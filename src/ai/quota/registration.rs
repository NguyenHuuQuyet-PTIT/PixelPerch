//! Opt-in native messaging for this Windows user. Only the packaged extension
//! can subscribe. Moving a portable link requires a separate user action.
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
use windows::core::{HSTRING, PCWSTR};

pub(super) const ORIGIN: &str = "chrome-extension://gjenobddmemaobobkeahbnbcnkiobhgd/";
const HOST: &str = "com.pixelperch.quota";
const MANIFEST: &str = "com.pixelperch.quota.json";
const BROWSERS: [&str; 3] = [r"Google\Chrome", r"Microsoft\Edge", r"BraveSoftware\Brave-Browser"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkState {
    #[default]
    Off,
    On,
    Watching {
        web: u8,
        profile: u8,
    },
    Busy,
    Previous,
    Conflict,
    Failed,
}

fn keys() -> [String; 3] {
    BROWSERS.map(|browser| format!(r"Software\{browser}\NativeMessagingHosts\{HOST}"))
}

fn path(key: &str) -> io::Result<Option<String>> {
    let mut data = [0u16; 4096];
    let mut len = size_of_val(&data) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    if matches!(result, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
        return Ok(None);
    }
    result.ok().map_err(io::Error::other)?;
    let value = String::from_utf16(&data[..(len as usize / 2)]).map_err(io::Error::other)?;
    Ok(Some(value.trim_end_matches('\0').into()))
}

fn remove_key(key: &str, target: &str) -> io::Result<()> {
    if path(key)?.is_some_and(|v| v.eq_ignore_ascii_case(target)) {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), PCWSTR::null()) }
            .ok()
            .map_err(io::Error::other)?;
    }
    Ok(())
}

fn set_key(key: &str, target: &str) -> io::Result<()> {
    let data: Vec<_> = target.encode_utf16().chain([0]).collect();
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            PCWSTR::null(),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            size_of_val(&data[..]) as u32,
        )
    }
    .ok()
    .map_err(io::Error::other)
}

fn expected(exe: &Path) -> serde_json::Value {
    serde_json::json!({
        "name": HOST, "description": "PixelPerch quota", "path": exe,
        "type": "stdio", "allowed_origins": [ORIGIN],
    })
}

