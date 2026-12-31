use std::collections::HashMap;

use khairn_domain::{
    AutoRecordMode, AutoRecordPhase, AutoRecordStatus, DetectedCall, MeetingId, RecordingTrigger,
    UserSettings,
};

pub const START_DEBOUNCE_MS: i64 = 5_000;
pub const PROMPT_STALE_MS: i64 = 3_000;
pub const COOLDOWN_MS: i64 = 300_000;
pub const SUPPRESS_THRESHOLD: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoRecordEffect {
    ShowAskPrompt {
        call: DetectedCall,
    },
    HidePrompt,
    StartAutoRecording {
        call: DetectedCall,
        suggested_title: String,
    },
    StopAndSave {
        meeting_id: MeetingId,
    },
    SuppressApp {
        app_id: String,
        app_label: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MachineState {
    Idle,
    Armed {
        pending_call: Option<(DetectedCall, i64)>,
    },
    Prompting {
        call: DetectedCall,
        missing_since_ms: Option<i64>,
    },
    Recording {
        meeting_id: MeetingId,
        trigger: RecordingTrigger,
        call: Option<DetectedCall>,
        keep_manual: bool,
    },
    Paused {
        meeting_id: MeetingId,
        trigger: RecordingTrigger,
        call: Option<DetectedCall>,
        keep_manual: bool,
    },
    EndingGrace {
        meeting_id: MeetingId,
        call: DetectedCall,
        ends_at_ms: i64,
    },
    Cooldown {
        app_id: String,
        until_ms: i64,
    },
}

/// Pure deterministic state machine for Auto-Record lifecycle transitions.
#[derive(Debug)]
pub struct AutoRecordStateMachine {
    state: MachineState,
    enabled: bool,
    mode: AutoRecordMode,
    grace_secs: u16,
    suppressed_apps: Vec<String>,
    discard_counts: HashMap<String, u32>,
    suppression_notice: Option<String>,
}

impl Default for AutoRecordStateMachine {
    fn default() -> Self {
        Self::new(&UserSettings::default())
    }
}

impl AutoRecordStateMachine {
    pub fn new(settings: &UserSettings) -> Self {
        let initial = if settings.auto_record_enabled {
            MachineState::Armed { pending_call: None }
        } else {
            MachineState::Idle
        };
        Self {
            state: initial,
            enabled: settings.auto_record_enabled,
            mode: settings.auto_record_mode,
            grace_secs: settings.auto_record_grace_secs,
            suppressed_apps: settings.suppressed_apps.clone(),
            discard_counts: HashMap::new(),
            suppression_notice: None,
        }
    }

    pub fn sync_settings(&mut self, settings: &UserSettings) -> Vec<AutoRecordEffect> {
        self.enabled = settings.auto_record_enabled;
        self.mode = settings.auto_record_mode;
        self.grace_secs = settings.auto_record_grace_secs;
        self.suppressed_apps = settings.suppressed_apps.clone();
        if let Some(ref notice) = self.suppression_notice {
            if self.suppressed_apps.is_empty()
                || !self.suppressed_apps.iter().any(|id| {
                    notice
                        .to_ascii_lowercase()
                        .contains(&id.to_ascii_lowercase())
                })
            {
                self.suppression_notice = None;
            }
        }

        let mut effects = Vec::new();
        match &self.state {
            MachineState::Idle if self.enabled => {
                self.state = MachineState::Armed { pending_call: None };
            }
            MachineState::Armed { .. } if !self.enabled => {
                self.state = MachineState::Idle;
            }
            MachineState::Prompting { .. } if !self.enabled => {
                self.state = MachineState::Idle;
                effects.push(AutoRecordEffect::HidePrompt);
            }
            MachineState::Cooldown { .. } if !self.enabled => {
                self.state = MachineState::Idle;
            }
            _ => {}
        }
        effects
    }

    pub fn should_poll(&self) -> bool {
        self.enabled
            || matches!(
                self.state,
                MachineState::Recording {
                    trigger: RecordingTrigger::Auto,
                    keep_manual: false,
                    ..
                } | MachineState::EndingGrace { .. }
            )
    }

    pub fn poll(&mut self, detected: Option<DetectedCall>, now_ms: i64) -> Vec<AutoRecordEffect> {
        let mut effects = Vec::new();

        match self.state.clone() {
            MachineState::Idle => {
                if self.enabled {
                    self.state = MachineState::Armed { pending_call: None };
                }
            }
            MachineState::Cooldown { app_id, until_ms } => {
                if now_ms >= until_ms {
                    self.state = if self.enabled {
                        MachineState::Armed { pending_call: None }
                    } else {
                        MachineState::Idle
                    };
                } else if let Some(ref call) = detected {
                    if !call.app_id.eq_ignore_ascii_case(&app_id) && self.enabled {
                        self.state = MachineState::Armed {
                            pending_call: Some((call.clone(), now_ms)),
                        };
                    }
                }
            }
            MachineState::Armed { pending_call } => {
                if !self.enabled {
                    self.state = MachineState::Idle;
                    return effects;
                }
                match detected {
                    None => {
                        self.state = MachineState::Armed { pending_call: None };
                    }
                    Some(call) => {
                        if let Some((prev, first_seen)) = pending_call {
                            if prev.app_id.eq_ignore_ascii_case(&call.app_id) {
                                if now_ms.saturating_sub(first_seen) >= START_DEBOUNCE_MS {
                                    match self.mode {
                                        AutoRecordMode::Ask => {
                                            self.state = MachineState::Prompting {
                                                call: call.clone(),
                                                missing_since_ms: None,
                                            };
                                            effects.push(AutoRecordEffect::ShowAskPrompt { call });
                                        }
                                        AutoRecordMode::Auto => {
                                            let title =
                                                format_auto_meeting_title(&call.app_label, now_ms);
                                            self.state = MachineState::Armed { pending_call: None };
                                            effects.push(AutoRecordEffect::StartAutoRecording {
                                                call,
                                                suggested_title: title,
                                            });
                                        }
                                    }
                                } else {
                                    self.state = MachineState::Armed {
                                        pending_call: Some((call, first_seen)),
                                    };
                                }
                            } else {
                                self.state = MachineState::Armed {
                                    pending_call: Some((call, now_ms)),
                                };
                            }
                        } else {
                            self.state = MachineState::Armed {
                                pending_call: Some((call, now_ms)),
                            };
                        }
                    }
                }
            }
            MachineState::Prompting {
                call,
                missing_since_ms,
            } => {
                if !self.enabled {
                    self.state = MachineState::Idle;
                    effects.push(AutoRecordEffect::HidePrompt);
                    return effects;
                }
                if detected.is_some() {
                    self.state = MachineState::Prompting {
                        call,
                        missing_since_ms: None,
                    };
                } else {
                    let missing_start = missing_since_ms.unwrap_or(now_ms);
                    if now_ms.saturating_sub(missing_start) >= PROMPT_STALE_MS {
                        self.state = MachineState::Armed { pending_call: None };
                        effects.push(AutoRecordEffect::HidePrompt);
                    } else {
                        self.state = MachineState::Prompting {
                            call,
                            missing_since_ms: Some(missing_start),
                        };
                    }
                }
            }
            MachineState::Recording {
                meeting_id,
                trigger,
                call,
                keep_manual,
            } => {
                if trigger == RecordingTrigger::Auto && !keep_manual {
                    if let Some(active_call) = call {
                        if detected.is_none() && self.grace_secs > 0 {
                            let ends_at_ms =
                                now_ms.saturating_add(i64::from(self.grace_secs) * 1_000);
                            self.state = MachineState::EndingGrace {
                                meeting_id,
                                call: active_call,
                                ends_at_ms,
                            };
                        }
                    }
                }
            }
            MachineState::Paused { .. } => {}
            MachineState::EndingGrace {
                meeting_id,
                call,
                ends_at_ms,
            } => {
                if let Some(reconnected) = detected {
                    self.state = MachineState::Recording {
                        meeting_id,
                        trigger: RecordingTrigger::Auto,
                        call: Some(reconnected),
                        keep_manual: false,
                    };
                } else if now_ms >= ends_at_ms {
                    self.state = if self.enabled {
                        MachineState::Armed { pending_call: None }
                    } else {
                        MachineState::Idle
                    };
                    effects.push(AutoRecordEffect::StopAndSave { meeting_id });
                } else {
                    let _ = call;
                }
            }
        }

        effects
    }

    pub fn on_recording_started(
        &mut self,
        meeting_id: MeetingId,
        trigger: RecordingTrigger,
        call: Option<DetectedCall>,
    ) {
        self.state = MachineState::Recording {
            meeting_id,
            trigger,
            call,
            keep_manual: trigger == RecordingTrigger::Manual,
        };
    }

    pub fn pending_prompt_call(&self) -> Option<DetectedCall> {
        match &self.state {
            MachineState::Prompting { call, .. } => Some(call.clone()),
            _ => None,
        }
    }

    pub fn on_ignore_prompt(&mut self, now_ms: i64) -> Option<String> {
        let app_id = match &self.state {
            MachineState::Prompting { call, .. } => call.app_id.clone(),
            _ => return None,
        };
        self.state = MachineState::Cooldown {
            app_id: app_id.clone(),
            until_ms: now_ms.saturating_add(COOLDOWN_MS),
        };
        Some(app_id)
    }

    pub fn on_keep_recording(&mut self) -> bool {
        match self.state.clone() {
            MachineState::EndingGrace {
                meeting_id, call, ..
            } => {
                self.state = MachineState::Recording {
                    meeting_id,
                    trigger: RecordingTrigger::Auto,
                    call: Some(call),
                    keep_manual: true,
                };
                true
            }
            MachineState::Recording {
                meeting_id,
                trigger,
                call,
                ..
            } => {
                self.state = MachineState::Recording {
                    meeting_id,
                    trigger,
                    call,
                    keep_manual: true,
                };
                true
            }
            _ => false,
        }
    }

    pub fn on_paused(&mut self, meeting_id: &MeetingId) -> bool {
        match self.state.clone() {
            MachineState::Recording {
                meeting_id: active,
                trigger,
                call,
                keep_manual,
            } if &active == meeting_id => {
                self.state = MachineState::Paused {
                    meeting_id: active,
                    trigger,
                    call,
                    keep_manual,
                };
                true
            }
            MachineState::EndingGrace {
                meeting_id: active,
                call,
                ..
            } if &active == meeting_id => {
                self.state = MachineState::Paused {
                    meeting_id: active,
                    trigger: RecordingTrigger::Auto,
                    call: Some(call),
                    keep_manual: false,
                };
                true
            }
            _ => false,
        }
    }

    pub fn on_resumed(&mut self, meeting_id: &MeetingId) -> bool {
        match self.state.clone() {
            MachineState::Paused {
                meeting_id: active,
                trigger,
                call,
                keep_manual,
            } if &active == meeting_id => {
                self.state = MachineState::Recording {
                    meeting_id: active,
                    trigger,
                    call,
                    keep_manual,
                };
                true
            }
            _ => false,
        }
    }

    pub fn on_stop_saved(&mut self, meeting_id: Option<&MeetingId>) {
        if let Some(target) = meeting_id {
            match &self.state {
                MachineState::Recording {
                    meeting_id: active, ..
                }
                | MachineState::Paused {
                    meeting_id: active, ..
                }
                | MachineState::EndingGrace {
                    meeting_id: active, ..
                } if active == target => {}
                _ => return,
            }
        }
        self.state = if self.enabled {
            MachineState::Armed { pending_call: None }
        } else {
            MachineState::Idle
        };
    }

    pub fn on_discard(&mut self, now_ms: i64) -> Option<AutoRecordEffect> {
        let discarded_call = match &self.state {
            MachineState::Recording { call, .. } | MachineState::Paused { call, .. } => {
                call.clone()
            }
            MachineState::EndingGrace { call, .. } => Some(call.clone()),
            _ => None,
        };

        let Some(call) = discarded_call else {
            self.state = if self.enabled {
                MachineState::Armed { pending_call: None }
            } else {
                MachineState::Idle
            };
            return None;
        };

        self.state = MachineState::Cooldown {
            app_id: call.app_id.clone(),
            until_ms: now_ms.saturating_add(COOLDOWN_MS),
        };
        let key = call.app_id.to_ascii_lowercase();
        let count = self.discard_counts.entry(key.clone()).or_insert(0);
        *count += 1;
        if *count >= SUPPRESS_THRESHOLD
            && !self
                .suppressed_apps
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&call.app_id))
        {
            self.suppressed_apps.push(call.app_id.clone());
            self.suppression_notice = Some(format!(
                "Paused auto-record for {} after 3 discards. Re-enable it in Settings.",
                call.app_label
            ));
            return Some(AutoRecordEffect::SuppressApp {
                app_id: call.app_id,
                app_label: call.app_label,
            });
        }
        None
    }

    pub fn on_unsuppress_app(&mut self, app_id: &str) {
        self.suppressed_apps
            .retain(|s| !s.eq_ignore_ascii_case(app_id));
        self.discard_counts.remove(&app_id.to_ascii_lowercase());
        self.suppression_notice = None;
    }

    pub fn status(&self, now_ms: i64) -> AutoRecordStatus {
        let (phase, active_call, trigger_source, grace_remaining_secs, cooldown_until_ms) =
            match &self.state {
                MachineState::Idle => (AutoRecordPhase::Idle, None, None, None, None),
                MachineState::Armed { .. } => (AutoRecordPhase::Armed, None, None, None, None),
                MachineState::Prompting { call, .. } => (
                    AutoRecordPhase::Prompting,
                    Some(call.clone()),
                    None,
                    None,
                    None,
                ),
                MachineState::Recording { trigger, call, .. } => (
                    AutoRecordPhase::Recording,
                    call.clone(),
                    Some(*trigger),
                    None,
                    None,
                ),
                MachineState::Paused { trigger, call, .. } => (
                    AutoRecordPhase::Paused,
                    call.clone(),
                    Some(*trigger),
                    None,
                    None,
                ),
                MachineState::EndingGrace {
                    call, ends_at_ms, ..
                } => {
                    let rem_ms = ends_at_ms.saturating_sub(now_ms).max(0);
                    let rem_secs = u16::try_from((rem_ms + 999) / 1_000).unwrap_or(0);
                    (
                        AutoRecordPhase::EndingGrace,
                        Some(call.clone()),
                        Some(RecordingTrigger::Auto),
                        Some(rem_secs),
                        None,
                    )
                }
                MachineState::Cooldown { until_ms, .. } => {
                    (AutoRecordPhase::Cooldown, None, None, None, Some(*until_ms))
                }
            };

        AutoRecordStatus {
            phase,
            enabled: self.enabled,
            mode: self.mode,
            active_call,
            trigger_source,
            grace_remaining_secs,
            grace_total_secs: self.grace_secs,
            cooldown_until_ms,
            suppressed_apps: self.suppressed_apps.clone(),
            suppression_notice: self.suppression_notice.clone(),
        }
    }
}

