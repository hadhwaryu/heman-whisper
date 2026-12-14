//! Passive macOS modifier shortcuts. The primary shortcut can be a prefix of
//! another gesture, so a press alone cannot establish the user's intent.
use crate::settings::ShortcutActivation;
use crate::TranscriptionCoordinator;
use ::handy_keys::{Hotkey, KeyboardListener, Modifiers};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[derive(Debug, PartialEq, Eq)]
enum Edge {
    Tap(String),
    Hold(String, Instant),
    Release(String),
    Interrupt(Instant),
}

struct Candidate {
    binding: String,
    pressed: Instant,
    delay: Option<Duration>,
    started: bool,
    can_tap: bool,
}

#[derive(Default)]
struct Gestures {
    shortcuts: BTreeMap<String, Modifiers>,
    current: Option<Candidate>,
    // After any ordinary key, do not infer a shortcut from the remaining
    // modifiers when a user releases the chord one key at a time.
    suppressed: bool,
}

impl Gestures {
    fn register(&mut self, id: &str, hotkey: Hotkey) {
        self.shortcuts.insert(id.to_string(), hotkey.modifiers);
    }

    fn interrupt(&mut self) -> Option<Edge> {
        let active = self.current.take()?;
        active.started.then_some(Edge::Interrupt(active.pressed))
    }

    fn input(
        &mut self,
        mods: Modifiers,
        pressed: bool,
        modifier: bool,
        now: Instant,
    ) -> Option<Edge> {
        if self.suppressed || !modifier {
            self.suppressed = !mods.is_empty();
            return self.interrupt();
        }
        if !pressed {
            self.suppressed = !mods.is_empty();
            let active = self.current.take()?;
            return if active.started {
                Some(Edge::Release(active.binding))
            } else if active.can_tap {
                Some(Edge::Tap(active.binding))
            } else {
                None
            };
        }
        let interrupted = self.interrupt();
        // Only select a new mode on a down edge. Releasing Command must
        // never re-arm Light while Option is still physically held.
        if let Some((id, _)) = self.shortcuts.iter().find(|(_, mask)| mask.matches(mods)) {
            self.current = Some(Candidate {
                binding: id.clone(),
                pressed: now,
                delay: None,
                started: false,
                can_tap: true,
            });
        }
        interrupted
    }

    fn advance(&mut self, now: Instant, secure: bool) -> Option<Edge> {
        if secure {
            self.suppressed |= self.current.is_some();
            return self.interrupt();
        }
        let active = self.current.as_mut()?;
        if active.started || now.duration_since(active.pressed) < active.delay? {
            return None;
        }
        active.started = true;
        Some(Edge::Hold(active.binding.clone(), active.pressed))
    }

    fn arm(&mut self, mode: ShortcutActivation, threshold: Duration) {
        if let Some(active) = self.current.as_mut() {
            active.can_tap = mode != ShortcutActivation::PushToTalk;
            active.delay = match mode {
                ShortcutActivation::Toggle => None,
                // Allow the second modifier (or an ordinary key) to arrive
                // before opening the microphone even in push-to-talk mode.
                ShortcutActivation::PushToTalk => Some(Duration::from_millis(150)),
                ShortcutActivation::HoldOrToggle => Some(threshold),
            };
        }
    }
}

#[derive(Default)]
pub(super) struct ModifierListener {
    listener: Option<KeyboardListener>,
    gestures: Gestures,
}

impl ModifierListener {
    pub(super) fn register(&mut self, id: &str, binding: &str) -> Result<bool, String> {
        if !crate::transcription_coordinator::is_transcribe_binding(id) {
            return Ok(false);
        }
        let key: Hotkey = binding
            .parse()
            .map_err(|e| format!("Invalid shortcut: {e}"))?;
        if key.key.is_some() {
            return Ok(false);
        }
        if self.listener.is_none() {
            self.listener = Some(
                KeyboardListener::new()
                    .map_err(|e| format!("Modifier listener unavailable: {e}"))?,
            );
        }
        self.gestures.register(id, key);
        Ok(true)
    }

    pub(super) fn unregister(&mut self, app: &AppHandle, id: &str) {
        self.gestures.shortcuts.remove(id);
        if self
            .gestures
            .current
            .as_ref()
            .is_some_and(|g| g.binding == id)
        {
            self.gestures.suppressed = true;
            Self::dispatch(app, self.gestures.interrupt());
        }
        if self.gestures.shortcuts.is_empty() {
            self.listener = None;
            self.gestures = Gestures::default();
        }
    }

    fn dispatch(app: &AppHandle, edge: Option<Edge>) {
        let Some(edge) = edge else { return };
        let Some(c) = app.try_state::<TranscriptionCoordinator>() else {
            return;
        };
        match edge {
            Edge::Interrupt(at) => c.interrupt_modifier(at),
            Edge::Hold(id, at) => c.modifier_input(&id, at, true, false),
            Edge::Release(id) => c.modifier_input(&id, Instant::now(), false, false),
            Edge::Tap(id) => c.modifier_input(&id, Instant::now(), true, true),
        }
    }

