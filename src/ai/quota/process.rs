//! Read-only CLI requests. Time and memory are bounded, and no shell, account
//! file, model prompt, or provider output in logs is needed.

use super::Failure;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const MAX_BYTES: u64 = 1_048_576;
const NO_WINDOW: u32 = 0x08000000;

pub(super) fn run(exe: &Path, args: &[&str], input: &[u8]) -> Result<String, Failure> {
    request(exe, args, input, None, 20)
}

pub(super) fn app_helper(exe: &Path, args: &[&str]) -> Result<String, Failure> {
    request(exe, args, &[], None, 5)
}

pub(super) fn run_until(exe: &Path, args: &[&str], input: &[u8], finished: fn(&str) -> bool) -> Result<String, Failure> {
    request(exe, args, input, Some(finished), 20)
}

fn request(exe: &Path, args: &[&str], input: &[u8], finished: Option<fn(&str) -> bool>, timeout: u64) -> Result<String, Failure> {
    // Keep the CLI away from any project-level config in the launch folder.
    let home = std::env::var_os("USERPROFILE").ok_or(Failure::Unavailable)?;
    let mut child = Command::new(exe)
        .args(args)
        .current_dir(home)
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Unavailable)?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (send, receive) = mpsc::sync_channel(1);
    let input = input.to_vec();
    let _reader = std::thread::Builder::new().name("quota-io".into()).spawn(move || {
        let answer = (|| {
            stdin.write_all(&input).map_err(|_| Failure::Unavailable)?;
            let mut reader = BufReader::new(stdout.take(MAX_BYTES + 1));
            let mut text = String::new();
            if let Some(done) = finished {
                // The Codex RPC is cancelled if we close its input early.
                loop {
                    text.clear();
                    if reader.read_line(&mut text).map_err(|_| Failure::Unavailable)? == 0 {
                        return Err(Failure::Unavailable);
                    }
                    if done(&text) {
                        break;
                    }
                }
            } else {
                drop(stdin);
                reader.read_to_string(&mut text).map_err(|_| Failure::Unavailable)?;
            }
            if text.len() as u64 > MAX_BYTES {
                return Err(Failure::Unavailable);
            }
            Ok(text)
        })();
        let _ = send.send(answer);
    });
    let reply = receive.recv_timeout(Duration::from_secs(timeout)).map_err(|_| Failure::Timeout);
    // A server can outlive its response. Give it a short grace period to
    // exit on EOF, then always reap the exact child we launched.
    let mut success = false;
    if reply.is_ok() {
        for _ in 0..20 {
            if let Ok(Some(status)) = child.try_wait() {
                success = status.success();
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    let text = reply??;
    if !success && finished.is_none() {
        let message = text.to_ascii_lowercase();
        return Err(if message.contains("sign in") || message.contains("authentication failed") {
            Failure::SignIn
        } else if message.contains("no quota summary") || message.contains("api key") {
            Failure::Unsupported
        } else {
            Failure::Unavailable
        });
    }
    Ok(text)
}
