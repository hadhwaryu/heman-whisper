//! Observe modifier-only shortcuts passively so modifier keys still reach
//! other apps. Defer taps until release and cancel holds that become chords.
//! Only modifier state is retained, never ordinary keys.
use crate::{
    settings::{get_settings, ShortcutActivation},
    TranscriptionCoordinator,
};
use ::handy_keys::{Hotkey, KeyEvent, Modifiers};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const LIGHT: &str = "transcribe";
const SMART: &str = "transcribe_with_post_process";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Tap(&'static str, Instant),
    Down(&'static str, Instant),
    Up(&'static str),
    Switch(&'static str, Instant),
    EndPair(&'static str, Instant),
    Upgrade,
    CancelChord(Instant),
}

const PAIR: Modifiers = Modifiers::CTRL.union(Modifiers::OPT);

struct Gesture {
    id: &'static str,
    release: Modifiers,
    // Physical keys in a default two-key hold, distinct from a custom chord.
    paired: Option<Modifiers>,
    cancel: Option<Modifiers>,
    pressed: Instant,
    selected_at: Instant,
    started: bool,
    hold_after: Option<Duration>,
    alias: Option<Modifiers>,
}

#[derive(Default)]
pub(super) struct ModifierShortcuts {
    bindings: HashMap<&'static str, (Modifiers, String)>,
    gesture: Option<Gesture>,
    // Preserve the preview across the coordinator handoff. The overlay
    // generation protects actual capture. Expire if start was rejected.
    preview_handoff: Option<(bool, Instant)>,
    light_registered: bool,
    // A typing chord owns its modifiers until release, even after key-up.
    typing_chord: bool,
    wait_for_release: bool,
}

impl ModifierShortcuts {
    pub(super) fn register(&mut self, id: &str, shortcut: &str) -> bool {
        let id = match id {
            LIGHT => LIGHT,
            SMART => SMART,
            _ => return false,
        };
        let Ok(key) = shortcut.parse::<Hotkey>() else {
            return false;
        };
        if id == LIGHT {
            self.light_registered = true;
        }
        if key.key.is_some() {
            return false;
        }
        self.bindings
            .insert(id, (key.modifiers, shortcut.to_string()));
        true
    }

    pub(super) fn unregister(&mut self, id: &str) -> Option<Action> {
        if id == LIGHT {
            self.light_registered = false;
        }
        self.bindings.remove(id);
        // Suspension can hide the release from this binding. Cancel only
        // its active hold, and ignore the rest of this chord after rebinding.
        if self.gesture.as_ref().is_some_and(|g| {
            g.id == id
                || (g.paired.is_some() && matches!(id, LIGHT | SMART))
                || (id == LIGHT && g.alias.is_some())
        }) {
            self.wait_for_release = true;
            return self.interrupt();
        }
        None
    }

    pub(super) fn arm_new_gesture(&mut self, app: &AppHandle, now: Instant) {
        if !self.gesture.as_ref().is_some_and(|g| g.selected_at == now) {
            return;
        }
        let settings = get_settings(app);
        let recording = app
            .try_state::<std::sync::Arc<crate::managers::audio::AudioRecordingManager>>()
            .is_some_and(|audio| audio.is_recording());
        self.arm(
            settings.shortcut_activation,
            Duration::from_millis(settings.hold_threshold_ms),
            recording,
            settings
                .bindings
                .get("cancel")
                .map(|b| b.current_binding.as_str()),
        );
    }

    fn arm(
        &mut self,
        mode: ShortcutActivation,
        threshold: Duration,
        recording: bool,
        cancel: Option<&str>,
    ) {
        let Some(g) = self.gesture.as_mut() else {
            return;
        };
        g.cancel = cancel
            .and_then(|s| s.parse::<Hotkey>().ok())
            .filter(|k| k.key.is_none())
            .map(|k| k.modifiers);
        if g.alias
            .zip(g.cancel)
            .is_some_and(|(alias, cancel)| cancel.matches(alias))
        {
            self.gesture = None;
            return;
        }
        // Never use an in-progress Option chord to end an existing locked take.
        g.hold_after = match mode {
            _ if recording => None,
            ShortcutActivation::Toggle => None,
            // Give the second key a chance to select Smart before Option
            // starts a push-to-talk take. Shift upgrades remain immediate.
            ShortcutActivation::PushToTalk
                if g.id == LIGHT
                    && self.bindings.get(SMART).is_some_and(|(mods, _)| {
                        mods.intersects(Modifiers::CMD) && (*mods - Modifiers::CMD) == g.release
                    }) =>
            {
                Some(Duration::from_millis(150))
            }
            ShortcutActivation::PushToTalk => Some(Duration::ZERO),
            ShortcutActivation::HoldOrToggle => Some(threshold),
        };
    }

    // Secure Event Input hides ordinary keys. A visible Option edge may be
    // part of typing, so quarantine the entire chord through its last release.
    fn interrupt(&mut self) -> Option<Action> {
        self.preview_handoff = None;
        self.typing_chord = false;
        let gesture = self.gesture.take()?;
        gesture
            .started
            .then_some(Action::CancelChord(gesture.pressed))
    }

    pub(super) fn observe(
        &mut self,
        event: KeyEvent,
        now: Instant,
        secure: bool,
    ) -> Option<Action> {
        if secure || self.wait_for_release {
            self.wait_for_release = !event.modifiers.is_empty();
            return self.interrupt();
        }
        self.input(event, now)
    }

    pub(super) fn tick(&mut self, now: Instant, secure: bool) -> Option<Action> {
        if secure {
            self.wait_for_release |= self.gesture.is_some() || self.typing_chord;
            return self.interrupt();
        }
        if self.preview_handoff.is_some_and(|(_, until)| now >= until) {
            self.preview_handoff = None;
        }
        self.flush(now)
    }

    // The press timestamp owns provisional audio until dispatch or rejection.
    pub(super) fn provisional_press(&self) -> Option<Instant> {
        self.gesture
            .as_ref()
            .filter(|g| !g.started)
            .map(|g| g.pressed)
    }

    pub(super) fn pending_preview(&self) -> Option<bool> {
        self.gesture
            .as_ref()
            .filter(|g| !g.started && g.hold_after.is_some())
            .map(|g| g.id == SMART)
            .or_else(|| self.preview_handoff.map(|(smart, _)| smart))
    }

    fn flush(&mut self, now: Instant) -> Option<Action> {
        let gesture = self.gesture.as_mut()?;
        if !gesture.started && now.duration_since(gesture.pressed) >= gesture.hold_after? {
            gesture.started = true;
            self.preview_handoff = Some((gesture.id == SMART, now + Duration::from_secs(1)));
            return Some(Action::Down(gesture.id, gesture.pressed));
        }
        None
    }

    fn input(&mut self, event: KeyEvent, now: Instant) -> Option<Action> {
        let shift = self.light_registered
            && event
                .changed_modifier
                .is_some_and(|m| m.intersects(Modifiers::SHIFT));
        // Ignore further presses until the typing chord has fully ended.
        // A nonmodifier Light hotkey is owned by the physical key handler,
        // so let Shift upgrade that take without arming a new gesture.
        if self.typing_chord {
            self.typing_chord = !event.modifiers.is_empty();
            return (shift && event.is_key_down && !self.bindings.contains_key(LIGHT))
                .then_some(Action::Upgrade);
        }
        self.typing_chord = event.key.is_some() && event.is_key_down && !event.modifiers.is_empty();
        if !event.is_key_down {
            let g = self.gesture.as_mut()?;
            if !event
                .changed_modifier
                .is_some_and(|m| g.release.intersects(m))
            {
                return None;
            }
            if g.paired.is_some() {
                if event.modifiers.intersects(PAIR) {
                    g.paired = Some(event.modifiers & PAIR);
                    return None;
                }
                let g = self.gesture.take()?;
                if g.started {
                    return Some(Action::EndPair(g.id, g.pressed));
                }
                // A quick Control+Option chord must never latch the microphone.
                return (now.duration_since(g.pressed) >= g.hold_after?)
                    .then_some(Action::Tap(g.id, g.pressed));
            }
            let g = self.gesture.take()?;
            return Some(if g.started {
                Action::Up(g.id)
            } else {
                if g.hold_after.is_some() {
                    self.preview_handoff = Some((g.id == SMART, now + Duration::from_secs(1)));
                }
                Action::Tap(g.id, g.pressed)
            });
        }

        if let Some(g) = self.gesture.as_mut() {
            // Only the two standalone Mac defaults can share a hold. Keep
            // the original provisional capture when the second key arrives early.
            if g.hold_after.is_some()
                && event.key.is_none()
                && !g.cancel.is_some_and(|key| key.matches(event.modifiers))
                && self
                    .bindings
                    .get(LIGHT)
                    .is_some_and(|b| b.0 == Modifiers::CTRL)
                && self
                    .bindings
                    .get(SMART)
                    .is_some_and(|b| b.0 == Modifiers::OPT)
            {
                let down = event.modifiers - Modifiers::SHIFT;
                if event.changed_modifier.is_some_and(|m| m.intersects(PAIR))
                    && (down - PAIR).is_empty()
                {
                    // Ignore duplicate down events while one mode key is held.
                    if !PAIR.matches(down) {
                        return None;
                    }
                    let previous = g.paired.replace(down).unwrap_or(g.release);
                    g.release = PAIR;
                    if PAIR.matches(previous) {
                        return None;
                    }
                    g.id = if g.id == LIGHT { SMART } else { LIGHT };
                    return g.started.then_some(Action::Switch(g.id, g.pressed));
                }
                if shift && (g.started || g.paired.is_some()) {
                    if g.id == SMART || crate::actions::live_edit::focused() {
                        return None;
                    }
                    // Shift selects the same effective mode before or after
                    // capture starts. Control still owns the physical release.
                    g.paired.get_or_insert(down);
                    g.id = SMART;
                    return g.started.then_some(Action::Switch(SMART, g.pressed));
                }
            }
        }
        self.preview_handoff = None;
        if self.gesture.as_ref().is_some_and(|g| g.started) {
            let smart_chord = event.key.is_none()
                && self.gesture.as_ref().is_some_and(|g| g.id == LIGHT)
                && self
                    .bindings
                    .get(SMART)
                    .is_some_and(|(mods, _)| mods.matches(event.modifiers));
            if shift || smart_chord {
                return Some(Action::Upgrade);
            }
            return self.gesture.take().map(|g| Action::CancelChord(g.pressed));
        }
        if event.key.is_some() {
            self.gesture = None;
            return None;
        }
        // Legacy bindings can overlap. Match Light first in the same
        // order as keyed shortcuts, independent of hash iteration order.
        let explicit = [LIGHT, SMART].into_iter().find_map(|id| {
            let (mods, _) = self.bindings.get(id)?;
            mods.matches(event.modifiers).then_some((id, *mods, None))
        });
        // Shift + base remains available when a legacy custom secondary key
        // was migrated. An explicit assignment always has priority.
        let matched = explicit.or_else(|| {
            let (base, _) = self.bindings.get(LIGHT)?;
            let alias = *base | Modifiers::SHIFT;
            (!base.intersects(Modifiers::SHIFT) && alias.matches(event.modifiers)).then_some((
                SMART,
                alias,
                Some(event.modifiers),
            ))
        });
        if let Some((id, mods, alias)) = matched {
            let release = if id == SMART && !(mods - Modifiers::SHIFT).is_empty() {
                mods - Modifiers::SHIFT
            } else {
                mods
            };
            // Adding Shift changes the mode, not the start of the hold.
            // Keep selection time separate for conflict and activation checks.
            let pressed = self
                .gesture
                .as_ref()
                .filter(|g| g.id == LIGHT && id == SMART && shift && g.release.intersects(release))
                .map_or(now, |g| g.pressed);
            self.gesture = Some(Gesture {
                id,
                release,
                paired: None,
                cancel: None,
                pressed,
                selected_at: now,
                started: false,
                hold_after: None,
                alias,
            });
            return None;
        }
        self.gesture = None;
        shift.then_some(Action::Upgrade)
    }

    pub(super) fn dispatch(&self, app: &AppHandle, action: Action, now: Instant) {
        let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() else {
            return;
        };
        let id = match action {
            Action::Upgrade => {
                if !crate::actions::live_edit::focused() {
                    coordinator.upgrade();
                }
                return;
            }
            Action::CancelChord(at) => {
                coordinator.cancel_chord(at);
                return;
            }
            Action::Switch(id, _)
            | Action::EndPair(id, _)
            | Action::Down(id, _)
            | Action::Tap(id, _)
            | Action::Up(id) => id,
        };
        let shortcut = match self.bindings.get(id) {
            Some((_, key)) => key.clone(),
            None if id == SMART => {
                let Some((_, base)) = self.bindings.get(LIGHT) else {
                    return;
                };
                format!("shift+{base}")
            }
            _ => return,
        };
        let settings = get_settings(app);
        let send = |pressed, at| {
            coordinator.send_input_at(
                id,
                &shortcut,
                pressed,
                settings.shortcut_activation,
                Duration::from_millis(settings.hold_threshold_ms),
                at,
            )
        };
        match action {
            Action::Tap(_, at) => {
                send(true, at);
                send(false, now);
            }
            Action::Switch(_, owner) | Action::EndPair(_, owner) => {
                coordinator.held_mode(
                    owner,
                    id,
                    &shortcut,
                    matches!(action, Action::Switch(..)),
                    now,
                );
            }
            Action::Down(_, at) => send(true, at),
            Action::Up(_) => send(false, now),
            Action::Upgrade | Action::CancelChord(_) => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::handy_keys::Key;
    use Modifiers as M;

    fn event(modifiers: M, changed: M, down: bool) -> KeyEvent {
        KeyEvent {
            modifiers,
            key: None,
            is_key_down: down,
            changed_modifier: Some(changed),
        }
    }

    #[test]
    fn suspension_cancels_only_the_started_modifier_hold_once() {
        let at = Instant::now();
        for (owner, other, mods) in [
            (LIGHT, SMART, M::OPT_LEFT),
            (SMART, LIGHT, M::OPT_LEFT | M::SHIFT_RIGHT),
        ] {
            let mut keys = defaults();
            keys.observe(event(mods, M::OPT_LEFT, true), at, false);
            keys.arm(ShortcutActivation::PushToTalk, Duration::ZERO, false, None);
            assert_eq!(keys.tick(at, false), Some(Action::Down(owner, at)));
            assert_eq!(keys.unregister(other), None);
            assert_eq!(keys.unregister(owner), Some(Action::CancelChord(at)));
            assert_eq!(keys.unregister(owner), None);
            keys.register(LIGHT, "option");
            keys.register(SMART, "option+shift");
            assert_eq!(
                keys.observe(event(M::empty(), M::OPT_LEFT, false), at, false),
                None
            );
            keys.observe(event(M::OPT_LEFT, M::OPT_LEFT, true), at, false);
            assert_eq!(
                keys.observe(event(M::empty(), M::OPT_LEFT, false), at, false),
                Some(Action::Tap(LIGHT, at))
            );
        }
    }

    #[test]
    fn cleanup_shortcuts_suspension_discards_pending_input_and_shift() {
        let mut keys = defaults();
        let now = Instant::now();
        keys.input(event(M::OPT_LEFT, M::OPT_LEFT, true), now);
        assert_eq!(keys.unregister(LIGHT), None);
        assert_eq!(keys.unregister(SMART), None);
        assert_eq!(keys.flush(now + Duration::from_secs(1)), None);
        assert_eq!(keys.input(event(M::empty(), M::OPT_LEFT, false), now), None);
        assert_eq!(
            keys.input(event(M::SHIFT_LEFT, M::SHIFT_LEFT, true), now),
            None
        );
    }

    #[test]
    fn cleanup_shortcuts_shift_alias_survives_custom_smart_in_either_order() {
        let at = Instant::now();
        let opt = M::OPT_RIGHT;
        let shift = M::SHIFT_LEFT;
        for (first, second) in [(opt, shift), (shift, opt)] {
            let mut keys = ModifierShortcuts::default();
            keys.register(LIGHT, "option");
            keys.register(SMART, "f14");
            keys.input(event(first, first, true), at);
            assert_eq!(keys.input(event(first | second, second, true), at), None);
            assert_eq!(
                keys.input(event(shift, opt, false), at),
                Some(Action::Tap(SMART, at))
            );
        }
    }

    #[test]
    fn cleanup_shortcuts_delayed_option_letter_must_not_lock_a_recording() {
        let mut keys = defaults();
        let now = Instant::now();
        keys.input(event(M::OPT_LEFT, M::OPT_LEFT, true), now);
        keys.arm(
            ShortcutActivation::HoldOrToggle,
            Duration::from_millis(300),
            false,
            None,
        );
        let later = now + Duration::from_millis(150);
        assert_eq!(keys.flush(later), None);
        assert_eq!(keys.input(letter(), later), None);
        assert_eq!(
            keys.input(
                event(M::empty(), M::OPT_LEFT, false),
                now + Duration::from_millis(200)
            ),
            None
        );
    }

    #[test]
    fn typing_chord_cannot_rearm_until_option_is_released() {
        let mut keys = defaults();
        let at = Instant::now();
        let opt = M::OPT_LEFT;
        let shift = M::SHIFT_LEFT;
        for input in [
            event(opt, opt, true),
            letter(),
            KeyEvent {
                is_key_down: false,
                ..letter()
            },
            event(opt | shift, shift, true),
            event(shift, opt, false),
            event(M::empty(), shift, false),
        ] {
            assert_eq!(keys.input(input, at), None);
        }
        keys.input(event(opt, opt, true), at);
        assert_eq!(
            keys.input(event(M::empty(), opt, false), at),
            Some(Action::Tap(LIGHT, at))
        );
    }

    #[test]
    fn held_nonmodifier_shortcut_still_accepts_shift_upgrade() {
        let mut keys = ModifierShortcuts::default();
        let at = Instant::now();
        assert!(!keys.register(LIGHT, "ctrl+a"));
        keys.input(
            KeyEvent {
                modifiers: M::CTRL_LEFT,
                ..letter()
            },
            at,
        );
        assert_eq!(
            keys.input(
                event(M::CTRL_LEFT | M::SHIFT_RIGHT, M::SHIFT_RIGHT, true),
                at
            ),
            Some(Action::Upgrade)
        );
    }

    #[test]
    fn pending_shift_upgrade_preserves_original_hold_threshold() {
        let at = Instant::now();
        let delay = Duration::from_millis;
        let opt = M::OPT_LEFT;
        let shift = M::SHIFT_RIGHT;
        for custom in [false, true] {
            let mut keys = defaults();
            if custom {
                assert_eq!(keys.unregister(SMART), None);
                keys.register(SMART, "f14");
            }
            keys.input(event(opt, opt, true), at);
            keys.arm(ShortcutActivation::HoldOrToggle, delay(300), false, None);
            keys.input(event(opt | shift, shift, true), at + delay(250));
            keys.arm(ShortcutActivation::HoldOrToggle, delay(300), false, None);
            assert_eq!(keys.flush(at + delay(299)), None);
            assert_eq!(keys.flush(at + delay(300)), Some(Action::Down(SMART, at)));
            assert_eq!(keys.input(event(opt, shift, false), at + delay(350)), None);
            assert_eq!(
                keys.input(event(M::empty(), opt, false), at + delay(450)),
                Some(Action::Up(SMART))
            );
        }
    }

    #[test]
    fn secure_input_hides_letters_so_modifier_edges_must_not_start_or_upgrade() {
        let at = Instant::now();
        let opt = M::OPT_LEFT;
        let shift = M::SHIFT_RIGHT;
        let mut keys = defaults();
        // Option+A looks like an Option tap when macOS hides the letter.
        assert_eq!(keys.observe(event(opt, opt, true), at, true), None);
        assert_eq!(keys.tick(at + Duration::from_secs(1), true), None);
        assert_eq!(
            keys.observe(event(opt | shift, shift, true), at, true),
            None
        );
        assert_eq!(keys.observe(event(opt, shift, false), at, false), None);
        assert_eq!(keys.observe(event(M::empty(), opt, false), at, false), None);
        assert_eq!(keys.observe(event(opt, opt, true), at, false), None);
        assert_eq!(
            keys.observe(event(M::empty(), opt, false), at, false),
            Some(Action::Tap(LIGHT, at))
        );
    }

    #[test]
    fn secure_input_interrupts_pending_and_started_modifier_holds() {
        let at = Instant::now();
        let opt = M::OPT_LEFT;
        for started in [false, true] {
            let mut keys = defaults();
            keys.observe(event(opt, opt, true), at, false);
            keys.arm(ShortcutActivation::PushToTalk, Duration::ZERO, false, None);
            if started {
                assert_eq!(keys.tick(at, false), Some(Action::Down(LIGHT, at)));
            }
            assert_eq!(
                keys.tick(at, true),
                started.then_some(Action::CancelChord(at))
            );
            assert_eq!(keys.tick(at, true), None);
            assert_eq!(
                keys.observe(event(opt | M::SHIFT_LEFT, M::SHIFT_LEFT, true), at, false),
                None
            );
            assert_eq!(keys.observe(event(M::empty(), opt, false), at, false), None);
        }
    }

    fn letter() -> KeyEvent {
        KeyEvent {
            modifiers: M::OPT_LEFT,
            key: Some(Key::A),
            is_key_down: true,
            changed_modifier: None,
        }
    }

    #[test]
    fn cleanup_shortcuts_held_chords_cancel_only_the_started_take() {
        for mode in [
            ShortcutActivation::PushToTalk,
            ShortcutActivation::HoldOrToggle,
            ShortcutActivation::Toggle,
        ] {
            for active in [true, false] {
                let mut keys = defaults();
                let now = Instant::now();
                keys.input(event(M::OPT_LEFT, M::OPT_LEFT, true), now);
                keys.arm(mode, Duration::from_millis(300), active, None);
                let later = now + Duration::from_secs(1);
                let started = !active && mode != ShortcutActivation::Toggle;
                assert_eq!(
                    keys.flush(later),
                    started.then_some(Action::Down(LIGHT, now))
                );
                assert_eq!(
                    keys.input(letter(), later),
                    started.then_some(Action::CancelChord(now))
                );
                assert_eq!(
                    keys.input(event(M::empty(), M::OPT_LEFT, false), later),
                    None
                );
            }
        }
    }

    #[test]
    fn cleanup_shortcuts_cancel_has_priority_over_derived_alias() {
        let mut keys = defaults();
        assert_eq!(keys.unregister(SMART), None);
        keys.register(SMART, "f14");
        let now = Instant::now();
        keys.input(event(M::SHIFT_LEFT | M::OPT_LEFT, M::OPT_LEFT, true), now);
        keys.arm(
            ShortcutActivation::HoldOrToggle,
            Duration::from_millis(300),
            false,
            Some("shift+alt"),
        );
        assert_eq!(
            keys.input(event(M::SHIFT_LEFT, M::OPT_LEFT, false), now),
            None
        );
    }

    #[test]
    fn physical_overlap_in_migrated_bindings_prefers_light() {
        let at = Instant::now();
        for (side, key) in [("option_left", M::OPT_LEFT), ("option_right", M::OPT_RIGHT)] {
            let mut keys = ModifierShortcuts::default();
            keys.register(SMART, side);
            keys.register(LIGHT, "option");
            keys.input(event(key, key, true), at);
            assert_eq!(
                keys.input(event(M::empty(), key, false), at),
                Some(Action::Tap(LIGHT, at))
            );
        }
    }

    #[test]
    fn preview_survives_confirmed_tap_and_hold_until_capture_or_timeout() {
        for hold in [false, true] {
            let mut keys = defaults();
            let at = Instant::now();
            keys.observe(event(M::OPT_LEFT, M::OPT_LEFT, true), at, false);
            keys.arm(
                ShortcutActivation::HoldOrToggle,
                Duration::from_millis(300),
                false,
                None,
            );
            let now = at + Duration::from_millis(if hold { 300 } else { 60 });
            let action = if hold {
                keys.tick(now, false)
            } else {
                keys.observe(event(M::empty(), M::OPT_LEFT, false), now, false)
            };
            assert!(matches!(action, Some(Action::Tap(..) | Action::Down(..))));
            assert_eq!(keys.pending_preview(), Some(false));
            keys.tick(now + Duration::from_secs(2), false);
            assert_eq!(keys.pending_preview(), None);
        }
    }

    #[test]
    fn provisional_audio_ends_on_typing_or_secure_input() {
        for (key, modifier) in [("ctrl", M::CTRL_LEFT), ("option", M::OPT_RIGHT)] {
            let mut keys = ModifierShortcuts::default();
            keys.register(LIGHT, key);
            let at = Instant::now();
            keys.observe(event(modifier, modifier, true), at, false);
            assert_eq!(keys.provisional_press(), Some(at));
            keys.tick(at, true);
            assert_eq!(keys.provisional_press(), None);
            keys.observe(event(M::empty(), modifier, false), at, false);
            keys.observe(event(modifier, modifier, true), at, false);
            let mut letter = event(modifier, modifier, true);
            letter.key = Some(Key::A);
            letter.changed_modifier = None;
            keys.observe(letter, at, false);
            assert_eq!(keys.provisional_press(), None);
        }
    }

    #[test]
    fn pending_preview_tracks_mode_without_starting_capture() {
        let now = Instant::now();
        let mut keys = defaults();
        for (mods, changed, smart) in [
            (M::OPT_LEFT, M::OPT_LEFT, false),
            (M::OPT_LEFT | M::SHIFT_LEFT, M::SHIFT_LEFT, true),
        ] {
            assert_eq!(keys.observe(event(mods, changed, true), now, false), None);
            keys.arm(
                ShortcutActivation::HoldOrToggle,
                Duration::from_millis(300),
                false,
                None,
            );
            assert_eq!(keys.pending_preview(), Some(smart));
            assert_eq!(keys.tick(now, false), None);
        }
        assert_eq!(keys.tick(now, true), None);
        assert_eq!(keys.pending_preview(), None);
    }

    fn defaults() -> ModifierShortcuts {
        let mut keys = ModifierShortcuts::default();
        assert!(keys.register(LIGHT, "option"));
        assert!(keys.register(SMART, "option+shift"));
        keys
    }

    #[test]
    fn cleanup_shortcuts_fresh_taps_and_copy_paste() {
        let settings = crate::settings::get_default_settings();
        let mut keys = ModifierShortcuts::default();
        for id in [LIGHT, SMART] {
            assert!(keys.register(id, &settings.bindings[id].current_binding));
        }
        let at = Instant::now();
        for (key, id) in [
            (M::CTRL_LEFT, LIGHT),
            (M::CTRL_RIGHT, LIGHT),
            (M::OPT_LEFT, SMART),
            (M::OPT_RIGHT, SMART),
        ] {
            assert_eq!(keys.input(event(key, key, true), at), None);
            assert_eq!(
                keys.input(event(M::empty(), key, false), at),
                Some(Action::Tap(id, at))
            );
        }
        for key in [Key::C, Key::V] {
            let cmd = M::CMD_LEFT;
            keys.input(event(cmd, cmd, true), at);
            assert_eq!(
                keys.input(
                    KeyEvent {
                        modifiers: cmd,
                        key: Some(key),
                        is_key_down: true,
                        changed_modifier: None
                    },
                    at
                ),
                None
            );
            assert_eq!(keys.input(event(M::empty(), cmd, false), at), None);
            assert_eq!(keys.flush(at + Duration::from_secs(1)), None);
        }
    }

    #[test]
    fn cleanup_shortcuts_command_chord_works_either_way_without_light() {
        let at = Instant::now();
        let opt = M::OPT_LEFT;
        let cmd = M::CMD_RIGHT;
        for (first, second) in [(opt, cmd), (cmd, opt)] {
            for (up, last) in [(opt, cmd), (cmd, opt)] {
                let mut keys = defaults();
                keys.register(SMART, "option+command");
                assert_eq!(keys.input(event(first, first, true), at), None);
                keys.arm(ShortcutActivation::PushToTalk, Duration::ZERO, false, None);
                assert_eq!(keys.flush(at + Duration::from_millis(40)), None);
                let next = at + Duration::from_millis(60);
                assert_eq!(keys.input(event(first | second, second, true), next), None);
                keys.arm(ShortcutActivation::PushToTalk, Duration::ZERO, false, None);
                assert!(matches!(keys.flush(next), Some(Action::Down(SMART, _))));
                assert_eq!(
                    keys.input(event(last, up, false), next),
                    Some(Action::Up(SMART))
                );
                assert_eq!(keys.input(event(M::empty(), last, false), next), None);
                keys.input(event(first, first, true), at);
                keys.input(event(first | second, second, true), at);
                assert_eq!(
                    keys.input(event(last, up, false), at),
                    Some(Action::Tap(SMART, at))
                );
                assert_eq!(keys.input(event(M::empty(), last, false), at), None);
            }
        }
    }

    #[test]
    fn cleanup_shortcuts_modifier_order_and_ordinary_typing() {
        let at = Instant::now();
        let opt = M::OPT_LEFT;
        let shift = M::SHIFT_RIGHT;
        for (first, second) in [(opt, shift), (shift, opt)] {
            let mut keys = defaults();
            keys.input(event(first, first, true), at);
            keys.input(event(first | second, second, true), at);
            let action = keys.input(event(opt, shift, false), at);
            assert_eq!(action, None);
            assert_eq!(
                keys.input(event(M::empty(), opt, false), at),
                Some(Action::Tap(SMART, at))
            );
        }
        let mut keys = defaults();
        keys.input(event(opt, opt, true), at);
        keys.input(
            KeyEvent {
                modifiers: opt,
                key: Some(Key::A),
                is_key_down: true,
                changed_modifier: None,
            },
            at,
        );
        assert_eq!(keys.input(event(M::empty(), opt, false), at), None);
        assert_eq!(keys.flush(at + Duration::from_secs(1)), None);
    }

    #[test]
    fn cleanup_shortcuts_upgrade_does_not_restart_or_release_held_option() {
        let mut keys = defaults();
        let at = Instant::now();
        let opt = M::OPT_RIGHT;
        let shift = M::SHIFT_LEFT;
        keys.input(event(opt, opt, true), at);
        keys.arm(
            ShortcutActivation::PushToTalk,
            Duration::from_millis(300),
            false,
            None,
        );
        let held = at + Duration::from_millis(200);
        assert_eq!(keys.flush(held), Some(Action::Down(LIGHT, at)));
        assert_eq!(
            keys.input(event(opt | shift, shift, true), held),
            Some(Action::Upgrade)
        );
        assert_eq!(keys.input(event(opt, shift, false), held), None);
        assert_eq!(
            keys.input(event(M::empty(), opt, false), held),
            Some(Action::Up(LIGHT))
        );
        assert_eq!(
            keys.input(event(shift, shift, true), held),
            Some(Action::Upgrade)
        );
    }

    #[test]
    fn held_modes_wait_for_the_last_release() {
        let mut keys = ModifierShortcuts::default();
        keys.register(LIGHT, "ctrl");
        keys.register(SMART, "option");
        let at = Instant::now();
        let later = at + Duration::from_secs(60);
        let (a, b) = (M::CTRL_LEFT, M::OPT_RIGHT);
        keys.input(event(a, a, true), at);
        keys.arm(
            ShortcutActivation::HoldOrToggle,
            Duration::from_millis(300),
            false,
            None,
        );
        assert_eq!(keys.tick(later, false), Some(Action::Down(LIGHT, at)));
        let change = keys.input(event(a | b, b, true), later);
        assert_eq!(change, Some(Action::Switch(SMART, at)));
        assert_eq!(keys.input(event(b, a, false), later), None);
        assert_eq!(
            keys.input(event(M::empty(), b, false), later),
            Some(Action::EndPair(SMART, at))
        );
    }

    #[test]
    fn held_modes_preserve_custom_chord_release() {
        let mut keys = ModifierShortcuts::default();
        keys.register(LIGHT, "ctrl+option");
        let at = Instant::now();
        let (a, b) = (M::CTRL_LEFT, M::OPT_RIGHT);
        keys.input(event(a | b, b, true), at);
        keys.arm(ShortcutActivation::PushToTalk, Duration::ZERO, false, None);
        assert_eq!(keys.tick(at, false), Some(Action::Down(LIGHT, at)));
        assert_eq!(keys.input(event(a, b, false), at), Some(Action::Up(LIGHT)));
    }

    #[test]
    fn held_modes_repeat_without_restarting_and_cancel_on_typing() {
        for (a, b, start, other) in [
            (M::CTRL_RIGHT, M::OPT_LEFT, LIGHT, SMART),
            (M::OPT_RIGHT, M::CTRL_LEFT, SMART, LIGHT),
        ] {
            let mut keys = ModifierShortcuts::default();
            keys.register(LIGHT, "ctrl");
            keys.register(SMART, "option");
            let at = Instant::now();
            keys.input(event(a, a, true), at);
            keys.arm(
                ShortcutActivation::HoldOrToggle,
                Duration::from_millis(300),
                false,
                None,
            );
            assert_eq!(
                keys.input(event(a | b, b, true), at + Duration::from_millis(100)),
                None
            );
            assert_eq!(keys.provisional_press(), Some(at));
            assert_eq!(keys.pending_preview(), Some(other == SMART));
            let held = at + Duration::from_millis(300);
            assert_eq!(keys.tick(held, false), Some(Action::Down(other, at)));
            for expected in [start, other, start] {
                assert_eq!(keys.input(event(a, b, false), held), None);
                assert_eq!(
                    keys.input(event(a | b, b, true), held),
                    Some(Action::Switch(expected, at))
                );
                assert_eq!(keys.input(event(a | b, b, true), held), None);
            }
            assert_eq!(keys.input(letter(), held), Some(Action::CancelChord(at)));
            assert_eq!(keys.input(event(M::empty(), a, false), held), None);
        }
    }

    #[test]
    fn held_modes_ignore_repeated_down_and_respect_cancel_binding() {
        for (key, other, id) in [
            (M::CTRL_LEFT, M::OPT_RIGHT, LIGHT),
            (M::OPT_LEFT, M::CTRL_RIGHT, SMART),
        ] {
            let mut keys = ModifierShortcuts::default();
            keys.register(LIGHT, "ctrl");
            keys.register(SMART, "option");
            let at = Instant::now();
            keys.input(event(key, key, true), at);
            keys.arm(
                ShortcutActivation::PushToTalk,
                Duration::ZERO,
                false,
                Some("ctrl+option"),
            );
            assert_eq!(keys.tick(at, false), Some(Action::Down(id, at)));
            assert_eq!(keys.input(event(key, key, true), at), None);
            assert_eq!(
                keys.input(event(key | other, other, true), at),
                Some(Action::CancelChord(at))
            );
        }
    }

    #[test]
    fn held_modes_discard_quick_chords_and_cancel_secure_holds() {
        for started in [false, true] {
            let mut keys = ModifierShortcuts::default();
            keys.register(LIGHT, "ctrl");
            keys.register(SMART, "option");
            let at = Instant::now();
            let (a, b) = (M::CTRL_LEFT, M::OPT_RIGHT);
            keys.observe(event(a, a, true), at, false);
            keys.arm(
                ShortcutActivation::HoldOrToggle,
                Duration::from_millis(300),
                false,
                None,
            );
            assert_eq!(keys.observe(event(a | b, b, true), at, false), None);
            let now = if started {
                at + Duration::from_secs(1)
            } else {
                at
            };
            if started {
                assert_eq!(keys.tick(now, false), Some(Action::Down(SMART, at)));
                assert_eq!(keys.tick(now, true), Some(Action::CancelChord(at)));
            }
            assert_eq!(keys.observe(event(a, b, false), now, false), None);
            assert_eq!(keys.observe(event(M::empty(), a, false), now, false), None);
            assert_eq!(keys.tick(now, false), None);
            assert_eq!(keys.provisional_press(), None);
        }
    }

    #[test]
    fn held_modes_option_after_shift_returns_to_light_on_either_side_of_threshold() {
        for early in [true, false] {
            let mut keys = ModifierShortcuts::default();
            keys.register(LIGHT, "ctrl");
            keys.register(SMART, "option");
            let at = Instant::now();
            let threshold = Duration::from_millis(300);
            let held = at + threshold;
            let (ctrl, opt, shift) = (M::CTRL_LEFT, M::OPT_RIGHT, M::SHIFT_LEFT);
            keys.input(event(ctrl, ctrl, true), at);
            keys.arm(ShortcutActivation::HoldOrToggle, threshold, false, None);
            if !early {
                assert_eq!(keys.tick(held, false), Some(Action::Down(LIGHT, at)));
            }
            let when = if early {
                at + Duration::from_millis(150)
            } else {
                held
            };
            let upgrade = keys.input(event(ctrl | shift, shift, true), when);
            if early {
                assert_eq!(upgrade, None);
                keys.arm(ShortcutActivation::HoldOrToggle, threshold, false, None);
            } else {
                assert!(matches!(upgrade, Some(Action::Switch(SMART, _))));
            }
            assert_eq!(keys.input(event(ctrl, shift, false), when), None);
            if early {
                assert_eq!(keys.tick(held, false), Some(Action::Down(SMART, at)));
            }
            assert_eq!(
                keys.input(event(ctrl | opt, opt, true), held),
                Some(Action::Switch(LIGHT, at))
            );
            assert_eq!(keys.input(event(ctrl, opt, false), held), None);
            assert_eq!(
                keys.input(event(M::empty(), ctrl, false), held),
                Some(Action::EndPair(LIGHT, at))
            );
        }
    }
}