    pub(super) fn poll(&mut self, app: &AppHandle) {
        let Some(listener) = &self.listener else {
            return;
        };
        while let Some(event) = listener.try_recv() {
            let now = Instant::now();
            let modifier =
                event.changed_modifier.is_some() && !crate::secure_input::is_enabled_now();
            Self::dispatch(
                app,
                self.gestures
                    .input(event.modifiers, event.is_key_down, modifier, now),
            );
            if modifier && event.is_key_down && self.gestures.current.is_some() {
                let settings = crate::settings::get_settings(app);
                let recording = app
                    .try_state::<std::sync::Arc<crate::managers::audio::AudioRecordingManager>>()
                    .is_some_and(|audio| audio.is_recording());
                let mode = if recording {
                    ShortcutActivation::Toggle
                } else {
                    settings.shortcut_activation
                };
                self.gestures
                    .arm(mode, Duration::from_millis(settings.hold_threshold_ms));
            }
        }
        if self.gestures.current.is_some() {
            Self::dispatch(
                app,
                self.gestures
                    .advance(Instant::now(), crate::secure_input::is_enabled_now()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OPT: Modifiers = Modifiers::OPT_LEFT;
    const CMD: Modifiers = Modifiers::CMD_RIGHT;
    const NONE: Modifiers = Modifiers::empty();
    const WAIT: Duration = Duration::from_millis(300);
    fn configured() -> Gestures {
        let mut g = Gestures::default();
        g.register("transcribe_raw", "option".parse().unwrap());
        g.register("transcribe", "option+command".parse().unwrap());
        g
    }
    #[test]
    fn option_tap_and_both_chord_orders() {
        let now = Instant::now();
        let mut g = configured();
        assert_eq!(g.input(OPT, true, true, now), None);
        assert_eq!(
            g.input(NONE, false, true, now),
            Some(Edge::Tap("transcribe_raw".into()))
        );
        for first in [OPT, CMD] {
            for last in [CMD, OPT] {
                assert_eq!(g.input(first, true, true, now), None);
                assert_eq!(g.input(OPT | CMD, true, true, now), None);
                assert_eq!(
                    g.input(last, false, true, now),
                    Some(Edge::Tap("transcribe".into()))
                );
                assert_eq!(g.input(NONE, false, true, now), None);
            }
        }
    }
    #[test]
    fn hold_typing_and_secure_cancellation() {
        let now = Instant::now();
        for mods in [OPT, OPT | CMD] {
            let id = if mods == OPT {
                "transcribe_raw"
            } else {
                "transcribe"
            };
            let mut g = configured();
            g.input(mods, true, true, now);
            g.arm(ShortcutActivation::HoldOrToggle, WAIT);
            g.input(mods, true, false, now);
            assert_eq!(g.advance(now + WAIT, false), None);
            assert_eq!(g.input(NONE, false, true, now + WAIT), None);
            for secure in [false, true] {
                g.input(mods, true, true, now);
                g.arm(ShortcutActivation::HoldOrToggle, WAIT);
                assert_eq!(
                    g.advance(now + WAIT, false),
                    Some(Edge::Hold(id.into(), now))
                );
                let interrupted = if secure {
                    g.advance(now + WAIT, true)
                } else {
                    g.input(mods, true, false, now + WAIT)
                };
                assert_eq!(interrupted, Some(Edge::Interrupt(now)));
                assert_eq!(g.input(NONE, false, true, now + WAIT), None);
            }
            g.input(mods, true, true, now);
            g.arm(ShortcutActivation::HoldOrToggle, WAIT);
            assert_eq!(
                g.advance(now + WAIT, false),
                Some(Edge::Hold(id.into(), now))
            );
            assert_eq!(
                g.input(NONE, false, true, now + WAIT),
                Some(Edge::Release(id.into()))
            );
        }
    }

    #[test]
    fn toggle_and_push_to_talk_keep_distinct_semantics() {
        let now = Instant::now();
        let mut g = configured();
        g.input(OPT, true, true, now);
        g.arm(ShortcutActivation::Toggle, WAIT);
        assert_eq!(g.advance(now + WAIT, false), None);
        assert_eq!(
            g.input(NONE, false, true, now + WAIT),
            Some(Edge::Tap("transcribe_raw".into()))
        );
        g.input(OPT, true, true, now);
        g.arm(ShortcutActivation::PushToTalk, WAIT);
        assert_eq!(g.input(NONE, false, true, now), None);
        g.input(OPT, true, true, now);
        g.arm(ShortcutActivation::PushToTalk, WAIT);
        assert_eq!(
            g.advance(now + WAIT, false),
            Some(Edge::Hold("transcribe_raw".into(), now))
        );
        assert_eq!(
            g.input(NONE, false, true, now + WAIT),
            Some(Edge::Release("transcribe_raw".into()))
        );
    }
    #[test]
    fn pressing_a_letter_owns_the_rest_of_the_chord() {
        let now = Instant::now();
        let mut g = configured();
        g.input(OPT, true, true, now);
        g.input(OPT, true, false, now);
        g.input(OPT, false, false, now);
        g.input(OPT | CMD, true, true, now);
        assert_eq!(g.input(OPT, false, true, now), None);
        assert_eq!(g.input(NONE, false, true, now), None);
        g.input(OPT, true, true, now);
        assert_eq!(
            g.input(NONE, false, true, now),
            Some(Edge::Tap("transcribe_raw".into()))
        );
    }
}
