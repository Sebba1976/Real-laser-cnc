use crate::{cam::ValidatedProgram, models::MachineProfile, Error, Result};
use async_trait::async_trait;
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, watch};

mod simulator;
pub use simulator::{SimulatorSnapshot, VirtualControllerSimulator};
#[cfg(all(feature = "serial", not(any(target_os = "android", target_os = "ios"))))]
mod serial;
#[cfg(all(feature = "serial", not(any(target_os = "android", target_os = "ios"))))]
pub use serial::SerialTransport;
#[cfg(feature = "network")]
mod websocket;
#[cfg(feature = "network")]
pub use websocket::WebSocketTransport;

/// Writes must be bounded. read_line must preserve partial frames when cancelled
/// so real-time requests can interrupt receive waits.
#[async_trait]
pub trait MachineTransport: Send + Sync {
    /// Release hardware handles even when an interrupted operation still owns an Arc.
    async fn close(&self) -> Result<()> {
        Ok(())
    }
    /// Diagnostic input injection is deliberately unsupported on hardware.
    async fn set_simulated_limit(&self, _axis: &str, _triggered: bool) -> Result<()> {
        Err(Error::Unsupported(
            "switch injection is available only on the simulator".into(),
        ))
    }
    async fn write(&self, bytes: &[u8]) -> Result<()>;
    async fn read_line(&self) -> Result<String>;
    /// Independent path: never waits for a G-code response or RX-buffer capacity.
    async fn realtime(&self, byte: u8) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::VirtualControllerSimulator;

    fn profile() -> MachineProfile {
        serde_json::from_str(include_str!("../../../configs/default_hybrid_cnc.json")).unwrap()
    }

    #[tokio::test]
    async fn oversized_wire_line_is_rejected_before_any_write() {
        let p = profile();
        let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
        let mut streamer = Streamer::new(sim.clone(), p).unwrap();
        assert!(matches!(
            streamer.send_lines(&["X".repeat(127)]).await,
            Err(Error::Invalid(_))
        ));
        assert_eq!(sim.snapshot().max_rx_bytes, 0);
    }

    #[tokio::test]
    async fn raw_newline_injection_is_rejected_before_any_write() {
        let p = profile();
        let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
        let mut streamer = Streamer::new(sim.clone(), p).unwrap();
        assert!(matches!(
            streamer.send_lines(&["M5\nG0 X9999".into()]).await,
            Err(Error::Invalid(_))
        ));
        assert_eq!(sim.snapshot().max_rx_bytes, 0);
    }
    #[tokio::test]
    async fn priority_reset_survives_streamer_drop() {
        let p = profile();
        let sim = Arc::new(VirtualControllerSimulator::new(p.clone(), Duration::ZERO).unwrap());
        let streamer = Streamer::new(sim.clone(), p).unwrap();
        let handle = streamer.realtime_handle();
        drop(streamer);
        handle.send(RealtimeCommand::EmergencyStop).await.unwrap();
        assert_eq!(sim.snapshot().reset_count, 1);
    }

