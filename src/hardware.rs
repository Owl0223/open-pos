//! Sends raw bytes to a receipt printer. The printer address is a URI:
//!
//! - `tcp://192.168.1.50:9100`  network printer (raw port 9100, the common default)
//! - `file:///dev/usb/lp0`      USB or serial device on Linux (or any file, handy for testing)
//! - `cups://Receipt_Printer`   a CUPS queue on macOS/Linux, sent with `lp -o raw`

use std::time::Duration;

use tokio::io::AsyncWriteExt;

const TIMEOUT: Duration = Duration::from_secs(5);

pub async fn send(uri: &str, bytes: &[u8]) -> Result<(), String> {
    let uri = uri.trim();
    match tokio::time::timeout(TIMEOUT, send_inner(uri, bytes)).await {
        Ok(r) => r,
        Err(_) => Err(format!(
            "Printer at {uri} did not respond within {}s",
            TIMEOUT.as_secs()
        )),
    }
}

async fn send_inner(uri: &str, bytes: &[u8]) -> Result<(), String> {
    if uri.is_empty() {
        return Err("No printer is configured for this till".into());
    }
    if let Some(addr) = uri.strip_prefix("tcp://") {
        let addr = if addr.contains(':') {
            addr.to_string()
        } else {
            format!("{addr}:9100")
        };
        let mut stream = tokio::net::TcpStream::connect(&addr)
            .await
            .map_err(|e| format!("Cannot reach printer at {addr}: {e}"))?;
        stream
            .write_all(bytes)
            .await
            .map_err(|e| format!("Printer write failed: {e}"))?;
        stream.shutdown().await.ok();
        return Ok(());
    }
    if let Some(path) = uri.strip_prefix("file://") {
        let mut f = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .await
            .map_err(|e| format!("Cannot open {path}: {e}"))?;
        f.write_all(bytes)
            .await
            .map_err(|e| format!("Write to {path} failed: {e}"))?;
        f.flush().await.ok();
        return Ok(());
    }
    if let Some(queue) = uri.strip_prefix("cups://") {
        if queue.is_empty()
            || !queue
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-.@".contains(c))
        {
            return Err("Invalid CUPS queue name".into());
        }
        let mut child = tokio::process::Command::new("lp")
            .args(["-d", queue, "-o", "raw"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Cannot run lp: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(bytes)
                .await
                .map_err(|e| format!("lp write failed: {e}"))?;
        }
        let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
        return if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "lp failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        };
    }
    Err("Printer address must start with tcp://, file:// or cups://".into())
}

pub fn valid_uri(uri: &str) -> bool {
    let u = uri.trim();
    u.is_empty()
        || ["tcp://", "file://", "cups://"]
            .iter()
            .any(|p| u.starts_with(p) && u.len() > p.len())
}
