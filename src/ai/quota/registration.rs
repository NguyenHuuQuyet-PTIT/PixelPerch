//! Opt-in native messaging for this Windows user. Only the packaged extension
//! can subscribe. A previous registration for another copy is never replaced.
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, Prefix};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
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
    if metadata.is_file()
        && metadata.len() <= 16384
        && serde_json::from_slice::<serde_json::Value>(&fs::read(file)?).ok() == Some(expected(exe))
    {
        return Ok(true);
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn change(exe: &Path, keys: &[String], command: Option<bool>) -> io::Result<LinkState> {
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
    if command == Some(false) {
        for key in keys {
            remove_key(key, target)?;
        }
        if exists && own(&file, exe)? {
            fs::remove_file(file)?;
        }
        super::listener::stop(exe);
        return Ok(LinkState::Off);
    }

    let mut missing = Vec::new();
    for key in keys {
        match path(key)? {
            Some(previous) if !previous.eq_ignore_ascii_case(target) => return Ok(LinkState::Conflict),
            Some(_) => {}
            None => missing.push(key),
        }
    }
    if command.is_none() {
        return Ok(if exists && missing.is_empty() {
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
    for (i, key) in missing.iter().enumerate() {
        if let Err(error) = set_key(key, target) {
            for prior in &missing[..i] {
                let _ = remove_key(prior, target);
            }
            if !exists && own(&file, exe).unwrap_or(false) {
                let _ = fs::remove_file(&file);
            }
            return Err(error);
        }
    }
    Ok(LinkState::On)
}

pub(super) fn apply(command: Option<bool>) -> LinkState {
    if crate::store::STORE {
        return LinkState::Failed;
    }
    match std::env::current_exe().and_then(|exe| {
        let state = change(&exe, &keys(), command)?;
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
    let _ = change(exe, &keys(), Some(false));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_published_companion_can_register_and_unrelated_files_are_kept() {
        let d = std::env::temp_dir().join(format!("PixelPerch.Host.{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let exe = d.join("pixelperch.exe");
        fs::write(&exe, b"test").unwrap();
        let file = d.join(MANIFEST);
        let expected = expected(&exe);
        assert_eq!(expected["allowed_origins"], serde_json::json!([ORIGIN]));
        assert_eq!(change(&exe, &[], Some(true)).unwrap(), LinkState::On);
        assert!(own(&file, &exe).unwrap());
        assert_eq!(change(&exe, &[], Some(false)).unwrap(), LinkState::Off);
        assert!(!file.exists());
        fs::write(&file, b"unrelated").unwrap();
        assert!(change(&exe, &[], Some(true)).is_err());
        assert!(change(&exe, &[], Some(false)).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"unrelated");
        fs::remove_file(file).unwrap();
        fs::remove_file(exe).unwrap();
        fs::remove_dir(d).unwrap();
    }

    #[test]
    #[ignore = "writes only a disposable, per-process test registry key"]
    fn native_host_registration_is_reversible_and_respects_other_installations() {
        use windows::Win32::System::Registry::RegDeleteTreeW;
        let root = format!(r"Software\PixelPerchQuotaTest_{}_{}", std::process::id(), super::super::now());
        let keys = [format!(r"{root}\one"), format!(r"{root}\two")];
        let d = std::env::temp_dir().join(format!("PixelPerch.Host.Test.{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let exe = d.join("pixelperch.exe");
        fs::write(&exe, b"test").unwrap();
        assert_eq!(change(&exe, &keys, None).unwrap(), LinkState::Off);
        assert_eq!(change(&exe, &keys, Some(true)).unwrap(), LinkState::On);
        assert_eq!(change(&exe, &keys, None).unwrap(), LinkState::On);
        assert_eq!(path(&keys[0]).unwrap().unwrap(), d.join(MANIFEST).to_str().unwrap());
        set_key(&keys[1], "different").unwrap();
        assert_eq!(change(&exe, &keys, Some(true)).unwrap(), LinkState::Conflict);
        assert_eq!(change(&exe, &keys, Some(false)).unwrap(), LinkState::Off);
        assert!(path(&keys[0]).unwrap().is_none());
        assert_eq!(path(&keys[1]).unwrap().unwrap(), "different");
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(root)) }.ok().unwrap();
        fs::remove_file(exe).unwrap();
        fs::remove_dir(d).unwrap();
    }
}
