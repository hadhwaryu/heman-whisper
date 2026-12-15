use crate::actions::ACTION_MAP;
use crate::managers::audio::AudioRecordingManager;
use crate::settings::ShortcutActivation;
use log::{debug, error, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

const DEBOUNCE: Duration = Duration::from_millis(30);
const RELEASE_GRACE: Duration = Duration::from_millis(50);

/// Recording phase events for windows that follow along (onboarding's Try it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum RecordingPhase {
    /// Recording began.
    Started,
    /// The key came up before the hold threshold (or the binding toggles):
    /// recording stays on until the next press.
    Locked,
    /// Recording ended; transcription follows.
    Stopped,
    /// The session was cancelled.
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct RecordingStateEvent {
    pub session: u64,
    pub phase: RecordingPhase,
}

fn emit_recording_phase(app: &AppHandle, phase: RecordingPhase) {
    if let Err(e) = (RecordingStateEvent {
        session: crate::actions::recording_session(),
        phase,
    })
    .emit(app)
    {
        warn!("Failed to emit recording state {phase:?}: {e}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PttAction {
    Passthrough,
    DeferRelease,
    CancelRelease,
}

/// A key-up deferred by `RELEASE_GRACE` so a synthesized X11 auto-repeat
/// press can cancel it (#1539). When the grace elapses the hold is resolved
/// by [`CoordinatorState::finish_hold`] (recording) or
/// [`CoordinatorState::finish_pending_hold`] (press remembered while busy).
struct PendingRelease {
    binding_id: String,
    hotkey_string: String,
    deadline: Instant,
    /// When the key actually went up. The hold duration is measured to this
    /// instant, not to the grace expiry.
    released_at: Instant,
    /// Holds at least this long stop recording; shorter ones lock it on.
    /// Push-to-talk passes zero so every release stops.
    hold_threshold: Duration,
}

/// A press that arrived while the pipeline was still busy processing the
/// previous transcription. Toggle-style triggers (SIGUSR2, CLI flags, some
/// pedal setups) flip state on every edge, so dropping a busy press desyncs
/// the parity: the next edge starts a recording nobody will ever stop.
struct PendingPress {
    binding_id: String,
    hotkey_string: String,
    /// The real key-down time, so a hold that straddles the drain is still
    /// measured from when the user pressed, not from when recording began.
    pressed_at: Instant,
    owner: Instant,
    /// The recording will start locked on when the pipeline drains: set from
    /// the start for toggle, and for hold-or-toggle once the key came back up
    /// within the threshold (a tap). An unlocked pending press is a key we
    /// believe is still held.
    locked: bool,
}

impl PendingPress {
    fn remembered(&self) -> Remembered {
        if self.locked {
            Remembered::Locked
        } else {
            Remembered::Held
        }
    }
}

/// What kind of press is already waiting for the pipeline to drain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Remembered {
    /// The key is still down as far as we know.
    Held,
    /// A toggle press or a classified tap: it will start a locked session.
    Locked,
}

/// Bookkeeping for the key press that started the current recording.
struct Hold {
    #[cfg(target_os = "macos")]
    modifier_shortcut: bool,
    upgraded: bool,
    pressed_at: Instant,
    owner: Instant,
    /// Recording outlives the key: the next press stops it, releases are
    /// ignored. Always set for toggle; set for hold-or-toggle once a release
    /// has been classified as a tap.
    locked: bool,
}

/// What to do with an input that arrives while the pipeline is busy
/// (`Stage::Processing`). `remembered` is the press for the same binding
/// already waiting for the pipeline to drain, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BusyAction {
    /// Ignore the input entirely.
    Ignore,
    /// Remember the press; start recording when the pipeline finishes.
    Remember,
    /// This press cancels a previously remembered press: two presses during
    /// one busy window net to no-op, exactly as a press stops a locked
    /// session once recording.
    Forget,
}

fn classify_busy_input(
    is_pressed: bool,
    mode: ShortcutActivation,
    remembered: Option<Remembered>,
) -> BusyAction {
    use ShortcutActivation::*;
    match (mode, is_pressed, remembered) {
        // Toggle: presses alternate remember/forget to preserve parity.
        (Toggle, true, Some(_)) => BusyAction::Forget,
        (Toggle, true, None) => BusyAction::Remember,
        // Toggle mode ignores releases.
        (Toggle, false, _) => BusyAction::Ignore,
        // Hold modes: a press while busy means the user is holding the key —
        // start as soon as the pipeline drains. A press on a queued tap stops
        // it (parity); a press while the key is already down is a repeat.
        (PushToTalk | HoldOrToggle, true, None) => BusyAction::Remember,
        (PushToTalk | HoldOrToggle, true, Some(Remembered::Locked)) => BusyAction::Forget,
        (PushToTalk | HoldOrToggle, true, Some(Remembered::Held)) => BusyAction::Ignore,
        // Releases of a held pending press are deferred by the grace window
        // before reaching here and resolved by `finish_pending_hold`; any
        // other release (no press remembered, or already locked) is noise.
        (PushToTalk | HoldOrToggle, false, _) => BusyAction::Ignore,
    }
}

/// Pipeline lifecycle.
#[derive(Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Recording(String), // binding_id
    Processing,
}

/// A keyboard/signal edge for a transcribe binding.
struct InputEvent {
    binding_id: String,
    hotkey_string: String,
    is_pressed: bool,
    mode: ShortcutActivation,
    /// Hold-or-toggle: minimum press duration that counts as a hold.
    hold_threshold: Duration,
    /// External triggers (SIGUSR2, CLI flags) rather than physical keys.
    /// They fire on every edge by design and must never be debounced —
    /// dropping one desyncs toggle parity and wedges recording on.
    external: bool,
    /// When the sender observed the edge, not when the coordinator thread
    /// dequeues it. The coordinator executes `Effect::Start` inline, and the
    /// first activation after startup spends hundreds of milliseconds
    /// initializing the microphone; a release queued behind that block must
    /// still be measured from the real key-up, or a short tap classifies as
    /// a hold and the just-started recording stops with zero samples
    /// (#2089). The loop passes this as the `now` of `on_input`.
    received_at: Instant,
}

#[cfg(target_os = "macos")]
fn is_mode_modifier(shortcut: &str) -> bool {
    shortcut.parse::<handy_keys::Hotkey>().is_ok_and(|key| {
        key.key.is_none() && !key.modifiers.intersects(handy_keys::Modifiers::SHIFT)
    })
}

impl InputEvent {
    /// The hold duration at or above which a release stops recording.
    fn effective_hold_threshold(&self) -> Duration {
        match self.mode {
            ShortcutActivation::HoldOrToggle => self.hold_threshold,
            // Every release stops; toggle never defers releases at all.
            ShortcutActivation::PushToTalk | ShortcutActivation::Toggle => Duration::ZERO,
        }
    }
}

/// A side effect decided by [`CoordinatorState`]; the coordinator thread is
/// the only executor. Keeping decisions pure lets tests drive the exact
/// production transitions without a Tauri `AppHandle` or real timers.
#[derive(Debug, PartialEq, Eq)]
enum Effect {
    #[cfg(target_os = "macos")]
    Switch {
        previous: String,
        next: String,
        previous_upgrade: bool,
    },
    Start {
        binding_id: String,
        hotkey_string: String,
    },
    Stop {
        upgraded: bool,
        binding_id: String,
        hotkey_string: String,
    },
}

/// Commands processed sequentially by the coordinator thread.
enum Command {
    #[cfg(target_os = "macos")]
    FinishEnter(Instant),
    LimitReached(u64),
    #[cfg(target_os = "macos")]
    Provisional(Option<Instant>, Option<Instant>),
    #[cfg(target_os = "macos")]
    HeldMode(Instant, InputEvent),
    CancelChord(Instant),
    Upgrade,
    Input(InputEvent),
    Cancel {
        recording_was_active: bool,
    },
    #[cfg(target_os = "macos")]
    QueueTimeout(Instant),
    ProcessingFinished,
}

/// Decide whether a key-up should be deferred (so auto-repeat can cancel it)
/// or a key-down cancels a deferred release. `hold_to_talk` is whether a
/// release currently ends the session: true for push-to-talk and for an
/// unlocked hold-or-toggle session, false for toggle and a locked session.
/// `held_binding` is the binding whose key we believe is down — the one
/// recording, or the one remembered while the pipeline is busy.
fn classify_ptt_event(
    pending_release_binding: Option<&str>,
    is_pressed: bool,
    hold_to_talk: bool,
    binding_id: &str,
    held_binding: Option<&str>,
) -> PttAction {
    if !hold_to_talk {
        return PttAction::Passthrough;
    }

    if is_pressed {
        if pending_release_binding == Some(binding_id) {
            PttAction::CancelRelease
        } else {
            PttAction::Passthrough
        }
    } else if held_binding == Some(binding_id) && pending_release_binding.is_none() {
        PttAction::DeferRelease
    } else {
        PttAction::Passthrough
    }
}

/// Pure lifecycle state machine: owns every transition decision (release
/// grace, hold-vs-tap classification, debounce, busy-pipeline
/// remember/forget, cancel, drain). Produces [`Effect`]s instead of touching
/// the app, so unit tests exercise the real production logic.
///
/// All three activation modes run through one machine. A recording starts on
/// key-down in every mode; what differs is how it ends:
///
/// * push-to-talk — every release stops (hold threshold of zero)
/// * toggle — releases are ignored, the next press stops (locked from the start)
/// * hold-or-toggle — a release after a long hold stops; a release after a
///   short tap locks the session, and the next press stops
struct CoordinatorState {
    promoting_queue: bool,
    stage: Stage,
    hold: Option<Hold>,
    last_press: Option<Instant>,
    pending_release: Option<PendingRelease>,
    pending_press: Option<PendingPress>,
}

impl CoordinatorState {
    fn new() -> Self {
        Self {
            promoting_queue: false,
            stage: Stage::Idle,
            hold: None,
            last_press: None,
            pending_release: None,
            pending_press: None,
        }
    }

    /// Deadline of the deferred release, if any — drives `recv_timeout`.
    fn grace_deadline(&self) -> Option<Instant> {
        self.pending_release.as_ref().map(|p| p.deadline)
    }

