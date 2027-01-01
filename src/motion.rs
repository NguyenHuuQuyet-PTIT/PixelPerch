//! One shared policy. Animations have a finite lifetime and only the displayed
//! panel can request frames. Offscreen workers only see the saving flag.
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use crate::config::{General, Motion};

static MODE: AtomicU8 = AtomicU8::new(1);
static SAVING: AtomicBool = AtomicBool::new(false);
static FULLSCREEN: AtomicBool = AtomicBool::new(false);
static ON_BATTERY: AtomicBool = AtomicBool::new(false);
thread_local! {
    static POINTER: Cell<Option<(f32,f32)>> = const { Cell::new(None) };
}

use crate::layout::RectF;
use std::time::Instant;
thread_local! {
    static CARD: Cell<Option<(Option<RectF>,Option<RectF>,Instant)>> = const { Cell::new(None) };
}

pub fn target(r: Option<RectF>, pointer: Option<(f32,f32)>) -> bool {
    let moved = POINTER.replace(pointer) != pointer;
    let before = CARD.get().and_then(|(_,r,_)| r);
    let after = r.filter(|_| enabled());
    if before == after { return moved && after.is_some(); }
    CARD.set(Some((before, after, Instant::now())));
    true
}
pub fn animating() -> bool {
    CARD.get().is_some_and(|(_,_,start)| enabled() && start.elapsed().as_millis() < 160)
}
pub fn pointer() -> Option<(f32,f32)> { POINTER.get() }
pub fn lift(area: RectF) -> f32 {
    let Some((before, after, start))=CARD.get() else {return 0.0};
    if !enabled() { return 0.0 }
    let progress = 1.0 - (1.0 - start.elapsed().as_secs_f32() / 0.16).max(0.0).powi(3);
    let matches = |r: RectF| area.contains(r.x+r.w*0.5, r.y+r.h*0.5);
    if after.is_some_and(matches) {progress} else if before.is_some_and(matches) {1.0-progress} else {0.0}
}
pub fn enabled() -> bool { MODE.load(Relaxed) > 0 }
pub fn advanced() -> bool { MODE.load(Relaxed) == 2 }
pub fn saving() -> bool { SAVING.load(Relaxed) }

fn policy(cfg: &General, system_animation: bool, full: bool, battery: bool) -> (u8, bool) {
    let game = cfg.game_mode && full;
    let save = game || (cfg.battery_saver && battery);
    let mode = if !system_animation || save { 0 } else {
        match cfg.motion { Motion::Static => 0, Motion::Smooth => 1, Motion::Advanced => 2 }
    };
    (mode, save)
}

pub fn power(cfg: &General) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_ok() {
        ON_BATTERY.store(s.SystemStatusFlag == 1 || (s.ACLineStatus == 0 && s.BatteryFlag & 128 == 0), Relaxed);
    }
    apply(cfg);
}

pub fn foreground(cfg: &General, full: bool) {
    if FULLSCREEN.swap(full, Relaxed) != full { apply(cfg); }
}

fn apply(cfg: &General) {
    let (mode, save) = policy(cfg, crate::ui::hover::animations_on(), FULLSCREEN.load(Relaxed), ON_BATTERY.load(Relaxed));
    MODE.store(mode, Relaxed);
    SAVING.store(save, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_moves_update_the_card_without_restarting_the_lift() {
        let card = Some(RectF {x: 0., y: 0., w: 180., h: 40.});
        target(None, None);
        assert!(target(card, Some((8., 20.))));
        let start = CARD.get().unwrap().2;
        assert!(target(card, Some((38., 20.))));
        assert_eq!(CARD.get().unwrap().2, start);
        assert!(!target(card, Some((38., 20.))));
        assert!(target(None, None));
        assert!(!target(None, Some((2., 2.))));
    }

    #[test]
    fn visual_policy_respects_system_flags_without_changing_preferences() {
        let mut c=General { game_mode:true, battery_saver:true, ..General::default() };
        assert_eq!(policy(&c,true,false,false),(1,false));
        c.motion=Motion::Advanced;
        assert_eq!(policy(&c,true,false,false),(2,false));
        assert_eq!(policy(&c,false,false,false),(0,false));
        assert_eq!(policy(&c,true,true,false),(0,true));
        assert_eq!(policy(&c,true,false,true),(0,true));
        c.game_mode=false;
        c.battery_saver=false;
        assert_eq!(policy(&c,true,true,true),(2,false));
        c.motion=Motion::Static;
        assert_eq!(policy(&c,true,false,false),(0,false));
    }
}
