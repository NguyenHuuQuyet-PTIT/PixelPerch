//! Opt-in, read-only sensor snapshots. Each tick has at most one worker.
//! A board/ACPI thermal zone isn't necessarily the CPU. Only use readings
//! whose device can be identified, and never show a missing sensor as 0 °C.
use std::sync::Mutex;
use std::time::{Instant,Duration};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{IWbemClassObject, IWbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator};
use windows::core::{BSTR, PCWSTR, w};
use crate::events::{AppEvent,EventSender};
use crate::i18n::tr;

pub type Readings = [Option<u32>;3];
const LIMITS: [u32;3] = [90,85,45];
static CURRENT: Mutex<Option<(Instant,Readings)>> = Mutex::new(None);

#[derive(Default)]
pub struct Monitor {
    running: bool,
    generation: u64,
    since: Option<Instant>,
    hot: [bool;3],
}
impl Monitor {
    pub fn enable(&mut self, enabled: bool) -> bool {
        if self.running==enabled {return false;}
        self.running=enabled;
        self.generation=self.generation.wrapping_add(1);
        self.since=None;
        self.hot=[false;3];
        if let Ok(mut state)=CURRENT.lock() {*state=None;}
        enabled
    }
    pub fn sample(&mut self, tx:&EventSender) {
        if !self.running || self.since.is_some() {return;}
        let epoch=self.generation;
        let tx=tx.clone();
        let worker=std::thread::Builder::new().name("sensors".into()).spawn(move ||{
            use windows::Win32::System::Com::{CoInitializeEx,CoUninitialize,COINIT_MULTITHREADED};
            let com=unsafe { CoInitializeEx(None,COINIT_MULTITHREADED) }.is_ok();
            let values=read(com);
            if com {unsafe { CoUninitialize(); }}
            tx.send(AppEvent::Temperatures(epoch,values));
        });
        if worker.is_ok(){self.since=Some(Instant::now());}
    }
    pub fn accept(&mut self, epoch:u64, readings:Readings) -> Option<String> {
        if !self.running || epoch!=self.generation {return None;}
        if self.since.take()?.elapsed()>Duration::from_secs(20) { return None; }
        if let Ok(mut state)=CURRENT.lock(){*state=Some((Instant::now(),readings));}
        let mut alerts=readings;
        for (i,value) in readings.into_iter().enumerate(){
            if let Some(v)=value && v+5<=LIMITS[i] {self.hot[i]=false;}
            if !self.hot[i] && value.is_some_and(|v|v>=LIMITS[i]) {
                self.hot[i]=true;
            } else {alerts[i]=None;}
        }
        let msg=summary(alerts);
        (!msg.is_empty()).then_some(msg)
    }
}

fn summary(values:Readings)->String {
    let labels=[tr("CPU"),tr("GPU"),tr("Battery")];
    values.iter().zip(labels).filter_map(|(val,name)|val.map(|v|format!("{name} {v}°C"))).collect::<Vec<_>>().join("  ·  ")
}
pub fn status()->Option<String>{
    let (at,values)=(*CURRENT.lock().ok()?)?;
    if at.elapsed()>Duration::from_secs(120){return None;}
    let msg=summary(values);
    Some(if msg.is_empty(){tr("No temperature sensor").into()}else{msg})
}

fn sensor(id:&str)->Option<usize>{
    let id=id.to_ascii_lowercase();
    let device=id.trim_start_matches('/').split('/').next()?;
    if matches!(device,"amdcpu"|"intelcpu"|"cpu"){Some(0)}
    else if matches!(device,"gpu-nvidia"|"gpu-amd"|"gpu-intel"|"nvidiagpu"|"atigpu"){Some(1)}
    else if device=="battery"{Some(2)}else{None}
}

fn update(values:&mut Readings, slot:usize, celsius:f64){
    let max=if slot==2{90.0}else{135.0};
    if celsius.is_finite() && (1.0..=max).contains(&celsius) {
        values[slot]=Some(values[slot].unwrap_or_default().max(celsius.round() as u32));
    }
}
fn property(row:&IWbemClassObject,key:PCWSTR)->Option<VARIANT>{
    let mut v=VARIANT::default();
    unsafe {row.Get(key,0,&mut v,None,None)}.ok()?;
    Some(v)
}