/// Formats an automatic meeting title like `Zoom · 14:00` using UTC epoch milliseconds.
pub fn format_auto_meeting_title(app_label: &str, started_at_ms: i64) -> String {
    let total_secs = started_at_ms.div_euclid(1_000);
    let secs_in_day = total_secs.rem_euclid(86_400);
    let hours = secs_in_day / 3_600;
    let minutes = (secs_in_day % 3_600) / 60;
    let clean = app_label.trim();
    if clean.is_empty() {
        format!("Meeting · {hours:02}:{minutes:02}")
    } else {
        format!("{clean} · {hours:02}:{minutes:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoom_call() -> DetectedCall {
        DetectedCall {
            app_id: "zoom".to_owned(),
            app_label: "Zoom".to_owned(),
            process_name: "zoom.us".to_owned(),
            pid: Some(100),
        }
    }

    #[test]
    fn given_armed_ask_mode_when_call_persists_for_5s_then_prompts_and_ignore_enters_cooldown() {
        let settings = UserSettings {
            auto_record_enabled: true,
            auto_record_mode: AutoRecordMode::Ask,
            ..UserSettings::default()
        };
        let mut sm = AutoRecordStateMachine::new(&settings);
        assert!(sm.poll(Some(zoom_call()), 1_000).is_empty());
        assert!(sm.poll(Some(zoom_call()), 5_999).is_empty());

        let effects = sm.poll(Some(zoom_call()), 6_000);
        assert!(matches!(
            effects.as_slice(),
            [AutoRecordEffect::ShowAskPrompt { call }] if call.app_id == "zoom"
        ));
        assert_eq!(sm.status(6_000).phase, AutoRecordPhase::Prompting);

        assert_eq!(sm.on_ignore_prompt(7_000), Some("zoom".to_owned()));
        assert_eq!(sm.status(7_000).phase, AutoRecordPhase::Cooldown);
        assert!(sm.poll(Some(zoom_call()), 10_000).is_empty());

        let _ = sm.poll(None, 7_000 + COOLDOWN_MS);
        assert_eq!(sm.status(7_000 + COOLDOWN_MS).phase, AutoRecordPhase::Armed);
    }

    #[test]
    fn given_auto_recording_when_call_drops_and_reconnects_then_grace_cancels_or_stops() {
        let settings = UserSettings {
            auto_record_enabled: true,
            auto_record_mode: AutoRecordMode::Auto,
            auto_record_grace_secs: 20,
            ..UserSettings::default()
        };
        let mut sm = AutoRecordStateMachine::new(&settings);
        assert!(sm.poll(Some(zoom_call()), 0).is_empty());
        let start_fx = sm.poll(Some(zoom_call()), 5_000);
        assert!(matches!(
            start_fx.as_slice(),
            [AutoRecordEffect::StartAutoRecording { .. }]
        ));

        let mid = MeetingId::try_from_str("mtg-auto-1").unwrap_or_default();
        sm.on_recording_started(mid.clone(), RecordingTrigger::Auto, Some(zoom_call()));
        assert!(sm.poll(None, 10_000).is_empty());
        assert_eq!(sm.status(10_000).phase, AutoRecordPhase::EndingGrace);
        assert_eq!(sm.status(10_000).grace_remaining_secs, Some(20));

        // Reconnect cancels grace period seamlessly.
        assert!(sm.poll(Some(zoom_call()), 15_000).is_empty());
        assert_eq!(sm.status(15_000).phase, AutoRecordPhase::Recording);

        // Second drop completes grace and stops.
        assert!(sm.poll(None, 20_000).is_empty());
        assert!(sm.poll(None, 39_999).is_empty());
        let stop_fx = sm.poll(None, 40_000);
        assert!(matches!(
            stop_fx.as_slice(),
            [AutoRecordEffect::StopAndSave { meeting_id }] if meeting_id == &mid
        ));
    }

    #[test]
    fn given_three_discards_for_same_app_then_auto_suppresses_and_unsuppress_recovers() {
        let settings = UserSettings {
            auto_record_enabled: true,
            auto_record_mode: AutoRecordMode::Auto,
            ..UserSettings::default()
        };
        let mut sm = AutoRecordStateMachine::new(&settings);
        let mid = MeetingId::try_from_str("mtg-d").unwrap_or_default();

        sm.on_recording_started(mid.clone(), RecordingTrigger::Auto, Some(zoom_call()));
        assert_eq!(sm.on_discard(1_000), None);
        sm.on_recording_started(mid.clone(), RecordingTrigger::Auto, Some(zoom_call()));
        assert_eq!(sm.on_discard(2_000), None);
        sm.on_recording_started(mid, RecordingTrigger::Auto, Some(zoom_call()));
        let third = sm.on_discard(3_000);
        assert!(matches!(
            third,
            Some(AutoRecordEffect::SuppressApp { ref app_id, .. }) if app_id == "zoom"
        ));
        assert!(sm
            .status(3_000)
            .suppressed_apps
            .contains(&"zoom".to_owned()));

        sm.on_unsuppress_app("zoom");
        assert!(sm.status(3_500).suppressed_apps.is_empty());
    }

    #[test]
    fn given_keep_recording_during_grace_then_switches_to_manual_hold() {
        let settings = UserSettings {
            auto_record_enabled: true,
            auto_record_mode: AutoRecordMode::Auto,
            auto_record_grace_secs: 15,
            ..UserSettings::default()
        };
        let mut sm = AutoRecordStateMachine::new(&settings);
        let mid = MeetingId::try_from_str("mtg-keep").unwrap_or_default();
        sm.on_recording_started(mid, RecordingTrigger::Auto, Some(zoom_call()));
        assert!(sm.poll(None, 1_000).is_empty());
        assert_eq!(sm.status(1_000).phase, AutoRecordPhase::EndingGrace);

        assert!(sm.on_keep_recording());
        assert_eq!(sm.status(2_000).phase, AutoRecordPhase::Recording);
        assert!(sm.poll(None, 60_000).is_empty());
        assert_eq!(sm.status(60_000).phase, AutoRecordPhase::Recording);
    }

    #[test]
    fn given_auto_recording_when_paused_then_suppresses_ending_grace_until_resumed() {
        let settings = UserSettings {
            auto_record_enabled: true,
            auto_record_mode: AutoRecordMode::Auto,
            auto_record_grace_secs: 20,
            ..UserSettings::default()
        };
        let mut sm = AutoRecordStateMachine::new(&settings);
        let mid = MeetingId::new();
        sm.on_recording_started(mid.clone(), RecordingTrigger::Auto, Some(zoom_call()));

        assert!(sm.on_paused(&mid));
        assert_eq!(sm.status(1_000).phase, AutoRecordPhase::Paused);
        assert!(sm.poll(None, 2_000).is_empty());
        assert!(sm.poll(None, 60_000).is_empty());
        assert_eq!(sm.status(60_000).phase, AutoRecordPhase::Paused);

        assert!(sm.on_resumed(&mid));
        assert_eq!(sm.status(61_000).phase, AutoRecordPhase::Recording);
        assert!(sm.poll(None, 62_000).is_empty());
        assert_eq!(sm.status(62_000).phase, AutoRecordPhase::EndingGrace);

        assert!(sm.on_paused(&mid));
        assert_eq!(sm.status(63_000).phase, AutoRecordPhase::Paused);
        sm.on_stop_saved(Some(&mid));
        assert_eq!(sm.status(64_000).phase, AutoRecordPhase::Armed);
    }
}
