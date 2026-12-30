#[cfg(target_os = "linux")]
use std::io::Read;
#[cfg(target_os = "linux")]
use std::process::{Child, Command, Stdio};
#[cfg(target_os = "linux")]
use std::sync::mpsc::{self, Receiver, SyncSender};
#[cfg(target_os = "linux")]
use std::thread;
#[cfg(target_os = "linux")]
use std::time::Instant;

use khairn_domain::{AudioCapturePort, AudioError, AudioFrame, AudioLevels, CaptureMode};

#[cfg(target_os = "linux")]
use crate::pipewire_probe::probe_linux_audio;
#[cfg(target_os = "linux")]
use crate::ring_buffer::{compute_rms, detect_echo_risk};

/// Dual-channel Linux PipeWire audio capture adapter (ADR-0002).
///
/// Uses safe subprocess capture (`pw-record` with `parec` fallback) fed through a
/// bounded channel (`sync_channel(64)`), preserving `#![forbid(unsafe_code)]`.
#[derive(Debug)]
pub struct PipeWireAudioAdapter {
    #[cfg(target_os = "linux")]
    rx: Receiver<AudioFrame>,
    #[cfg(target_os = "linux")]
    children: Vec<Child>,
    #[cfg(target_os = "linux")]
    last_mic_rms: f32,
    #[cfg(target_os = "linux")]
    last_system_rms: f32,
    #[cfg(target_os = "linux")]
    echo_cancel_active: bool,
}

impl PipeWireAudioAdapter {
    /// Starts dual-channel or mic-only capture via PipeWire (`pw-record` / `parec`).
    #[cfg(target_os = "linux")]
    pub fn start(mode: CaptureMode) -> Result<Self, AudioError> {
        Self::start_with_options(mode, true)
    }

    /// Starts dual-channel or mic-only capture with optional default-device following.
    #[cfg(target_os = "linux")]
    pub fn start_with_options(
        mode: CaptureMode,
        follow_device_switches: bool,
    ) -> Result<Self, AudioError> {
        if mode == CaptureMode::Replay {
            return Err(AudioError::InvalidFixture(
                "use WavReplayAudioAdapter for replay mode".to_owned(),
            ));
        }

        let topology = probe_linux_audio();
        let (tx, rx) = mpsc::sync_channel::<AudioFrame>(64);
        let started = Instant::now();
        let mut children = Vec::new();

        // When following device switches, omit static hardware target so WirePlumber routes
        // the stream dynamically if headphones or Bluetooth headsets connect mid-call.
        let mic_target = if follow_device_switches {
            None
        } else {
            topology.default_mic.as_deref()
        };
        let mic_child = spawn_pcm_reader(
            mic_target,
            khairn_domain::Speaker::SelfUser,
            tx.clone(),
            started,
        )?;
        children.push(mic_child);

        if mode == CaptureMode::Dual {
            let monitor = topology.default_sink_monitor.ok_or_else(|| {
                AudioError::DeviceUnavailable("no PipeWire default sink monitor found".to_owned())
            })?;
            let remote_child = spawn_pcm_reader(
                Some(&monitor),
                khairn_domain::Speaker::RemoteParticipants,
                tx,
                started,
            )?;
            children.push(remote_child);
        }

        Ok(Self {
            rx,
            children,
            last_mic_rms: 0.0,
            last_system_rms: 0.0,
            echo_cancel_active: topology.echo_cancel_active,
        })
    }

    /// Returns `DeviceUnavailable` cleanly on non-Linux hosts.
    #[cfg(not(target_os = "linux"))]
    pub fn start(_mode: CaptureMode) -> Result<Self, AudioError> {
        Self::start_with_options(_mode, true)
    }

    /// Returns `DeviceUnavailable` cleanly on non-Linux hosts.
    #[cfg(not(target_os = "linux"))]
    pub fn start_with_options(
        _mode: CaptureMode,
        _follow_device_switches: bool,
    ) -> Result<Self, AudioError> {
        Err(AudioError::DeviceUnavailable(
            "PipeWire capture requires Linux with pw-record or parec installed".to_owned(),
        ))
    }

    /// Stops and reaps any running capture subprocesses cleanly.
    pub fn stop(&mut self) {
        #[cfg(target_os = "linux")]
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
        #[cfg(target_os = "linux")]
        self.children.clear();
    }
}

impl Drop for PipeWireAudioAdapter {
    fn drop(&mut self) {
        self.stop();
    }
}

impl AudioCapturePort for PipeWireAudioAdapter {
    fn next_frame(&mut self) -> Result<Option<AudioFrame>, AudioError> {
        #[cfg(target_os = "linux")]
        {
            match self.rx.try_recv() {
                Ok(frame) => {
                    let rms = compute_rms(&frame.samples);
                    match frame.speaker {
                        khairn_domain::Speaker::SelfUser => self.last_mic_rms = rms,
                        khairn_domain::Speaker::RemoteParticipants => self.last_system_rms = rms,
                    }
                    Ok(Some(frame))
                }
                Err(mpsc::TryRecvError::Empty) => Ok(None),
                Err(mpsc::TryRecvError::Disconnected) => Ok(None),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(None)
        }
    }

    fn levels(&self) -> AudioLevels {
        #[cfg(target_os = "linux")]
        {
            let echo_risk = !self.echo_cancel_active
                && detect_echo_risk(self.last_mic_rms, self.last_system_rms);
            AudioLevels {
                mic_rms: self.last_mic_rms,
                system_rms: self.last_system_rms,
                echo_risk,
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            AudioLevels {
                mic_rms: 0.0,
                system_rms: 0.0,
                echo_risk: false,
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn spawn_pcm_reader(
    target: Option<&str>,
    speaker: khairn_domain::Speaker,
    tx: SyncSender<AudioFrame>,
    started: Instant,
) -> Result<Child, AudioError> {
    let mut cmd = Command::new("pw-record");
    cmd.args(["--format", "s16", "--rate", "16000", "--channels", "1", "-"]);
    if let Some(node) = target {
        cmd.args(["--target", node]);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::null());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => {
            let mut fallback = Command::new("parec");
            fallback.args(["--format=s16le", "--rate=16000", "--channels=1"]);
            if let Some(node) = target {
                fallback.args(["--device", node]);
            }
            fallback.stdout(Stdio::piped()).stderr(Stdio::null());
            fallback.spawn().map_err(|err| {
                AudioError::DeviceUnavailable(format!(
                    "neither pw-record nor parec available: {err}"
                ))
            })?
        }
    };

    let Some(mut stdout) = child.stdout.take() else {
        return Err(AudioError::DeviceUnavailable(
            "capture subprocess stdout unavailable".to_owned(),
        ));
    };

    thread::spawn(move || {
        let mut raw = [0u8; 3200]; // 100ms of 16kHz s16le mono
        loop {
            match stdout.read(&mut raw) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let samples = raw[..n]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / f32::from(i16::MAX))
                        .collect();
                    let frame = AudioFrame {
                        speaker,
                        sample_rate_hz: 16_000,
                        start_ms: i64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                        samples,
                    };
                    if tx.try_send(frame).is_err() {
                        // Bounded channel backpressure: drop newest chunk rather than blocking/growing RAM.
                        continue;
                    }
                }
            }
        }
    });

    Ok(child)
}
