use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const FOCUS_MIN_MINUTES: u32 = 1;
pub const FOCUS_MAX_MINUTES: u32 = 180;
pub const SHORT_BREAK_MIN_MINUTES: u32 = 1;
pub const SHORT_BREAK_MAX_MINUTES: u32 = 60;
pub const LONG_BREAK_MIN_MINUTES: u32 = 1;
pub const LONG_BREAK_MAX_MINUTES: u32 = 120;
pub const SESSIONS_MIN: u32 = 1;
pub const SESSIONS_MAX: u32 = 12;
pub const VOLUME_MAX: u8 = 100;
pub const CUSTOM_SOUND_MIN_DURATION_MS: u32 = 500;
pub const CUSTOM_SOUND_MAX_DURATION_MS: u32 = 300_000;
pub const CLIP_MIN_DURATION_MS: u32 = 2_000;
pub const CLIP_MAX_DURATION_MS: u32 = 15_000;
pub const CLIP_DEFAULT_DURATION_MS: u32 = 8_000;

const CLOCK_JUMP_THRESHOLD_MS: i64 = 2_000;
const MINUTE_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Focus,
    ShortBreak,
    LongBreak,
}

impl Phase {
    pub fn duration_ms(self, settings: &PomodoroSettings) -> i64 {
        let minutes = match self {
            Self::Focus => settings.focus_minutes,
            Self::ShortBreak => settings.short_break_minutes,
            Self::LongBreak => settings.long_break_minutes,
        };
        i64::from(minutes) * MINUTE_MS
    }