    /// Whether the current session (recording, or remembered for the drain)
    /// outlives the key, so releases are ignored and the next press ends it.
    fn is_locked(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| h.locked)
            || self.pending_press.as_ref().is_some_and(|p| p.locked)
    }

    /// A recording is running and outlives its key (a tap, or toggle mode).
    fn is_recording_locked(&self) -> bool {
        matches!(self.stage, Stage::Recording(_)) && self.hold.as_ref().is_some_and(|h| h.locked)
    }

    #[cfg(target_os = "macos")]
    fn enter_owner(&self) -> Option<Instant> {
        let hold = self.hold.as_ref()?;
        (hold.modifier_shortcut
            && self.is_recording_locked()
            && matches!(&self.stage, Stage::Recording(id)
                if matches!(id.as_str(), "transcribe" | "transcribe_with_post_process")))
        .then_some(hold.owner)
    }

    #[cfg(target_os = "macos")]
    fn finish_enter(&mut self, owner: Instant) -> Option<Effect> {
        // A queued Enter must never start a take or finish a later one.
        if self.enter_owner() != Some(owner) {
            return None;
        }
        let Stage::Recording(id) = &self.stage else {
            return None;
        };
        Some(self.begin_processing(id.clone(), "Return".into()))
    }

    // Re-pressing during grace changes chord ownership, but the queued
    // buffer is still identified by the first physical press.
    fn capture_start(&self) -> Option<Instant> {
        self.hold.as_ref().map(|hold| {
            if self.promoting_queue {
                hold.pressed_at
            } else {
                hold.owner
            }
        })
    }

    fn on_input(&mut self, input: InputEvent, now: Instant) -> Option<Effect> {
        self.route_input(input, now, false)
    }

    #[cfg(target_os = "macos")]
    fn held_mode(&mut self, owner: Instant, mut input: InputEvent) -> Option<Effect> {
        // An overlap is part of one physical hold. Never let a stale switch
        // start a new recording or stop a locked one after cancellation.
        let active = match (&self.stage, &self.hold, &self.pending_press) {
            (Stage::Recording(id), Some(h), _) if !h.locked && h.owner == owner => id,
            (Stage::Processing, _, Some(p)) if !p.locked && p.owner == owner => &p.binding_id,
            _ => return None,
        };
        if self.pending_release.is_some() {
            return None;
        }
        if !input.is_pressed {
            // A rejected mode change must still release the actual recording.
            input.binding_id.clone_from(active);
        }
        let now = input.received_at;
        self.route_input(input, now, true)
    }

    fn route_input(&mut self, mut input: InputEvent, now: Instant, paired: bool) -> Option<Effect> {
        // A confirmed physical modifier tap can change cleanup on a locked take. External
        // controls and Shift aliases retain their original stop semantics.
        #[cfg(target_os = "macos")]
        if input.is_pressed && !input.external && is_mode_modifier(&input.hotkey_string) {
            // A different modifier confirms the first key really came up.
            // Resolve only a short tap here. Physical holds keep their release.
            let first = self
                .hold
                .as_ref()
                .map(|h| h.pressed_at)
                .or_else(|| self.pending_press.as_ref().map(|p| p.pressed_at));
            if let (Some(release), Some(first)) = (&self.pending_release, first) {
                if release.binding_id != input.binding_id
                    && release.released_at.saturating_duration_since(first) < release.hold_threshold
                {
                    self.on_grace_expired();
                }
            }
            if let Some(pending) = &mut self.pending_press {
                if (pending.locked || paired)
                    && is_mode_modifier(&pending.hotkey_string)
                    && matches!(
                        (pending.binding_id.as_str(), input.binding_id.as_str()),
                        ("transcribe", "transcribe_with_post_process")
                            | ("transcribe_with_post_process", "transcribe")
                    )
                {
                    // One draft uses the final mode but owns the original audio.
                    pending.binding_id = input.binding_id;
                    pending.hotkey_string = input.hotkey_string;
                    self.last_press = Some(now);
                    return None;
                }
            }
            if self.is_recording_locked() || paired {
                if let Stage::Recording(active) = &self.stage {
                    if matches!(
                        (active.as_str(), input.binding_id.as_str()),
                        ("transcribe", "transcribe_with_post_process")
                            | ("transcribe_with_post_process", "transcribe")
                    ) {
                        let previous = active.clone();
                        let next = input.binding_id;
                        self.stage = Stage::Recording(next.clone());
                        self.last_press = Some(now);
                        let previous_upgrade = self
                            .hold
                            .as_mut()
                            .is_some_and(|hold| std::mem::take(&mut hold.upgraded));
                        return Some(Effect::Switch {
                            previous,
                            next,
                            previous_upgrade,
                        });
                    }
                }
            }
        }
        if paired && input.is_pressed {
            return None;
        }
        // Only a locked take or an explicit external stop can use another
        // shortcut to stop. A physical hold must keep its own release, even
        // if the other shortcut is pressed during RELEASE_GRACE.
        if input.is_pressed && (self.is_recording_locked() || input.external) {
            if let Stage::Recording(active) = &self.stage {
                if matches!(
                    (active.as_str(), input.binding_id.as_str()),
                    ("transcribe_with_post_process", "transcribe")
                        | ("transcribe", "transcribe_raw_external")
                        | ("transcribe_raw_external", "transcribe")
                ) {
                    input.binding_id.clone_from(active);
                }
            }
        }
        let pending_release_binding = self
            .pending_release
            .as_ref()
            .map(|pending| pending.binding_id.as_str());
        let held_binding = match &self.stage {
            Stage::Recording(id) => Some(id.as_str()),
            Stage::Processing => self.pending_press.as_ref().map(|p| p.binding_id.as_str()),
            Stage::Idle => None,
        };
        let hold_to_talk = input.mode != ShortcutActivation::Toggle && !self.is_locked();

        match classify_ptt_event(
            pending_release_binding,
            input.is_pressed,
            hold_to_talk,
            &input.binding_id,
            held_binding,
        ) {
            PttAction::CancelRelease => {
                // A rapid re-press inherits the hold duration, but only this
                // physical press can now cancel it if Secure Input hides key-up.
                if let Some(hold) = &mut self.hold {
                    hold.owner = now;
                } else if let Some(pending) = &mut self.pending_press {
                    pending.owner = now;
                }
                self.pending_release = None;
                return None;
            }
            PttAction::DeferRelease => {
                self.pending_release = Some(PendingRelease {
                    hold_threshold: input.effective_hold_threshold(),
                    binding_id: input.binding_id,
                    hotkey_string: input.hotkey_string,
                    deadline: now + RELEASE_GRACE,
                    released_at: now,
                });
                return None;
            }
            PttAction::Passthrough => {}
        }

        // Debounce rapid-fire press events (key repeat / double-tap).
        // Releases in the hold modes are deferred above to absorb X11 auto-repeat.
        // External triggers are exempt: each one is a deliberate edge from the
        // user's own integration, and dropping it desyncs toggle parity.
        if input.is_pressed && !input.external {
            if self
                .last_press
                .is_some_and(|t| now.duration_since(t) < DEBOUNCE)
            {
                debug!("Debounced press for '{}'", input.binding_id);
                return None;
            }
            self.last_press = Some(now);
        }

        // A busy pipeline can't accept lifecycle changes now: classify the
        // input against any already-remembered press instead of dropping it
        // silently.
        if let Stage::Processing = self.stage {
            // Only one press can be remembered. Once a binding has claimed it,
            // inputs for a different binding are ignored — the same rule as a
            // different binding pressed while recording — rather than silently
            // replacing the remembered press and breaking its parity.
            if let Some(pending) = &self.pending_press {
                if pending.binding_id != input.binding_id {
                    debug!(
                        "Ignoring input for '{}': '{}' is already pending",
                        input.binding_id, pending.binding_id
                    );
                    return None;
                }
            }
            let remembered = self.pending_press.as_ref().map(|p| p.remembered());
            match classify_busy_input(input.is_pressed, input.mode, remembered) {
                BusyAction::Remember => {
                    debug!(
                        "Remembering press for '{}': pipeline busy",
                        input.binding_id
                    );
                    self.pending_press = Some(PendingPress {
                        // Toggle never ends on a release: locked from the start.
                        locked: input.mode == ShortcutActivation::Toggle,
                        binding_id: input.binding_id,
                        hotkey_string: input.hotkey_string,
                        pressed_at: now,
                        owner: now,
                    });
                }
                BusyAction::Forget => {
                    debug!("Forgetting remembered press for '{}'", input.binding_id);
                    self.pending_press = None;
                }
                BusyAction::Ignore => {
                    debug!("Ignoring input for '{}': pipeline busy", input.binding_id);
                }
            }
            return None;
        }

        if input.is_pressed {
            match &self.stage {
                Stage::Idle => {
                    // Toggle never ends on a release: locked from the start.
                    let locked = input.mode == ShortcutActivation::Toggle;
                    return Some(self.begin_recording(
                        input.binding_id,
                        input.hotkey_string,
                        now,
                        now,
                        locked,
                    ));
                }
                Stage::Recording(id) if id == &input.binding_id => {
                    // A locked session ends on the next press. In toggle mode
                    // every press ends it, even if the recording began under a
                    // hold mode (the setting changed mid-recording) — otherwise
                    // nothing but Escape could stop it.
                    if self.is_locked() || input.mode == ShortcutActivation::Toggle {
                        return Some(self.begin_processing(input.binding_id, input.hotkey_string));
                    }
                    // The key is still held (its release will end this
                    // recording), so a repeated press means nothing.
                    debug!("Ignoring press for '{}': key is held", input.binding_id);
                }
                _ => debug!(
                    "Ignoring press for '{}': another binding is recording",
                    input.binding_id
                ),
            }
        } else if hold_to_talk
            && matches!(&self.stage, Stage::Recording(id) if id == &input.binding_id)
        {
            // A release that was not deferred (one is already pending for this
            // binding): resolve it immediately rather than dropping it.
            let threshold = input.effective_hold_threshold();
            return self.finish_hold(input.binding_id, input.hotkey_string, now, threshold);
        }
        None
    }

    /// The `RELEASE_GRACE` window elapsed with no cancelling press arriving:
    /// resolve the deferred release against whatever that binding's key was
    /// holding — the live recording, or a press remembered while busy.
    fn on_grace_expired(&mut self) -> Option<Effect> {
        let pending = self.pending_release.take()?;
        match &self.stage {
            Stage::Recording(id) if *id == pending.binding_id => self.finish_hold(
                pending.binding_id,
                pending.hotkey_string,
                pending.released_at,
                pending.hold_threshold,
            ),
            Stage::Processing => {
                self.finish_pending_hold(&pending);
                None
            }
            _ => None,
        }
    }

    /// A press remembered while the pipeline was busy has been released for
    /// real, still before the drain. A completed hold has nothing left to
    /// start; a tap queues a locked session so the drain starts it — the
    /// same hold-vs-tap rule as [`CoordinatorState::finish_hold`].
    fn finish_pending_hold(&mut self, release: &PendingRelease) {
        let Some(pending) = self
            .pending_press
            .as_mut()
            .filter(|p| p.binding_id == release.binding_id)
        else {
            return;
        };
        let held = release
            .released_at
            .saturating_duration_since(pending.pressed_at);
        if held < release.hold_threshold {
            debug!(
                "Tap ({held:?}) for '{}' while busy: will start locked on when the pipeline drains",
                release.binding_id
            );
            pending.locked = true;
        } else {
            debug!(
                "Forgetting remembered press for '{}': released after a {held:?} hold while busy",
                release.binding_id
            );
            self.pending_press = None;
        }
    }

    /// The key that started the current recording has been released for real.
    /// A hold at least `threshold` long stops recording; anything shorter was a
    /// tap, which locks the session on until the next press.
    fn finish_hold(
        &mut self,
        binding_id: String,
        hotkey_string: String,
        released_at: Instant,
        threshold: Duration,
    ) -> Option<Effect> {
        let held = self
            .hold
            .as_ref()
            .map(|h| released_at.saturating_duration_since(h.pressed_at))
            // No hold bookkeeping means we cannot tell a tap from a hold;
            // stopping is the safe reading (it is what push-to-talk always did).
            .unwrap_or(Duration::MAX);
        if held >= threshold {
            return Some(self.begin_processing(binding_id, hotkey_string));
        }
        if let Some(hold) = &mut self.hold {
            debug!("Tap ({held:?}) for '{binding_id}': recording locked on until the next press");
            hold.locked = true;
        }
        None
    }

    /// Abandon a typing chord or a hold whose release Secure Input can hide. A
    /// locked take or earlier transcription can never be owned by that chord.
    fn cancel_chord(&mut self, pressed_at: Instant) -> bool {
        if self
            .pending_press
            .as_ref()
            .is_some_and(|p| !p.locked && p.owner == pressed_at)
        {
            self.pending_press = None;
            self.pending_release = None;
        }
        if self
            .hold
            .as_ref()
            .is_some_and(|h| !h.locked && h.owner == pressed_at)
        {
            self.on_cancel(true);
            return true;
        }
        false
    }

    fn on_cancel(&mut self, recording_was_active: bool) {
        self.pending_release = None;
        // An explicit cancel abandons any remembered start too — the user
        // asked for silence, not a deferred recording.
        self.pending_press = None;
        // Don't reset during processing — wait for the pipeline to finish.
        if !matches!(self.stage, Stage::Processing)
            && (recording_was_active || matches!(self.stage, Stage::Recording(_)))
        {
            self.stage = Stage::Idle;
            self.hold = None;
        }
    }

    fn on_processing_finished(&mut self) -> Option<Effect> {
        self.stage = Stage::Idle;
        self.hold = None;
        let pending = self.pending_press.take()?;
        debug!(
            "Pipeline drained; starting remembered press for '{}'",
            pending.binding_id
        );
        Some(self.begin_recording(
            pending.binding_id,
            pending.hotkey_string,
            pending.pressed_at,
            pending.owner,
            pending.locked,
        ))
    }

    /// Reconcile the optimistic `Stage::Recording` after the executor reports
    /// whether recording actually began (microphone access can be denied).
    fn on_start_result(&mut self, binding_id: &str, started: bool) {
        if !started && matches!(&self.stage, Stage::Recording(id) if id == binding_id) {
            self.stage = Stage::Idle;
            self.hold = None;
        }
    }

    /// Optimistic transition to `Recording`; rolled back via
    /// [`CoordinatorState::on_start_result`] if the effect fails to start
    /// recording for real.
    fn begin_recording(
        &mut self,
        binding_id: String,
        hotkey_string: String,
        pressed_at: Instant,
        owner: Instant,
        locked: bool,
    ) -> Effect {
        self.stage = Stage::Recording(binding_id.clone());
        self.hold = Some(Hold {
            #[cfg(target_os = "macos")]
            modifier_shortcut: hotkey_string
                .parse::<handy_keys::Hotkey>()
                .is_ok_and(|key| key.key.is_none()),
            pressed_at,
            owner,
            locked,
            upgraded: false,
        });
        Effect::Start {
            binding_id,
            hotkey_string,
        }
    }

    fn upgrade(&mut self) -> bool {
        if !matches!(&self.stage, Stage::Recording(id) if id == "transcribe") {
            return false;
        }
        // During release grace the coordinator still says Recording. Only a
        // tap shorter than the threshold will keep this take open.
        if let (Some(release), Some(hold)) = (&self.pending_release, &self.hold) {
            if release
                .released_at
                .saturating_duration_since(hold.pressed_at)
                >= release.hold_threshold
            {
                return false;
            }
        }
        self.hold
            .as_mut()
            .is_some_and(|hold| !std::mem::replace(&mut hold.upgraded, true))
    }

    fn begin_processing(&mut self, binding_id: String, hotkey_string: String) -> Effect {
        self.stage = Stage::Processing;
        Effect::Stop {
            upgraded: self.hold.take().is_some_and(|hold| hold.upgraded),
            binding_id,
            hotkey_string,
        }
    }
}

