//! One window's connection to the daemon of a run (V2.5 D11 RU2).

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

/// How long the daemon may take to open its pipe, and to answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// A connection past its handshake.
pub struct Window {
    to: WriteHalf<NamedPipeClient>,
    from: BufReader<ReadHalf<NamedPipeClient>>,
    next: u64,
}

impl Window {
    /// Opens one.
    /// # Errors
    /// The daemon isn't there or refuses.
    pub async fn open(home: &Path) -> Result<Self, String> {
        let name = svapna_ipc::home::pipe_name_for_home(home).map_err(|e| e.to_string())?;
        let since = Instant::now();
        let pipe = loop {
            match ClientOptions::new().open(&name) {
                Ok(pipe) => break pipe,
                Err(error) if since.elapsed() > PATIENCE => return Err(error.to_string()),
                Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        };
        let (from, to) = tokio::io::split(pipe);
        let mut window = Self {
            to,
            from: BufReader::new(from),
            next: 0,
        };
        let token = std::fs::read_to_string(home.join("daemon").join("token"));
        let token = token.map_err(|e| e.to_string())?;
        let hello = json!({
            "protocolVersion": svapna_protocol::PROTOCOL_VERSION,
            "clientVersion": {
                "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID"),
            },
            "token": token.trim(),
        });
        window.call("daemon.hello", hello).await?;
        Ok(window)
    }

    /// Asks and waits for the answer.
    /// # Errors
    /// The daemon's own refusal, or that it said nothing.
    pub async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let bytes = format!("{line}\n").into_bytes();
        self.to.write_all(&bytes).await.map_err(|e| e.to_string())?;
        self.to.flush().await.map_err(|e| e.to_string())?;
        loop {
            let mut line = Vec::new();
            let read = self.from.read_until(b'\n', &mut line);
            let read = tokio::time::timeout(PATIENCE, read).await;
            match read {
                Ok(Ok(0)) => return Err(format!("{method}: the connection is gone")),
                Ok(Ok(_)) => {}
                Ok(Err(error)) => return Err(format!("{method}: {error}")),
                Err(_) => return Err(format!("{method}: no answer")),
            }
            let mut said: Value = serde_json::from_slice(&line).map_err(|e| e.to_string())?;
            if said["id"] != id {
                continue;
            }
            return match said.get("error") {
                Some(error) => Err(format!("{method}: {error}")),
                None => Ok(said["result"].take()),
            };
        }
    }
}
