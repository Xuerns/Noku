use super::machine::{Phase, PomodoroNotification, PomodoroSettings, PomodoroState, Status};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const CONFIG_FILE_NAME: &str = "pomodoro.json";
const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedPomodoro {
    pub schema_version: u32,
    pub phase: Phase,
    pub status: Status,
    pub generation: u64,
    pub revision: u64,
    pub phase_duration_ms: i64,
    pub remaining_ms: i64,
    pub ends_at_wall_ms: Option<i64>,
    pub completed_today: u32,
    pub focus_streak: u32,
    pub daily_key: String,
    pub settings: PomodoroSettings,
    pub last_notification: Option<PomodoroNotification>,
    pub next_notification_id: u64,
}

impl Default for PersistedPomodoro {
    fn default() -> Self {
        let settings = PomodoroSettings::default();
        let phase_duration_ms = Phase::Focus.duration_ms(&settings);
        Self {
            schema_version: SCHEMA_VERSION,
            phase: Phase::Focus,
            status: Status::Idle,
            generation: 1,
            revision: 1,
            phase_duration_ms,
            remaining_ms: phase_duration_ms,
            ends_at_wall_ms: None,
            completed_today: 0,
            focus_streak: 0,
            daily_key: String::new(),
            settings,
            last_notification: None,
            next_notification_id: 1,
        }
    }
}

impl PersistedPomodoro {
    pub fn from_state(state: &PomodoroState) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            phase: state.phase,
            status: state.status,
            generation: state.generation,
            revision: state.revision,
            phase_duration_ms: state.phase_duration_ms,
            remaining_ms: state.remaining_ms,
            ends_at_wall_ms: state.ends_at_wall_ms,
            completed_today: state.completed_today,
            focus_streak: state.focus_streak,
            daily_key: state.daily_key.clone(),
            settings: state.settings.clone(),
            last_notification: state.last_notification.clone(),
            next_notification_id: state.next_notification_id,
        }
    }

    pub fn into_state(self) -> Option<PomodoroState> {
        if self.schema_version != SCHEMA_VERSION || self.settings.validate().is_err() {
            return None;
        }
        let phase_duration_ms = if self.phase_duration_ms > 0 {
            self.phase_duration_ms
        } else {
            self.phase.duration_ms(&self.settings)
        };
        let remaining_ms = self.remaining_ms.clamp(0, phase_duration_ms);
        Some(PomodoroState {
            phase: self.phase,
            status: self.status,
            generation: self.generation.max(1),
            revision: self.revision.max(1),
            phase_duration_ms,
            remaining_ms,
            ends_at_wall_ms: self.ends_at_wall_ms,
            ends_at_mono_ms: None,
            completed_today: self.completed_today,
            focus_streak: self
                .focus_streak
                .min(self.settings.sessions_before_long_break),
            daily_key: self.daily_key,
            settings: self.settings,
            last_notification: self.last_notification,
            next_notification_id: self.next_notification_id.max(1),
        })
    }
}

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(CONFIG_FILE_NAME))
}

pub fn load(app: &AppHandle) -> Option<PomodoroState> {
    let path = config_path(app)?;
    let raw = fs::read_to_string(path).ok()?;
    parse(&raw)
}

pub fn parse(raw: &str) -> Option<PomodoroState> {
    serde_json::from_str::<PersistedPomodoro>(raw)
        .ok()
        .and_then(PersistedPomodoro::into_state)
}

pub fn save(app: &AppHandle, state: &PomodoroState) -> Result<(), String> {
    let path = config_path(app)
        .ok_or_else(|| String::from("Unable to locate the Pomodoro config directory"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to prepare Pomodoro config directory: {error}"))?;
    }
    let payload = serde_json::to_string_pretty(&PersistedPomodoro::from_state(state))
        .map_err(|error| format!("Failed to serialize Pomodoro state: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, payload)
        .map_err(|error| format!("Failed to write Pomodoro state: {error}"))?;
    fs::rename(&temporary, &path)
        .map_err(|error| format!("Failed to replace Pomodoro state: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pomodoro::machine::{Now, PomodoroEvent, apply};

    fn now() -> Now {
        Now {
            wall_ms: 1_766_000_000_000,
            mono_ms: 1_000,
            daily_key: String::from("2026-12-12"),
        }
    }

    #[test]
    fn round_trip_keeps_phase_and_notification() {
        let now = now();
        let mut state = PomodoroState::initial(&now, PomodoroSettings::default());
        state.completed_today = 2;
        state.focus_streak = 2;
        state.last_notification = Some(PomodoroNotification {
            id: 7,
            message: String::from("Focus done, time for a break"),
            phase: Phase::Focus,
            at_ms: now.wall_ms,
        });
        state.next_notification_id = 8;

        let raw = serde_json::to_string(&PersistedPomodoro::from_state(&state))
            .expect("serialize persisted state");
        let restored = parse(&raw).expect("restore persisted state");
        assert_eq!(restored.completed_today, 2);
        assert_eq!(restored.focus_streak, 2);
        assert_eq!(
            restored.last_notification.as_ref().map(|item| item.id),
            Some(7)
        );
    }

    #[test]
    fn corrupted_json_falls_back_to_no_state() {
        assert!(parse("{not valid json").is_none());
    }

    #[test]
    fn unsupported_schema_is_ignored() {
        let now = now();
        let state = PomodoroState::initial(&now, PomodoroSettings::default());
        let mut persisted = PersistedPomodoro::from_state(&state);
        persisted.schema_version = 99;
        let raw = serde_json::to_string(&persisted).expect("serialize persisted state");
        assert!(parse(&raw).is_none());
    }

    #[test]
    fn restore_running_phase_uses_wall_deadline_once() {
        let mut now = now();
        let state = PomodoroState::initial(&now, PomodoroSettings::default());
        let generation = state.generation;
        let (running, _) = apply(state, PomodoroEvent::Start { generation }, now.clone())
            .expect("start should succeed");
        let persisted = PersistedPomodoro::from_state(&running);
        let raw = serde_json::to_string(&persisted).expect("serialize persisted state");
        let restored = parse(&raw).expect("restore persisted state");

        now.wall_ms += 60 * 60_000;
        let (next, effects) =
            apply(restored, PomodoroEvent::Restore, now).expect("restore should succeed");
        assert_eq!(next.phase, Phase::ShortBreak);
        assert_eq!(next.completed_today, 1);
        assert_eq!(
            effects
                .iter()
                .filter(|effect| matches!(
                    effect,
                    crate::pomodoro::machine::PomodoroEffect::Notify(_)
                ))
                .count(),
            1
        );
    }
}
