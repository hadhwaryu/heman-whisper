//! Observe modifier-only shortcuts passively so Option and Shift still reach
//! other apps. A brief chord window lets Option+letter cancel a pending tap.
//! Only modifier state is retained, never ordinary keys.
use crate::{settings::get_settings, TranscriptionCoordinator};
use ::handy_keys::{Hotkey, KeyEvent, Modifiers};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const LIGHT: &str = "transcribe";
const SMART: &str = "transcribe_with_post_process";
const CHORD_WINDOW: Duration = Duration::from_millis(120);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Tap(&'static str, Instant),
    Down(&'static str, Instant),
    Up(&'static str),
    Upgrade,
    StartAndUpgrade(Instant),
}

struct Gesture {
    id: &'static str,
    release: Modifiers,
    pressed: Instant,
    started: bool,
}

#[derive(Default)]
pub(super) struct ModifierShortcuts {
    bindings: HashMap<&'static str, (Modifiers, String)>,
    gesture: Option<Gesture>,
    light_registered: bool,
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

    pub(super) fn unregister(&mut self, id: &str) {
        if id == LIGHT {
            self.light_registered = false;
        }
        self.bindings.remove(id);
        if self.gesture.as_ref().is_some_and(|g| g.id == id) {
            self.gesture = None;
        }
    }

    pub(super) fn flush(&mut self, now: Instant) -> Option<Action> {
        let gesture = self.gesture.as_mut()?;
        if !gesture.started && now.duration_since(gesture.pressed) >= CHORD_WINDOW {
            gesture.started = true;
            return Some(Action::Down(gesture.id, gesture.pressed));
        }
        None
    }

    pub(super) fn input(&mut self, event: KeyEvent, now: Instant) -> Option<Action> {
        let shift = self.light_registered
            && event
                .changed_modifier
                .is_some_and(|m| m.intersects(Modifiers::SHIFT));
        if !event.is_key_down {
            let g = self.gesture.as_ref()?;
            if !event
                .changed_modifier
                .is_some_and(|m| g.release.intersects(m))
            {
                return None;
            }
            let g = self.gesture.take()?;
            return Some(if g.started {
                Action::Up(g.id)
            } else {
                Action::Tap(g.id, g.pressed)
            });
        }

        if self.gesture.as_ref().is_some_and(|g| g.started) {
            return shift.then_some(Action::Upgrade);
        }
        if event.key.is_some() {
            self.gesture = None;
            return None;
        }
        if let Some((&id, (mods, _))) = self
            .bindings
            .iter()
            .find(|(_, (mods, _))| mods.matches(event.modifiers))
        {
            // Shift selects Smart, but releasing it must not end an Option hold.
            let release = if id == SMART && !(*mods - Modifiers::SHIFT).is_empty() {
                *mods - Modifiers::SHIFT
            } else {
                *mods
            };
            self.gesture = Some(Gesture {
                id,
                release,
                pressed: now,
                started: false,
            });
            return None;
        }
        if shift {
            // A customized Smart binding can differ from Shift + base.
            if let Some(g) = self.gesture.as_mut() {
                if g.id == LIGHT {
                    g.started = true;
                    return Some(Action::StartAndUpgrade(g.pressed));
                }
            }
            return Some(Action::Upgrade);
        }
        self.gesture = None;
        None
    }

    pub(super) fn dispatch(&self, app: &AppHandle, action: Action, now: Instant) {
        let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() else {
            return;
        };
        let id = match action {
            Action::Upgrade => {
                coordinator.upgrade();
                return;
            }
            Action::StartAndUpgrade(_) => LIGHT,
            Action::Down(id, _) | Action::Tap(id, _) | Action::Up(id) => id,
        };
        let Some((_, shortcut)) = self.bindings.get(id) else {
            return;
        };
        let settings = get_settings(app);
        let send = |pressed, at| {
            coordinator.send_input_at(
                id,
                shortcut,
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
            Action::StartAndUpgrade(at) => {
                send(true, at);
                coordinator.upgrade();
            }
            Action::Down(_, at) => send(true, at),
            Action::Up(_) => send(false, now),
            Action::Upgrade => unreachable!(),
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
    fn cleanup_shortcuts_suspension_discards_pending_input_and_shift() {
        let mut keys = defaults();
        let now = Instant::now();
        keys.input(event(M::OPT_LEFT, M::OPT_LEFT, true), now);
        keys.unregister(LIGHT);
        keys.unregister(SMART);
        assert_eq!(keys.flush(now + Duration::from_secs(1)), None);
        assert_eq!(keys.input(event(M::empty(), M::OPT_LEFT, false), now), None);
        assert_eq!(
            keys.input(event(M::SHIFT_LEFT, M::SHIFT_LEFT, true), now),
            None
        );
    }

    fn defaults() -> ModifierShortcuts {
        let mut keys = ModifierShortcuts::default();
        assert!(keys.register(LIGHT, "option"));
        assert!(keys.register(SMART, "option+shift"));
        keys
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
}
