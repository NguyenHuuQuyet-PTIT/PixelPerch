//! Putting the app in its folder, taking its place in an update, and
//! removing it. Only for this account: nothing here needs an administrator.

use crate::i18n::{tr, trf};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_TIMEOUT, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, IsUserAnAdmin, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId, PostMessageW};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, w};

use super::identity::{self, Outcome};
use crate::events::WM_APP_QUIT;
use crate::log;
use crate::window::overlay::CLASS_NAME;

pub const EXE: &str = "pixelperch.exe";
const NEW: &str = "pixelperch.new";
/// What an update took the place of.
const OLD: &str = "pixelperch.old";
pub const NAME: &str = "PixelPerch AI";
/// How Windows' list of apps knows it.
const APPS_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PixelPerch AI");
const UPSTREAM_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PixelPerch");
/// The app has this long to end by itself.
const ENDING: Duration = Duration::from_secs(10);

pub fn known(folder: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        path
    }
}

/// Where it was installed before.
fn location(key: PCWSTR) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut len = size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("InstallLocation"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) };
    let n = buf.iter().position(|c| *c == 0)?;
    (r.is_ok() && n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

fn installed() -> Option<PathBuf> {
    location(APPS_KEY).filter(|d| d.is_absolute())
}

pub(super) fn upstream_installed() -> bool {
    location(UPSTREAM_KEY).is_some()
        || known(&FOLDERID_LocalAppData).is_some_and(|d| d.join(r"Programs\PixelPerch").join(EXE).is_file())
}

pub fn default_dir() -> PathBuf {
    installed().unwrap_or_else(|| known(&FOLDERID_LocalAppData).unwrap_or_else(|| PathBuf::from(r"C:\")).join("Programs").join(NAME))
}

/// A folder of its own in the one picked.
pub fn folder_in(picked: &Path) -> PathBuf {
    let own = picked.file_name().is_some_and(|n| n.eq_ignore_ascii_case(NAME)) || is_ai_copy(picked);
    if own { picked.into() } else { picked.join(NAME) }
}

/// Both editions have the same filename. This mode is present in every quota
/// build including the first portable release. It identifies which edition
/// occupies a folder, independently of update signature checks.
fn is_ai_copy(dir: &Path) -> bool {
    const MODE: &[u8] = b"--claude-quota";
    let mut bytes = Vec::new();
    let Ok(file) = File::open(dir.join(EXE)) else { return false };
    file.take(16 * 1024 * 1024).read_to_end(&mut bytes).is_ok() && bytes.windows(MODE.len()).any(|w| w == MODE)
}

fn same_path(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// The overlay class and mutex are shared. Only close the exact running
/// copy that is about to be updated or removed. A different copy stays open.
fn quit_running(dir: &Path) -> Result<bool, String> {
    let Ok(app) = (unsafe { FindWindowW(CLASS_NAME, None) }) else { return Ok(true) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(app, Some(&mut pid)) };
    let matches = crate::taskmgr::sys::exe_path(pid).is_some_and(|p| same_path(Path::new(&p), &dir.join(EXE)));
    if !matches || !is_ai_copy(dir) {
        return Ok(false);
    }
    end(app, pid).map_err(|e| trf("PixelPerch is still running and couldn't be closed: {}", &[&e]))?;
    Ok(true)
}

fn end(app: HWND, pid: u32) -> windows::core::Result<()> {
    unsafe {
        let process = match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(p) => p,
            // It has ended meanwhile.
            Err(_) if FindWindowW(CLASS_NAME, None).is_err() => return Ok(()),
            Err(e) => return Err(e),
        };
        let mut owner = 0;
        GetWindowThreadProcessId(app, Some(&mut owner));
        if owner == pid {
            let _ = PostMessageW(Some(app), WM_APP_QUIT, WPARAM(0), LPARAM(0));
        }
        let done = WaitForSingleObject(process, ENDING.as_millis() as u32);
        let _ = CloseHandle(process);
        if done == WAIT_OBJECT_0 { Ok(()) } else { Err(ERROR_TIMEOUT.to_hresult().into()) }
    }
}

/// Lays `program` ready in `dir`. Whatever is wrong with the folder shows
/// here, before the running app is closed.
fn stage(program: &[u8], dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(NEW), program)
}

/// Makes what `stage` laid there the app. One that is there (or still
/// running) is moved aside first, and comes back if anything goes wrong.
fn swap(dir: &Path) -> io::Result<()> {
    swap_to(&dir.join(EXE))
}

/// The same for a program that may have another name (a portable copy).
fn swap_to(exe: &Path) -> io::Result<()> {
    crate::ai::quota::listener::stop(exe);
    let (new, old) = (exe.with_file_name(NEW), exe.with_file_name(OLD));
    // A virus scanner or the program's last moments can hold it.
    let had = exe.is_file();
    if had {
        patiently(|| {
            let _ = std::fs::remove_file(&old);
            std::fs::rename(exe, &old)
        })?;
    }
    if let Err(e) = patiently(|| std::fs::rename(&new, exe)) {
        if had {
            let _ = std::fs::rename(&old, exe);
        }
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    Ok(())
}

fn patiently(act: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let since = Instant::now();
    loop {
        match act() {
            Err(_) if since.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(200)),
            done => return done,
        }
    }
}

/// At the app's start: what it took the place of goes.
pub fn tidy(dir: &Path) {
    let old = dir.join(OLD);
    if !old.exists() {
        return;
    }
    crate::net::spawn("setup-tidy", move || {
        // Its watchdog can take a moment to end.
        if let Err(e) = patiently(|| std::fs::remove_file(&old)) {
            log::debug(&format!("setup: the old version is still there: {e}"));
        }
    });
}

/// This program, as the app or as a setup. Read and written, not copied: the
/// mark of a download would go along.
fn this_as(app: bool) -> Result<Vec<u8>, String> {
    let bytes = std::env::current_exe().and_then(std::fs::read).map_err(|e| trf("This file can't be read: {}", &[&e]))?;
    identity::belonging(&bytes, app)
}

/// Makes the program at `exe` the app if it is still named a setup, as the
/// portable copies up to 1.3.0 are: Windows never gave those their identity,
/// however often they were set up (#253). Whether it changed anything; the
/// new one counts from the next start on.
pub fn become_app(exe: &Path) -> Result<bool, String> {
    let now = std::fs::read(exe).map_err(|e| trf("This file can't be read: {}", &[&e]))?;
    let app = identity::belonging(&now, true)?;
    if app == now {
        return Ok(false);
    }
    let dir = exe.parent().unwrap_or(exe);
    stage(&app, dir).and_then(|_| swap_to(exe)).map_err(|e| trf("It couldn't be put in that folder: {}", &[&e]))?;
    Ok(true)
}

/// An uninstall can leave the fork's data for a later reinstall.
const RETAINED: &str = ".pixelperch-ai";

fn can_install(dir: &Path) -> bool {
    if !matches!(std::fs::symlink_metadata(dir.join(EXE)), Err(e) if e.kind() == io::ErrorKind::NotFound) {
        return is_ai_copy(dir);
    }
    let data = dir.join("data");
    !data.exists() || data.join(RETAINED).is_file()
}

/// A fresh installation should not compete with a previous copy at sign-in.
/// Never rewrite config.toml when repairing or upgrading.
fn initial_config(dir: &Path, startup: bool) -> io::Result<()> {
    let data = dir.join("data");
    std::fs::create_dir_all(&data)?;
    let file = OpenOptions::new().create_new(true).write(true).open(data.join("config.toml"));
    match file {
        Ok(mut f) => writeln!(f, "theme = \"mist\"\n\n[general]\nlanguage = \"vi\"\nupdates = true\nstart_with_windows = {startup}"),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

pub struct Installed {
    pub started: bool,
    pub notifications: Option<Outcome>,
}

// Setup and portable users get the same optional connectors. Installing only
// unpacks them. Browser registration and Claude configuration are opt-in.
macro_rules! companions {
    ($($file:literal),* $(,)?) => {
        const COMPANIONS: &[(&str, &[u8])] = &[$(($file, include_bytes!(concat!("../../", $file)))),*];
    };
}

companions!(
    "scripts/connect-quota.ps1", "scripts/connect-claude.ps1",
    "extensions/ai-quota/manifest.json", "extensions/ai-quota/README.md",
    "extensions/ai-quota/read.mjs", "extensions/ai-quota/popup.mjs",
    "extensions/ai-quota/sync.mjs", "extensions/ai-quota/worker.mjs",
    "extensions/ai-quota/usage.html", "extensions/ai-quota/usage.mjs",
    "extensions/ai-quota/popup.html", "extensions/ai-quota/popup.css",
    "docs/AI-QUOTA.vi.md", "docs/pictures/ai-quota.png",
    "docs/pictures/ai-quota-details.png",
    "docs/pictures/ai-quota-bars.png", "docs/pictures/ai-quota-night.png",
    "docs/pictures/ai-quota-both.png", "docs/pictures/ai-sync-browser.png",
    "docs/pictures/ai-sync-sources.png", "docs/pictures/ai-extension.png",
    "docs/pictures/ai-themes.png",
    "docs/pictures/ai-themes-dark.png", "docs/pictures/ai-sync-connected.png",
    "docs/CONNECT-AI.html",
    "LICENSE", "res/brands/LICENSE.txt", "PRIVACY.md",
);

fn unpack_companions(dir: &Path, upgrade: bool) -> io::Result<()> {
    let base = dir.canonicalize()?;
    for &(file, bytes) in COMPANIONS {
        let path = dir.join(file);
        let folder = path.parent().unwrap();
        std::fs::create_dir_all(folder)?;
        if !folder.canonicalize()?.starts_with(&base) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if !upgrade && path.exists() {
            continue;
        }
        // Never follow links when writing a replacement.
        let tmp = path.with_extension(format!("{}.new", std::process::id()));
        let mut out = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let result = out.write_all(bytes);
        drop(out);
        if let Err(e) = result.and_then(|_| std::fs::rename(&tmp, &path)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    Ok(())
}

fn remove_companions(dir: &Path) {
    let Ok(base) = dir.canonicalize() else { return };
    for &(name, bytes) in COMPANIONS {
        let path = dir.join(name);
        if path.canonicalize().is_ok_and(|p| p.starts_with(&base))
            && path.metadata().is_ok_and(|m| m.len() == bytes.len() as u64)
            && std::fs::read(&path).is_ok_and(|file| file == bytes)
        {
            let _ = std::fs::remove_file(path);
        }
    }
    for folder in ["extensions/ai-quota", "extensions", "scripts", "docs/pictures", "docs", "res/brands", "res"] {
        let path = dir.join(folder);
        if path.canonicalize().is_ok_and(|p| p.starts_with(&base)) {
            let _ = std::fs::remove_dir(path);
        }
    }
}

pub fn install(dir: &Path, notifications: bool) -> Result<Installed, String> {
    if !can_install(dir) {
        return Err(trf("It couldn't be put in that folder: {}", &[&dir.display()]));
    }
    let program = this_as(true)?;
    let unfit = |e: io::Error| trf("It couldn't be put in that folder: {}", &[&e]);
    let upgrade = is_ai_copy(dir);
    stage(&program, dir).map_err(unfit)?;
    let launch = quit_running(dir)?;
    if let Err(e) = swap(dir) {
        // The one that was closed goes on.
        if launch && is_ai_copy(dir) {
            let _ = start(dir);
        }
        return Err(unfit(e));
    }
    initial_config(dir, launch && !upstream_installed()).map_err(unfit)?;
    unpack_companions(dir, upgrade).map_err(unfit)?;
    if let Err(e) = list(dir, program.len()) {
        log::debug(&format!("setup: not in the list of apps: {e}"));
    }
    if let Err(e) = shortcut(dir) {
        log::debug(&format!("setup: no shortcut: {e}"));
    }
    let known = notifications.then(|| identity::register(dir, true));
    if launch {
        start(dir)?;
    }
    Ok(Installed { started: launch, notifications: known })
}

/// Takes the place of the app in `dir` and starts it. If that can't be done,
/// the old one starts again.
pub fn update(dir: &Path) -> Result<(), String> {
    if !is_ai_copy(dir) {
        return Err(tr("there is no app to update").into());
    }
    let mut launch = true;
    let done = this_as(true).and_then(|program| {
        stage(&program, dir).map_err(|e| e.to_string())?;
        launch = quit_running(dir)?;
        swap(dir).map_err(|e| e.to_string())?;
        unpack_companions(dir, true).map_err(|e| e.to_string())?;
        // Copies that were only unpacked aren't in Windows' list.
        if installed().is_some_and(|d| d == dir) {
            let _ = list(dir, program.len()).inspect_err(|e| log::debug(&format!("setup: {e}")));
        }
        identity::refresh(dir);
        Ok(())
    });
    if launch {
        start(dir)?;
    }
    done
}

/// Starts the app, as the user and not as an administrator.
fn start(dir: &Path) -> Result<(), String> {
    let exe = dir.join(EXE);
    let mut run = if unsafe { IsUserAnAdmin() }.as_bool() {
        let mut shell = Command::new("explorer.exe");
        shell.arg(&exe);
        shell
    } else {
        Command::new(&exe)
    };
    run.current_dir(dir).spawn().map(|_| ()).map_err(|e| trf("It couldn't be started: {}", &[&e]))
}

fn write(name: &str, text: &str) -> windows::core::Result<()> {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, APPS_KEY, &HSTRING::from(name), REG_SZ.0, Some(wide.as_ptr().cast()), size_of_val(&wide[..]) as u32) }.ok()
}

fn write_number(name: &str, n: u32) -> windows::core::Result<()> {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, APPS_KEY, &HSTRING::from(name), REG_DWORD.0, Some((&raw const n).cast()), 4) }.ok()
}

/// Into Windows' list of installed apps.
fn list(dir: &Path, size: usize) -> windows::core::Result<()> {
    let exe = dir.join(EXE);
    write("DisplayName", NAME)?;
    write("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    write("Publisher", env!("CARGO_PKG_AUTHORS"))?;
    write("DisplayIcon", &exe.to_string_lossy())?;
    write("InstallLocation", &dir.to_string_lossy())?;
    write("UninstallString", &format!("\"{}\" {}", exe.display(), super::UNINSTALL))?;
    write("URLInfoAbout", crate::update::PAGE)?;
    write_number("EstimatedSize", (size / 1024) as u32)?;
    write_number("NoModify", 1)?;
    write_number("NoRepair", 1)
}

fn shortcut_file() -> Option<PathBuf> {
    known(&FOLDERID_Programs).map(|d| d.join(format!("{NAME}.lnk")))
}

/// In the Start menu. The app has no window to show, so it opens Settings.
fn shortcut(dir: &Path) -> windows::core::Result<()> {
    let Some(file) = shortcut_file() else { return Ok(()) };
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(dir.join(EXE).as_path()))?;
        link.SetArguments(w!("--settings"))?;
        link.SetWorkingDirectory(&HSTRING::from(dir))?;
        link.SetDescription(&HSTRING::from(tr("Dynamic Island and dock")))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_path()), true)
    }
}

