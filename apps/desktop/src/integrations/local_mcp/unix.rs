//! Private per-user socket. The lock serializes stale socket recovery after crashes.
//! Both endpoints check the OS user; any application under that user is trusted.
use super::*;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt},
    path::PathBuf,
};
use tokio::net::{UnixListener, UnixStream};
fn uid() -> u32 {
    // SAFETY: geteuid takes no arguments and has no preconditions.
    unsafe { libc::geteuid() }
}
fn path() -> io::Result<PathBuf> {
    let root = PathBuf::from(format!("/tmp/micron-{}", uid()));
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&root)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    let meta = fs::symlink_metadata(&root)?;
    if !meta.is_dir() || meta.uid() != uid() || meta.mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut hash = DefaultHasher::new();
    env!("CARGO_PKG_VERSION").hash(&mut hash);
    std::env::current_exe()?.canonicalize()?.hash(&mut hash);
    Ok(root.join(format!("{:016x}.sock", hash.finish())))
}
fn check(s: &UnixStream) -> io::Result<()> {
    if s.peer_cred()?.uid() != uid() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}
pub(super) async fn connect() -> io::Result<UnixStream> {
    let s = UnixStream::connect(path()?).await?;
    check(&s)?;
    Ok(s)
}
struct Socket {
    listener: UnixListener,
    path: PathBuf,
    _lock: fs::File,
}
impl Drop for Socket {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
pub(super) fn listen() -> io::Result<Listener> {
    let rt = runtime()?;
    let path = path()?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path.with_extension("lock"))?;
    lock.try_lock().map_err(io::Error::from)?;
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if !meta.file_type().is_socket() || meta.uid() != uid() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        fs::remove_file(&path)?;
    }
    let socket = {
        let _guard = rt.enter();
        Socket {
            listener: UnixListener::bind(&path)?,
            path,
            _lock: lock,
        }
    };
    let (tx, calls) = std::sync::mpsc::sync_channel(1);
    let (stop, mut stopped) = oneshot::channel();
    std::thread::Builder::new()
        .name("local-mcp".into())
        .spawn(move || {
            rt.block_on(async move {
                tokio::select! {
                    _ = &mut stopped => (),
                    _ = async {
                        while let Ok((mut stream, _)) = socket.listener.accept().await {
                            if check(&stream).is_ok() {
                                let _ = timeout(LIMIT, serve(&mut stream, &tx)).await;
                            }
                        }
                    } => ()
                }
            })
        })?;
    Ok(Listener { calls, _stop: stop })
}
