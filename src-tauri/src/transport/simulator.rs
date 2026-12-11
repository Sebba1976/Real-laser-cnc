use super::MachineTransport;
use crate::{models::MachineProfile, Error, Result};
use async_trait::async_trait;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct SimulatorSnapshot {
    pub x: f64,
    pub y1: f64,
    pub y2: f64,
    pub z: f64,
    pub work_offset: [f64; 3],
    pub homed: bool,
    pub alarm: bool,
    pub held: bool,
    pub reset_count: usize,
    pub executed_lines: usize,
    pub max_rx_bytes: usize,
    pub laser_mode: bool,
    pub output_power: f64,
}
struct Queued {
    bytes: usize,
    line: String,
    ready: tokio::time::Instant,
}
struct State {
    dwell_until: Option<tokio::time::Instant>,
    limits: [bool; 4],
    incremental: bool,
    snapshot: SimulatorSnapshot,
    queue: VecDeque<Queued>,
    responses: VecDeque<String>,
    used: usize,
}
/// Deterministic protocol simulator; acknowledgement represents motion completion.
/// Firmware motor pull-off values model the explicitly provisioned sample profile.
#[derive(Clone)]
pub struct VirtualControllerSimulator {
    profile: MachineProfile,
    state: Arc<Mutex<State>>,
    latency: Duration,
}
impl VirtualControllerSimulator {
    pub fn new(profile: MachineProfile, latency: Duration) -> Result<Self> {
        profile.validate()?;
        Ok(Self {
            profile,
            state: Arc::new(Mutex::new(State {
                dwell_until: None,
                limits: [false; 4],
                incremental: false,
                snapshot: SimulatorSnapshot {
                    x: 0.0,
                    y1: 0.0,
                    y2: 0.0,
                    z: 0.0,
                    work_offset: [0.0; 3],
                    homed: false,
                    alarm: false,
                    held: false,
                    reset_count: 0,
                    executed_lines: 0,
                    max_rx_bytes: 0,
                    laser_mode: false,
                    output_power: 0.0,
                },
                queue: VecDeque::new(),
                responses: VecDeque::new(),
                used: 0,
            })),
            latency,
        })
    }
    pub fn snapshot(&self) -> SimulatorSnapshot {
        self.state.lock().unwrap().snapshot.clone()
    }
    pub fn set_work_offset(&self, offset: [f64; 3]) -> Result<()> {
        if offset.iter().any(|v| !v.is_finite()) {
            return Err(Error::Invalid("invalid offset".into()));
        }
        self.state.lock().unwrap().snapshot.work_offset = offset;
        Ok(())
    }
    fn execute(&self, state: &mut State, line: &str) -> String {
        let s = &mut state.snapshot;
        if line == "$$" {
            for setting in [
                "$13=0".to_string(),
                "$30=1000".into(),
                "$31=0".into(),
                format!("$32={}", u8::from(s.laser_mode)),
                format!("$130={}", self.profile.x_max),
                format!("$131={}", self.profile.y_max),
                format!("$110={}", self.profile.max_feed_rate),
                format!("$111={}", self.profile.max_feed_rate),
            ] {
                state.responses.push_back(setting);
            }
            state.responses.push_back("ok".into());
            return state.responses.pop_front().unwrap();
        }
        if line == "$I" {
            state.responses.push_back("ok".into());
            return match self.profile.dialect {
                crate::models::ControllerDialect::GrblHal => {
                    "[VER:1.1h.grblHAL:VirtualControllerSimulator]"
                }
                crate::models::ControllerDialect::FluidNc => {
                    "[VER:3.0:FluidNC VirtualControllerSimulator]"
                }
                crate::models::ControllerDialect::Grbl1_1 => {
                    "[VER:1.1h:VirtualControllerSimulator]"
                }
            }
            .into();
        }
        if line.starts_with("G4 P") {
            state.dwell_until = Some(
                tokio::time::Instant::now()
                    + Duration::from_secs_f64(word(line, 'P').unwrap_or(0.0)),
            );
            return "ok".into();
        }
        if line == "$X" {
            s.alarm = false;
            return "ok".into();
        }
        if s.alarm {
            return "error:9".into();
        }
        if line == "$H" {
            if state.limits.iter().any(|v| *v) {
                s.alarm = true;
                return "ALARM:9".into();
            }
            s.x = 0.0;
            s.z = 0.0;
            s.y1 = self.profile.dual_y.y1_pulloff_mm;
            s.y2 = if self.profile.dual_y.has_dual_y {
                self.profile.dual_y.y2_pulloff_mm
            } else {
                s.y1
            };
            s.homed = true;
            return "ok".into();
        }
        if line == "$HY" {
            s.y1 = 0.0;
            return "ok".into();
        }
        if line == "$HA" || line == "$HB" {
            s.y2 = 0.0;
            return "ok".into();
        }
        if line == "$32=1" {
            s.laser_mode = true;
            return "ok".into();
        }
        if line == "$32=0" {
            s.laser_mode = false;
            return "ok".into();
        }
        if line == "$$" {
            return "ok".into();
        }
        if line == "M5" || line == "M2" {
            s.output_power = 0.0;
            return "ok".into();
        }
        if line.starts_with("M3 ") || line.starts_with("M4 ") {
            if let Some(v) = word(line, 'S') {
                s.output_power = v;
            }
            return "ok".into();
        }
        if line.starts_with("G21 ") {
            state.incremental = line.split_whitespace().any(|v| v == "G91");
            return "ok".into();
        }
        if line == "G90" {
            state.incremental = false;
            return "ok".into();
        }
        if line.starts_with("G38.2 ") {
            if !s.homed || !state.incremental {
                return "error:9".into();
            }
            let travel = word(line, 'Z').unwrap_or(f64::NAN);
            if self.profile.check(s.x, s.y1, s.z + travel).is_err() {
                s.alarm = true;
                return "ALARM:2".into();
            }
            s.z += travel / 2.0;
            state
                .responses
                .push_back(format!("[PRB:{:.4},{:.4},{:.4}:1]", s.x, s.y1, s.z));
            return "ok".into();
        }
        if !(line.starts_with("G53 G0 ") || line.starts_with("G53 G1 ")) {
            return "error:20".into();
        }
        if !s.homed {
            return "error:9".into();
        }
        let x = word(line, 'X').unwrap_or(s.x);
        let y = word(line, 'Y').unwrap_or(s.y1);
        let z = word(line, 'Z').unwrap_or(s.z);
        let slave = word(line, 'A').or_else(|| word(line, 'B'));
        if self.profile.check(x, y, z).is_err()
            || slave.is_some_and(|v| !v.is_finite() || v < 0.0 || v > self.profile.y_max)
        {
            s.alarm = true;
            s.output_power = 0.0;
            return "ALARM:2".into();
        }
        let y_delta = y - s.y1;
        s.x = x;
        s.y1 = y;
        s.z = z;
        if let Some(v) = slave {
            s.y2 = v;
        } else if word(line, 'Y').is_some() {
            s.y2 += y_delta;
        }
        if let Some(v) = word(line, 'S') {
            s.output_power = v;
        }
        "ok".into()
    }
}
fn word(line: &str, key: char) -> Option<f64> {
    line.split_whitespace()
        .find_map(|t| t.strip_prefix(key).and_then(|s| s.parse().ok()))
}
#[async_trait]
impl MachineTransport for VirtualControllerSimulator {
    async fn set_simulated_limit(&self, axis: &str, triggered: bool) -> Result<()> {
        let index = match axis {
            "X" => 0,
            "Y1" => 1,
            "Y2" => 2,
            "Z" => 3,
            _ => return Err(Error::Invalid("unknown limit input".into())),
        };
        self.state.lock().unwrap().limits[index] = triggered;
        Ok(())
    }
    async fn write(&self, bytes: &[u8]) -> Result<()> {
        let text = std::str::from_utf8(bytes).map_err(|e| Error::Transport(e.to_string()))?;
        let mut state = self.state.lock().unwrap();
        if state.used + bytes.len() > 127 {
            return Err(Error::Transport("RX buffer overflow".into()));
        }
        if !text.ends_with('\n') {
            return Err(Error::Transport("unterminated line".into()));
        }
        state.used += bytes.len();
        state.snapshot.max_rx_bytes = state.snapshot.max_rx_bytes.max(state.used);
        state.queue.push_back(Queued {
            bytes: bytes.len(),
            line: text.trim().into(),
            ready: tokio::time::Instant::now() + self.latency,
        });
        Ok(())
    }
    async fn read_line(&self) -> Result<String> {
        loop {
            {
                let mut state = self.state.lock().unwrap();
                if let Some(line) = state.responses.pop_front() {
                    return Ok(line);
                }
                if !state.snapshot.held
                    && state
                        .dwell_until
                        .is_none_or(|until| until <= tokio::time::Instant::now())
                    && state
                        .queue
                        .front()
                        .is_some_and(|q| q.ready <= tokio::time::Instant::now())
                {
                    let q = state.queue.pop_front().unwrap();
                    state.used -= q.bytes;
                    let response = self.execute(&mut state, &q.line);
                    state.snapshot.executed_lines += 1;
                    return Ok(response);
                }
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
    async fn realtime(&self, byte: u8) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        match byte {
            0x18 => {
                state.dwell_until = None;
                state.queue.clear();
                state.responses.clear();
                state.used = 0;
                let s = &mut state.snapshot;
                s.reset_count += 1;
                s.alarm = true;
                s.homed = false;
                s.held = false;
                s.output_power = 0.0;
                state.responses.push_back("Grbl simulator reset".into());
            }
            b'!' => state.snapshot.held = true,
            b'~' => {
                if !state.snapshot.alarm {
                    state.snapshot.held = false;
                }
            }
            b'?' => {
                let s = &state.snapshot;
                let state_name = if s.alarm {
                    "Alarm"
                } else if s.held {
                    "Hold:0"
                } else if !state.queue.is_empty() {
                    "Run"
                } else {
                    "Idle"
                };
                let response = format!(
                    "<{state_name}|MPos:{:.4},{:.4},{:.4}|WPos:{:.4},{:.4},{:.4}|Y2:{:.4}|Lim:{}{}{}{}>",
                    s.x,
                    s.y1,
                    s.z,
                    s.x - s.work_offset[0],
                    s.y1 - s.work_offset[1],
                    s.z - s.work_offset[2],
                    s.y2,state.limits[0] as u8,state.limits[1] as u8,state.limits[2] as u8,state.limits[3] as u8
                );
                state.responses.push_back(response);
            }
            _ => return Err(Error::Unsupported("unknown real-time byte".into())),
        }
        Ok(())
    }
}