/// Started in the folder that is to go: a copy outside of it does the rest.
/// It stays in the folder for temporary files, which Windows clears.
pub fn leave_and_uninstall() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no folder")?;
    let (copy, _held) = stage_temp("PixelPerch-AI-Uninstall.exe", &this_as(false)?).map_err(|e| e.to_string())?;
    start_setup(&copy, super::UNINSTALL_FROM, dir)
}

/// What staged folders are called, so a later start can clear them away.
pub const STAGED: &str = "PixelPerch-AI-stage-";
/// Lets other programs read a held file, and no more.
const SHARE_READ: u32 = 0x1;

/// Writes `bytes` as `name` in a new folder of its own in %TEMP%, and holds it
/// open so that nothing can change it while it is started (GHSA-rfh6-5x47-2vq6):
/// a fixed name there could be put in place first, or swapped once written.
/// Keep the `File` until the program has started.
pub fn stage_temp(name: &str, bytes: &[u8]) -> io::Result<(PathBuf, File)> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("{STAGED}{}-{nanos}", std::process::id()));
    // Not create_dir_all: a folder already there is someone else's.
    std::fs::create_dir(&dir)?;
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path)?.write_all(bytes)?;
    let mut held = OpenOptions::new().read(true).share_mode(SHARE_READ).open(&path)?;
    let mut now = Vec::with_capacity(bytes.len());
    held.read_to_end(&mut now)?;
    if now != bytes {
        return Err(io::Error::other("the staged file changed"));
    }
    Ok((path, held))
}