fn own(file: &Path, exe: &Path) -> io::Result<bool> {
    let metadata = match file.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if metadata.is_file() && metadata.len() <= 16384 && serde_json::from_slice::<serde_json::Value>(&fs::read(file)?).ok() == Some(expected(exe)) {
        return Ok(true);
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

// Only the default value of the three browser-specific keys is ours. Keep
// registry effects out of the tests, including on machines running the app.
trait Registry {
    fn get(&self, key: &str) -> io::Result<Option<String>>;
    fn write(&mut self, key: &str, value: &str) -> io::Result<()>;
    fn remove(&mut self, key: &str, expected: &str) -> io::Result<()>;
    fn stop(&mut self, exe: &Path);
}

struct WindowsRegistry;

impl Registry for WindowsRegistry {
    fn get(&self, key: &str) -> io::Result<Option<String>> {
        path(key)
    }
    fn write(&mut self, key: &str, value: &str) -> io::Result<()> {
        set_key(key, value)
    }
    fn remove(&mut self, key: &str, expected: &str) -> io::Result<()> {
        remove_key(key, expected)
    }
    fn stop(&mut self, exe: &Path) {
        super::listener::stop(exe);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Check,
    Connect,
    Disconnect,
    Transfer,
}

// Recognise the portable bundle without launching the old program. Require
// all three registrations, a plain local path, our exact five-field host
// manifest and the packaged extension's pinned key. Installed copies do not
// have README-VI.txt. An absent folder is not proof of ownership.
fn previous(values: &[Option<String>]) -> Option<PathBuf> {
    let first = values.first()?.as_deref()?;
    if values.len() != BROWSERS.len() || !values.iter().all(|v| v.as_deref() == Some(first)) {
        return None;
    }
    let file = Path::new(first);
    let Component::Prefix(prefix) = file.components().next()? else { return None };
    let Prefix::Disk(letter) = prefix.kind() else { return None };
    if !file.is_absolute() || file.file_name()? != MANIFEST || first[2..].contains([':', '\0']) || file.components().any(|c| matches!(c, Component::ParentDir))
    {
        return None;
    }
    let root = HSTRING::from(format!("{}:\\", char::from(letter)));
    if !matches!(unsafe { GetDriveTypeW(&root) }, 2 | 3 | 6) {
        return None;
    }
    let dir = file.parent()?;
    let plain = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.file_attributes() & 0x400 == 0);
    let exe = dir.join("pixelperch.exe");
    let companion = dir.join("extensions/ai-quota/manifest.json");
    // Check from the root down before accessing any child of a junction.
    if !dir.ancestors().collect::<Vec<_>>().into_iter().rev().all(plain)
        || !plain(&dir.join("extensions"))
        || !plain(&dir.join("extensions/ai-quota"))
        || ![file, exe.as_path(), companion.as_path()].into_iter().all(plain)
        || !dir.join("README-VI.txt").symlink_metadata().is_ok_and(|m| m.is_file())
        || !own(file, &exe).ok()?
    {
        return None;
    }
    let mut data = Vec::new();
    fs::File::open(companion).ok()?.take(16_385).read_to_end(&mut data).ok()?;
    if data.len() > 16_384 {
        return None;
    }
    let ext: serde_json::Value = serde_json::from_slice(&data).ok()?;
    let packaged: serde_json::Value = serde_json::from_slice(include_bytes!("../../../extensions/ai-quota/manifest.json")).ok()?;
    if ext["manifest_version"] != 3 || !packaged["key"].is_string() || ext["key"] != packaged["key"] {
        return None;
    }
    // The same edition marker used by setup::install::is_ai_copy.
    const MARKER: &[u8] = b"--claude-quota";
    data.clear();
    fs::File::open(&exe).ok()?.take(16 * 1024 * 1024).read_to_end(&mut data).ok()?;
    (data.starts_with(b"MZ")
        && [MARKER, HOST.as_bytes(), ORIGIN.as_bytes()]
            .into_iter()
            .all(|needle| data.windows(needle.len()).any(|w| w == needle)))
    .then_some(exe)
}

fn change(reg: &mut impl Registry, exe: &Path, command: Action) -> io::Result<LinkState> {
    if !exe.is_absolute()
        || !matches!(exe.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        || !exe
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("pixelperch.exe"))
        || exe.to_str().is_none()
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let file = exe.with_file_name(MANIFEST);
    let target = file.to_str().unwrap();
    let exists = own(&file, exe)?;
    let keys = keys();
    if command == Action::Disconnect {
        for key in &keys {
            reg.remove(key, target)?;
        }
        if exists && own(&file, exe)? {
            fs::remove_file(file)?;
        }
        reg.stop(exe);
        return Ok(LinkState::Off);
    }

    // Snapshot before touching the destination. Never take over a mixture
    // of current, foreign or missing keys, even on an explicit transfer.
    let before = keys.iter().map(|k| reg.get(k)).collect::<io::Result<Vec<_>>>()?;
    let old = if before.iter().flatten().any(|v| !v.eq_ignore_ascii_case(target)) {
        let Some(other) = previous(&before) else { return Ok(LinkState::Conflict) };
        if command != Action::Transfer {
            return Ok(LinkState::Previous);
        }
        Some(other)
    } else {
        if command == Action::Transfer {
            return Ok(LinkState::Conflict);
        }
        None
    };
    if command == Action::Check {
        return Ok(if exists && before.iter().all(Option::is_some) {
            LinkState::On
        } else {
            LinkState::Off
        });
    }
    if !exe.is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    if !exists {
        let mut stream = OpenOptions::new().write(true).create_new(true).open(&file)?;
        if let Err(error) = stream.write_all(&serde_json::to_vec(&expected(exe))?) {
            drop(stream);
            let _ = fs::remove_file(&file);
            return Err(error);
        }
    }
    let mut written: Vec<usize> = Vec::new();
    let result = (|| -> io::Result<()> {
        for (i, key) in keys.iter().enumerate() {
            if reg.get(key)? != before[i] {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            if old.is_some() || before[i].is_none() {
                reg.write(key, target)?;
                written.push(i);
            }
        }
        if !own(&file, exe)? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        for key in &keys {
            if !reg.get(key)?.is_some_and(|s| s.eq_ignore_ascii_case(target)) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        // Restore only values we actually changed and still control. Do
        // not erase someone else's concurrent edit or a referenced file.
        for &i in written.iter().rev() {
            let key = &keys[i];
            if reg.get(key).ok().flatten().as_deref() == Some(target) {
                match &before[i] {
                    Some(value) => {
                        let _ = reg.write(key, value);
                    }
                    None => {
                        let _ = reg.remove(key, target);
                    }
                }
            }
        }
        if !exists && keys.iter().all(|k| reg.get(k).is_ok_and(|v| v.is_none_or(|s| !s.eq_ignore_ascii_case(target)))) && own(&file, exe).unwrap_or(false) {
            let _ = fs::remove_file(&file);
        }
        return Err(error);
    }
    if let Some(other) = old {
        reg.stop(&other);
    }
    Ok(LinkState::On)
}

pub(super) fn apply(command: Option<bool>) -> LinkState {
    run(match command {
        Some(true) => Action::Connect,
        Some(false) => Action::Disconnect,
        None => Action::Check,
    })
}

pub(super) fn migrate() -> LinkState {
    run(Action::Transfer)
}

fn run(command: Action) -> LinkState {
    if crate::store::STORE {
        return LinkState::Failed;
    }
    match std::env::current_exe().and_then(|exe| {
        let state = change(&mut WindowsRegistry, &exe, command)?;
        if state != LinkState::On {
            return Ok(state);
        }
        let web = super::listener::subscriptions(&exe, super::Feed::Web);
        let profile = super::listener::subscriptions(&exe, super::Feed::Profile);
        Ok(if web == 0 && profile == 0 {
            state
        } else {
            LinkState::Watching { web, profile }
        })
    }) {
        Ok(state) => state,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => LinkState::Conflict,
        Err(_) => LinkState::Failed,
    }
}

pub(crate) fn uninstall(exe: &Path) {
    let _ = change(&mut WindowsRegistry, exe, Action::Disconnect);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Memory {
        values: HashMap<String, String>,
        stopped: Vec<PathBuf>,
        fail_at: Option<usize>,
        writes: usize,
        interfere: bool,
    }

    impl Registry for Memory {
        fn get(&self, key: &str) -> io::Result<Option<String>> {
            Ok(self.values.get(key).cloned())
        }
        fn write(&mut self, key: &str, value: &str) -> io::Result<()> {
            self.writes += 1;
            if self.fail_at == Some(self.writes) {
                if self.interfere {
                    self.values.insert(keys()[0].clone(), "another host".into());
                }
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            self.values.insert(key.into(), value.into());
            Ok(())
        }
        fn remove(&mut self, key: &str, expected: &str) -> io::Result<()> {
            if self.get(key)?.as_deref() == Some(expected) {
                self.values.remove(key);
            }
            Ok(())
        }
        fn stop(&mut self, exe: &Path) {
            self.stopped.push(exe.to_owned());
        }
    }

    struct Bundle(PathBuf);
    impl Bundle {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("PixelPerch.Host.{}.{}", std::process::id(), super::super::next_generation()));
            fs::create_dir(&dir).unwrap();
            let exe = dir.join("pixelperch.exe");
            fs::write(&exe, format!("MZ--claude-quota {HOST} {ORIGIN}")).unwrap();
            fs::create_dir_all(dir.join("extensions/ai-quota")).unwrap();
            fs::write(
                dir.join("extensions/ai-quota/manifest.json"),
                include_bytes!("../../../extensions/ai-quota/manifest.json"),
            )
            .unwrap();
            fs::write(dir.join("README-VI.txt"), b"portable").unwrap();
            Self(exe)
        }
        fn file(&self) -> PathBuf {
            self.0.with_file_name(MANIFEST)
        }
        fn act(&self, reg: &mut Memory, command: Action) -> LinkState {
            change(reg, &self.0, command).unwrap()
        }
    }

    impl Drop for Bundle {
        fn drop(&mut self) {
            // This private test directory was created with create_dir above.
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    #[test]
    fn only_the_published_companion_can_register_and_unrelated_files_are_kept() {
        let mut reg = Memory::default();
        let app = Bundle::new();
        assert_eq!(expected(&app.0)["allowed_origins"], serde_json::json!([ORIGIN]));
        assert_eq!(app.act(&mut reg, Action::Check), LinkState::Off);
        assert_eq!(app.act(&mut reg, Action::Connect), LinkState::On);
        assert!(own(&app.file(), &app.0).unwrap());
        assert_eq!(app.act(&mut reg, Action::Check), LinkState::On);
        assert_eq!(app.act(&mut reg, Action::Disconnect), LinkState::Off);
        assert!(!app.file().exists());
        fs::write(app.file(), b"unrelated").unwrap();
        for action in [Action::Connect, Action::Disconnect, Action::Transfer] {
            assert!(change(&mut reg, &app.0, action).is_err());
        }
        assert_eq!(fs::read(app.file()).unwrap(), b"unrelated");
        assert!(reg.values.is_empty());
    }

    #[test]
    fn native_host_registration_is_reversible_and_respects_other_installations() {
        let mut reg = Memory::default();
        let app = Bundle::new();
        app.act(&mut reg, Action::Connect);
        let foreign = keys()[1].clone();
        reg.values.insert(foreign.clone(), "different".into());
        assert_eq!(app.act(&mut reg, Action::Connect), LinkState::Conflict);
        assert_eq!(app.act(&mut reg, Action::Transfer), LinkState::Conflict);
        assert_eq!(app.act(&mut reg, Action::Disconnect), LinkState::Off);
        assert_eq!(reg.values, HashMap::from([(foreign, "different".to_string())]));
    }

    #[test]
    fn portable_transfer_requires_an_explicit_action_and_can_be_reversed() {
        let mut reg = Memory::default();
        let (old, new) = (Bundle::new(), Bundle::new());
        old.act(&mut reg, Action::Connect);
        let original = reg.values.clone();
        let manifest = fs::read(old.file()).unwrap();
        for command in [Action::Check, Action::Connect] {
            assert_eq!(new.act(&mut reg, command), LinkState::Previous);
            assert_eq!(reg.values, original);
            assert!(!new.file().exists());
            assert!(reg.stopped.is_empty());
        }
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::On);
        assert_eq!(reg.stopped, [old.0.clone()]);
        assert_eq!(fs::read(old.file()).unwrap(), manifest);
        assert!(reg.values.values().all(|v| Path::new(v) == new.file()));
        assert_eq!(old.act(&mut reg, Action::Transfer), LinkState::On);
        assert_eq!(reg.values, original);
        // A previous choice in the UI must not force a transfer once the
        // current registration has disappeared or already points here.
        assert_eq!(old.act(&mut reg, Action::Transfer), LinkState::Conflict);
        assert_eq!(old.act(&mut reg, Action::Disconnect), LinkState::Off);
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::Conflict);
        assert!(reg.values.is_empty());
    }

    #[test]
    fn rejects_partial_and_unrecognized_previous_links() {
        let mut reg = Memory::default();
        let (old, new) = (Bundle::new(), Bundle::new());
        old.act(&mut reg, Action::Connect);
        let original = reg.values.clone();
        reg.values.remove(&keys()[1]);
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::Conflict);
        reg.values = original.clone();
        fs::remove_file(old.file()).unwrap();
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::Conflict);
        let mut altered = expected(&old.0);
        altered["allowed_origins"] = serde_json::json!(["chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"]);
        fs::write(old.file(), serde_json::to_vec(&altered).unwrap()).unwrap();
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::Conflict);
        fs::write(old.file(), serde_json::to_vec(&expected(&old.0)).unwrap()).unwrap();
        fs::remove_file(old.0.with_file_name("README-VI.txt")).unwrap();
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::Conflict);
        fs::write(old.0.with_file_name("README-VI.txt"), b"portable").unwrap();
        fs::write(&old.0, b"MZother app").unwrap();
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::Conflict);
        fs::write(&old.0, format!("MZ--claude-quota {HOST} {ORIGIN}")).unwrap();
        fs::write(old.0.with_file_name("extensions/ai-quota/manifest.json"), b"{}").unwrap();
        assert_eq!(new.act(&mut reg, Action::Transfer), LinkState::Conflict);
        assert_eq!(reg.values, original);
        assert!(reg.stopped.is_empty());
        assert!(!new.file().exists());
    }

    #[test]
    fn transfer_rolls_back_only_its_own_writes_on_failure() {
        for (fail, concurrent) in [(1, false), (2, false), (3, false), (3, true)] {
            let mut reg = Memory::default();
            let (old, new) = (Bundle::new(), Bundle::new());
            old.act(&mut reg, Action::Connect);
            let mut original = reg.values.clone();
            reg.fail_at = Some(reg.writes + fail);
            reg.interfere = concurrent;
            if concurrent {
                original.insert(keys()[0].clone(), "another host".into());
            }
            assert!(change(&mut reg, &new.0, Action::Transfer).is_err());
            assert_eq!(reg.values, original);
            assert!(reg.stopped.is_empty());
            assert!(own(&old.file(), &old.0).unwrap());
            assert!(!new.file().exists());
        }
    }
}