    pub fn next_after_skip(self) -> Self {
        match self {
            Self::Focus => Self::ShortBreak,
            Self::ShortBreak | Self::LongBreak => Self::Focus,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    #[default]
    Idle,
    Running,
    Paused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlertSoundPreset {
    #[default]
    Chime,
    Bell,
    Marimba,
    Pulse,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PomodoroSettings {
    pub focus_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    pub sessions_before_long_break: u32,
    pub sound_enabled: bool,
    pub volume: u8,
    pub sound_preset: AlertSoundPreset,
    pub custom_sound_name: Option<String>,
    pub custom_sound_duration_ms: u32,
    pub clip_start_ms: u32,
    pub clip_duration_ms: u32,
}

impl Default for PomodoroSettings {
    fn default() -> Self {
        Self {
            focus_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            sessions_before_long_break: 4,
            sound_enabled: true,
            volume: 70,
            sound_preset: AlertSoundPreset::Chime,
            custom_sound_name: None,
            custom_sound_duration_ms: 0,
            clip_start_ms: 0,
            clip_duration_ms: CLIP_DEFAULT_DURATION_MS,
        }
    }
}

impl PomodoroSettings {
    pub fn validate(&self) -> Result<(), PomodoroError> {
        validate_range(
            "focusMinutes",
            self.focus_minutes,
            FOCUS_MIN_MINUTES,
            FOCUS_MAX_MINUTES,
        )?;
        validate_range(
            "shortBreakMinutes",
            self.short_break_minutes,
            SHORT_BREAK_MIN_MINUTES,
            SHORT_BREAK_MAX_MINUTES,
        )?;
        validate_range(
            "longBreakMinutes",
            self.long_break_minutes,
            LONG_BREAK_MIN_MINUTES,
            LONG_BREAK_MAX_MINUTES,
        )?;
        validate_range(
            "sessionsBeforeLongBreak",
            self.sessions_before_long_break,
            SESSIONS_MIN,
            SESSIONS_MAX,
        )?;
        if self.volume > VOLUME_MAX {
            return Err(PomodoroError::InvalidSettings {
                field: "volume",
                reason: "must be between 0 and 100",
            });
        }
        if self.custom_sound_duration_ms > 0 {
            validate_range(
                "customSoundDurationMs",
                self.custom_sound_duration_ms,
                CUSTOM_SOUND_MIN_DURATION_MS,
                CUSTOM_SOUND_MAX_DURATION_MS,
            )?;
            let min_clip = CLIP_MIN_DURATION_MS.min(self.custom_sound_duration_ms);
            let max_clip = CLIP_MAX_DURATION_MS.min(self.custom_sound_duration_ms);
            validate_range("clipDurationMs", self.clip_duration_ms, min_clip, max_clip)?;
            if self.clip_start_ms.saturating_add(self.clip_duration_ms)
                > self.custom_sound_duration_ms
            {
                return Err(PomodoroError::InvalidSettings {
                    field: "clipStartMs",
                    reason: "exceeds the custom audio duration",
                });
            }
        } else if self.sound_preset == AlertSoundPreset::Custom {
            return Err(PomodoroError::InvalidSettings {
                field: "customSound",
                reason: "must select a valid custom audio file",
            });
        }
        Ok(())
    }
}

fn validate_range(
    field: &'static str,
    value: u32,
    min: u32,
    max: u32,
) -> Result<(), PomodoroError> {
    if value < min {
        return Err(PomodoroError::InvalidSettings {
            field,
            reason: "is below the minimum",
        });
    }
    if value > max {
        return Err(PomodoroError::InvalidSettings {
            field,
            reason: "is above the maximum",
        });
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroNotification {
    pub id: u64,
    pub message: String,
    pub phase: Phase,
    pub at_ms: i64,
}

#[derive(Clone, Debug)]
pub struct PomodoroState {
    pub phase: Phase,
    pub status: Status,
    pub generation: u64,
    pub revision: u64,
    pub phase_duration_ms: i64,
    pub remaining_ms: i64,
    pub ends_at_wall_ms: Option<i64>,
    pub ends_at_mono_ms: Option<u64>,
    pub completed_today: u32,
    pub focus_streak: u32,
    pub daily_key: String,
    pub settings: PomodoroSettings,
    pub last_notification: Option<PomodoroNotification>,
    pub next_notification_id: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroSnapshot {
    pub phase: Phase,
    pub status: Status,
    pub generation: u64,
    pub revision: u64,
    pub ends_at_ms: Option<i64>,
    pub remaining_ms: i64,
    pub phase_duration_ms: i64,
    pub completed_today: u32,
    pub focus_streak: u32,
    pub settings: PomodoroSettings,
    pub last_notification: Option<PomodoroNotification>,
    pub server_now_ms: i64,
}

#[derive(Clone, Debug)]
pub struct Now {
    pub wall_ms: i64,
    pub mono_ms: u64,
    pub daily_key: String,
}

#[derive(Clone, Debug)]
pub enum PomodoroEvent {
    Start { generation: u64 },
    Pause { generation: u64 },
    Resume { generation: u64 },
    Skip { generation: u64 },
    Reset { generation: u64 },
    ResetCycle { generation: u64 },
    UpdateSettings(PomodoroSettings),
    Tick { generation: u64 },
    Restore,
}

#[derive(Clone, Debug)]
pub enum PomodoroEffect {
    Persist,
    Notify(PomodoroNotification),
    Emit,
}

#[derive(Debug, Error)]
pub enum PomodoroError {
    #[error("Cannot {action} while the timer is {status:?}")]
    InvalidTransition {
        action: &'static str,
        status: Status,
    },
    #[error("The timer changed before this action completed")]
    StaleGeneration,
    #[error("Invalid {field}: {reason}")]
    InvalidSettings {
        field: &'static str,
        reason: &'static str,
    },
}

impl PomodoroState {
    pub fn initial(now: &Now, settings: PomodoroSettings) -> Self {
        let phase = Phase::Focus;
        let phase_duration_ms = phase.duration_ms(&settings);
        Self {
            phase,
            status: Status::Idle,
            generation: 1,
            revision: 1,
            phase_duration_ms,
            remaining_ms: phase_duration_ms,
            ends_at_wall_ms: None,
            ends_at_mono_ms: None,
            completed_today: 0,
            focus_streak: 0,
            daily_key: now.daily_key.clone(),
            settings,
            last_notification: None,
            next_notification_id: 1,
        }
    }

    pub fn remaining_ms(&self, now: &Now) -> i64 {
        let raw = match self.status {
            Status::Running => self
                .ends_at_mono_ms
                .map(|end| end.saturating_sub(now.mono_ms) as i64)
                .unwrap_or(self.remaining_ms),
            Status::Idle | Status::Paused => self.remaining_ms,
        };
        raw.clamp(0, self.phase_duration_ms.max(0))
    }

    pub fn snapshot(&self, now: &Now) -> PomodoroSnapshot {
        PomodoroSnapshot {
            phase: self.phase,
            status: self.status,
            generation: self.generation,
            revision: self.revision,
            ends_at_ms: match self.status {
                Status::Running => self.ends_at_wall_ms,
                Status::Idle | Status::Paused => None,
            },
            remaining_ms: self.remaining_ms(now),
            phase_duration_ms: self.phase_duration_ms,
            completed_today: self.completed_today,
            focus_streak: self.focus_streak,
            settings: self.settings.clone(),
            last_notification: self.last_notification.clone(),
            server_now_ms: now.wall_ms,
        }
    }

    fn set_running(&mut self, now: &Now, duration_ms: i64) {
        self.status = Status::Running;
        self.remaining_ms = duration_ms;
        self.ends_at_wall_ms = Some(now.wall_ms.saturating_add(duration_ms));
        self.ends_at_mono_ms = Some(now.mono_ms.saturating_add(duration_ms as u64));
    }

    fn clear_deadline(&mut self) {
        self.ends_at_wall_ms = None;
        self.ends_at_mono_ms = None;
    }

    fn arm(&mut self, phase: Phase, status: Status, now: &Now) {
        self.phase = phase;
        self.phase_duration_ms = phase.duration_ms(&self.settings);
        self.generation = self.generation.saturating_add(1);
        match status {
            Status::Running => self.set_running(now, self.phase_duration_ms),
            Status::Paused => {
                self.status = Status::Paused;
                self.remaining_ms = self.phase_duration_ms;
                self.clear_deadline();
            }
            Status::Idle => {
                self.status = Status::Idle;
                self.remaining_ms = self.phase_duration_ms;
                self.clear_deadline();
            }
        }
    }

    fn complete_phase(&mut self, now: &Now) -> PomodoroNotification {
        let completed_phase = self.phase;
        if completed_phase == Phase::Focus {
            self.completed_today = self.completed_today.saturating_add(1);
            self.focus_streak = self.focus_streak.saturating_add(1);
        }

        let (next_phase, message) = match completed_phase {
            Phase::Focus if self.focus_streak >= self.settings.sessions_before_long_break => {
                self.focus_streak = 0;
                (Phase::LongBreak, "Focus done, time for a long break")
            }
            Phase::Focus => (Phase::ShortBreak, "Focus done, time for a break"),
            Phase::ShortBreak | Phase::LongBreak => (Phase::Focus, "Break over, back to focus"),
        };

        self.arm(next_phase, Status::Running, now);

        let notification = PomodoroNotification {
            id: self.next_notification_id,
            message: String::from(message),
            phase: completed_phase,
            at_ms: now.wall_ms,
        };
        self.next_notification_id = self.next_notification_id.saturating_add(1);
        self.last_notification = Some(notification.clone());
        notification
    }
}

fn ensure_generation(state: &PomodoroState, generation: u64) -> Result<(), PomodoroError> {
    if state.generation != generation {
        return Err(PomodoroError::StaleGeneration);
    }
    Ok(())
}

fn invalid_transition(action: &'static str, state: &PomodoroState) -> PomodoroError {
    PomodoroError::InvalidTransition {
        action,
        status: state.status,
    }
}

pub fn apply(
    state: PomodoroState,
    event: PomodoroEvent,
    now: Now,
) -> Result<(PomodoroState, Vec<PomodoroEffect>), PomodoroError> {
    let mut next = state;
    let mut changed = false;
    let mut notification = None;

    if next.daily_key != now.daily_key {
        next.daily_key = now.daily_key.clone();
        next.completed_today = 0;
        changed = true;
    }

    match event {
        PomodoroEvent::Start { generation } => {
            ensure_generation(&next, generation)?;
            if next.status != Status::Idle {
                return Err(invalid_transition("start", &next));
            }
            let duration = next.phase_duration_ms.max(1);
            next.set_running(&now, duration);
            changed = true;
        }
        PomodoroEvent::Pause { generation } => {
            ensure_generation(&next, generation)?;
            if next.status != Status::Running {
                return Err(invalid_transition("pause", &next));
            }
            let remaining = next.remaining_ms(&now);
            if remaining <= 0 {
                notification = Some(next.complete_phase(&now));
            } else {
                next.status = Status::Paused;
                next.remaining_ms = remaining;
                next.clear_deadline();
            }
            changed = true;
        }
        PomodoroEvent::Resume { generation } => {
            ensure_generation(&next, generation)?;
            if next.status != Status::Paused {
                return Err(invalid_transition("resume", &next));
            }
            let duration = next.phase_duration_ms.max(1);
            let remaining = next.remaining_ms(&now).clamp(1, duration);
            next.set_running(&now, remaining);
            changed = true;
        }
        PomodoroEvent::Skip { generation } => {
            ensure_generation(&next, generation)?;
            let next_phase = next.phase.next_after_skip();
            let status = next.status;
            next.last_notification = None;
            next.arm(next_phase, status, &now);
            changed = true;
        }
        PomodoroEvent::Reset { generation } => {
            ensure_generation(&next, generation)?;
            let phase = next.phase;
            next.arm(phase, Status::Idle, &now);
            changed = true;
        }
        PomodoroEvent::ResetCycle { generation } => {
            ensure_generation(&next, generation)?;
            next.completed_today = 0;
            next.focus_streak = 0;
            next.daily_key = now.daily_key.clone();
            next.last_notification = None;
            next.arm(Phase::Focus, Status::Idle, &now);
            changed = true;
        }
        PomodoroEvent::UpdateSettings(settings) => {
            settings.validate()?;
            next.settings = settings;
            if next.status == Status::Idle {
                next.phase_duration_ms = next.phase.duration_ms(&next.settings);
                next.remaining_ms = next.phase_duration_ms;
            }
            changed = true;
        }
        PomodoroEvent::Tick { generation } => {
            ensure_generation(&next, generation)?;
            if next.status == Status::Running {
                let mono_remaining = next.remaining_ms(&now);
                let wall_deadline = next
                    .ends_at_wall_ms
                    .unwrap_or_else(|| now.wall_ms.saturating_add(mono_remaining));
                let wall_remaining = wall_deadline.saturating_sub(now.wall_ms);

                if mono_remaining <= 0
                    || (wall_remaining <= -CLOCK_JUMP_THRESHOLD_MS
                        && wall_remaining < mono_remaining - CLOCK_JUMP_THRESHOLD_MS)
                {
                    notification = Some(next.complete_phase(&now));
                    changed = true;
                } else if (wall_remaining - mono_remaining).abs() > CLOCK_JUMP_THRESHOLD_MS {
                    next.ends_at_wall_ms = Some(now.wall_ms.saturating_add(mono_remaining));
                    changed = true;
                }
            }
        }
        PomodoroEvent::Restore => {
            let duration = next.phase_duration_ms.max(1);
            match next.status {
                Status::Running => {
                    let wall_remaining = next
                        .ends_at_wall_ms
                        .map(|end| end.saturating_sub(now.wall_ms))
                        .unwrap_or(next.remaining_ms);
                    if wall_remaining <= 0 {
                        notification = Some(next.complete_phase(&now));
                    } else {
                        let remaining = wall_remaining.clamp(1, duration);
                        next.remaining_ms = remaining;
                        next.ends_at_wall_ms = Some(now.wall_ms.saturating_add(remaining));
                        next.ends_at_mono_ms = Some(now.mono_ms.saturating_add(remaining as u64));
                    }
                    changed = true;
                }
                Status::Paused => {
                    let remaining = next.remaining_ms.clamp(0, duration);
                    next.remaining_ms = if remaining == 0 { duration } else { remaining };
                    next.clear_deadline();
                    changed = true;
                }
                Status::Idle => {
                    next.remaining_ms = duration;
                    next.clear_deadline();
                    changed = true;
                }
            }
        }
    }

    let mut effects = Vec::new();
    if changed {
        next.revision = next.revision.saturating_add(1);
        effects.push(PomodoroEffect::Persist);
        if let Some(notification) = notification {
            effects.push(PomodoroEffect::Notify(notification));
        }
        effects.push(PomodoroEffect::Emit);
    }
    Ok((next, effects))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeClock {
        mono_ms: u64,
        wall_ms: i64,
        daily_key: String,
    }

    impl FakeClock {
        fn new() -> Self {
            Self {
                mono_ms: 1_000,
                wall_ms: 1_766_000_000_000,
                daily_key: String::from("2026-12-12"),
            }
        }

        fn now(&self) -> Now {
            Now {
                wall_ms: self.wall_ms,
                mono_ms: self.mono_ms,
                daily_key: self.daily_key.clone(),
            }
        }

        fn advance(&mut self, ms: i64) {
            self.mono_ms = self.mono_ms.saturating_add(ms as u64);
            self.wall_ms = self.wall_ms.saturating_add(ms);
        }
    }

    fn settings_with_sessions(count: u32) -> PomodoroSettings {
        PomodoroSettings {
            sessions_before_long_break: count,
            ..PomodoroSettings::default()
        }
    }

    fn started(clock: &FakeClock, settings: PomodoroSettings) -> PomodoroState {
        let state = PomodoroState::initial(&clock.now(), settings);
        let generation = state.generation;
        apply(state, PomodoroEvent::Start { generation }, clock.now())
            .map(|(next, _)| next)
            .expect("start should succeed")
    }

    fn tick(state: PomodoroState, clock: &FakeClock) -> (PomodoroState, Vec<PomodoroEffect>) {
        let generation = state.generation;
        apply(state, PomodoroEvent::Tick { generation }, clock.now()).expect("tick should succeed")
    }

    fn notifications(effects: &[PomodoroEffect]) -> Vec<&PomodoroNotification> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                PomodoroEffect::Notify(notification) => Some(notification),
                PomodoroEffect::Persist | PomodoroEffect::Emit => None,
            })
            .collect()
    }

    #[test]
    fn automatic_cycle_reaches_long_break_and_returns_to_focus() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, settings_with_sessions(2));

        clock.advance(25 * MINUTE_MS);
        let (next, effects) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::ShortBreak);
        assert_eq!(state.status, Status::Running);
        assert_eq!(state.completed_today, 1);
        assert_eq!(state.focus_streak, 1);
        assert_eq!(notifications(&effects).len(), 1);

        clock.advance(5 * MINUTE_MS);
        let (next, effects) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::Focus);
        assert_eq!(state.completed_today, 1);
        assert_eq!(notifications(&effects).len(), 1);

        clock.advance(25 * MINUTE_MS);
        let (next, effects) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::LongBreak);
        assert_eq!(state.status, Status::Running);
        assert_eq!(state.completed_today, 2);
        assert_eq!(state.focus_streak, 0);
        assert_eq!(notifications(&effects).len(), 1);