/// Staged folders that are no longer in use.
pub fn clear_staged() {
    let Ok(all) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for e in all.flatten() {
        if e.file_name().to_string_lossy().starts_with(STAGED) && e.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Starts the setup `exe` from its own folder, to do `what` with `dir`.
pub fn start_setup(exe: &Path, what: &str, dir: &Path) -> Result<(), String> {
    let home = exe.parent().ok_or("no folder")?;
    Command::new(exe).arg(what).arg(dir).current_dir(home).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Takes everything back; settings and history only if `data`.
pub fn uninstall(dir: &Path, data: bool) -> Result<(), String> {
    if !is_ai_copy(dir) || !installed().is_some_and(|d| same_path(&d, dir)) {
        return Err(tr("PixelPerch isn't in that folder any more").into());
    }
    let launch = quit_running(dir)?;
    // All or nothing: its watchdog, or a scanner, can still hold it.
    crate::ai::quota::listener::stop(&dir.join(EXE));
    if let Err(e) = patiently(|| free(&dir.join(EXE))) {
        if launch {
            let _ = start(dir);
        }
        return Err(trf("PixelPerch is still in use: {}", &[&e]));
    }
    identity::unregister(dir);
    crate::ai::quota::registration::uninstall(&dir.join(EXE));
    if let Err(e) = crate::autostart::remove() {
        log::debug(&format!("setup: {e}"));
    }
    if let Some(link) = shortcut_file() {
        let _ = std::fs::remove_file(link);
    }
    remove_files(dir, data).map_err(|e| trf("Some files are still in use: {}", &[&e]))?;
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, APPS_KEY) };
    Ok(())
}

/// Whether nothing runs or holds it.
fn free(exe: &Path) -> io::Result<()> {
    std::fs::OpenOptions::new().write(true).open(exe).map(|_| ())
}

/// Only what is ours; the folder too, if nothing else is in it.
fn remove_files(dir: &Path, data: bool) -> io::Result<()> {
    patiently(|| std::fs::remove_file(dir.join(EXE)))?;
    remove_companions(dir);
    for left in [OLD, NEW] {
        let _ = std::fs::remove_file(dir.join(left));
    }
    let kept = dir.join("data");
    if kept.is_dir() {
        if data {
            patiently(|| std::fs::remove_dir_all(&kept))?;
        } else {
            let _ = OpenOptions::new().create_new(true).write(true).open(kept.join(RETAINED));
        }
    }
    let _ = std::fs::remove_dir(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;

    /// Starts a console program without a window.
    const CREATE_NO_WINDOW: u32 = windows::Win32::System::Threading::CREATE_NO_WINDOW.0;

    #[test]
    fn a_staged_file_is_new_held_unchanged_and_still_starts() {
        // A real program, so starting it while held is tried too.
        let cmd = std::fs::read(r"C:\Windows\System32\cmd.exe").unwrap();
        let (path, held) = stage_temp("np-stage-test.exe", &cmd).unwrap();
        let dir = path.parent().unwrap().to_path_buf();
        assert!(dir.file_name().unwrap().to_string_lossy().starts_with(STAGED));
        assert_eq!(std::fs::read(&path).unwrap(), cmd);
        assert!(OpenOptions::new().write(true).open(&path).is_err(), "nobody may change it while held");
        assert!(std::fs::remove_file(&path).is_err(), "nor take it away");
        // Hidden: a console program flashes a window otherwise.
        let ran = Command::new(&path).args(["/c", "exit", "0"]).creation_flags(CREATE_NO_WINDOW).status().unwrap();
        assert!(ran.success());
        drop(held);
        // Each stage is a folder of its own.
        let (again, held2) = stage_temp("np-stage-test.exe", b"x").unwrap();
        assert_ne!(again.parent(), Some(dir.as_path()));
        drop(held2);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(again.parent().unwrap());
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("np-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn setup_provides_connectors_without_configuring_them_or_removing_unrelated_files() {
        let d = folder("connectors");
        let manifest = d.join("extensions/ai-quota/manifest.json");
        std::fs::write(d.join("LICENSE"), b"unrelated").unwrap();
        unpack_companions(&d, false).unwrap();
        assert_eq!(std::fs::read(d.join("LICENSE")).unwrap(), b"unrelated");
        assert!(!d.join("data").exists() && !d.join("com.pixelperch.quota.json").exists());
        assert!(manifest.is_file());
        std::fs::write(&manifest, b"prior build").unwrap();
        unpack_companions(&d, true).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
        assert_eq!(json["manifest_version"], 3);
        assert_eq!(json["background"]["service_worker"], "worker.mjs");
        for module in ["worker.mjs", "sync.mjs", "read.mjs", "popup.mjs", "usage.html", "usage.mjs"] {
            assert!(manifest.parent().unwrap().join(module).is_file());
        }
        std::fs::write(d.join("scripts/custom.ps1"), b"user file").unwrap();
        remove_companions(&d);
        assert!(!manifest.exists() && d.join("scripts/custom.ps1").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn it_gets_a_folder_of_its_own() {
        assert_eq!(folder_in(Path::new(r"D:\Apps")), Path::new(r"D:\Apps\PixelPerch AI"));
        assert_eq!(folder_in(Path::new(r"D:\")), Path::new(r"D:\PixelPerch AI"));
        assert_eq!(folder_in(Path::new(r"D:\Apps\pixelperch ai")), Path::new(r"D:\Apps\pixelperch ai"));
        let d = folder("own");
        std::fs::write(d.join(EXE), "original").unwrap();
        assert_eq!(folder_in(&d), d.join(NAME));
        std::fs::write(d.join(EXE), "fork --claude-quota").unwrap();
        assert_eq!(folder_in(&d), d);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn another_editions_program_and_data_are_never_install_update_or_remove_targets() {
        let d = folder("isolation");
        assert!(can_install(&d));
        let data = d.join("data");
        std::fs::create_dir(&data).unwrap();
        std::fs::write(data.join("config.toml"), "original settings").unwrap();
        assert!(!can_install(&d));
        std::fs::write(d.join(EXE), "original").unwrap();
        assert!(install(&d, false).is_err());
        assert!(update(&d).is_err());
        assert!(uninstall(&d, true).is_err());
        assert_eq!(std::fs::read(d.join(EXE)).unwrap(), b"original");
        assert_eq!(std::fs::read(data.join("config.toml")).unwrap(), b"original settings");
        assert!(!d.join(NEW).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_existing_edition_keeps_startup_and_reinstall_keeps_the_users_preferences() {
        let d = folder("defaults");
        initial_config(&d, false).unwrap();
        let path = d.join(r"data\config.toml");
        let config = crate::config::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(config.general.language, "vi");
        assert_eq!(config.theme, "mist");
        assert!(!config.general.start_with_windows && config.general.updates);
        std::fs::write(&path, "custom settings").unwrap();
        initial_config(&d, true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"custom settings");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn put(program: &[u8], dir: &Path) -> io::Result<()> {
        stage(program, dir).and_then(|_| swap(dir))
    }

    #[test]
    fn a_portable_copy_becomes_the_app_whatever_its_name() {
        let d = folder("portable");
        let exe = d.join("My PixelPerch.exe");
        let setup = include_bytes!("../../res/app.manifest");
        std::fs::write(&exe, setup).unwrap();
        assert_eq!(become_app(&exe), Ok(true));
        assert_eq!(std::fs::read(&exe).unwrap(), identity::belonging(setup, true).unwrap());
        assert_eq!(std::fs::read(d.join(OLD)).unwrap(), setup, "the running one is moved aside");
        assert_eq!(become_app(&exe), Ok(false), "only once");
        std::fs::write(&exe, "something else").unwrap();
        assert!(become_app(&exe).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_it_cant_be_in_shows_before_anything_is_closed() {
        let d = folder("unfit");
        std::fs::write(d.join("file"), "x").unwrap();
        assert!(stage(b"one", &d.join("file").join("PixelPerch")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_new_version_takes_the_place_and_settings_stay() {
        let d = folder("put").join("PixelPerch");
        put(b"one", &d).unwrap();
        std::fs::create_dir_all(d.join("data")).unwrap();
        std::fs::write(d.join("data").join("config.toml"), "theme").unwrap();
        put(b"two", &d).unwrap();
        assert_eq!(std::fs::read(d.join(EXE)).unwrap(), b"two");
        assert_eq!(std::fs::read(d.join("data").join("config.toml")).unwrap(), b"theme");
        tidy(&d);
        patiently(|| if d.join(OLD).exists() { Err(io::ErrorKind::ResourceBusy.into()) } else { Ok(()) }).unwrap();
        assert!(!d.join(NEW).exists());
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn a_running_program_can_be_replaced() {
        let d = folder("running");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", d.join(EXE)).unwrap();
        let mut child = Command::new(d.join(EXE)).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn().unwrap();
        let busy = free(&d.join(EXE)).is_err();
        let done = put(b"new", &d);
        let _ = child.kill();
        let _ = child.wait();
        done.unwrap();
        assert!(busy && free(&d.join(EXE)).is_ok());
        assert_eq!(std::fs::read(d.join(EXE)).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn removing_leaves_what_isnt_ours() {
        let fill = |d: &Path| {
            std::fs::create_dir_all(d.join("data")).unwrap();
            std::fs::write(d.join(EXE), "x").unwrap();
            std::fs::write(d.join("data").join("a"), "x").unwrap();
        };
        let d = folder("remove");
        fill(&d);
        remove_files(&d, false).unwrap();
        assert!(can_install(&d));
        assert!(d.join("data").join("a").exists() && !d.join(EXE).exists());
        fill(&d);
        std::fs::write(d.join("mine.txt"), "x").unwrap();
        remove_files(&d, true).unwrap();
        assert!(d.join("mine.txt").exists() && !d.join("data").exists());
        std::fs::remove_file(d.join("mine.txt")).unwrap();
        fill(&d);
        remove_files(&d, true).unwrap();
        assert!(!d.exists());
    }
}
