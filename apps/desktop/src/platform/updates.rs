//! Windows portable updates. The release channel and trust roots are fixed at build time.
//! Never use a project URL, a runtime server override or a signed-in user's credentials.
use crate::*;
use micron_project::hex_digest;
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::Duration,
};
const VERSION: &str = env!("CARGO_PKG_VERSION");
const LIMIT: u64 = 192 * 1024 * 1024;
const GITHUB: &str = "https://api.github.com/repos/qwq-software/micron/releases/latest";
#[derive(Clone, PartialEq, Debug)]
struct Release {
    version: String,
    digest: String,
    size: u64,
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let mut nums = [0; 3];
    for n in &mut nums {
        let part = parts.next()?;
        *n = part.parse().ok()?;
        if part != n.to_string() {
            return None;
        }
    }
    parts.next().is_none().then_some(nums)
}
fn parse(data: &Value, current: &str) -> Option<Option<Release>> {
    if data.get("channel").is_some() || data["draft"] != false || data["prerelease"] != false {
        return None;
    }
    let v = data["tag_name"].as_str()?.strip_prefix('v')?;
    if version(v)? <= version(current)? {
        return Some(None);
    }
    let name = format!("Micron-{v}-Windows-x64.exe");
    let asset = data["assets"]
        .as_array()?
        .iter()
        .find(|a| a["name"] == name)?;
    let digest = asset["digest"].as_str()?.strip_prefix("sha256:")?;
    let size = asset["size"].as_u64()?;
    if !(1024..=LIMIT).contains(&size)
        || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    Some(Some(Release {
        version: v.into(),
        digest: digest.to_ascii_lowercase(),
        size,
    }))
}
fn fetch_release(release: Option<&Release>) -> Option<Vec<u8>> {
    let mut config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(if release.is_some() {
            180
        } else {
            12
        })));
    let url = if let Some(r) = release {
        config = config.max_redirects(3);
        format!(
            "https://github.com/qwq-software/micron/releases/download/v{0}/Micron-{0}-Windows-x64.exe",
            r.version
        )
    } else {
        GITHUB.into()
    };
    let agent: ureq::Agent = config.build().into();
    let mut res = agent
        .get(url)
        .header("User-Agent", concat!("Micron/", env!("CARGO_PKG_VERSION")))
        .header("Cache-Control", "no-cache")
        .call()
        .ok()?;
    if res.status() != 200 {
        return None;
    }
    res.body_mut()
        .with_config()
        .limit(release.map_or(1024 * 1024, |r| r.size))
        .read_to_vec()
        .ok()
}
fn check() -> Option<Option<Release>> {
    parse(
        &serde_json::from_slice(&fetch_release(None)?).ok()?,
        VERSION,
    )
}
fn verified(bytes: &[u8], r: &Release) -> bool {
    if bytes.len() as u64 != r.size || !bytes.starts_with(b"MZ") || bytes.len() < 64 {
        return false;
    }
    let offset = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
    bytes.get(offset..offset + 6) == Some(b"PE\0\0\x64\x86") && hex_digest(bytes) == r.digest
}
// Never restart or quit the current editing session. Keep a recovery copy beside the EXE.
fn replace(exe: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    let temp = exe.with_extension(format!("{}.pending", std::process::id()));
    let backup = exe.with_extension(format!("{VERSION}.bak"));
    if backup.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        // SAFETY: all three buffers are zero-terminated and live for the duration of the call.
        let ok = unsafe {
            ReplaceFileW(
                wide(exe).as_ptr(),
                wide(&temp).as_ptr(),
                wide(&backup).as_ptr(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if ok == 0 {
            let err = io::Error::last_os_error();
            if !exe.exists() && backup.is_file() {
                fs::rename(&backup, exe)?;
            }
            return Err(err);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
#[derive(Clone, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    Current,
    Available(String),
    Installing,
    Installed,
    Failed,
}
impl Status {
    fn action(&self) -> &'static str {
        match self {
            Self::Checking => "Checking…",
            Self::Available(_) => "Download and install",
            Self::Installing => "Installing…",
            Self::Installed => "Restart to apply",
            Self::Failed => "Retry",
            _ => "Check for updates",
        }
    }
}
pub fn run(ed: Editor, install: bool) {
    let state = ed.settings.update;
    let auto = !install && ed.settings.auto_install.get();
    let wanted = match state.get() {
        Status::Checking | Status::Installing | Status::Installed => return,
        Status::Available(v) if install => Some(v),
        _ => None,
    };
    state.set(if wanted.is_some() {
        Status::Installing
    } else {
        Status::Checking
    });
    let job = std::thread::spawn(move || {
        let Some(r) = check()? else {
            return Some(Status::Current);
        };
        if !auto && wanted.as_deref() != Some(&r.version) {
            return Some(Status::Available(r.version));
        }
        let bytes = fetch_release(Some(&r))?;
        if !verified(&bytes, &r) {
            return None;
        }
        replace(&std::env::current_exe().ok()?, &bytes).ok()?;
        Some(Status::Installed)
    });
    ed.spawn(async move {
        while !job.is_finished() {
            timer(Duration::from_millis(150)).await;
        }
        state.set(job.join().ok().flatten().unwrap_or(Status::Failed));
    });
}
pub fn panel(ed: Editor) -> View {
    let state = ed.settings.update;
    let channel = "GitHub";
    view()
        .gap(px(4.))
        .child(
            row()
                .child(
                    text(format!("Micron {VERSION} · {channel}"))
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK))),
                )
                .child(spacer())
                .child(
                    button()
                        .test_id("Check for updates")
                        .px(px(10.))
                        .h(px(28.))
                        .bg(rgb(tone(GRAY)))
                        .on_press(move || run(ed, true))
                        .child(
                            text(move || tr(state.get().action()))
                                .text_size(px(12.))
                                .text_color(rgb(tone(INK))),
                        ),
                ),
        )
        .child(
            text(move || match state.get() {
                Status::Current => tr("Up to date").to_owned(),
                Status::Available(v) => format!("{} · {v}", tr("Update available")),
                Status::Installed => tr("Applies next time you open Micron").into(),
                Status::Failed => tr("Update failed. Check network and file permissions.").into(),
                _ => String::new(),
            })
            .text_size(px(11.))
            .text_color(rgb(tone(MUTED))),
        )
}
#[test]
fn stable_channels_and_digest() {
    let mut bytes = vec![0u8; 2048];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60] = 128;
    bytes[128..134].copy_from_slice(b"PE\0\0\x64\x86");
    let mut data = serde_json::json!({"draft":false,"prerelease":false,"tag_name":"v0.2.12","assets":[{"name":"Micron-0.2.12-Windows-x64.exe","size":2048,"digest":format!("sha256:{}",hex_digest(&bytes))}]});
    let r = parse(&data, "0.2.9").unwrap().unwrap();
    assert!(verified(&bytes, &r));
    bytes[100] += 1;
    assert!(!verified(&bytes, &r));
    assert_eq!(parse(&data, "0.3.0"), Some(None));
    data["channel"] = "other".into();
    assert_eq!(parse(&data, "0.2.9"), None);
    data.as_object_mut().unwrap().remove("channel");
    data["tag_name"] = "v0.3.0-beta".into();
    assert_eq!(parse(&data, "0.2.9"), None);
}
#[test]
fn swap_preserves_old_binary() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("app.exe");
    fs::write(&exe, b"old").unwrap();
    replace(&exe, b"new").unwrap();
    assert_eq!(fs::read(&exe).unwrap(), b"new");
    let backup = exe.with_extension(format!("{VERSION}.bak"));
    assert_eq!(fs::read(&backup).unwrap(), b"old");
    assert!(replace(&exe, b"again").is_err());
    fs::remove_file(backup).unwrap();
    fs::remove_file(exe).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn update_while_running() {
    // Only exercise a disposable copy of the test executable, never the test runner.
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("running.exe");
    fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
    use std::io::{BufRead, Read};
    let mut child = std::process::Command::new(&exe)
        .args([
            "--exact",
            "platform::updates::wait_for_parent",
            "--ignored",
            "--nocapture",
        ])
        .stdout(std::process::Stdio::piped())
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Wait until the loader has released its startup handles and the helper is live.
    let mut output = io::BufReader::new(child.stdout.take().unwrap());
    assert!(
        output
            .by_ref()
            .lines()
            .any(|line| line.unwrap().ends_with("MICRON_READY"))
    );
    assert!(child.try_wait().unwrap().is_none());
    let result = replace(&exe, b"next");
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    if result.is_ok() {
        assert_eq!(fs::read(&exe).unwrap(), b"next");
    }
    for path in [exe.with_extension(format!("{VERSION}.bak")), exe] {
        if path.exists() {
            fs::remove_file(path).unwrap();
        }
    }
    fs::remove_dir(dir).unwrap();
    result.unwrap();
}
#[test]
#[ignore = "child of update_while_running"]
fn wait_for_parent() {
    println!("MICRON_READY");
    io::stdout().flush().unwrap();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
}