/// Serialises all transcription lifecycle events through a single thread
/// to eliminate race conditions between keyboard shortcuts, signals, and
/// the async transcribe-paste pipeline. The thread is a thin shell: it
/// transports commands to the pure [`CoordinatorState`] and executes the
/// returned [`Effect`]s.
pub struct TranscriptionCoordinator {
    tx: Sender<Command>,
    // Expose the stop decision only during the synchronous action dispatch.
    upgraded: AtomicBool,
}

pub fn upgraded_to_smart(app: &AppHandle) -> bool {
    app.try_state::<TranscriptionCoordinator>()
        .is_some_and(|c| c.upgraded.load(Ordering::Acquire))
}

pub fn is_transcribe_binding(id: &str) -> bool {
    matches!(
        id,
        "transcribe"
            | "transcribe_raw"
            | "transcribe_raw_external"
            | "transcribe_with_post_process"
    )
}

#[cfg(target_os = "macos")]
fn guard_queue_focus<T>(
    arm: impl FnOnce(),
    capture: impl FnOnce() -> T,
    still_active: impl FnOnce() -> bool,
) -> Option<T> {
    arm();
    let target = capture();
    still_active().then_some(target)
}

impl TranscriptionCoordinator {
    pub fn new(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();

        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut state = CoordinatorState::new();
                #[cfg(target_os = "macos")]
                let mut queued = None;
                #[cfg(target_os = "macos")]
                let recorder = app.state::<Arc<AudioRecordingManager>>();

                #[cfg(target_os = "macos")]
                let mut enter_owner = None;
                loop {
                    #[cfg(target_os = "macos")]
                    if enter_owner != state.enter_owner() {
                        enter_owner = state.enter_owner();
                        if let Some(keys) =
                            app.try_state::<crate::shortcut::native_keys::NativeKeysState>()
                        {
                            keys.set_enter_owner(enter_owner);
                        }
                    }
                    #[cfg(target_os = "macos")]
                    if state.pending_press.is_none() {
                        if let Some((at, _)) = queued.take() {
                            recorder.abandon_queue(at);
                            crate::shortcut::unregister_cancel_shortcut(&app);
                            crate::tray::set_tray_state(&app, crate::tray::TrayIconState::Idle);
                        }
                    }
                    let cmd = if let Some(deadline) = state.grace_deadline() {
                        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                            Ok(cmd) => cmd,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                let was_locked = state.is_recording_locked();
                                if let Some(effect) = state.on_grace_expired() {
                                    run_effect(&app, &mut state, effect);
                                }
                                if !was_locked && state.is_recording_locked() {
                                    emit_recording_phase(&app, RecordingPhase::Locked);
                                }
                                continue;
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    } else {
                        match rx.recv() {
                            Ok(cmd) => cmd,
                            Err(_) => break,
                        }
                    };

                    let was_locked = state.is_recording_locked();
                    match cmd {
                        #[cfg(target_os = "macos")]
                        Command::Provisional(before, after) => {
                            let rm = app.state::<Arc<AudioRecordingManager>>();
                            if let Some(at) = before {
                                rm.discard_provisional(at);
                            }
                            if let Some(at) = after {
                                if !crate::secure_input::is_enabled_now() {
                                    rm.begin_provisional(at);
                                }
                            }
                        }
                        Command::CancelChord(pressed_at) => {
                            if state.cancel_chord(pressed_at) {
                                crate::utils::cancel_operation_resources(&app);
                                emit_recording_phase(&app, RecordingPhase::Cancelled);
                            }
                        }
                        #[cfg(target_os = "macos")]
                        Command::FinishEnter(owner) => {
                            if let Some(effect) = state.finish_enter(owner) {
                                run_effect(&app, &mut state, effect);
                            }
                        }
                        Command::LimitReached(session) => {
                            if session == crate::actions::recording_session() {
                                if let Stage::Recording(id) = &state.stage {
                                    let effect = state
                                        .begin_processing(id.clone(), "Recording limit".into());
                                    run_effect(&app, &mut state, effect);
                                }
                            }
                        }
                        Command::Upgrade => {
                            if state.upgrade() {
                                crate::overlay::emit_cleanup_mode(&app, true);
                            }
                        }
                        #[cfg(target_os = "macos")]
                        Command::HeldMode(owner, input) => {
                            if let Some(effect) = state.held_mode(owner, input) {
                                run_effect(&app, &mut state, effect);
                            }
                        }
                        Command::Input(input) => {
                            // Hold durations are measured edge-to-edge via the
                            // sender's stamp, so time spent blocked in a prior
                            // effect (first-activation mic init) cannot turn a
                            // tap into a hold (#2089).
                            let now = input.received_at;
                            #[cfg(target_os = "macos")]
                            let candidate = matches!(state.stage, Stage::Processing)
                                && state.pending_press.is_none()
                                && input.is_pressed
                                && !input.external
                                && is_mode_modifier(&input.hotkey_string);
                            if let Some(effect) = state.on_input(input, now) {
                                // Consume the stop key's own mark before the
                                // worker inspects marks for the following take.
                                #[cfg(target_os = "macos")]
                                if matches!(&effect, Effect::Stop { .. }) {
                                    recorder.discard_provisional(now);
                                }
                                run_effect(&app, &mut state, effect);
                            }
                            #[cfg(target_os = "macos")]
                            if candidate && state.pending_press.is_some() {
                                if !crate::secure_input::is_enabled_now() {
                                    recorder.begin_provisional(now);
                                }
                                if !crate::secure_input::is_enabled_now()
                                    && recorder.confirm_queue(now)
                                {
                                    // AX can block. Arm Escape first and discard the
                                    // result if cancellation or timeout won the race.
                                    let target = guard_queue_focus(
                                        || crate::shortcut::register_cancel_shortcut(&app),
                                        || {
                                            crate::paste_tx::focused_field::FocusedField::capture(
                                                recorder.paste_guard(),
                                            )
                                        },
                                        || recorder.queue_active(now),
                                    );
                                    if let Some(target) = target {
                                        queued = Some((now, target));
                                        crate::tray::set_tray_state(
                                            &app,
                                            crate::tray::TrayIconState::Recording,
                                        );
                                    } else {
                                        state.pending_press = None;
                                        crate::shortcut::unregister_cancel_shortcut(&app);
                                    }
                                } else {
                                    state.pending_press = None;
                                    recorder.discard_provisional(now);
                                }
                            }
                        }
                        Command::Cancel {
                            recording_was_active,
                        } => {
                            // A cancel while transcribing ends the take too.
                            let busy =
                                recording_was_active || matches!(state.stage, Stage::Processing);
                            state.on_cancel(recording_was_active);
                            if busy {
                                emit_recording_phase(&app, RecordingPhase::Cancelled);
                            }
                        }
                        #[cfg(target_os = "macos")]
                        Command::QueueTimeout(at) => {
                            if queued.as_ref().is_some_and(|(start, _)| *start == at) {
                                state.pending_press = None;
                                state.pending_release = None;
                                warn!("Timed out waiting for prior dictation");
                            }
                        }
                        Command::ProcessingFinished => {
                            if let Some(effect) = state.on_processing_finished() {
                                #[cfg(target_os = "macos")]
                                {
                                    state.promoting_queue = queued.is_some();
                                }
                                run_effect(&app, &mut state, effect);
                                state.promoting_queue = false;
                                #[cfg(target_os = "macos")]
                                if let Some((at, target)) = queued.take() {
                                    recorder.abandon_queue(at);
                                    if matches!(state.stage, Stage::Recording(_)) {
                                        crate::actions::restore_queued_target(target);
                                    } else {
                                        crate::shortcut::unregister_cancel_shortcut(&app);
                                        crate::tray::set_tray_state(
                                            &app,
                                            crate::tray::TrayIconState::Idle,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if !was_locked && state.is_recording_locked() {
                        emit_recording_phase(&app, RecordingPhase::Locked);
                    }
                }
                debug!("Transcription coordinator exited");
            }));
            #[cfg(target_os = "macos")]
            if let Some(keys) = app.try_state::<crate::shortcut::native_keys::NativeKeysState>() {
                keys.set_enter_owner(None);
            }
            if let Err(e) = result {
                error!("Transcription coordinator panicked: {e:?}");
            }
        });

        Self {
            tx,
            upgraded: AtomicBool::new(false),
        }
    }

    #[cfg(target_os = "macos")]
    pub fn queue_timeout(&self, at: Instant) {
        let _ = self.tx.send(Command::QueueTimeout(at));
    }

    #[cfg(target_os = "macos")]
    pub fn provisional(&self, before: Option<Instant>, after: Option<Instant>) {
        let _ = self.tx.send(Command::Provisional(before, after));
    }

    #[cfg(target_os = "macos")]
    pub fn held_mode(&self, owner: Instant, id: &str, shortcut: &str, pressed: bool, now: Instant) {
        let _ = self.tx.send(Command::HeldMode(
            owner,
            InputEvent {
                binding_id: id.into(),
                hotkey_string: shortcut.into(),
                is_pressed: pressed,
                mode: ShortcutActivation::PushToTalk,
                hold_threshold: Duration::ZERO,
                external: false,
                received_at: now,
            },
        ));
    }

    #[cfg(target_os = "macos")]
    pub fn cancel_chord(&self, pressed_at: Instant) {
        let _ = self.tx.send(Command::CancelChord(pressed_at));
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn finish_enter(&self, owner: Instant) {
        let _ = self.tx.send(Command::FinishEnter(owner));
    }

    #[cfg(target_os = "macos")]
    pub fn upgrade(&self) {
        let _ = self.tx.send(Command::Upgrade);
    }

    /// Send a keyboard input event for a transcribe binding. `hold_threshold`
    /// only matters for [`ShortcutActivation::HoldOrToggle`].
    pub fn send_input(
        &self,
        binding_id: &str,
        hotkey_string: &str,
        is_pressed: bool,
        mode: ShortcutActivation,
        hold_threshold: Duration,
    ) {
        self.send_input_at(
            binding_id,
            hotkey_string,
            is_pressed,
            mode,
            hold_threshold,
            Instant::now(),
        );
    }

    pub fn send_input_at(
        &self,
        binding_id: &str,
        hotkey_string: &str,
        is_pressed: bool,
        mode: ShortcutActivation,
        hold_threshold: Duration,
        received_at: Instant,
    ) {
        self.send(InputEvent {
            binding_id: binding_id.to_owned(),
            hotkey_string: hotkey_string.to_owned(),
            is_pressed,
            mode,
            hold_threshold,
            external: false,
            received_at,
        });
    }

    /// Send an external trigger (SIGUSR2, CLI flag). Always a toggle press,
    /// always exempt from debounce — see [`InputEvent::external`].
    pub fn send_external_input(&self, binding_id: &str, source: &str) {
        self.send(InputEvent {
            binding_id: binding_id.to_owned(),
            hotkey_string: source.to_owned(),
            is_pressed: true,
            mode: ShortcutActivation::Toggle,
            hold_threshold: Duration::ZERO,
            external: true,
            received_at: Instant::now(),
        });
    }

    fn send(&self, input: InputEvent) {
        if self.tx.send(Command::Input(input)).is_err() {
            warn!("Transcription coordinator channel closed");
        }
    }

    pub fn notify_cancel(&self, recording_was_active: bool) {
        if self
            .tx
            .send(Command::Cancel {
                recording_was_active,
            })
            .is_err()
        {
            warn!("Transcription coordinator channel closed");
        }
    }

    pub fn limit_reached(&self, session: u64) {
        let _ = self.tx.send(Command::LimitReached(session));
    }
    pub fn notify_processing_finished(&self) {
        if self.tx.send(Command::ProcessingFinished).is_err() {
            warn!("Transcription coordinator channel closed");
        }
    }
}

fn run_effect(app: &AppHandle, state: &mut CoordinatorState, effect: Effect) {
    match effect {
        #[cfg(target_os = "macos")]
        Effect::Switch {
            previous,
            next,
            previous_upgrade,
        } => {
            let rm = app.state::<Arc<AudioRecordingManager>>();
            if !crate::secure_input::is_enabled_now() && rm.select_cleanup(&previous, &next) {
                // Change only the badge. Showing the overlay again resets the live draft.
                crate::overlay::emit_cleanup_mode(app, next == "transcribe_with_post_process");
            } else {
                state.stage = Stage::Recording(previous);
                if let Some(hold) = &mut state.hold {
                    hold.upgraded = previous_upgrade;
                }
            }
        }
        Effect::Start {
            binding_id,
            hotkey_string,
        } => {
            let started = start(
                app,
                &binding_id,
                &hotkey_string,
                state.capture_start(),
                state.promoting_queue,
            );
            state.on_start_result(&binding_id, started);
            if started {
                emit_recording_phase(app, RecordingPhase::Started);
            }
        }
        Effect::Stop {
            binding_id,
            hotkey_string,
            upgraded,
        } => {
            let coordinator = app.state::<TranscriptionCoordinator>();
            coordinator.upgraded.store(upgraded, Ordering::Release);
            stop(app, &binding_id, &hotkey_string);
            coordinator.upgraded.store(false, Ordering::Release);
            emit_recording_phase(app, RecordingPhase::Stopped);
        }
    }
}

/// Execute a start effect; returns whether recording actually began, so the
/// state machine can roll back its optimistic transition on failure.
fn start(
    app: &AppHandle,
    binding_id: &str,
    hotkey_string: &str,
    pressed: Option<Instant>,
    queued: bool,
) -> bool {
    // A remembered start can execute long after the original key events.
    #[cfg(target_os = "macos")]
    if crate::secure_input::is_enabled_now()
        && hotkey_string
            .parse::<handy_keys::Hotkey>()
            .is_ok_and(|key| key.key.is_none())
    {
        return false;
    }

    let Some(action) = ACTION_MAP.get(binding_id) else {
        warn!("No action in ACTION_MAP for '{binding_id}'");
        return false;
    };
    action.start_at(app, binding_id, hotkey_string, pressed, queued);
    let recording = app
        .try_state::<Arc<AudioRecordingManager>>()
        .is_some_and(|a| a.is_recording());
    if !recording {
        debug!("Start for '{binding_id}' did not begin recording; staying idle");
    }
    recording
}

fn stop(app: &AppHandle, binding_id: &str, hotkey_string: &str) {
    let Some(action) = ACTION_MAP.get(binding_id) else {
        warn!("No action in ACTION_MAP for '{binding_id}'");
        return;
    };
    action.stop(app, binding_id, hotkey_string);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_to_talk_release_while_recording_defers_release() {
        assert_eq!(
            classify_ptt_event(None, false, true, "transcribe", Some("transcribe")),
            PttAction::DeferRelease
        );
    }

    #[test]
    fn push_to_talk_press_matching_pending_release_cancels_release() {
        assert_eq!(
            classify_ptt_event(
                Some("transcribe"),
                true,
                true,
                "transcribe",
                Some("transcribe")
            ),
            PttAction::CancelRelease
        );
    }

    #[test]
    fn toggle_mode_press_and_release_pass_through() {
        assert_eq!(
            classify_ptt_event(
                Some("transcribe"),
                true,
                false,
                "transcribe",
                Some("transcribe")
            ),
            PttAction::Passthrough
        );
        assert_eq!(
            classify_ptt_event(None, false, false, "transcribe", Some("transcribe")),
            PttAction::Passthrough
        );
    }

    #[test]
    fn press_for_different_binding_than_pending_release_passes_through() {
        assert_eq!(
            classify_ptt_event(
                Some("transcribe"),
                true,
                true,
                "transcribe_with_post_process",
                Some("transcribe")
            ),
            PttAction::Passthrough
        );
    }

    #[test]
    fn press_matching_pending_release_cancels_without_recording_state() {
        assert_eq!(
            classify_ptt_event(Some("transcribe"), true, true, "transcribe", None),
            PttAction::CancelRelease
        );
    }

    // ---------------------------------------------------------------------
    // Busy-pipeline input classification.
    //
    // Toggle-style triggers (SIGUSR2, CLI flags, pedals that signal on both
    // edges) flip state on every edge. Dropping a press that arrives while
    // the previous pipeline is still processing desyncs the parity: the next
    // edge then starts a recording no one will stop, leaving the overlay
    // waiting for input with the button long released.
    // ---------------------------------------------------------------------

    #[test]
    fn toggle_press_during_processing_remembers_start() {
        assert_eq!(
            classify_busy_input(true, ShortcutActivation::Toggle, None),
            BusyAction::Remember
        );
    }

    #[test]
    fn second_toggle_press_during_processing_forgets_press() {
        assert_eq!(
            classify_busy_input(true, ShortcutActivation::Toggle, Some(Remembered::Locked)),
            BusyAction::Forget
        );
    }

    #[test]
    fn toggle_release_during_processing_is_ignored() {
        assert_eq!(
            classify_busy_input(false, ShortcutActivation::Toggle, None),
            BusyAction::Ignore
        );
        assert_eq!(
            classify_busy_input(false, ShortcutActivation::Toggle, Some(Remembered::Locked)),
            BusyAction::Ignore
        );
    }

    #[test]
    fn hold_modes_classify_busy_inputs_by_pending_state() {
        let cases = [
            (true, None, BusyAction::Remember),
            (true, Some(Remembered::Held), BusyAction::Ignore),
            (true, Some(Remembered::Locked), BusyAction::Forget),
            (false, None, BusyAction::Ignore),
            (false, Some(Remembered::Held), BusyAction::Ignore),
            (false, Some(Remembered::Locked), BusyAction::Ignore),
        ];

        for mode in [
            ShortcutActivation::PushToTalk,
            ShortcutActivation::HoldOrToggle,
        ] {
            for (is_pressed, remembered, expected) in cases {
                assert_eq!(classify_busy_input(is_pressed, mode, remembered), expected);
            }
        }
    }

    /// Toggle parity across a busy window: an odd number of presses remembers
    /// one start, each further press flips the remembered press off/on again.
    #[test]
    fn toggle_presses_alternate_remember_and_forget_while_busy() {
        let mut remembered = None;
        for expected in [
            BusyAction::Remember,
            BusyAction::Forget,
            BusyAction::Remember,
        ] {
            let action = classify_busy_input(true, ShortcutActivation::Toggle, remembered);
            assert_eq!(action, expected);
            remembered = (action == BusyAction::Remember).then_some(Remembered::Locked);
        }
        assert!(remembered.is_some());
    }

    // ---------------------------------------------------------------------
    // Sequence-level regression coverage for issue #1539.
    //
    // Under X11 key auto-repeat, holding a push-to-talk key does not emit one
    // long press. It emits the initial press followed by a stream of
    // synthesized release/press pairs, then a single genuine release on key-up.
    // Before the fix, every synthesized release passed straight through and
    // stopped recording, so holding the key "rapidly toggled" recording on and
    // off. The fix defers each release for a short grace window and cancels it
    // when the matching auto-repeat press arrives.
    //
    // The unit tests above assert the classifiers in isolation. The harness
    // below drives the real `CoordinatorState` through whole event sequences
    // — the same `on_input` / `on_grace_expired` handlers the coordinator
    // thread runs — so a burst can be exercised deterministically without a
    // Tauri AppHandle or real timers, and the tests can never drift from the
    // production transitions.
    // ---------------------------------------------------------------------

    const BINDING: &str = "transcribe";

    #[derive(Clone, Copy)]
    enum Ev {
        /// A key-down event (real initial press or a synthesized auto-repeat press).
        Press,
        /// A key-up event (synthesized auto-repeat release or the genuine key-up).
        Release,
        /// The `RELEASE_GRACE` window elapsed with no cancelling press arriving.
        Grace,
    }

    struct DriveResult {
        starts: u32,
        stops: u32,
        stage: Stage,
    }

    fn ptt_input(is_pressed: bool) -> InputEvent {
        InputEvent {
            binding_id: BINDING.to_string(),
            hotkey_string: BINDING.to_string(),
            is_pressed,
            mode: ShortcutActivation::PushToTalk,
            hold_threshold: Duration::ZERO,
            external: false,
            received_at: Instant::now(),
        }
    }

    /// Feeds an event sequence to a real [`CoordinatorState`] the way the
    /// coordinator thread would; effects are counted instead of executed.
    fn drive(events: &[Ev]) -> DriveResult {
        let mut state = CoordinatorState::new();
        let mut clock = Instant::now();
        let mut starts = 0u32;
        let mut stops = 0u32;

        for ev in events {
            // Auto-repeat events arrive a few ms apart, well inside DEBOUNCE.
            clock += Duration::from_millis(5);

            let effect = match ev {
                Ev::Grace => state.on_grace_expired(),
                Ev::Press | Ev::Release => {
                    state.on_input(ptt_input(matches!(ev, Ev::Press)), clock)
                }
            };
            match effect {
                Some(Effect::Start { .. }) => starts += 1,
                Some(Effect::Stop { .. }) => stops += 1,
                #[cfg(target_os = "macos")]
                Some(Effect::Switch { .. }) => panic!("hold events must never switch modes"),
                None => {}
            }
        }

        DriveResult {
            starts,
            stops,
            stage: state.stage,
        }
    }

    /// Initial press plus several synthesized release/press pairs, as X11 emits
    /// while a push-to-talk key is held down.
    fn autorepeat_burst() -> Vec<Ev> {
        let mut events = vec![Ev::Press];
        for _ in 0..6 {
            events.push(Ev::Release);
            events.push(Ev::Press);
        }
        events
    }

    /// Regression for #1539: a burst of X11 auto-repeat release/press pairs must
    /// not stop recording. Before the fix the first synthesized release stopped
    /// recording immediately (stops == 1, stage left Recording), which produced
    /// the rapid on/off toggling. With the fix the releases are coalesced and
    /// recording stays continuously active for the whole burst.
    #[test]
    fn x11_autorepeat_burst_does_not_toggle_recording() {
        let result = drive(&autorepeat_burst());
        assert_eq!(result.starts, 1, "recording should start exactly once");
        assert_eq!(
            result.stops, 0,
            "synthesized auto-repeat releases must not stop recording mid-burst"
        );
        assert_eq!(
            result.stage,
            Stage::Recording(BINDING.to_string()),
            "recording must remain active across the entire auto-repeat burst"
        );
    }

    /// Complements the burst test: once the key is genuinely released and the
    /// grace window elapses with no re-press, recording stops exactly once. This
    /// proves the debounce only coalesces synthesized releases and does not wedge
    /// the coordinator or swallow the real key-up.
    #[test]
    fn genuine_release_after_grace_stops_recording_once() {
        let mut events = autorepeat_burst();
        events.push(Ev::Release); // genuine key-up
        events.push(Ev::Grace); // grace window elapses, no cancelling press
        let result = drive(&events);
        assert_eq!(result.starts, 1, "recording should start exactly once");
        assert_eq!(
            result.stops, 1,
            "a genuine release should stop recording exactly once"
        );
        assert_eq!(result.stage, Stage::Processing);
    }

    // ---------------------------------------------------------------------
    // Sequence-level coverage of the busy-pipeline and cancel paths, driven
    // through the real machine.
    // ---------------------------------------------------------------------

    /// PTT press while the pipeline is busy is remembered and starts recording
    /// once the pipeline drains.
    #[test]
    fn press_during_processing_starts_after_drain() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();

        let effect = state.on_input(ptt_input(true), now);
        assert!(matches!(effect, Some(Effect::Start { .. })));

        let effect = state.on_input(ptt_input(false), now + Duration::from_millis(100));
        assert!(effect.is_none(), "release should be deferred, not fired");

        let effect = state.on_grace_expired();
        assert!(matches!(effect, Some(Effect::Stop { .. })));

        let effect = state.on_input(ptt_input(true), now + Duration::from_millis(200));
        assert!(effect.is_none(), "busy pipeline must remember, not start");

        let effect = state.on_processing_finished();
        assert!(
            matches!(effect, Some(Effect::Start { .. })),
            "remembered press should start once the pipeline drains"
        );
    }

    /// Two toggle presses inside one busy window net to no-op: nothing starts
    /// when the pipeline drains (toggle parity).
    #[test]
    fn toggle_presses_during_processing_net_noop_after_drain() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();

        let effect = state.on_input(ptt_input(true), now);
        assert!(matches!(effect, Some(Effect::Start { .. })));
        let effect = state.on_input(ptt_input(false), now + Duration::from_millis(100));
        assert!(effect.is_none());
        let effect = state.on_grace_expired();
        assert!(matches!(effect, Some(Effect::Stop { .. })));

        let toggle = |state: &mut CoordinatorState, at: Instant| {
            state.on_input(
                InputEvent {
                    binding_id: BINDING.to_string(),
                    hotkey_string: BINDING.to_string(),
                    is_pressed: true,
                    mode: ShortcutActivation::Toggle,
                    hold_threshold: Duration::ZERO,
                    external: true,
                    received_at: at,
                },
                at,
            )
        };

        let effect = toggle(&mut state, now + Duration::from_millis(200));
        assert!(effect.is_none());
        let effect = toggle(&mut state, now + Duration::from_millis(300));
        assert!(effect.is_none());

        let effect = state.on_processing_finished();
        assert!(
            effect.is_none(),
            "even number of busy toggle presses must not start recording"
        );
        assert_eq!(state.stage, Stage::Idle);
    }

