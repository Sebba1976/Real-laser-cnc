use crate::{
    models::*,
    transport::{MachineTransport, Streamer},
    Error, Result,
};
use std::{sync::Arc, time::Duration};

pub struct DualYAlignmentManager;
impl DualYAlignmentManager {
    pub fn startup_sequence(profile: &MachineProfile) -> Result<Vec<String>> {
        profile.validate()?;
        let d = &profile.dual_y;
        let mut sequence = vec!["M5".into()];
        if !d.has_dual_y || d.squaring_mode == SquaringMode::Disabled {
            sequence.push("$H".into());
            return Ok(sequence);
        }
        if profile.dialect == ControllerDialect::Grbl1_1 {
            return Err(Error::Unsupported(
                "stock GRBL has no independent dual-Y homing".into(),
            ));
        }
        match d.squaring_mode {
            SquaringMode::FirmwareAuto => {
                if !d.firmware_calibration_verified {
                    return Err(Error::Invalid(
                        "provision and verify firmware Y1/Y2 pull-off calibration first".into(),
                    ));
                }
                // Calibration is firmware configuration, NOT arbitrary $settings:
                // grblHAL driver settings and FluidNC YAML differ per machine.
                sequence.push(format!(
                    "; Verified firmware pull-off Y1={:.4} Y2={:.4} mm",
                    d.y1_pulloff_mm, d.y2_pulloff_mm
                ));
                sequence.push("$H".into());
            }
            SquaringMode::DualSwitchManual => {
                for value in [d.y1_pulloff_mm, d.y2_pulloff_mm] {
                    let wire_value = format!("{value:.4}")
                        .parse::<f64>()
                        .map_err(|_| Error::Invalid("invalid pull-off".into()))?;
                    profile.check(0.0, wire_value, 0.0)?;
                }
                if !d.independent_axis_homing_verified || d.slave_axis_letter == SlaveAxis::Y2 {
                    return Err(Error::Unsupported(
                        "manual alignment requires verified independent Y and A/B switch homing"
                            .into(),
                    ));
                }
                let slave = match d.slave_axis_letter {
                    SlaveAxis::A => 'A',
                    SlaveAxis::B => 'B',
                    SlaveAxis::Y2 => unreachable!(),
                };
                sequence.extend([
                    "$H".into(),
                    "$HY".into(),
                    format!("$H{slave}"),
                    "G21 G90 G94 G17 G40 G49 G80".into(),
                    format!(
                        "G53 G1 Y{:.4} {slave}{:.4} F{:.4}",
                        d.y1_pulloff_mm, d.y2_pulloff_mm, d.squaring_feed_rate
                    ),
                ]);
            }
            SquaringMode::Disabled => unreachable!(),
        }
        Ok(sequence)
    }
    pub async fn execute(
        profile: &MachineProfile,
        transport: Arc<dyn MachineTransport>,
    ) -> Result<()> {
        let sequence = Self::startup_sequence(profile)?;
        let mut streamer = Streamer::new(transport.clone(), profile.clone())?;
        // Homing can take minutes; unlike regular G-code, wait for each command's
        // acknowledgement before issuing the next command.
        streamer.set_response_timeout(Duration::from_secs(180));
        for line in sequence {
            streamer.send_lines(&[line]).await?;
        }
        transport.realtime(b'?').await?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            let line = tokio::time::timeout_at(deadline, transport.read_line())
                .await
                .map_err(|_| Error::Timeout)??;
            if line.starts_with('<') {
                let status = crate::protocols::parse_status(&line)?;
                if status.state != "Idle" {
                    return Err(Error::Controller(format!(
                        "homing ended in {}",
                        status.state
                    )));
                }
                return Ok(());
            }
            if line.starts_with("ALARM") || line.starts_with("error") {
                return Err(Error::Controller(line));
            }
        }
    }
}
