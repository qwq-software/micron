//! Desktop local MCP: a stdio client opens one private IPC connection per
//! call. Discovery needs no open window. Only the UI thread touches Editor.
#[cfg(windows)]
mod peer;
#[cfg(unix)]
mod unix;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read, Write},
    time::Duration,
};
#[cfg(windows)]
use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::oneshot,
    time::timeout,
};
#[cfg(unix)]
use unix::listen;
#[cfg(windows)]
use windows_sys::Win32::{Foundation::ERROR_PIPE_BUSY, Storage::FileSystem::SECURITY_ANONYMOUS};

const REQUEST: usize = 8 * 1024 * 1024;
const RESPONSE: usize = 64 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(30);
type Reply = Result<Value, String>;
type Call = (Value, oneshot::Sender<Reply>);

fn tools() -> Vec<Value> {
    micron_mcp::editor_tools()
        .into_iter()
        .filter(|t| t["name"] != "editor_ui")
        .map(|mut t| {
            t["inputSchema"]["properties"]
                .as_object_mut()
                .unwrap()
                .remove("window_id");
            t
        })
        .collect()
}
fn runtime() -> io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}
async fn read(pipe: &mut (impl AsyncReadExt + Unpin), max: usize) -> io::Result<Vec<u8>> {
    let n = pipe.read_u32().await? as usize;
    if n > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; n];
    pipe.read_exact(&mut bytes).await?;
    Ok(bytes)
}
async fn write(
    pipe: &mut (impl AsyncWriteExt + Unpin),
    bytes: Vec<u8>,
    max: usize,
) -> io::Result<()> {
    if bytes.len() > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    pipe.write_u32(bytes.len() as u32).await?;
    pipe.write_all(&bytes).await
}
async fn forward(args: Value) -> io::Result<Reply> {
    #[cfg(unix)]
    let mut pipe = unix::connect().await?;
    #[cfg(windows)]
    let mut pipe = {
        // Only retry opening a busy pipe, never a submitted operation.
        let name = peer::name()?;
        let mut attempts = 0;
        let pipe = loop {
            match ClientOptions::new()
                .security_qos_flags(SECURITY_ANONYMOUS)
                .open(&name)
            {
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && attempts < 10 => {
                    attempts += 1;
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                result => break result?,
            }
        };
        peer::verify(&pipe, false)?;
        pipe
    };
    write(&mut pipe, serde_json::to_vec(&args)?, REQUEST).await?;
    let bytes = read(&mut pipe, RESPONSE).await?;
    // Keep the server from disconnecting before the final bytes are drained.
    let _ = pipe.write_u8(1).await;
    Ok(serde_json::from_slice(&bytes)?)
}
async fn call(args: Value) -> Reply {
    match timeout(LIMIT, forward(args)).await {
        Ok(Ok(result)) => result,
        Ok(Err(e)) if e.kind() == io::ErrorKind::NotFound => {
            Err("Open the matching Micron version and check MCP status in its panel".into())
        }
        #[cfg(windows)]
        Ok(Err(e)) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
            Err("Local Micron window is busy".into())
        }
        _ => Err("Local MCP interrupted. Inspect again before retrying an edit.".into()),
    }
}
/// The GUI executable runs without a window when launched by a stdio host.
pub fn stdio() -> io::Result<()> {
    let rt = runtime()?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        if input
            .by_ref()
            .take(REQUEST as u64 + 1)
            .read_until(b'\n', &mut line)?
            == 0
        {
            return Ok(());
        }
        if line.len() > REQUEST {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let reply = match serde_json::from_slice::<Value>(&line) {
            Err(_) => {
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
            }
            Ok(q) if q["jsonrpc"] != "2.0" || !q["method"].is_string() => {
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid request"}})
            }
            Ok(q) if q.get("id").is_none() => continue,
            Ok(q) => rt.block_on(micron_mcp::reply(q, tools, call)),
        };
        serde_json::to_writer(&mut output, &reply)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
}

async fn serve(
    pipe: &mut (impl AsyncReadExt + AsyncWriteExt + Unpin),
    tx: &std::sync::mpsc::SyncSender<Call>,
) -> io::Result<()> {
    let args: Value = serde_json::from_slice(&read(pipe, REQUEST).await?)?;
    if !tools().iter().any(|t| t["name"] == args["op"]) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let (send, recv) = oneshot::channel();
    tx.try_send((args, send))
        .map_err(|_| io::ErrorKind::BrokenPipe)?;
    let reply = recv.await.map_err(|_| io::ErrorKind::BrokenPipe)?;
    write(pipe, serde_json::to_vec(&reply)?, RESPONSE).await?;
    pipe.read_u8().await?;
    Ok(())
}
struct Listener {
    calls: std::sync::mpsc::Receiver<Call>,
    // Dropping this sender cancels even an idle or partially read connection.
    _stop: oneshot::Sender<()>,
}
#[cfg(windows)]
fn listen() -> io::Result<Listener> {
    let rt = runtime()?;
    let mut pipe = {
        let _guard = rt.enter();
        ServerOptions::new()
            .first_pipe_instance(true)
            .max_instances(1)
            .reject_remote_clients(true)
            .create(peer::name()?)?
    };
    let (tx, calls) = std::sync::mpsc::sync_channel(1);
    let (stop, mut stopped) = oneshot::channel();
    std::thread::Builder::new()
        .name("local-mcp".into())
        .spawn(move || {
            rt.block_on(async move {
                tokio::select! {
                    _=&mut stopped=>(),
                    _=async {
                        while pipe.connect().await.is_ok(){
                            if peer::verify(&pipe,true).is_ok(){let _=timeout(LIMIT,serve(&mut pipe,&tx)).await;}
                            let _=pipe.disconnect();
                        }
                    }=>(),
                }
            })
        })?;
    Ok(Listener { calls, _stop: stop })
}
pub(crate) fn watch(ed: crate::Editor) {
    let slot = std::cell::RefCell::new(None::<Listener>);
    let _timer = crate::set_interval(Duration::from_millis(16), move || {
        let mut slot = slot.borrow_mut();
        if !ed.control.get() {
            *slot = None;
            return;
        }
        if slot.is_none() {
            *slot = listen().ok();
        }
        if let Some(listener) = slot.as_ref() {
            if ed.control_status.get() != "MCP on" {
                ed.control_status.set("MCP on");
            }
            match listener.calls.try_recv() {
                Ok((args, reply)) if !reply.is_closed() => {
                    let result = crate::bridge::execute(ed, &args);
                    let _ = reply.send(result);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => *slot = None,
                _ => return,
            }
        }
        ed.control.set(false);
        ed.control_status.set("MCP unavailable");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_and_validation_do_not_need_a_window() {
        let rt = runtime().unwrap();
        let request = |name: &str, args: Value| json!({"method":"tools/call","id":7,"params":{"name":name,"arguments":args}});
        let check = |q| {
            rt.block_on(micron_mcp::reply(q, tools, async |_| {
                panic!("unexpected dispatch")
            }))
        };
        let list = check(json!({"method":"tools/list","id":1}));
        let advertised = list["result"]["tools"].as_array().unwrap();
        assert_eq!(advertised.len(), 19);
        for name in ["get_motion", "get_variable_bindings", "get_prototype"] {
            let tool = advertised.iter().find(|t| t["name"] == name).unwrap();
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
            assert!(tool["inputSchema"]["properties"].get("window_id").is_none());
        }
        for name in ["editor_ui", "create"] {
            assert_eq!(check(request(name, json!({})))["error"]["code"], -32602);
        }
        for q in [
            request("editor_edit", json!({})),
            request("editor_inspect", json!({"op":"editor_edit"})),
        ] {
            assert_eq!(check(q)["result"]["isError"], true);
        }
    }

    #[test]
    fn one_window_repeated_calls_and_revocation() {
        let listener = listen().unwrap();
        assert!(listen().is_err());
        let client = std::thread::spawn(|| {
            let rt = runtime().unwrap();
            for i in 0..10 {
                let reply = rt.block_on(call(json!({"op":"editor_inspect"}))).unwrap();
                assert_eq!(reply["count"], i);
            }
        });
        for i in 0..10 {
            let (args, send) = listener.calls.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(args["op"], "editor_inspect");
            send.send(Ok(json!({"count":i}))).unwrap();
        }
        client.join().unwrap();
        drop(listener);
        for _ in 0..100 {
            if listen().is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("pipe was not released");
    }
}