    struct Chatter;
    #[async_trait]
    impl MachineTransport for Chatter {
        async fn write(&self, _: &[u8]) -> Result<()> {
            Ok(())
        }
        async fn read_line(&self) -> Result<String> {
            tokio::task::yield_now().await;
            Ok("<Idle|MPos:0,0,0>".into())
        }
        async fn realtime(&self, _: u8) -> Result<()> {
            Ok(())
        }
    }
    #[tokio::test]
    async fn status_frames_cannot_replace_acknowledgements_or_extend_deadline() {
        let mut streamer = Streamer::new(Arc::new(Chatter), profile()).unwrap();
        streamer.set_response_timeout(Duration::from_millis(15));
        assert!(matches!(
            streamer.send_lines(&["M5".into()]).await,
            Err(Error::Timeout)
        ));
    }
}
#[derive(Clone, Copy, Debug)]
pub enum RealtimeCommand {
    EmergencyStop,
    FeedHold,
    Resume,
}
impl RealtimeCommand {
    pub fn byte(self) -> u8 {
        match self {
            Self::EmergencyStop => 0x18,
            Self::FeedHold => b'!',
            Self::Resume => b'~',
        }
    }
}
struct PriorityRequest {
    command: RealtimeCommand,
    done: oneshot::Sender<Result<()>>,
}
#[derive(Clone)]
pub struct RealtimeHandle {
    sender: mpsc::UnboundedSender<PriorityRequest>,
    interrupted: Arc<AtomicBool>,
    held: watch::Receiver<bool>,
}
impl RealtimeHandle {
    /// Resolves after the byte has reached the transport, not just the queue.
    pub async fn send(&self, command: RealtimeCommand) -> Result<()> {
        if matches!(command, RealtimeCommand::EmergencyStop) {
            self.interrupted.store(true, Ordering::SeqCst);
        }
        let (done, wait) = oneshot::channel();
        self.sender
            .send(PriorityRequest { command, done })
            .map_err(|_| Error::Transport("priority channel closed".into()))?;
        wait.await
            .map_err(|_| Error::Transport("priority worker stopped".into()))?
    }
}
/// Owns the controller connection. Do not use other writers while streaming.
/// Reset latches this session: reconnect/rehome with a new session to continue.
pub struct Streamer {
    transport: Arc<dyn MachineTransport>,
    profile: MachineProfile,
    realtime: RealtimeHandle,
    _worker: tokio::task::JoinHandle<()>,
    response_timeout: Duration,
}
// Dropping the streamer closes its sender, but must not abort a queued reset.
// The worker drains requests and exits when the last real-time handle is dropped.
impl Streamer {
    pub fn new(transport: Arc<dyn MachineTransport>, profile: MachineProfile) -> Result<Self> {
        profile.validate()?;
        let (sender, mut receiver) = mpsc::unbounded_channel::<PriorityRequest>();
        let interrupted = Arc::new(AtomicBool::new(false));
        let (hold_tx, held) = watch::channel(false);
        let rt_transport = transport.clone();
        let rt_interrupted = interrupted.clone();
        let worker = tokio::spawn(async move {
            while let Some(request) = receiver.recv().await {
                let result = tokio::time::timeout(
                    Duration::from_secs(2),
                    rt_transport.realtime(request.command.byte()),
                )
                .await
                .unwrap_or(Err(Error::Timeout));
                if result.is_err() {
                    rt_interrupted.store(true, Ordering::SeqCst);
                }
                if result.is_ok() {
                    match request.command {
                        RealtimeCommand::FeedHold => {
                            hold_tx.send_replace(true);
                        }
                        RealtimeCommand::Resume => {
                            hold_tx.send_replace(false);
                        }
                        RealtimeCommand::EmergencyStop => {
                            rt_interrupted.store(true, Ordering::SeqCst);
                        }
                    }
                }
                let _ = request.done.send(result);
            }
        });
        Ok(Self {
            transport,
            profile,
            realtime: RealtimeHandle {
                sender,
                interrupted,
                held,
            },
            _worker: worker,
            response_timeout: Duration::from_secs(30),
        })
    }
    pub fn realtime_handle(&self) -> RealtimeHandle {
        self.realtime.clone()
    }
    pub fn set_response_timeout(&mut self, timeout: Duration) {
        self.response_timeout = timeout;
    }
    pub async fn stream(&mut self, program: &ValidatedProgram) -> Result<()> {
        if serde_json::to_string(&self.profile).map_err(|e| Error::Invalid(e.to_string()))?
            != program.profile_json
        {
            return Err(Error::Invalid(
                "program was validated for a different profile".into(),
            ));
        }
        self.send_lines(&program.lines).await
    }
    pub(crate) async fn send_lines(&mut self, lines: &[String]) -> Result<()> {
        if self.realtime.interrupted.load(Ordering::SeqCst) {
            return Err(Error::Interrupted);
        }
        // Strip comments and validate ALL wire lengths before transmitting anything.
        let wire: Vec<String> = lines
            .iter()
            .filter(|s| !s.starts_with(';'))
            .map(|s| format!("{s}\n"))
            .collect();
        if wire
            .iter()
            .any(|s| s.len() > 127 || !s.is_ascii() || s[..s.len() - 1].contains(['\n', '\r']))
        {
            return Err(Error::Invalid("invalid or oversized G-code line".into()));
        }
        let result = self.run(&wire).await;
        if result.is_err() {
            // Fail closed: clear queued motion on errors/timeouts, not only on E-stop.
            self.realtime.interrupted.store(true, Ordering::SeqCst);
            let already_reset = matches!(&result, Err(Error::Interrupted))
                || matches!(&result,Err(Error::Controller(line)) if line.starts_with("Grbl"));
            if !already_reset {
                let _ = self.realtime.send(RealtimeCommand::EmergencyStop).await;
            }
        }
        result
    }
    async fn run(&self, wire: &[String]) -> Result<()> {
        let mut pending = VecDeque::new();
        let mut used = 0;
        let mut next = 0;
        let mut held = self.realtime.held.clone();
        // Each outstanding acknowledgement shares a fixed deadline. Status chatter
        // must not keep a missing acknowledgement alive indefinitely.
        let mut deadline = tokio::time::Instant::now() + self.response_timeout;
        loop {
            if self.realtime.interrupted.load(Ordering::SeqCst) {
                return Err(Error::Interrupted);
            }
            if *held.borrow() {
                tokio::select! {
                    _=held.changed()=>{},
                    _=tokio::time::sleep(Duration::from_millis(1))=>{},
                }
                // Operator hold time is not a communications timeout.
                deadline = tokio::time::Instant::now() + self.response_timeout;
                continue;
            }
            // Transmit one bounded line per iteration, leaving scheduling points for
            // the independent priority worker. 127 bytes leaves the ring sentinel.
            if next < wire.len() && used + wire[next].len() <= 127 {
                tokio::time::timeout(
                    self.response_timeout,
                    self.transport.write(wire[next].as_bytes()),
                )
                .await
                .map_err(|_| Error::Timeout)??;
                if pending.is_empty() {
                    deadline = tokio::time::Instant::now() + self.response_timeout;
                }
                used += wire[next].len();
                pending.push_back(wire[next].len());
                next += 1;
                tokio::task::yield_now().await;
                continue;
            }
            if pending.is_empty() && next == wire.len() {
                return Ok(());
            }
            tokio::select! {
                biased;
                _=tokio::time::sleep_until(deadline)=>return Err(Error::Timeout),
                _=tokio::time::sleep(Duration::from_millis(1))=>{},
                line=self.transport.read_line()=>{
                    let line=line?; let line=line.trim();
                    if line=="ok" {
                        let len=pending.pop_front().ok_or_else(||Error::Controller("unexpected acknowledgement".into()))?;
                        used-=len; deadline=tokio::time::Instant::now()+self.response_timeout;
                    } else if line.starts_with("error:") || line.starts_with("ALARM:") || line.starts_with("Grbl") {
                        return Err(Error::Controller(line.into()));
                    }
                }
            }
        }
    }
}