    /// Cancel while processing abandons a remembered press: the pipeline drains
    /// to idle and nothing starts.
    #[test]
    fn cancel_during_processing_drops_remembered_press() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();

        let effect = state.on_input(ptt_input(true), now);
        assert!(matches!(effect, Some(Effect::Start { .. })));
        let effect = state.on_input(ptt_input(false), now + Duration::from_millis(100));
        assert!(effect.is_none());
        let effect = state.on_grace_expired();
        assert!(matches!(effect, Some(Effect::Stop { .. })));

        let effect = state.on_input(ptt_input(true), now + Duration::from_millis(200));
        assert!(effect.is_none());

        state.on_cancel(false);
        assert_eq!(
            state.stage,
            Stage::Processing,
            "cancel must not reset mid-processing — the pipeline still finishes"
        );

        let effect = state.on_processing_finished();
        assert!(
            effect.is_none(),
            "cancelled session must not spawn a deferred recording"
        );
        assert_eq!(state.stage, Stage::Idle);
    }

    fn toggle_input(external: bool) -> InputEvent {
        toggle_input_for(BINDING, external)
    }

    fn toggle_input_for(binding_id: &str, external: bool) -> InputEvent {
        InputEvent {
            binding_id: binding_id.to_string(),
            hotkey_string: binding_id.to_string(),
            is_pressed: true,
            mode: ShortcutActivation::Toggle,
            hold_threshold: Duration::ZERO,
            external,
            received_at: Instant::now(),
        }
    }

    /// Start and stop one toggle recording so the machine sits in `Processing`.
    fn drive_into_processing(state: &mut CoordinatorState, now: Instant) {
        let effect = state.on_input(toggle_input(true), now);
        assert!(matches!(effect, Some(Effect::Start { .. })));
        let effect = state.on_input(toggle_input(true), now + Duration::from_millis(100));
        assert!(matches!(effect, Some(Effect::Stop { .. })));
        assert_eq!(state.stage, Stage::Processing);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn enter_finishes_only_its_locked_take_once() {
        for (binding, key) in [(BINDING, "ctrl"), (OTHER_BINDING, "option")] {
            let mut state = CoordinatorState::new();
            let at = Instant::now();
            let mut tap = toggle_input_for(binding, false);
            tap.hotkey_string = key.into();
            state.on_input(tap, at);
            assert_eq!(state.enter_owner(), Some(at));
            assert!(state.finish_enter(at + ms(1)).is_none());
            assert!(matches!(state.finish_enter(at),
                Some(Effect::Stop { binding_id, .. }) if binding_id == binding));
            assert!(state.finish_enter(at).is_none());
            assert!(state.on_processing_finished().is_none());
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn enter_follows_tap_switch_shift_and_cancel() {
        let at = Instant::now();
        for action in ["switch", "shift", "cancel"] {
            let mut state = CoordinatorState::new();
            for pressed in [true, false] {
                let mut edge = input(ShortcutActivation::HoldOrToggle, pressed);
                edge.hotkey_string = "ctrl".into();
                state.on_input(edge, if pressed { at } else { at + ms(60) });
                assert_eq!(state.enter_owner(), None);
            }
            state.on_grace_expired();
            assert_eq!(state.enter_owner(), Some(at));
            match action {
                "switch" => {
                    let mut switch = toggle_input_for(OTHER_BINDING, false);
                    switch.hotkey_string = "option".into();
                    state.on_input(switch, at + ms(300));
                    assert!(matches!(state.finish_enter(at),
                        Some(Effect::Stop { binding_id, .. }) if binding_id == OTHER_BINDING));
                }
                "shift" => {
                    assert!(state.upgrade());
                    assert!(matches!(
                        state.finish_enter(at),
                        Some(Effect::Stop { upgraded: true, .. })
                    ));
                }
                _ => {
                    state.on_cancel(true);
                    assert!(state.finish_enter(at).is_none());
                }
            }
        }
    }

    #[test]
    fn cli_raw_toggle_and_regular_shortcut_can_stop_each_others_recordings() {
        for (first, second) in [
            (
                toggle_input_for("transcribe", false),
                toggle_input_for("transcribe_raw_external", true),
            ),
            (
                toggle_input_for("transcribe_raw_external", true),
                toggle_input_for("transcribe", false),
            ),
        ] {
            let now = Instant::now();
            let mut state = CoordinatorState::new();
            let started_by = first.binding_id.clone();
            assert!(matches!(
                state.on_input(first, now),
                Some(Effect::Start { .. })
            ));
            assert!(matches!(
                state.on_input(second, now + Duration::from_millis(500)),
                Some(Effect::Stop { binding_id, .. }) if binding_id == started_by
            ));
        }
    }

    #[test]
    fn cross_binding_press_cannot_swallow_a_held_recordings_release() {
        for mode in [
            ShortcutActivation::PushToTalk,
            ShortcutActivation::HoldOrToggle,
        ] {
            for (first, second) in [(OTHER_BINDING, BINDING), (BINDING, OTHER_BINDING)] {
                let mut state = CoordinatorState::new();
                let at = Instant::now();
                let edge = |binding: &str, pressed| InputEvent {
                    binding_id: binding.into(),
                    hotkey_string: binding.into(),
                    ..input(mode, pressed)
                };
                state.on_input(edge(first, true), at);
                state.on_input(edge(first, false), at + ms(400));
                let deadline = state.grace_deadline().unwrap();
                state.on_input(edge(second, true), at + ms(410));
                state.on_input(edge(second, false), at + ms(420));
                assert_eq!(state.grace_deadline(), Some(deadline), "{mode:?} {first}");
                assert!(matches!(state.on_grace_expired(),
                    Some(Effect::Stop { binding_id, .. }) if binding_id == first));
                assert!(state.on_processing_finished().is_none());
                assert_eq!(state.stage, Stage::Idle);
            }
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn selecting_light_after_smart_clears_an_earlier_shift_upgrade() {
        let mut state = CoordinatorState::new();
        let at = Instant::now();
        state.on_input(toggle_input(false), at);
        assert!(state.upgrade());
        for (delay, binding, key) in [(200, OTHER_BINDING, "option"), (400, BINDING, "ctrl")] {
            let mut event = toggle_input_for(binding, false);
            event.hotkey_string = key.into();
            assert!(matches!(
                state.on_input(event, at + ms(delay)),
                Some(Effect::Switch { .. })
            ));
        }
        assert!(matches!(
            state.on_input(toggle_input(false), at + ms(700)),
            Some(Effect::Stop { binding_id, upgraded: false, .. }) if binding_id == BINDING
        ));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn modifier_handoff_keeps_recording_in_both_directions() {
        for (start, finish) in [(BINDING, OTHER_BINDING), (OTHER_BINDING, BINDING)] {
            let mut state = CoordinatorState::new();
            let at = Instant::now();
            let tap = |binding: &str| {
                let mut event = toggle_input_for(binding, false);
                event.hotkey_string = if binding == BINDING { "ctrl" } else { "option" }.into();
                event
            };
            assert!(matches!(
                state.on_input(tap(start), at),
                Some(Effect::Start { .. })
            ));
            for (index, (from, to)) in [(start, finish), (finish, start), (start, finish)]
                .into_iter()
                .enumerate()
            {
                let effect = state.on_input(tap(to), at + ms((index as u64 + 1) * 90));
                assert!(
                    matches!(effect, Some(Effect::Switch { previous, next, .. }) if previous == from && next == to)
                );
                assert_eq!(state.stage, Stage::Recording(to.into()));
                assert!(state.is_recording_locked());
            }
            assert!(matches!(
                state.on_input(tap(finish), at + ms(400)),
                Some(Effect::Stop { binding_id, upgraded: false, .. }) if binding_id == finish
            ));
            assert_eq!(state.stage, Stage::Processing);
            assert!(state.on_processing_finished().is_none());
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn escape_during_focus_capture_does_not_restore_queued_audio() {
        let armed = std::cell::Cell::new(false);
        let active = std::cell::Cell::new(true);
        let result = guard_queue_focus(
            || armed.set(true),
            || {
                assert!(armed.get());
                active.set(false);
                1
            },
            || active.get(),
        );
        assert!(result.is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn queued_escape_cancels_before_previous_paste_finishes() {
        use crate::managers::audio::RecordingState;
        let mut state = CoordinatorState::new();
        let t = Instant::now();
        drive_into_processing(&mut state, t);
        let first = t + ms(500);
        state.on_input(toggle_input(true), first);
        assert!(state.pending_press.is_some());
        assert!(!RecordingState::Provisional(first).can_cancel());
        let queued = RecordingState::Queued(first);
        assert!(queued.can_cancel());
        if queued.can_cancel() {
            state.on_cancel(false);
        }
        assert!(state.pending_press.is_none());
        assert!(state.on_processing_finished().is_none());
        assert_eq!(state.stage, Stage::Idle);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn busy_single_draft_keeps_first_timestamp_and_final_mode() {
        let mut state = CoordinatorState::new();
        let t = Instant::now();
        drive_into_processing(&mut state, t);
        for (i, (id, key)) in [
            (BINDING, "ctrl"),
            (OTHER_BINDING, "option"),
            (BINDING, "ctrl"),
            (OTHER_BINDING, "option"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut edge = toggle_input_for(id, false);
            edge.hotkey_string = key.into();
            state.on_input(edge, t + ms(500 + i as u64 * 100));
            assert_eq!(state.pending_press.as_ref().unwrap().binding_id, id);
        }
        assert!(
            matches!(state.on_processing_finished(),Some(Effect::Start{binding_id,..}) if binding_id==OTHER_BINDING)
        );
        assert_eq!(state.hold.unwrap().owner, t + ms(500));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn confirmed_tap_switches_during_short_release_grace() {
        let mut state = CoordinatorState::new();
        let at = Instant::now();
        let mode = ShortcutActivation::HoldOrToggle;
        state.on_input(input(mode, true), at);
        state.on_input(input(mode, false), at + ms(40));
        let mut next = input(mode, true);
        next.binding_id = OTHER_BINDING.into();
        next.hotkey_string = "option".into();
        assert!(matches!(
            state.on_input(next, at + ms(55)),
            Some(Effect::Switch { .. })
        ));
        assert!(state.grace_deadline().is_none());
    }

    #[test]
    fn base_shortcut_can_stop_smart_without_changing_the_audio_owner() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();
        state.on_input(toggle_input_for(OTHER_BINDING, false), now);
        assert!(matches!(
            state.on_input(toggle_input(false), now + Duration::from_millis(150)),
            Some(Effect::Stop { binding_id, .. }) if binding_id == OTHER_BINDING
        ));
    }

    #[test]
    fn shift_during_release_grace_only_upgrades_a_tap_that_will_lock() {
        use ShortcutActivation::{HoldOrToggle, PushToTalk};
        for (mode, duration, locks) in [
            (PushToTalk, 400, false),
            (PushToTalk, 20, false),
            (HoldOrToggle, 300, false),
            (HoldOrToggle, 400, false),
            (HoldOrToggle, 299, true),
        ] {
            let at = Instant::now();
            let mut state = CoordinatorState::new();
            state.on_input(input(mode, true), at);
            state.on_input(input(mode, false), at + ms(duration));
            assert!(state.grace_deadline().is_some());
            assert_eq!(state.upgrade(), locks, "{mode:?} {duration}");
            let stop = if locks {
                assert!(state.on_grace_expired().is_none());
                assert!(state.is_recording_locked());
                state.on_input(input(mode, true), at + ms(600))
            } else {
                state.on_grace_expired()
            };
            assert!(matches!(stop, Some(Effect::Stop { upgraded, .. }) if upgraded == locks));
        }
    }

    #[test]
    fn upgrade_is_one_way_and_scoped_to_the_current_light_take() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();
        assert!(!state.upgrade());
        state.on_input(ptt_input(true), now);
        assert!(state.upgrade());
        assert!(!state.upgrade());
        state.on_input(ptt_input(false), now + Duration::from_millis(150));
        assert!(matches!(
            state.on_grace_expired(),
            Some(Effect::Stop { upgraded: true, .. })
        ));
        assert!(!state.upgrade());
        state.on_processing_finished();
        state.on_input(ptt_input(true), now + Duration::from_secs(1));
        assert!(state.upgrade());
        state.on_cancel(true);
        assert!(!state.upgrade());
        state.on_input(ptt_input(true), now + Duration::from_secs(2));
        state.on_input(ptt_input(false), now + Duration::from_secs(3));
        assert!(matches!(
            state.on_grace_expired(),
            Some(Effect::Stop {
                upgraded: false,
                ..
            })
        ));
    }
    #[test]
    fn secure_input_after_repress_cancels_current_owner_without_resetting_duration() {
        let at = Instant::now();
        let again = at + Duration::from_millis(110);
        for busy in [false, true] {
            for drain in [false, true] {
                let mut state = CoordinatorState::new();
                if busy {
                    state.stage = Stage::Processing;
                }
                state.on_input(ptt_input(true), at);
                state.on_input(ptt_input(false), at + Duration::from_millis(100));
                state.on_input(ptt_input(true), again);
                if busy && drain {
                    state.on_processing_finished();
                    state.promoting_queue = true;
                    assert!(crate::managers::audio::RecordingState::Queued(at)
                        .claims(state.capture_start()));
                }
                assert!(!state.cancel_chord(at), "old press cannot own the new hold");
                if busy && !drain {
                    assert_eq!(state.pending_press.as_ref().unwrap().pressed_at, at);
                    assert!(!state.cancel_chord(again));
                    assert!(state.on_processing_finished().is_none());
                } else {
                    assert_eq!(state.hold.as_ref().unwrap().pressed_at, at);
                    assert!(state.cancel_chord(again));
                }
                assert_eq!(state.stage, Stage::Idle);
            }
        }
    }

    #[test]
    fn chord_cancels_only_the_hold_that_started_it() {
        let now = Instant::now();
        let mut state = CoordinatorState::new();
        state.on_input(ptt_input(true), now);
        assert!(!state.cancel_chord(now + Duration::from_millis(1)));
        assert!(state.cancel_chord(now));
        assert_eq!(state.stage, Stage::Idle);
        let next = now + Duration::from_secs(1);
        state.on_input(toggle_input(false), next);
        assert!(!state.cancel_chord(next));
        assert!(state.is_recording_locked());
        state.on_input(toggle_input(false), next + Duration::from_secs(1));
        let pending = next + Duration::from_secs(2);
        state.on_input(ptt_input(true), pending);
        assert!(!state.cancel_chord(pending));
        assert_eq!(state.on_processing_finished(), None);
    }
    const OTHER_BINDING: &str = "transcribe_with_post_process";

    /// Only one press can be pending. Once a binding has claimed it, a toggle
    /// for a different binding is ignored (as it is while recording) instead of
    /// replacing the remembered press, so the pending binding's parity holds:
    /// two transcribe toggles still net to no-op.
    #[test]
    fn different_binding_does_not_replace_pending_press() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();
        drive_into_processing(&mut state, now);

        let at = |ms| now + Duration::from_millis(ms);
        assert!(state.on_input(toggle_input(true), at(200)).is_none());
        assert!(state
            .on_input(toggle_input_for(OTHER_BINDING, true), at(300))
            .is_none());
        assert!(state.on_input(toggle_input(true), at(400)).is_none());

        let effect = state.on_processing_finished();
        assert!(
            effect.is_none(),
            "two transcribe toggles net to no-op; the ignored post-process toggle must not start"
        );
        assert_eq!(state.stage, Stage::Idle);
    }

    /// The binding that claimed the pending press is the one that starts on
    /// drain, regardless of other bindings toggled in between.
    #[test]
    fn drain_starts_the_pending_binding_not_a_later_one() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();
        drive_into_processing(&mut state, now);

        let at = |ms| now + Duration::from_millis(ms);
        assert!(state.on_input(toggle_input(true), at(200)).is_none());
        assert!(state
            .on_input(toggle_input_for(OTHER_BINDING, true), at(300))
            .is_none());

        match state.on_processing_finished() {
            Some(Effect::Start { binding_id, .. }) => assert_eq!(binding_id, BINDING),
            other => panic!("expected Start for '{BINDING}', got {other:?}"),
        }
    }

    /// External triggers fire on every edge by design (e.g. SIGUSR2 sent on
    /// both key press and release). Two edges inside the debounce window must
    /// both be honoured, or the parity desyncs and recording wedges on.
    #[test]
    fn external_edges_inside_debounce_window_are_not_dropped() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();

        let effect = state.on_input(toggle_input(true), now);
        assert!(matches!(effect, Some(Effect::Start { .. })));

        let effect = state.on_input(toggle_input(true), now + Duration::from_millis(5));
        assert!(
            matches!(effect, Some(Effect::Stop { .. })),
            "second external edge inside DEBOUNCE must stop the recording"
        );
        assert_eq!(state.stage, Stage::Processing);
    }

    /// Physical keyboard presses keep the debounce: a repeat inside the window
    /// is still dropped and recording stays active.
    #[test]
    fn keyboard_press_inside_debounce_window_is_still_dropped() {
        let mut state = CoordinatorState::new();
        let now = Instant::now();

        let effect = state.on_input(toggle_input(false), now);
        assert!(matches!(effect, Some(Effect::Start { .. })));

        let effect = state.on_input(toggle_input(false), now + Duration::from_millis(5));
        assert!(
            effect.is_none(),
            "keyboard repeat inside DEBOUNCE must be debounced"
        );
        assert_eq!(state.stage, Stage::Recording(BINDING.to_string()));
    }

    /// If the start effect fails to begin recording (e.g. microphone access
    /// denied), the optimistic transition rolls back to idle.
    #[test]
    fn failed_start_rolls_back_to_idle() {
        let mut state = CoordinatorState::new();

        let effect = state.on_input(ptt_input(true), Instant::now());
        assert!(matches!(effect, Some(Effect::Start { .. })));

        state.on_start_result(BINDING, false);
        assert_eq!(state.stage, Stage::Idle);
    }

    // ---------------------------------------------------------------------
    // Hold-or-toggle (the combined mode from #147) and the two legacy modes,
    // driven through the real machine on a synthetic clock. Recording starts
    // on key-down in every mode; the tests pin how each mode ends it.
    // ---------------------------------------------------------------------

    const HOLD_THRESHOLD: Duration = Duration::from_millis(300);

    fn input(mode: ShortcutActivation, is_pressed: bool) -> InputEvent {
        InputEvent {
            binding_id: BINDING.to_string(),
            hotkey_string: BINDING.to_string(),
            is_pressed,
            mode,
            hold_threshold: HOLD_THRESHOLD,
            external: false,
            received_at: Instant::now(),
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Hold-or-toggle: a key held past the threshold is push-to-talk — the
    /// (deferred) release stops recording.
    #[test]
    fn hold_or_toggle_long_hold_stops_on_release() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        assert!(matches!(
            state.on_input(input(mode, true), t0),
            Some(Effect::Start { .. })
        ));
        assert!(state.on_input(input(mode, false), t0 + ms(800)).is_none());
        assert!(
            matches!(state.on_grace_expired(), Some(Effect::Stop { .. })),
            "an 800ms hold must stop when its release grace elapses"
        );
        assert_eq!(state.stage, Stage::Processing);
    }

    /// Hold-or-toggle: a tap keeps recording (locked on); the next press stops.
    #[test]
    fn hold_or_toggle_tap_locks_recording_until_next_press() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        assert!(matches!(
            state.on_input(input(mode, true), t0),
            Some(Effect::Start { .. })
        ));
        assert!(state.on_input(input(mode, false), t0 + ms(120)).is_none());
        assert!(
            state.on_grace_expired().is_none(),
            "a 120ms tap must not stop recording"
        );
        assert_eq!(state.stage, Stage::Recording(BINDING.to_string()));
        assert!(state.is_locked());

        // Seconds later the user presses again to finish.
        assert!(matches!(
            state.on_input(input(mode, true), t0 + ms(5000)),
            Some(Effect::Stop { .. })
        ));
        assert_eq!(state.stage, Stage::Processing);
        // The release of that stopping press lands in the busy window and is
        // ignored, so nothing is remembered for the drain.
        assert!(state.on_input(input(mode, false), t0 + ms(5080)).is_none());
        assert!(state.on_processing_finished().is_none());
        assert_eq!(state.stage, Stage::Idle);
    }

    /// Regression for #2089: the first activation after startup blocks the
    /// coordinator thread in `Effect::Start` while the microphone initializes
    /// (~400ms in the report). A short tap whose release is queued behind
    /// that block must still classify as a tap. The loop therefore measures
    /// the hold from the sender's `received_at` stamps (edge-to-edge), never
    /// from its own dequeue time; this drives the machine with exactly those
    /// stamps. Before the fix the release was stamped at dequeue — after the
    /// init — so a 150ms tap measured past the 300ms threshold, the
    /// just-started recording stopped on the spot, and the transcription
    /// came back empty.
    #[test]
    fn auto_mode_tap_survives_first_activation_start_latency() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        let mut press = input(mode, true);
        press.received_at = t0;
        assert!(matches!(
            state.on_input(press, t0),
            Some(Effect::Start { .. })
        ));

        // The user taps: the key really goes up 150ms in, while the
        // coordinator is still blocked initializing the microphone. The
        // release carries the edge time, not the much later dequeue time.
        let mut release = input(mode, false);
        release.received_at = t0 + ms(150);
        assert!(state.on_input(release, t0 + ms(150)).is_none());
        assert!(
            state.on_grace_expired().is_none(),
            "a 150ms tap measured edge-to-edge must not stop the recording"
        );
        assert_eq!(state.stage, Stage::Recording(BINDING.to_string()));
        assert!(state.is_locked(), "the tap must lock the session on");

        // The next press — long after the drain of that empty start — is what
        // ends the session, per tap semantics.
        let mut stop_press = input(mode, true);
        stop_press.received_at = t0 + ms(5000);
        assert!(matches!(
            state.on_input(stop_press, t0 + ms(5000)),
            Some(Effect::Stop { .. })
        ));
    }

    /// Hold-or-toggle: a locked session ignores stray releases — only a press
    /// ends it.
    #[test]
    fn hold_or_toggle_locked_session_ignores_release() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        state.on_input(input(mode, true), t0);
        state.on_input(input(mode, false), t0 + ms(100));
        assert!(state.on_grace_expired().is_none());
        assert!(state.is_locked());

        assert!(state.on_input(input(mode, false), t0 + ms(900)).is_none());
        assert!(
            state.grace_deadline().is_none(),
            "no release may be deferred once locked"
        );
        assert_eq!(state.stage, Stage::Recording(BINDING.to_string()));
    }

    /// Hold-or-toggle: while the key is genuinely held, extra presses do not
    /// stop the recording (that is the release's job).
    #[test]
    fn hold_or_toggle_press_while_held_is_ignored() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        state.on_input(input(mode, true), t0);
        assert!(state.on_input(input(mode, true), t0 + ms(400)).is_none());
        assert_eq!(state.stage, Stage::Recording(BINDING.to_string()));
        assert!(!state.is_locked());
    }

    /// Hold-or-toggle under X11 auto-repeat: the synthesized release/press
    /// pairs must not be misread as taps. The hold is measured from the
    /// original key-down to the genuine key-up.
    #[test]
    fn hold_or_toggle_autorepeat_burst_is_one_long_hold() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();
        let mut clock = t0;

        assert!(matches!(
            state.on_input(input(mode, true), clock),
            Some(Effect::Start { .. })
        ));
        // ~600ms of auto-repeat pairs a few ms apart.
        for _ in 0..60 {
            clock += ms(5);
            assert!(state.on_input(input(mode, false), clock).is_none());
            clock += ms(5);
            assert!(state.on_input(input(mode, true), clock).is_none());
            assert!(
                state.grace_deadline().is_none(),
                "auto-repeat press must cancel the deferred release"
            );
        }
        assert!(!state.is_locked(), "no tap may be classified mid-burst");

        clock += ms(5);
        assert!(state.on_input(input(mode, false), clock).is_none());
        assert!(
            matches!(state.on_grace_expired(), Some(Effect::Stop { .. })),
            "the genuine release after a ~600ms hold must stop recording"
        );
    }

    /// Hold-or-toggle: a press remembered during the busy window is measured
    /// from the real key-down, so a hold that straddles the drain still counts
    /// as a hold when it is released shortly after recording actually starts.
    #[test]
    fn hold_or_toggle_remembered_press_measures_hold_from_real_key_down() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        // Previous session: hold, release, stop → Processing.
        state.on_input(input(mode, true), t0);
        state.on_input(input(mode, false), t0 + ms(800));
        assert!(matches!(
            state.on_grace_expired(),
            Some(Effect::Stop { .. })
        ));

        // Pressed again while busy; still held when the pipeline drains 700ms later.
        assert!(state.on_input(input(mode, true), t0 + ms(1000)).is_none());
        assert!(matches!(
            state.on_processing_finished(),
            Some(Effect::Start { .. })
        ));
        // Released 100ms after recording began — but 800ms after key-down.
        assert!(state.on_input(input(mode, false), t0 + ms(1800)).is_none());
        assert!(
            matches!(state.on_grace_expired(), Some(Effect::Stop { .. })),
            "held 800ms overall: must stop, not lock"
        );
    }

    /// Toggle: releases never stop, the next press does. (Toggle is the
    /// combined machine with the session locked from the start.)
    #[test]
    fn toggle_mode_ignores_release_and_stops_on_next_press() {
        let mode = ShortcutActivation::Toggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        assert!(matches!(
            state.on_input(input(mode, true), t0),
            Some(Effect::Start { .. })
        ));
        assert!(state.is_locked());
        assert!(state.on_input(input(mode, false), t0 + ms(100)).is_none());
        assert!(
            state.grace_deadline().is_none(),
            "toggle never defers releases"
        );
        assert!(state.on_input(input(mode, false), t0 + ms(3000)).is_none());
        assert!(matches!(
            state.on_input(input(mode, true), t0 + ms(4000)),
            Some(Effect::Stop { .. })
        ));
    }

    /// Push-to-talk: even a very short press stops on release — there is no
    /// tap-to-lock in this mode (hold threshold of zero).
    #[test]
    fn push_to_talk_short_press_still_stops_on_release() {
        let mode = ShortcutActivation::PushToTalk;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        assert!(matches!(
            state.on_input(input(mode, true), t0),
            Some(Effect::Start { .. })
        ));
        assert!(state.on_input(input(mode, false), t0 + ms(40)).is_none());
        assert!(matches!(
            state.on_grace_expired(),
            Some(Effect::Stop { .. })
        ));
    }

    /// Cancel (Escape) during a locked hold-or-toggle session resets cleanly so
    /// the next press starts a fresh recording rather than stopping a dead one.
    #[test]
    fn hold_or_toggle_cancel_clears_locked_session() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        state.on_input(input(mode, true), t0);
        state.on_input(input(mode, false), t0 + ms(100));
        assert!(state.on_grace_expired().is_none());
        assert!(state.is_locked());

        state.on_cancel(true);
        assert_eq!(state.stage, Stage::Idle);
        assert!(!state.is_locked());
        assert!(matches!(
            state.on_input(input(mode, true), t0 + ms(2000)),
            Some(Effect::Start { .. })
        ));
    }

    /// Switching to toggle while an unlocked hold recording is running must not
    /// strand it: in toggle mode a press always stops.
    #[test]
    fn toggle_press_stops_recording_started_as_hold() {
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();

        state.on_input(input(ShortcutActivation::HoldOrToggle, true), t0);
        assert!(!state.is_locked());
        assert!(matches!(
            state.on_input(input(ShortcutActivation::Toggle, true), t0 + ms(2000)),
            Some(Effect::Stop { .. })
        ));
    }

    // Hold-vs-tap classification while the previous transcription is busy.
    fn hold_or_toggle_into_processing(state: &mut CoordinatorState, t0: Instant) {
        let mode = ShortcutActivation::HoldOrToggle;
        assert!(matches!(
            state.on_input(input(mode, true), t0),
            Some(Effect::Start { .. })
        ));
        assert!(state.on_input(input(mode, false), t0 + ms(800)).is_none());
        assert!(matches!(
            state.on_grace_expired(),
            Some(Effect::Stop { .. })
        ));
        assert_eq!(state.stage, Stage::Processing);
    }

    #[test]
    fn hold_or_toggle_tap_during_processing_queues_locked_start() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();
        hold_or_toggle_into_processing(&mut state, t0);

        assert!(state.on_input(input(mode, true), t0 + ms(1000)).is_none());
        assert!(state.on_input(input(mode, false), t0 + ms(1100)).is_none());
        assert!(state.on_grace_expired().is_none());
        assert!(state.is_locked(), "a busy tap should queue a locked start");
        assert!(matches!(
            state.on_processing_finished(),
            Some(Effect::Start { .. })
        ));
        assert!(state.is_locked());
    }

    #[test]
    fn hold_or_toggle_completed_hold_during_processing_nets_noop() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();
        hold_or_toggle_into_processing(&mut state, t0);

        assert!(state.on_input(input(mode, true), t0 + ms(1000)).is_none());
        assert!(state.on_input(input(mode, false), t0 + ms(1600)).is_none());
        assert!(state.on_grace_expired().is_none());
        assert!(!state.is_locked());

        assert!(
            state.on_processing_finished().is_none(),
            "a 600ms hold that ended before the drain has nothing left to start"
        );
        assert_eq!(state.stage, Stage::Idle);
    }

    #[test]
    fn hold_or_toggle_two_taps_during_processing_net_noop() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();
        hold_or_toggle_into_processing(&mut state, t0);

        assert!(state.on_input(input(mode, true), t0 + ms(1000)).is_none());
        assert!(state.on_input(input(mode, false), t0 + ms(1100)).is_none());
        assert!(state.on_grace_expired().is_none());
        assert!(state.is_locked());

        assert!(state.on_input(input(mode, true), t0 + ms(1500)).is_none());
        assert!(
            !state.is_locked(),
            "the second tap's press forgets the queued tap"
        );
        assert!(state.on_input(input(mode, false), t0 + ms(1600)).is_none());
        assert!(state.grace_deadline().is_none());

        assert!(state.on_processing_finished().is_none());
        assert_eq!(state.stage, Stage::Idle);
    }

    #[test]
    fn ptt_tap_inside_busy_window_nets_noop() {
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();
        hold_or_toggle_into_processing(&mut state, t0);

        assert!(state.on_input(ptt_input(true), t0 + ms(1000)).is_none());
        assert!(state.on_input(ptt_input(false), t0 + ms(1040)).is_none());
        assert!(state.on_grace_expired().is_none());
        assert!(state.on_processing_finished().is_none());
    }

    /// The pipeline drains inside the 50ms grace of a busy tap: recording
    /// starts first (unlocked, from the real key-down), and the grace then
    /// resolves against the live recording, locking it as the tap it was.
    #[test]
    fn hold_or_toggle_drain_inside_busy_release_grace_still_classifies_tap() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();
        hold_or_toggle_into_processing(&mut state, t0);

        assert!(state.on_input(input(mode, true), t0 + ms(1000)).is_none());
        assert!(state.on_input(input(mode, false), t0 + ms(1100)).is_none());
        assert!(matches!(
            state.on_processing_finished(),
            Some(Effect::Start { .. })
        ));
        assert!(!state.is_locked());

        assert!(state.on_grace_expired().is_none());
        assert!(state.is_locked(), "the deferred 100ms release is a tap");
    }

    /// X11 auto-repeat while busy, key still held at the drain: recording
    /// starts measured from the first press, not from the last synthesized
    /// press before the drain. Released 400ms after the real key-down but
    /// only ~100ms after the drain — a hold, so it must stop rather than lock.
    #[test]
    fn hold_or_toggle_autorepeat_burst_straddling_drain_measures_from_first_press() {
        let mode = ShortcutActivation::HoldOrToggle;
        let mut state = CoordinatorState::new();
        let t0 = Instant::now();
        hold_or_toggle_into_processing(&mut state, t0);

        let mut clock = t0 + ms(1000);
        assert!(state.on_input(input(mode, true), clock).is_none());
        for _ in 0..30 {
            clock += ms(5);
            assert!(state.on_input(input(mode, false), clock).is_none());
            clock += ms(5);
            assert!(state.on_input(input(mode, true), clock).is_none());
            assert!(state.grace_deadline().is_none());
        }

        // Drain at ~t0 + 1300ms with the key still down.
        assert!(matches!(
            state.on_processing_finished(),
            Some(Effect::Start { .. })
        ));
        assert!(!state.is_locked());

        for _ in 0..10 {
            clock += ms(5);
            assert!(state.on_input(input(mode, false), clock).is_none());
            clock += ms(5);
            assert!(state.on_input(input(mode, true), clock).is_none());
        }
        assert_eq!(clock, t0 + ms(1400));
        assert!(state.on_input(input(mode, false), clock).is_none());
        assert!(
            matches!(state.on_grace_expired(), Some(Effect::Stop { .. })),
            "held 400ms since the real key-down: must stop, not lock"
        );
        assert_eq!(state.stage, Stage::Processing);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn held_modes_switch_live_and_queued_then_stop_once() {
        for queued in [false, true] {
            let mut state = CoordinatorState::new();
            let t = Instant::now();
            if queued {
                drive_into_processing(&mut state, t);
            }
            let at = t + ms(1000);
            let edge = |id: &str, pressed| InputEvent {
                binding_id: id.into(),
                hotkey_string: if id == BINDING { "ctrl" } else { "option" }.into(),
                received_at: at + ms(500),
                ..ptt_input(pressed)
            };
            let start = state.on_input(edge(BINDING, true), at);
            assert_eq!(start.is_none(), queued);
            assert!(state.held_mode(t, edge(OTHER_BINDING, true)).is_none());
            let switch = state.held_mode(at, edge(OTHER_BINDING, true));
            if queued {
                assert!(switch.is_none());
                assert!(
                    matches!(state.on_processing_finished(),Some(Effect::Start{binding_id,..}) if binding_id==OTHER_BINDING)
                );
            } else {
                assert!(matches!(switch,Some(Effect::Switch{next,..}) if next==OTHER_BINDING));
            }
            assert!(
                matches!(state.held_mode(at,edge(BINDING,true)),Some(Effect::Switch{next,..}) if next==BINDING)
            );
            // Enter belongs only to hands-free dictation, even after a switch.
            assert_eq!(state.enter_owner(), None);
            assert!(state.finish_enter(at).is_none());
            assert!(state.upgrade());
            assert!(matches!(
                state.held_mode(at, edge(OTHER_BINDING, true)),
                Some(Effect::Switch {
                    previous_upgrade: true,
                    ..
                })
            ));
            assert!(state.held_mode(at, edge(OTHER_BINDING, false)).is_none());
            assert!(
                matches!(state.on_grace_expired(),Some(Effect::Stop{binding_id,upgraded:false,..}) if binding_id==OTHER_BINDING)
            );
            assert!(state.finish_enter(at).is_none());
            assert!(state.held_mode(at, edge(BINDING, true)).is_none());
            assert!(state.on_processing_finished().is_none());
        }
    }
}
