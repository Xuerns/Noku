mod clock;
mod machine;
mod notify;
mod sound;
mod storage;

use chrono::{DateTime, Local};
use clock::{Clock, SystemClock, duration_to_ms, system_time_to_ms};
use machine::{
    AlertSoundPreset, CLIP_DEFAULT_DURATION_MS, PomodoroEffect, PomodoroEvent, PomodoroSettings,
    PomodoroSnapshot, PomodoroState,
};
use serde::Serialize;
use serde::ser::{SerializeStruct, Serializer};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use thiserror::Error;

const STATE_EVENT: &str = "pomodoro://state";
const ALERT_DISMISS_EVENT: &str = "pomodoro://alert-dismiss";
const TICK_INTERVAL_MS: u64 = 250;

pub struct PomodoroRuntime {
    inner: Arc<RuntimeInner>,
}

struct RuntimeInner {
    state: Mutex<PomodoroState>,
    execution: Mutex<()>,
    clock: Arc<dyn Clock>,
}

impl PomodoroRuntime {
    pub fn new() -> Self {
        Self::with_clock(Arc::new(SystemClock::new()))
    }

    fn with_clock(clock: Arc<dyn Clock>) -> Self {
        let now = sample_clock(clock.as_ref());
        Self {
            inner: Arc::new(RuntimeInner {
                state: Mutex::new(PomodoroState::initial(&now, PomodoroSettings::default())),
                execution: Mutex::new(()),
                clock,
            }),
        }
    }

    pub fn start(&self, app: AppHandle) {
        let now = sample_clock(self.inner.clock.as_ref());
        let restored = storage::load(&app);
        if let Some(state) = restored {
            let outcome = match self.inner.execution.lock() {
                Ok(_execution) => match self.inner.state.lock() {
                    Ok(mut guard) => {
                        match machine::apply(state, PomodoroEvent::Restore, now.clone()) {
                            Ok((next, effects)) => {
                                let snapshot = next.snapshot(&now);
                                *guard = next.clone();
                                Some((next, snapshot, effects))
                            }
                            Err(_) => None,
                        }
                    }
                    Err(_) => None,
                },
                Err(_) => None,
            };
            if let Some((next, snapshot, effects)) = outcome {
                execute_effects(&app, &next, &snapshot, effects);
            }
        }

        let inner = Arc::clone(&self.inner);
        let worker_app = app.clone();
        thread::Builder::new()
            .name(String::from("noku-pomodoro-worker"))
            .spawn(move || {
                loop {
                    thread::sleep(Duration::from_millis(TICK_INTERVAL_MS));
                    let _ = tick_inner(&inner, &worker_app);
                }
            })
            .ok();
    }

    fn snapshot(&self) -> Result<PomodoroSnapshot, PomodoroCommandError> {
        let now = sample_clock(self.inner.clock.as_ref());
        let guard = self
            .inner
            .state
            .lock()
            .map_err(|_| PomodoroCommandError::LockPoisoned)?;
        Ok(guard.snapshot(&now))
    }

    fn apply(
        &self,
        app: &AppHandle,
        event: PomodoroEvent,
    ) -> Result<PomodoroSnapshot, PomodoroCommandError> {
        let _execution = self
            .inner
            .execution
            .lock()
            .map_err(|_| PomodoroCommandError::LockPoisoned)?;
        let now = sample_clock(self.inner.clock.as_ref());
        let (state, snapshot, effects) = {
            let mut guard = self
                .inner
                .state
                .lock()
                .map_err(|_| PomodoroCommandError::LockPoisoned)?;
            let (next, effects) = machine::apply(guard.clone(), event, now.clone())?;
            let snapshot = next.snapshot(&now);
            *guard = next.clone();
            (next, snapshot, effects)
        };
        execute_effects(app, &state, &snapshot, effects);
        Ok(snapshot)
    }
}

impl Default for PomodoroRuntime {
    fn default() -> Self {
        Self::new()
    }
}

fn tick_inner(
    inner: &RuntimeInner,
    app: &AppHandle,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    let _execution = inner
        .execution
        .lock()
        .map_err(|_| PomodoroCommandError::LockPoisoned)?;
    let now = sample_clock(inner.clock.as_ref());
    let (state, snapshot, effects) = {
        let mut guard = inner
            .state
            .lock()
            .map_err(|_| PomodoroCommandError::LockPoisoned)?;
        let current = guard.clone();
        let event = PomodoroEvent::Tick {
            generation: current.generation,
        };
        let (next, effects) = machine::apply(current, event, now.clone())?;
        let snapshot = next.snapshot(&now);
        *guard = next.clone();
        (next, snapshot, effects)
    };
    execute_effects(app, &state, &snapshot, effects);
    Ok(snapshot)
}

