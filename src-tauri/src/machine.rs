//! Single-owner controller sessions, usable by desktop IPC and headless tests.
use crate::{
    homing::DualYAlignmentManager,
    models::*,
    protocols::parse_status,
    transport::*,
    workspace::{self, VectorLayer},
    Error, Result,
};
use async_trait::async_trait;
use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    Arc, Mutex, RwLock,
};
use std::time::Duration;
use tokio::sync::{mpsc, Mutex as AsyncMutex};

#[derive(Clone, Debug, Serialize)]
pub struct MachineStatus {
    pub connected: bool,
    pub state: String,
    pub mpos: [f64; 3],
    pub wpos: [f64; 3],
    /// Independent motor telemetry is optional; never invent a second motor DRO.
    pub y2: Option<f64>,
    pub homed: bool,
    pub busy: bool,
    pub connection: String,
    pub limits: crate::protocols::LimitSwitches,
    pub limits_sampled_at_ms: Option<u64>,
    pub position_sampled_at_ms: Option<u64>,
}
impl Default for MachineStatus {
    fn default() -> Self {
        Self {
            connected: false,
            state: "Disconnected".into(),
            mpos: [0.0; 3],
            wpos: [0.0; 3],
            y2: None,
            homed: false,
            busy: false,
            connection: String::new(),
            limits: Default::default(),
            limits_sampled_at_ms: None,
            position_sampled_at_ms: None,
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct ConsoleLine {
    pub direction: String,
    pub line: String,
}
#[derive(Clone, Debug)]
pub enum MachineEvent {
    Status(MachineStatus),
    Console(ConsoleLine),
}
pub type EventSink = Arc<dyn Fn(MachineEvent) + Send + Sync>;

struct RoutedTransport {
    raw: Arc<dyn MachineTransport>,
    rx: AsyncMutex<mpsc::UnboundedReceiver<Result<String>>>,
    sink: EventSink,
    stopped: Arc<AtomicBool>,
    normal_write: AsyncMutex<()>,
}
#[async_trait]
impl MachineTransport for RoutedTransport {
    async fn write(&self, bytes: &[u8]) -> Result<()> {
        let _write = self.normal_write.lock().await;
        if self.stopped.load(Ordering::SeqCst)
            && !matches!(bytes, b"$$\n" | b"$I\n" | b"$X\n" | b"M5\n")
        {
            return Err(Error::Interrupted);
        }
        (self.sink)(MachineEvent::Console(ConsoleLine {
            direction: "TX".into(),
            line: String::from_utf8_lossy(bytes).trim().into(),
        }));
        self.raw.write(bytes).await
    }
    async fn read_line(&self) -> Result<String> {
        self.rx
            .lock()
            .await
            .recv()
            .await
            .ok_or_else(|| Error::Transport("connection closed".into()))?
    }
    async fn realtime(&self, b: u8) -> Result<()> {
        if b != b'?' {
            (self.sink)(MachineEvent::Console(ConsoleLine {
                direction: "TX".into(),
                line: if b == 0x18 {
                    "E-STOP [0x18]".into()
                } else {
                    (b as char).to_string()
                },
            }));
        }
        self.raw.realtime(b).await
    }
}
pub struct MachineSession {
    pub profile: MachineProfile,
    transport: Arc<RoutedTransport>,
    status: Arc<RwLock<MachineStatus>>,
    operation: AsyncMutex<()>,
    active: Mutex<Option<RealtimeHandle>>,
    stopped: Arc<AtomicBool>,
    reset_pending: Arc<AtomicBool>,
    has_position: Arc<AtomicBool>,
    homing: Arc<AtomicBool>,
    report_units: AtomicU8,
    reader: Mutex<Option<tokio::task::JoinHandle<()>>>,
    sink: EventSink,
}
impl MachineSession {
    pub fn new(
        raw: Arc<dyn MachineTransport>,
        profile: MachineProfile,
        connection: String,
        sink: EventSink,
    ) -> Result<Arc<Self>> {
        profile.validate()?;
        let slave_axis = profile.dual_y.slave_axis_letter;
        let (tx, rx) = mpsc::unbounded_channel();
        let status = Arc::new(RwLock::new(MachineStatus {
            connected: true,
            state: "Idle".into(),
            connection,
            ..Default::default()
        }));
        let stopped = Arc::new(AtomicBool::new(false));
        let transport = Arc::new(RoutedTransport {
            raw: raw.clone(),
            rx: AsyncMutex::new(rx),
            sink: sink.clone(),
            stopped: stopped.clone(),
            normal_write: AsyncMutex::new(()),
        });
        let reset_pending = Arc::new(AtomicBool::new(false));
        let has_position = Arc::new(AtomicBool::new(false));
        let homing = Arc::new(AtomicBool::new(false));
        let session = Arc::new(Self {
            profile,
            transport,
            status: status.clone(),
            operation: AsyncMutex::new(()),
            active: Mutex::new(None),
            stopped,
            reset_pending: reset_pending.clone(),
            has_position: has_position.clone(),
            homing: homing.clone(),
            report_units: AtomicU8::new(0),
            reader: Mutex::new(None),
            sink: sink.clone(),
        });
        let weak = Arc::downgrade(&session);
        let reader = tokio::spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_millis(125));
            let mut last_status = tokio::time::Instant::now();
            let mut wco: Option<Vec<f64>> = None;
            let mut pin_reporting_seen = false;
            let mut slave_reporting_seen = false;
            loop {
                tokio::select! {
                    _=timer.tick()=>{
                        if let Err(e)=raw.realtime(b'?').await {let _=tx.send(Err(e));break;}
                        // GRBL 1.1 suppresses status during $H. Keep the bounded
                        // homing acknowledgement deadline, not the normal watchdog.
                        let limit=if homing.load(Ordering::SeqCst) {185} else if !has_position.load(Ordering::SeqCst) {10} else {5};
                        if last_status.elapsed()>Duration::from_secs(limit) {
                            (sink)(MachineEvent::Console(ConsoleLine{direction:"ERR".into(),line:format!("No controller status for {limit}s. Check baud, controller reset, USB/network and homing configuration; connection closed.")}));
                            let _=tx.send(Err(Error::Timeout));break;
                        }
                        (sink)(MachineEvent::Status(status.read().unwrap().clone()));
                    },
                    line=raw.read_line()=>{
                        match line {
                            Err(e)=>{(sink)(MachineEvent::Console(ConsoleLine{direction:"ERR".into(),line:e.to_string()}));let _=tx.send(Err(e));break;},
                            Ok(line)=>{
                                (sink)(MachineEvent::Console(ConsoleLine{direction:"RX".into(),line:line.clone()}));
                                if line.starts_with('<') {
                                    match parse_status(&line) {
                                        Ok(report)=>{
                                            last_status=tokio::time::Instant::now();
                                            if report.work_offset.is_some() {wco=report.work_offset.clone();}
                                            let mut s=status.write().unwrap();
                                            let has_pins=line.contains("|Pn:");let explicit=line.contains("|Lim:");
                                            pin_reporting_seen|=has_pins;
                                            let sample=if !has_pins && !explicit && pin_reporting_seen {"<Idle|Pn:>"} else {&line};
                                            s.limits=match crate::protocols::parse_limit_switches(sample,slave_axis) {Ok(limits)=>limits,Err(e)=>{let _=tx.send(Err(e));break;}};
                                            slave_reporting_seen|=s.limits.y2.is_some();
                                            if slave_reporting_seen && s.limits.y2.is_none() {s.limits.y2=Some(false);}
                                            s.limits_sampled_at_ms=Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64);
                                            s.state=match report.state.split(':').next().unwrap_or("Alarm") {"EStop"=>"Alarm", state=>state}.into();
                                            if let Some(m)=&report.machine_position {
                                                s.mpos.copy_from_slice(&m[..3]);
                                                has_position.store(true,Ordering::SeqCst);
                                                s.position_sampled_at_ms=s.limits_sampled_at_ms;
                                                let slave_index=match slave_axis {SlaveAxis::A=>Some(3),SlaveAxis::B=>Some(4),SlaveAxis::Y2=>None};
                                                if let Some(v)=slave_index.and_then(|i|m.get(i)) {s.y2=Some(*v);}
                                            }
                                            if let Some(w)=&report.work_position {s.wpos.copy_from_slice(&w[..3]);}
                                            else if let (Some(m),Some(o))=(&report.machine_position,&wco) {for i in 0..3 {s.wpos[i]=m[i]-o[i];}}
                                            if report.machine_position.is_none() {
                                                if let (Some(w),Some(o))=(&report.work_position,&wco) {for i in 0..3 {s.mpos[i]=w[i]+o[i];}has_position.store(true,Ordering::SeqCst);s.position_sampled_at_ms=s.limits_sampled_at_ms;}
                                            }
                                            if let Some(v)=line.trim_end_matches('>').split('|').find_map(|s|s.strip_prefix("Y2:").and_then(|s|s.parse::<f64>().ok())).filter(|v|v.is_finite()) {s.y2=Some(v);}
                                            if s.state=="Alarm" {s.homed=false;}
                                        },
                                        Err(e)=>{let _=tx.send(Err(e));break;},
                                    }
                                    // Homing waits for a final status on the routed channel.
                                    if status.read().unwrap().busy {let _=tx.send(Ok(line));}
                                } else {
                                    if line.starts_with("Grbl") || line.starts_with("ALARM:") {
                                        if line.starts_with("Grbl") {reset_pending.store(false,Ordering::SeqCst);has_position.store(false,Ordering::SeqCst);wco=None;pin_reporting_seen=false;slave_reporting_seen=false;}
                                        let mut s=status.write().unwrap();s.homed=false;s.state="Alarm".into();
                                        if line.starts_with("Grbl") {s.limits=Default::default();s.limits_sampled_at_ms=None;s.position_sampled_at_ms=None;}
                                    }
                                    // Ignore startup banners/stray acknowledgements while idle.
                                    if status.read().unwrap().busy {let _=tx.send(Ok(line));}
                                }
                            }
                        }
                    }
                }
            }
            if let Some(session) = weak.upgrade() {
                session.stopped.store(true, Ordering::SeqCst);
                let _ = raw.realtime(0x18).await;
            }
            let mut s = status.write().unwrap();
            s.connected = false;
            s.homed = false;
            s.state = "Alarm".into();
            (sink)(MachineEvent::Status(s.clone()));
        });
        *session.reader.lock().unwrap() = Some(reader);
        Ok(session)
    }
    pub fn status(&self) -> MachineStatus {
        self.status.read().unwrap().clone()
    }
    /// Serialized, read-only firmware queries. A rejected query is reported as
    /// such: it is not a motion fault and must not reset an otherwise idle device.
    async fn query(&self, command: &str) -> Result<Vec<String>> {
        self.transport
            .write(format!("{command}\n").as_bytes())
            .await?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        let mut lines = Vec::new();
        let mut bytes = 0;
        loop {
            let line = tokio::time::timeout_at(deadline, self.transport.read_line())
                .await
                .map_err(|_| Error::Timeout)??;
            if line == "ok" {
                return Ok(lines);
            }
            if line.starts_with("error:") || line.starts_with("ALARM:") || line.starts_with("Grbl")
            {
                return Err(Error::Controller(format!("{command} read rejected: {line}; check controller alarm/E-stop and command permissions")));
            }
            if !line.starts_with('<') {
                bytes += line.len();
                if bytes > 2 * 1024 * 1024 {
                    return Err(Error::Invalid("settings response too large".into()));
                }
                lines.push(line);
            }
        }
    }
    async fn settings_inner(&self) -> Result<crate::controller_settings::ControllerSettings> {
        let mut settings = crate::controller_settings::ControllerSettings::default();
        for line in self.query("$$").await? {
            settings.absorb(&line);
        }
        self.report_units.store(
            if settings.number("13") == Some(1.0) {
                2
            } else if settings.number("13") == Some(0.0) {
                1
            } else {
                0
            },
            Ordering::SeqCst,
        );
        match self.query("$I").await {
            Ok(lines) => {
                for line in lines {
                    settings.absorb(&line);
                }
            }
            Err(Error::Controller(e)) => settings.warnings.push(e),
            Err(e) => return Err(e),
        }
        if settings.values.is_empty() {
            return Err(Error::Unsupported("controller returned no numeric $$ settings; check its firmware access/configuration interface".into()));
        }
        settings.warnings.push("Readback cannot identify motor wiring, fitted axes, E-stop contacts, coordinate origin or independent Y switches. Review these manually. No controller settings were changed.".into());
        Ok(settings)
    }
    pub async fn read_settings(&self) -> Result<crate::controller_settings::ControllerSettings> {
        let startup_deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while self.status().connected && self.status().limits_sampled_at_ms.is_none() {
            if tokio::time::Instant::now() >= startup_deadline {
                return Err(Error::Transport("no initial position/status received; verify baud and controller startup before reading settings".into()));
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        if !matches!(self.status().state.as_str(), "Idle" | "Alarm") {
            return Err(Error::Invalid(
                "read settings only while Idle or Alarm".into(),
            ));
        }
        let _guard = self.begin(false)?;
        let result = self.settings_inner().await;
        self.status.write().unwrap().busy = false;
        self.emit();
        // A timeout could leave a late acknowledgement in the channel. End this
        // session before another transaction can mistake it for its own reply.
        if matches!(result, Err(Error::Timeout) | Err(Error::Transport(_))) {
            let _ = self.disconnect().await;
        }
        result
    }
    pub async fn laser_assist(
        &self,
        layers: &[VectorLayer],
        request: Option<&crate::cam::laser_assist::FrameRequest>,
        power: f64,
        seconds: f64,
    ) -> Result<()> {
        crate::cam::laser_assist::check_power(&self.profile, power)?;
        if !seconds.is_finite() || !(0.1..=5.0).contains(&seconds) {
            return Err(Error::Invalid(
                "centering pulse must be 0.1–5 seconds".into(),
            ));
        }
        let _guard = self.begin(true)?;
        let prepared = async {
            let settings = self.settings_inner().await?;
            settings.verify_laser_scale()?;
            let start = self.status().mpos;
            self.profile.check(start[0], start[1], start[2])?;
            if !self.has_position.load(Ordering::SeqCst) {
                return Err(Error::Invalid("fresh machine position required".into()));
            }
            request
                .map(|request| {
                    crate::cam::laser_assist::generate(&self.profile, layers, request, start)
                })
                .transpose()
        }
        .await;
        let program = match prepared {
            Ok(program) => program,
            Err(error) => {
                self.status.write().unwrap().busy = false;
                self.emit();
                if matches!(error, Error::Timeout | Error::Transport(_)) {
                    let _ = self.disconnect().await;
                }
                return Err(error);
            }
        };
        let result = async {
            if self.stopped.load(Ordering::SeqCst) || !self.status().homed {
                return Err(Error::Interrupted);
            }
            if let Some(program) = program {
                let mut streamer = Streamer::new(self.transport.clone(), self.profile.clone())?;
                *self.active.lock().unwrap() = Some(streamer.realtime_handle());
                tokio::time::timeout(Duration::from_secs(130), async {
                    streamer.stream(&program).await?;
                    self.wait_idle().await
                })
                .await
                .map_err(|_| Error::Timeout)?
            } else {
                let power = crate::cam::laser_assist::check_power(&self.profile, power)?;
                // Firmware dwell + queued M5 bounds the pulse even if the UI
                // disappears. Session timeout/reset is an additional backstop.
                let lines = vec![
                    "M5".into(),
                    "G21 G90 G94".into(),
                    "$32=1".into(),
                    format!("M3 S{power}"),
                    format!("G4 P{seconds:.3}"),
                    "M5".into(),
                ];
                tokio::time::timeout(Duration::from_secs_f64(seconds + 5.0), async {
                    self.lines(&lines).await?;
                    self.wait_idle().await
                })
                .await
                .map_err(|_| Error::Timeout)?
            }
        }
        .await;
        self.finish(result).await
    }
    pub fn preflight(&self, layers: &[VectorLayer]) -> Result<workspace::JobPreview> {
        let s = self.status();
        if s.limits.any_triggered() {
            return Err(Error::Invalid(
                "release limit switch inputs before motion".into(),
            ));
        }
        if !s.connected || !s.homed || s.busy || s.state != "Idle" {
            return Err(Error::Invalid(
                "connect, home and wait for Idle before pre-run review".into(),
            ));
        }
        workspace::generate_job(&self.profile, layers).map(|(p, _)| p)
    }
    pub async fn set_simulated_limit(&self, axis: &str, triggered: bool) -> Result<()> {
        let _guard = self
            .operation
            .try_lock()
            .map_err(|_| Error::Invalid("finish motion before testing limit inputs".into()))?;
        self.transport
            .raw
            .set_simulated_limit(axis, triggered)
            .await?;
        self.transport.realtime(b'?').await
    }
    fn emit(&self) {
        (self.sink)(MachineEvent::Status(self.status()));
    }
    fn begin(&self, needs_home: bool) -> Result<tokio::sync::MutexGuard<'_, ()>> {
        let guard = self
            .operation
            .try_lock()
            .map_err(|_| Error::Invalid("machine is busy".into()))?;
        let mut s = self.status.write().unwrap();
        if needs_home && s.limits.any_triggered() {
            return Err(Error::Invalid(
                "release limit switch inputs before motion".into(),
            ));
        }
        if needs_home && self.report_units.load(Ordering::SeqCst) == 2 {
            return Err(Error::Unsupported("controller reports inches ($13=1); configure mm reporting and read settings again before motion".into()));
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        if needs_home
            && s.position_sampled_at_ms
                .is_none_or(|time| now.saturating_sub(time) > 750)
        {
            return Err(Error::Invalid(
                "fresh machine-position telemetry required before motion".into(),
            ));
        }
        if !s.connected {
            return Err(Error::Transport("not connected".into()));
        }
        if needs_home && (!s.homed || self.stopped.load(Ordering::SeqCst) || s.state != "Idle") {
            return Err(Error::Invalid(
                "home the machine and wait for Idle first".into(),
            ));
        }
        s.busy = true;
        drop(s);
        if let Ok(mut rx) = self.transport.rx.try_lock() {
            while rx.try_recv().is_ok() {}
        }
        self.emit();
        Ok(guard)
    }
    async fn finish(&self, result: Result<()>) -> Result<()> {
        *self.active.lock().unwrap() = None;
        if result.is_err() && !self.stopped.load(Ordering::SeqCst) {
            let _ = self.emergency_stop().await;
        }
        self.status.write().unwrap().busy = false;
        self.emit();
        result
    }
    pub async fn home(&self) -> Result<()> {
        if self.report_units.load(Ordering::SeqCst) == 2 {
            return Err(Error::Unsupported("controller reports inches ($13=1); configure mm reporting before homing with this profile".into()));
        }
        let _guard = self.begin(false)?;
        self.stopped.store(false, Ordering::SeqCst);
        self.homing.store(true, Ordering::SeqCst);
        let result = DualYAlignmentManager::execute(&self.profile, self.transport.clone())
            .await
            .and_then(|()| {
                if !self.has_position.load(Ordering::SeqCst) {
                    return Err(Error::Invalid(
                        "controller did not report machine coordinates".into(),
                    ));
                }
                let p = self.status().mpos;
                self.profile.check(p[0], p[1], p[2])
            });
        self.homing.store(false, Ordering::SeqCst);
        if result.is_ok() && !self.stopped.load(Ordering::SeqCst) {
            self.status.write().unwrap().homed = true;
        }
        self.finish(result).await
    }
    async fn lines(&self, lines: &[String]) -> Result<()> {
        let mut streamer = Streamer::new(self.transport.clone(), self.profile.clone())?;
        *self.active.lock().unwrap() = Some(streamer.realtime_handle());
        streamer.send_lines(lines).await
    }
    pub async fn run(&self, layers: &[VectorLayer]) -> Result<()> {
        let program = workspace::combine_job(&self.profile, layers)?;
        let _guard = self.begin(true)?;
        let mut streamer = Streamer::new(self.transport.clone(), self.profile.clone())?;
        *self.active.lock().unwrap() = Some(streamer.realtime_handle());
        let result = streamer.stream(&program).await;
        // GRBL ok means accepted, not motion finished. Wait for reported Idle.
        let result = match result {
            Ok(()) => self.wait_idle().await,
            Err(e) => Err(e),
        };
        self.finish(result).await
    }
    async fn wait_idle(&self) -> Result<()> {
        // Ask after the final acknowledgement and await a fresh response; never
        // use a cached Idle from before the job.
        self.transport.realtime(b'?').await?;
        loop {
            if self.stopped.load(Ordering::SeqCst) {
                return Err(Error::Interrupted);
            }
            let line = tokio::time::timeout(Duration::from_secs(5), self.transport.read_line())
                .await
                .map_err(|_| Error::Timeout)??;
            if line.starts_with('<') {
                let s = parse_status(&line)?;
                if s.state == "Idle" {
                    return Ok(());
                }
                if s.state.starts_with("Alarm") {
                    return Err(Error::Controller(s.state));
                }
            } else if line.starts_with("ALARM")
                || line.starts_with("Grbl")
                || line.starts_with("error:")
            {
                return Err(Error::Controller(line));
            }
        }
    }
    pub async fn jog(&self, axis: &str, distance: f64, feed: f64) -> Result<()> {
        if axis == "Z" && !self.profile.machine_options.has_z_axis {
            return Err(Error::Unsupported("no Z motor is fitted".into()));
        }
        self.profile.feed(feed)?;
        positive("jog distance", distance.abs())?;
        let _guard = self.begin(true)?;
        let mut p = self.status().mpos;
        let i = match axis {
            "X" => 0,
            "Y" => 1,
            "Z" => 2,
            _ => {
                return self
                    .finish(Err(Error::Invalid("invalid jog axis".into())))
                    .await
            }
        };
        p[i] += distance;
        let result = async {
            self.profile.check(p[0], p[1], p[2])?;
            for v in &mut p {
                *v = format!("{v:.4}")
                    .parse()
                    .map_err(|_| Error::Invalid("invalid rounded jog coordinate".into()))?;
            }
            self.profile.check(p[0], p[1], p[2])?;
            let line = if self.profile.machine_options.has_z_axis {
                format!("G53 G1 X{:.4} Y{:.4} Z{:.4} F{feed:.4}", p[0], p[1], p[2])
            } else {
                format!("G53 G1 X{:.4} Y{:.4} F{feed:.4}", p[0], p[1])
            };
            self.lines(&["M5".into(), "G21 G90 G94 G17 G40 G49 G80".into(), line])
                .await?;
            self.wait_idle().await
        }
        .await;
        self.finish(result).await
    }
    pub async fn probe(&self, travel: f64, feed: f64) -> Result<()> {
        if !self.profile.machine_options.has_z_axis {
            return Err(Error::Unsupported("no Z motor is fitted".into()));
        }
        self.profile.feed(feed)?;
        if !travel.is_finite() || travel >= 0.0 {
            return Err(Error::Invalid("probe travel must be negative".into()));
        }
        let _guard = self.begin(true)?;
        let p = self.status().mpos;
        let result = async {
            self.profile.check(p[0], p[1], p[2] + travel)?;
            // G38.2 cannot use G53: incremental travel is checked from fresh MPos.
            let probe = crate::protocols::protocol(self.profile.dialect).probe_z(travel, feed)?;
            self.lines(&["M5".into(), "G21 G91 G94".into(), probe, "G90".into()])
                .await?;
            self.wait_idle().await
        }
        .await;
        self.finish(result).await
    }
    pub async fn mdi(&self, line: &str) -> Result<()> {
        // Manual commands use the same validated actions; arbitrary modal/motion
        // code would bypass bounds, homing and laser/spindle separation.
        match line.trim().to_uppercase().as_str() {
            "$H"=>self.home().await,
            "!"=>self.realtime(RealtimeCommand::FeedHold).await,
            "~"=>self.realtime(RealtimeCommand::Resume).await,
            "?"=>self.transport.realtime(b'?').await,
            "$X"|"$$"|"M5"=>{
                let _guard=self.begin(false)?;let result=self.lines(&[line.trim().to_uppercase()]).await;self.finish(result).await
            },
            _=>Err(Error::Unsupported("MDI accepts $H, $X, $$, M5, ?, !, ~; use validated jog/probe/job controls for motion".into())),
        }
    }
    pub async fn realtime(&self, command: RealtimeCommand) -> Result<()> {
        let handle = self.active.lock().unwrap().clone();
        if let Some(handle) = handle {
            handle.send(command).await
        } else {
            self.transport.realtime(command.byte()).await
        }
    }
    pub async fn emergency_stop(&self) -> Result<()> {
        self.stopped.store(true, Ordering::SeqCst);
        self.reset_pending.store(true, Ordering::SeqCst);
        {
            let mut s = self.status.write().unwrap();
            s.homed = false;
            s.state = "Alarm".into();
        }
        self.emit();
        self.realtime(RealtimeCommand::EmergencyStop).await?;
        // Wait for the reset banner to be routed before allowing Unlock/Home.
        // The reset byte is already sent; this prevents a late banner poisoning
        // the next command's acknowledgement stream.
        tokio::time::timeout(Duration::from_secs(2), async {
            while self.reset_pending.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .map_err(|_| Error::Timeout)?;
        Ok(())
    }
    pub async fn disconnect(&self) -> Result<()> {
        let result = self.emergency_stop().await;
        let task = self.reader.lock().unwrap().take();
        if let Some(task) = task {
            task.abort();
            let _ = task.await;
        }
        let close_result = self.transport.raw.close().await;
        {
            let mut s = self.status.write().unwrap();
            s.connected = false;
            s.homed = false;
            s.state = "Disconnected".into();
        }
        self.emit();
        result.and(close_result)
    }
}
impl Drop for MachineSession {
    fn drop(&mut self) {
        if let Some(task) = self.reader.lock().unwrap().take() {
            task.abort();
        }
    }
}