fn query(namespace:&str,sql:&str,mut f:impl FnMut(&IWbemClassObject))->Option<()>{
    unsafe {
        let loc:IWbemLocator=CoCreateInstance(&WbemLocator,None,CLSCTX_INPROC_SERVER).ok()?;
        let svc=loc.ConnectServer(&BSTR::from(namespace), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
        CoSetProxyBlanket(&svc,RPC_C_AUTHN_WINNT,RPC_C_AUTHZ_NONE,None,RPC_C_AUTHN_LEVEL_CALL,RPC_C_IMP_LEVEL_IMPERSONATE,None,EOAC_NONE).ok()?;
        let rows=svc.ExecQuery(&BSTR::from("WQL"),&BSTR::from(sql),WBEM_FLAG_FORWARD_ONLY|WBEM_FLAG_RETURN_IMMEDIATELY,None).ok()?;
        let started=Instant::now();
        for _ in 0..96 {
            let mut buf=[None]; let mut got=0;
            rows.Next(400,&mut buf,&mut got).ok().ok()?;
            if got==0 || started.elapsed()>Duration::from_secs(2){break;}
            f(buf[0].as_ref()?);
        }
    }
    Some(())
}

fn read(com:bool)->Readings{
    let mut values=[None;3];
    if com {
        for root in [r"ROOT\LibreHardwareMonitor",r"ROOT\OpenHardwareMonitor"] {
            let ok=query(root,"SELECT Identifier,Value FROM Sensor WHERE SensorType='Temperature'",|row|{
                let Some(id)=property(row,w!("Identifier")).and_then(|v|BSTR::try_from(&v).ok()) else{return};
                let Some(index)=sensor(&String::from_utf16_lossy(&id)) else{return};
                if let Some(t)=property(row,w!("Value")).and_then(|v|f64::try_from(&v).ok()) {update(&mut values,index,t);}
            });
            if ok.is_some() && values.iter().all(Option::is_some){break;}
        }
        if values[2].is_none(){
            query(r"ROOT\WMI","SELECT Temperature FROM BatteryTemperature WHERE Active=TRUE", |row|{
                if let Some(t)=property(row,w!("Temperature")).and_then(|v|u32::try_from(&v).ok()){
                    update(&mut values,2,f64::from(t)/10.0-273.15);
                }
            });
        }
    }
    if values[1].is_none(){
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1,IDXGIFactory1};
        if let Ok(f)=unsafe{CreateDXGIFactory1::<IDXGIFactory1>()}{
            for index in 0..8{
                let Ok(adapter)=(unsafe{f.EnumAdapters1(index)}) else{break};
                if let Ok(desc)=unsafe{adapter.GetDesc1()} && let Some(t)=crate::taskmgr::sys::gpu_temperature(desc.AdapterLuid){
                    update(&mut values,1,f64::from(t));
                }
            }
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn board_sensors_are_not_cpu_readings(){
        assert_eq!(sensor("/intelcpu/0/temperature/1"),Some(0));
        assert_eq!(sensor("/gpu-amd/2/temperature/0"),Some(1));
        assert_eq!(sensor("/battery/0/temperature/1"),Some(2));
        assert_eq!(sensor("/lpc/0/temperature/0"),None);
        let mut v=[None;3];
        for x in [f64::NAN,0.0,999.0,-31.0] { update(&mut v,0,x); }
        assert_eq!(v,[None;3]);
    }
    #[test]
    fn warning_needs_valid_reading_and_hysteresis(){
        let mut m=Monitor::default();
        assert!(m.enable(true));
        let epoch=m.generation;
        for (value,warn) in [(Some(89),false),(Some(90),true),(None,false),(Some(89),false),(Some(91),false),(Some(85),false),(Some(92),true)]{
            m.since=Some(Instant::now());
            assert_eq!(m.accept(epoch,[value,None,None]).is_some(),warn);
        }
        m.enable(false);
        assert!(m.accept(epoch,[Some(98);3]).is_none());
    }
    #[test]
    #[ignore]
    fn live_supported_temperature_sources_only(){
        use windows::Win32::System::Com::{CoInitializeEx,COINIT_MULTITHREADED};
        let v=read(unsafe{CoInitializeEx(None,COINIT_MULTITHREADED)}.is_ok());
        println!("Supported sensors, CPU/GPU/battery: {v:?}");
        assert!(v.iter().flatten().all(|x|(1..=135).contains(x)));
    }
}
