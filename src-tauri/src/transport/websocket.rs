use super::MachineTransport;
use crate::{Error, Result};
use async_trait::async_trait;
use futures_util::{
    stream::{SplitSink, SplitStream},
    SinkExt, StreamExt,
};
use std::{collections::VecDeque, time::Duration};
use tokio::{net::TcpStream, sync::Mutex};
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
struct Reader {
    socket: SplitStream<Socket>,
    partial: String,
    lines: VecDeque<String>,
}
/// FluidNC WebSocket byte transport. Hardware endpoint/authentication is supplied
/// by the caller. TLS uses native certificate roots; certificate checks stay on.
pub struct WebSocketTransport {
    writer: Mutex<SplitSink<Socket, Message>>,
    reader: Mutex<Reader>,
}
impl WebSocketTransport {
    pub async fn connect(url: &str) -> Result<Self> {
        let (socket, _) = tokio::time::timeout(Duration::from_secs(10), connect_async(url))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(|e| Error::Transport(e.to_string()))?;
        let (writer, socket) = socket.split();
        Ok(Self {
            writer: Mutex::new(writer),
            reader: Mutex::new(Reader {
                socket,
                partial: String::new(),
                lines: VecDeque::new(),
            }),
        })
    }
    async fn send(&self, bytes: &[u8]) -> Result<()> {
        tokio::time::timeout(Duration::from_millis(250), async {
            self.writer
                .lock()
                .await
                .send(Message::Binary(bytes.to_vec().into()))
                .await
                .map_err(|e| Error::Transport(e.to_string()))
        })
        .await
        .map_err(|_| Error::Timeout)?
    }
}
#[async_trait]
impl MachineTransport for WebSocketTransport {
    async fn close(&self) -> Result<()> {
        tokio::time::timeout(Duration::from_millis(250), self.writer.lock().await.close())
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(|e| Error::Transport(e.to_string()))
    }
    async fn write(&self, bytes: &[u8]) -> Result<()> {
        self.send(bytes).await
    }
    async fn realtime(&self, byte: u8) -> Result<()> {
        self.send(&[byte]).await
    }
    async fn read_line(&self) -> Result<String> {
        let mut reader = self.reader.lock().await;
        loop {
            if let Some(line) = reader.lines.pop_front() {
                return Ok(line);
            }
            let frame = reader
                .socket
                .next()
                .await
                .ok_or_else(|| Error::Transport("WebSocket closed".into()))?
                .map_err(|e| Error::Transport(e.to_string()))?;
            let text = match frame {
                Message::Text(s) => s.to_string(),
                Message::Binary(b) => {
                    String::from_utf8(b.to_vec()).map_err(|e| Error::Transport(e.to_string()))?
                }
                Message::Close(_) => return Err(Error::Transport("WebSocket closed".into())),
                _ => continue,
            };
            reader.partial.push_str(&text);
            if reader.partial.len() > 65536 {
                return Err(Error::Transport("oversized controller frame".into()));
            }
            while let Some(end) = reader.partial.find('\n') {
                let line: String = reader.partial.drain(..=end).collect();
                reader.lines.push_back(line.trim().into());
            }
            // Some controller gateways send each status/ack as a complete WS
            // message without CRLF. Keep incomplete prefixes across messages.
            let tail = reader.partial.trim();
            if (tail.starts_with('<') && tail.ends_with('>'))
                || tail == "ok"
                || tail.starts_with("error:") && tail[6..].bytes().all(|b| b.is_ascii_digit())
            {
                let line = std::mem::take(&mut reader.partial);
                reader.lines.push_back(line.trim().into());
            }
        }
    }
}
