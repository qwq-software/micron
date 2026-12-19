//! The pipe is local-only. Verify the logon and executable on both ends before
//! exchanging document data. Other processes in the same account can launch
//! `micron --mcp`; enabling the panel grants that account editor access.
use std::{
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use windows_sys::Win32::{
    Foundation::HANDLE,
    Security::*,
    System::{Pipes::*, Threading::*},
};

fn logon(process: HANDLE) -> io::Result<(i32, u32)> {
    // SAFETY: OpenProcessToken initializes one owned handle on success. The
    // fixed TokenStatistics buffer stays live for the duration of the call.
    unsafe {
        let mut raw = std::ptr::null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut raw) == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = OwnedHandle::from_raw_handle(raw);
        let mut info = TOKEN_STATISTICS::default();
        let mut len = 0;
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenStatistics,
            (&raw mut info).cast(),
            size_of::<TOKEN_STATISTICS>() as u32,
            &mut len,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok((
            info.AuthenticationId.HighPart,
            info.AuthenticationId.LowPart,
        ))
    }
}

fn image(process: HANDLE) -> io::Result<Vec<u16>> {
    let mut path = vec![0; 32768];
    let mut len = path.len() as u32;
    // SAFETY: len is the capacity in UTF-16 units, not bytes.
    if unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len) } == 0 {
        return Err(io::Error::last_os_error());
    }
    path.truncate(len as usize);
    Ok(path)
}

// Match the endpoint namespace to verify(): a different installation can
// never pass the image check and must not occupy this installation's pipe.
fn pipe_name(prefix: &str, (hi, lo): (i32, u32), path: &[u16]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    path.hash(&mut hash);
    format!(
        r"\\.\pipe\{prefix}-v2-{}-{hi:x}-{lo:x}-{:016x}",
        env!("CARGO_PKG_VERSION"),
        hash.finish()
    )
}

#[test]
fn same_version_installations_do_not_contend_for_a_pipe() {
    let name = |path: &str| {
        pipe_name(
            "micron-test",
            (1, 2),
            &path.encode_utf16().collect::<Vec<_>>(),
        )
    };
    assert_ne!(name(r"C:\a\micron.exe"), name(r"C:\b\micron.exe"));
}

pub fn name() -> io::Result<String> {
    #[cfg(test)]
    let prefix = &format!("micron-test-{}", std::process::id());
    #[cfg(not(test))]
    let prefix = "micron-editor";
    // SAFETY: the pseudo-handle remains valid for the current process.
    let me = unsafe { GetCurrentProcess() };
    Ok(pipe_name(prefix, logon(me)?, &image(me)?))
}

pub fn verify(pipe: &impl AsRawHandle, server: bool) -> io::Result<()> {
    // SAFETY: the borrowed pipe lives throughout the lookup. Only the handle
    // returned by OpenProcess needs to be closed, not the pseudo-handle.
    unsafe {
        let mut pid = 0;
        let query = if server {
            GetNamedPipeClientProcessId
        } else {
            GetNamedPipeServerProcessId
        };
        if query(pipe.as_raw_handle(), &mut pid) == 0 {
            return Err(io::Error::last_os_error());
        }
        let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let peer = OwnedHandle::from_raw_handle(raw);
        let me = GetCurrentProcess();
        if logon(peer.as_raw_handle())? != logon(me)? || image(peer.as_raw_handle())? != image(me)?
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }
}
