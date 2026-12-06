use super::MachineTransport;
use crate::{Error, Result};
use async_trait::async_trait;
use std::{
    io::{Read, Write},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{mpsc, Mutex as AsyncMutex};
/// A dedicated blocking reader keeps incomplete serial frames across cancelled
/// receive futures. Reader and writer use separate OS handles; normal writes are
/// bounded to one GRBL line, with a short OS timeout.
pub struct SerialTransport {
    writer: Arc<Mutex<Box<dyn serialport::SerialPort>>>,
    responses: AsyncMutex<mpsc::UnboundedReceiver<Result<String>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
}
impl SerialTransport {
    pub fn open(path: &str, baud: u32) -> Result<Self> {
        let writer = serialport::new(path, baud)
            .timeout(Duration::from_millis(25))
            .open()
            .map_err(|e| Error::Transport(e.to_string()))?;
        let mut reader = writer
            .try_clone()
            .map_err(|e| Error::Transport(e.to_string()))?;
        let (tx, rx) = mpsc::unbounded_channel();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            let mut partial = Vec::new();
            let mut buf = [0u8; 256];
            while !stopped.load(std::sync::atomic::Ordering::Relaxed) {
                match reader.read(&mut buf) {
                    Ok(0) => {}
                    Ok(n) => {
                        for b in &buf[..n] {
                            if *b == b'\n' {
                                let result = String::from_utf8(std::mem::take(&mut partial))
                                    .map(|s| s.trim().into())
                                    .map_err(|e| Error::Transport(e.to_string()));
                                if tx.send(result).is_err() {
                                    return;
                                }
                            } else {
                                partial.push(*b);
                                if partial.len() > 65536 {
                                    let _ = tx.send(Err(Error::Transport(
                                        "oversized serial frame".into(),
                                    )));
                                    return;
                                }
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => {
                        let _ = tx.send(Err(Error::Transport(e.to_string())));
                        return;
                    }
                }
            }
        });
        Ok(Self {
            writer: Arc::new(Mutex::new(writer)),
            responses: AsyncMutex::new(rx),
            stop,
        })
    }
    async fn send(&self, bytes: &[u8]) -> Result<()> {
        let writer = self.writer.clone();
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || {
            writer
                .lock()
                .unwrap()
                .write_all(&bytes)
                .map_err(|e| Error::Transport(e.to_string()))
        })
        .await
        .map_err(|e| Error::Transport(e.to_string()))?
    }
}
impl Drop for SerialTransport {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
#[async_trait]
impl MachineTransport for SerialTransport {
    async fn write(&self, bytes: &[u8]) -> Result<()> {
        self.send(bytes).await
    }
    async fn realtime(&self, byte: u8) -> Result<()> {
        self.send(&[byte]).await
    }
    async fn read_line(&self) -> Result<String> {
        self.responses
            .lock()
            .await
            .recv()
            .await
            .ok_or_else(|| Error::Transport("serial reader closed".into()))?
    }
}