fn sample_clock(clock: &dyn Clock) -> machine::Now {
    let wall = clock.now_wall();
    let monotonic = clock.now_monotonic();
    let local: DateTime<Local> = wall.into();
    machine::Now {
        wall_ms: system_time_to_ms(wall),
        mono_ms: duration_to_ms(monotonic),
        daily_key: local.format("%Y-%m-%d").to_string(),
    }
}

fn execute_effects(
    app: &AppHandle,
    state: &PomodoroState,
    snapshot: &PomodoroSnapshot,
    effects: Vec<PomodoroEffect>,
) {
    for effect in effects {
        match effect {
            PomodoroEffect::Persist => {
                if let Err(error) = storage::save(app, state) {
                    eprintln!("{error}");
                }
            }
            PomodoroEffect::Notify(notification) => notify::show(app, &notification),
            PomodoroEffect::Emit => {
                let _ = app.emit(STATE_EVENT, snapshot.clone());
            }
        }
    }
}

#[derive(Debug, Error)]
pub enum PomodoroCommandError {
    #[error(transparent)]
    Machine(#[from] machine::PomodoroError),
    #[error("Pomodoro state is unavailable")]
    LockPoisoned,
}

impl PomodoroCommandError {
    fn code(&self) -> &'static str {
        match self {
            Self::Machine(machine::PomodoroError::InvalidTransition { .. }) => "invalidTransition",
            Self::Machine(machine::PomodoroError::StaleGeneration) => "staleGeneration",
            Self::Machine(machine::PomodoroError::InvalidSettings { .. }) => "invalidSettings",
            Self::LockPoisoned => "lockPoisoned",
        }
    }
}

impl Serialize for PomodoroCommandError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut payload = serializer.serialize_struct("PomodoroCommandError", 2)?;
        payload.serialize_field("code", self.code())?;
        payload.serialize_field("message", &self.to_string())?;
        payload.end()
    }
}

#[tauri::command]
pub(crate) fn pomodoro_get_state(
    runtime: State<'_, PomodoroRuntime>,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.snapshot()
}

#[tauri::command]
pub(crate) fn pomodoro_start(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
    generation: u64,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.apply(&app, PomodoroEvent::Start { generation })
}

#[tauri::command]
pub(crate) fn pomodoro_pause(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
    generation: u64,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.apply(&app, PomodoroEvent::Pause { generation })
}

#[tauri::command]
pub(crate) fn pomodoro_resume(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
    generation: u64,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.apply(&app, PomodoroEvent::Resume { generation })
}

#[tauri::command]
pub(crate) fn pomodoro_skip(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
    generation: u64,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.apply(&app, PomodoroEvent::Skip { generation })
}

#[tauri::command]
pub(crate) fn pomodoro_reset(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
    generation: u64,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.apply(&app, PomodoroEvent::Reset { generation })
}

#[tauri::command]
pub(crate) fn pomodoro_reset_cycle(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
    generation: u64,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.apply(&app, PomodoroEvent::ResetCycle { generation })
}

#[tauri::command]
pub(crate) fn pomodoro_update_settings(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
    settings: PomodoroSettings,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    runtime.apply(&app, PomodoroEvent::UpdateSettings(settings))
}

#[tauri::command]
pub(crate) async fn pomodoro_pick_custom_sound(
    app: AppHandle,
) -> Result<Option<sound::PickedCustomSound>, String> {
    let dialog_app = app.clone();
    let selected = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Select Pomodoro alert sound")
            .add_filter("Audio", sound::SUPPORTED_AUDIO_EXTENSIONS)
            .blocking_pick_file()
    })
    .await
    .map_err(|error| format!("File picker task failed: {error}"))?;

    let Some(file_path) = selected else {
        return Ok(None);
    };

    let path = match file_path {
        FilePath::Path(path) => path,
        FilePath::Url(_) => return Err(String::from("Only local audio files are supported.")),
    };

    let stored = sound::store_custom_sound(&app, &path)?;
    Ok(Some(stored))
}

#[tauri::command]
pub(crate) fn pomodoro_read_custom_sound(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    let bytes = sound::read_custom_sound(&app)?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub(crate) fn pomodoro_remove_custom_sound(
    app: AppHandle,
    runtime: State<'_, PomodoroRuntime>,
) -> Result<PomodoroSnapshot, PomodoroCommandError> {
    let _ = sound::remove_custom_sound(&app);
    let current = runtime.snapshot()?;
    let mut settings = current.settings;
    settings.custom_sound_name = None;
    settings.custom_sound_duration_ms = 0;
    settings.clip_start_ms = 0;
    settings.clip_duration_ms = CLIP_DEFAULT_DURATION_MS;
    if settings.sound_preset == AlertSoundPreset::Custom {
        settings.sound_preset = AlertSoundPreset::Chime;
    }
    runtime.apply(&app, PomodoroEvent::UpdateSettings(settings))
}

#[tauri::command]
pub(crate) fn pomodoro_dismiss_alert(app: AppHandle) {
    let _ = app.emit(ALERT_DISMISS_EVENT, ());
}