        clock.advance(15 * MINUTE_MS);
        let (next, effects) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::Focus);
        assert_eq!(state.completed_today, 2);
        assert_eq!(notifications(&effects).len(), 1);
    }

    #[test]
    fn long_break_happens_exactly_after_configured_sessions() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, settings_with_sessions(4));

        for completed in 1..=3 {
            clock.advance(25 * MINUTE_MS);
            let (next, _) = tick(state, &clock);
            state = next;
            assert_eq!(state.phase, Phase::ShortBreak);
            assert_eq!(state.completed_today, completed);

            clock.advance(5 * MINUTE_MS);
            let (next, _) = tick(state, &clock);
            state = next;
            assert_eq!(state.phase, Phase::Focus);
        }

        clock.advance(25 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::LongBreak);
        assert_eq!(state.completed_today, 4);
        assert_eq!(state.focus_streak, 0);
    }

    #[test]
    fn single_session_setting_goes_straight_to_long_break() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, settings_with_sessions(1));

        clock.advance(25 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::LongBreak);
        assert_eq!(state.completed_today, 1);
    }

    #[test]
    fn pause_freezes_remaining_and_resume_reanchors_deadline() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, PomodoroSettings::default());

        clock.advance(10_000);
        let generation = state.generation;
        let (paused, _) = apply(state, PomodoroEvent::Pause { generation }, clock.now())
            .expect("pause should succeed");
        state = paused;
        assert_eq!(state.status, Status::Paused);
        assert_eq!(state.ends_at_wall_ms, None);
        assert_eq!(state.remaining_ms, 25 * MINUTE_MS - 10_000);

        clock.advance(30_000);
        let (unchanged, effects) = tick(state.clone(), &clock);
        assert_eq!(unchanged.remaining_ms, state.remaining_ms);
        assert!(effects.is_empty());

        let generation = state.generation;
        let (running, _) = apply(state, PomodoroEvent::Resume { generation }, clock.now())
            .expect("resume should succeed");
        state = running;
        assert_eq!(state.status, Status::Running);
        assert_eq!(
            state.ends_at_wall_ms,
            Some(clock.wall_ms + 25 * MINUTE_MS - 10_000)
        );

        clock.advance(25 * MINUTE_MS - 10_001);
        let (next, effects) = tick(state, &clock);
        assert_eq!(next.status, Status::Running);
        assert!(effects.is_empty());

        clock.advance(1);
        let (next, effects) = tick(next, &clock);
        assert_eq!(next.phase, Phase::ShortBreak);
        assert_eq!(notifications(&effects).len(), 1);
    }

    #[test]
    fn invalid_transitions_are_rejected() {
        let clock = FakeClock::new();
        let state = PomodoroState::initial(&clock.now(), PomodoroSettings::default());
        let generation = state.generation;

        let pause = apply(
            state.clone(),
            PomodoroEvent::Pause { generation },
            clock.now(),
        );
        assert!(matches!(
            pause,
            Err(PomodoroError::InvalidTransition {
                action: "pause",
                status: Status::Idle
            })
        ));

        let resume = apply(state, PomodoroEvent::Resume { generation }, clock.now());
        assert!(matches!(
            resume,
            Err(PomodoroError::InvalidTransition {
                action: "resume",
                status: Status::Idle
            })
        ));
    }

    #[test]
    fn skip_preserves_status_and_does_not_count_focus() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, PomodoroSettings::default());

        clock.advance(5_000);
        let generation = state.generation;
        let (skipped, _) = apply(state, PomodoroEvent::Skip { generation }, clock.now())
            .expect("skip should succeed");
        state = skipped;
        assert_eq!(state.phase, Phase::ShortBreak);
        assert_eq!(state.status, Status::Running);
        assert_eq!(state.completed_today, 0);
        assert_eq!(state.focus_streak, 0);
        assert_eq!(state.remaining_ms, 5 * MINUTE_MS);

        let generation = state.generation;
        let (paused, _) = apply(state, PomodoroEvent::Pause { generation }, clock.now())
            .expect("pause should succeed");
        let generation = paused.generation;
        let (skipped, _) = apply(paused, PomodoroEvent::Skip { generation }, clock.now())
            .expect("skip should succeed");
        state = skipped;
        assert_eq!(state.phase, Phase::Focus);
        assert_eq!(state.status, Status::Paused);
        assert_eq!(state.remaining_ms, 25 * MINUTE_MS);

        let generation = state.generation;
        let (reset, _) = apply(state, PomodoroEvent::Reset { generation }, clock.now())
            .expect("reset should succeed");
        let generation = reset.generation;
        let (idle_skip, _) = apply(reset, PomodoroEvent::Skip { generation }, clock.now())
            .expect("skip should succeed");
        assert_eq!(idle_skip.phase, Phase::ShortBreak);
        assert_eq!(idle_skip.status, Status::Idle);
    }

    #[test]
    fn skip_from_long_break_returns_to_focus_without_counting() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, settings_with_sessions(1));

        clock.advance(25 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::LongBreak);
        assert_eq!(state.completed_today, 1);
        assert_eq!(state.focus_streak, 0);
        assert!(state.last_notification.is_some());

        clock.advance(60_000);
        let generation = state.generation;
        let (skipped, effects) = apply(state, PomodoroEvent::Skip { generation }, clock.now())
            .expect("skip should succeed");
        assert_eq!(skipped.phase, Phase::Focus);
        assert_eq!(skipped.status, Status::Running);
        assert_eq!(skipped.completed_today, 1);
        assert_eq!(skipped.focus_streak, 0);
        assert_eq!(skipped.remaining_ms, 25 * MINUTE_MS);
        assert!(skipped.last_notification.is_none());
        assert!(notifications(&effects).is_empty());
    }

    #[test]
    fn reset_keeps_counters_and_reset_cycle_clears_them() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, settings_with_sessions(4));

        clock.advance(25 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;
        assert_eq!(state.completed_today, 1);
        assert_eq!(state.focus_streak, 1);

        clock.advance(5 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::Focus);
        assert!(state.last_notification.is_some());

        let generation = state.generation;
        let (reset, effects) = apply(state, PomodoroEvent::Reset { generation }, clock.now())
            .expect("reset should succeed");
        assert_eq!(reset.phase, Phase::Focus);
        assert_eq!(reset.status, Status::Idle);
        assert_eq!(reset.remaining_ms, 25 * MINUTE_MS);
        assert_eq!(reset.completed_today, 1);
        assert_eq!(reset.focus_streak, 1);
        assert!(reset.last_notification.is_some());
        assert!(notifications(&effects).is_empty());

        let generation = reset.generation;
        let (cycle, _) = apply(reset, PomodoroEvent::ResetCycle { generation }, clock.now())
            .expect("reset cycle should succeed");
        assert_eq!(cycle.phase, Phase::Focus);
        assert_eq!(cycle.status, Status::Idle);
        assert_eq!(cycle.remaining_ms, 25 * MINUTE_MS);
        assert_eq!(cycle.completed_today, 0);
        assert_eq!(cycle.focus_streak, 0);
        assert!(cycle.last_notification.is_none());
    }

    #[test]
    fn settings_change_does_not_affect_current_phase() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, PomodoroSettings::default());

        clock.advance(60_000);
        let changed_settings = PomodoroSettings {
            focus_minutes: 5,
            short_break_minutes: 2,
            ..PomodoroSettings::default()
        };
        let (updated, _) = apply(
            state,
            PomodoroEvent::UpdateSettings(changed_settings.clone()),
            clock.now(),
        )
        .expect("settings update should succeed");
        state = updated;
        assert_eq!(state.phase_duration_ms, 25 * MINUTE_MS);
        assert_eq!(state.remaining_ms(&clock.now()), 24 * MINUTE_MS);
        assert_eq!(state.settings, changed_settings);

        clock.advance(24 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        assert_eq!(next.phase, Phase::ShortBreak);
        assert_eq!(next.phase_duration_ms, 2 * MINUTE_MS);
    }

    #[test]
    fn settings_change_applies_immediately_when_idle() {
        let clock = FakeClock::new();
        let state = PomodoroState::initial(&clock.now(), PomodoroSettings::default());

        let changed_settings = PomodoroSettings {
            focus_minutes: 40,
            ..PomodoroSettings::default()
        };
        let (updated, _) = apply(
            state,
            PomodoroEvent::UpdateSettings(changed_settings),
            clock.now(),
        )
        .expect("settings update should succeed");

        assert_eq!(updated.status, Status::Idle);
        assert_eq!(updated.phase_duration_ms, 40 * MINUTE_MS);
        assert_eq!(updated.remaining_ms, 40 * MINUTE_MS);
    }

    #[test]
    fn invalid_settings_are_rejected() {
        let clock = FakeClock::new();
        let state = PomodoroState::initial(&clock.now(), PomodoroSettings::default());

        let invalid = PomodoroSettings {
            focus_minutes: 0,
            ..PomodoroSettings::default()
        };
        let result = apply(
            state.clone(),
            PomodoroEvent::UpdateSettings(invalid),
            clock.now(),
        );
        assert!(matches!(
            result,
            Err(PomodoroError::InvalidSettings {
                field: "focusMinutes",
                ..
            })
        ));

        let invalid_volume = PomodoroSettings {
            volume: 101,
            ..PomodoroSettings::default()
        };
        let result = apply(
            state,
            PomodoroEvent::UpdateSettings(invalid_volume),
            clock.now(),
        );
        assert!(matches!(
            result,
            Err(PomodoroError::InvalidSettings {
                field: "volume",
                ..
            })
        ));
    }

    #[test]
    fn settings_bounds_are_enforced() {
        let minimums = PomodoroSettings {
            focus_minutes: FOCUS_MIN_MINUTES,
            short_break_minutes: SHORT_BREAK_MIN_MINUTES,
            long_break_minutes: LONG_BREAK_MIN_MINUTES,
            sessions_before_long_break: SESSIONS_MIN,
            sound_enabled: false,
            volume: 0,
            ..PomodoroSettings::default()
        };
        let maximums = PomodoroSettings {
            focus_minutes: FOCUS_MAX_MINUTES,
            short_break_minutes: SHORT_BREAK_MAX_MINUTES,
            long_break_minutes: LONG_BREAK_MAX_MINUTES,
            sessions_before_long_break: SESSIONS_MAX,
            sound_enabled: true,
            volume: VOLUME_MAX,
            ..PomodoroSettings::default()
        };
        assert!(minimums.validate().is_ok());
        assert!(maximums.validate().is_ok());

        let valid_custom = PomodoroSettings {
            sound_preset: AlertSoundPreset::Custom,
            custom_sound_name: Some(String::from("song.mp3")),
            custom_sound_duration_ms: 180_000,
            clip_start_ms: 45_000,
            clip_duration_ms: 10_000,
            ..PomodoroSettings::default()
        };
        assert!(valid_custom.validate().is_ok());

        let invalid_custom_missing = PomodoroSettings {
            sound_preset: AlertSoundPreset::Custom,
            custom_sound_duration_ms: 0,
            ..PomodoroSettings::default()
        };
        assert!(invalid_custom_missing.validate().is_err());

        let invalid_custom_too_long = PomodoroSettings {
            sound_preset: AlertSoundPreset::Custom,
            custom_sound_duration_ms: CUSTOM_SOUND_MAX_DURATION_MS + 1,
            clip_start_ms: 0,
            clip_duration_ms: CLIP_DEFAULT_DURATION_MS,
            ..PomodoroSettings::default()
        };
        assert!(invalid_custom_too_long.validate().is_err());

        let invalid_clip_overflow = PomodoroSettings {
            sound_preset: AlertSoundPreset::Custom,
            custom_sound_duration_ms: 10_000,
            clip_start_ms: 6_000,
            clip_duration_ms: 6_000,
            ..PomodoroSettings::default()
        };
        assert!(invalid_clip_overflow.validate().is_err());

        let cases = [
            (
                PomodoroSettings {
                    focus_minutes: FOCUS_MIN_MINUTES - 1,
                    ..PomodoroSettings::default()
                },
                "focusMinutes",
            ),
            (
                PomodoroSettings {
                    focus_minutes: FOCUS_MAX_MINUTES + 1,
                    ..PomodoroSettings::default()
                },
                "focusMinutes",
            ),
            (
                PomodoroSettings {
                    short_break_minutes: SHORT_BREAK_MIN_MINUTES - 1,
                    ..PomodoroSettings::default()
                },
                "shortBreakMinutes",
            ),
            (
                PomodoroSettings {
                    short_break_minutes: SHORT_BREAK_MAX_MINUTES + 1,
                    ..PomodoroSettings::default()
                },
                "shortBreakMinutes",
            ),
            (
                PomodoroSettings {
                    long_break_minutes: LONG_BREAK_MIN_MINUTES - 1,
                    ..PomodoroSettings::default()
                },
                "longBreakMinutes",
            ),
            (
                PomodoroSettings {
                    long_break_minutes: LONG_BREAK_MAX_MINUTES + 1,
                    ..PomodoroSettings::default()
                },
                "longBreakMinutes",
            ),
            (
                PomodoroSettings {
                    sessions_before_long_break: SESSIONS_MIN - 1,
                    ..PomodoroSettings::default()
                },
                "sessionsBeforeLongBreak",
            ),
            (
                PomodoroSettings {
                    sessions_before_long_break: SESSIONS_MAX + 1,
                    ..PomodoroSettings::default()
                },
                "sessionsBeforeLongBreak",
            ),
            (
                PomodoroSettings {
                    volume: VOLUME_MAX + 1,
                    ..PomodoroSettings::default()
                },
                "volume",
            ),
        ];

        for (settings, expected_field) in cases {
            match settings.validate() {
                Err(PomodoroError::InvalidSettings { field, .. }) => {
                    assert_eq!(field, expected_field);
                }
                other => panic!("expected invalid settings for {expected_field}, got {other:?}"),
            }
        }
    }

    #[test]
    fn stale_generation_cannot_double_complete_or_skip_new_phase() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, PomodoroSettings::default());
        let stale_generation = state.generation;

        clock.advance(25 * MINUTE_MS);
        let (next, first_effects) = tick(state, &clock);
        state = next;
        assert_eq!(state.phase, Phase::ShortBreak);
        assert_eq!(notifications(&first_effects).len(), 1);

        let stale_tick = apply(
            state.clone(),
            PomodoroEvent::Tick {
                generation: stale_generation,
            },
            clock.now(),
        );
        assert!(matches!(stale_tick, Err(PomodoroError::StaleGeneration)));

        let stale_skip = apply(
            state.clone(),
            PomodoroEvent::Skip {
                generation: stale_generation,
            },
            clock.now(),
        );
        assert!(matches!(stale_skip, Err(PomodoroError::StaleGeneration)));

        let (again, second_effects) = tick(state, &clock);
        assert_eq!(again.phase, Phase::ShortBreak);
        assert!(second_effects.is_empty());
    }

    #[test]
    fn restore_after_deadline_completes_once_and_starts_fresh() {
        let mut clock = FakeClock::new();
        let state = started(&clock, PomodoroSettings::default());

        clock.advance(10 * 60 * MINUTE_MS);
        let (restored, effects) =
            apply(state, PomodoroEvent::Restore, clock.now()).expect("restore should succeed");

        assert_eq!(restored.phase, Phase::ShortBreak);
        assert_eq!(restored.status, Status::Running);
        assert_eq!(restored.completed_today, 1);
        assert_eq!(restored.phase_duration_ms, 5 * MINUTE_MS);
        assert_eq!(restored.remaining_ms, 5 * MINUTE_MS);
        assert_eq!(notifications(&effects).len(), 1);
        assert_eq!(restored.generation, 2);

        let (second, second_effects) = apply(restored, PomodoroEvent::Restore, clock.now())
            .expect("second restore should succeed");
        assert_eq!(second.phase, Phase::ShortBreak);
        assert_eq!(second.completed_today, 1);
        assert!(notifications(&second_effects).is_empty());
    }

    #[test]
    fn restore_with_deadline_beyond_phase_duration_clamps() {
        let clock = FakeClock::new();
        let mut state = PomodoroState::initial(&clock.now(), PomodoroSettings::default());
        state.status = Status::Running;
        state.ends_at_wall_ms = Some(clock.wall_ms + 10 * 60 * MINUTE_MS);
        state.ends_at_mono_ms = Some(clock.mono_ms + 25 * MINUTE_MS as u64);

        let (restored, effects) =
            apply(state, PomodoroEvent::Restore, clock.now()).expect("restore should succeed");
        assert_eq!(restored.status, Status::Running);
        assert_eq!(restored.remaining_ms, 25 * MINUTE_MS);
        assert_eq!(
            restored.ends_at_wall_ms,
            Some(clock.wall_ms + 25 * MINUTE_MS)
        );
        assert!(notifications(&effects).is_empty());
    }

    #[test]
    fn forward_wall_clock_jump_past_deadline_completes_once() {
        let mut clock = FakeClock::new();
        let state = started(&clock, PomodoroSettings::default());
        clock.mono_ms += 1_000;
        clock.wall_ms += 30 * MINUTE_MS;

        let (next, effects) = tick(state, &clock);
        assert_eq!(next.phase, Phase::ShortBreak);
        assert_eq!(next.completed_today, 1);
        assert_eq!(notifications(&effects).len(), 1);

        let (again, second_effects) = tick(next, &clock);
        assert_eq!(again.phase, Phase::ShortBreak);
        assert!(second_effects.is_empty());
    }

    #[test]
    fn backward_wall_clock_jump_repairs_deadline_without_completing() {
        let mut clock = FakeClock::new();
        let state = started(&clock, PomodoroSettings::default());
        clock.advance(10_000);
        clock.wall_ms -= 10 * MINUTE_MS;

        let (next, effects) = tick(state, &clock);
        assert_eq!(next.phase, Phase::Focus);
        assert_eq!(next.status, Status::Running);
        assert_eq!(next.remaining_ms(&clock.now()), 25 * MINUTE_MS - 10_000);
        assert_eq!(
            next.ends_at_wall_ms,
            Some(clock.wall_ms + 25 * MINUTE_MS - 10_000)
        );
        assert!(notifications(&effects).is_empty());
    }

    #[test]
    fn daily_counter_rolls_over_without_resetting_focus_streak() {
        let mut clock = FakeClock::new();
        let mut state = started(&clock, settings_with_sessions(4));

        clock.advance(25 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;
        clock.advance(5 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;

        clock.advance(25 * MINUTE_MS);
        let (next, _) = tick(state, &clock);
        state = next;
        assert_eq!(state.completed_today, 2);
        assert_eq!(state.focus_streak, 2);

        clock.daily_key = String::from("2026-12-13");
        let (rolled, effects) = tick(state, &clock);
        assert_eq!(rolled.completed_today, 0);
        assert_eq!(rolled.daily_key, "2026-12-13");
        assert_eq!(rolled.focus_streak, 2);
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, PomodoroEffect::Persist))
        );
    }
}
