//! Decide whether to swallow Return and finish in the same event callback.
//! The ordinary shortcut listener omits the macOS autorepeat flag. After
//! Secure Input hides a release, a snapshot cannot reconstruct that flag.
use core_foundation_sys::{
    base::CFRelease,
    mach_port::{CFMachPortCreateRunLoopSource, CFMachPortInvalidate, CFMachPortRef},
    runloop::{
        kCFRunLoopDefaultMode, CFRunLoopAddSource, CFRunLoopGetCurrent, CFRunLoopRunInMode,
        CFRunLoopSourceInvalidate,
    },
};
use handy_keys::{Hotkey, Key};
use std::{
    ffi::c_void,
    ptr,
    sync::{Arc, Mutex},
    thread,
    time::Instant,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Pass,
    Swallow,
    Finish,
}
pub(super) enum Edge {
    Down,
    Repeat,
    Up,
}

#[derive(Default)]
pub(super) struct Press(Option<i64>);

impl Press {
    pub(super) fn handle(&mut self, code: i64, edge: Edge, eligible: bool) -> Decision {
        match edge {
            Edge::Down if eligible && self.0.is_none() => {
                self.0 = Some(code);
                Decision::Finish
            }
            // A new physical down supersedes a missing release. A repeat
            // never starts a press, even after a change of modifiers.
            Edge::Down => {
                if self.0 == Some(code) {
                    self.0 = None;
                }
                Decision::Pass
            }
            _ if self.0 != Some(code) => Decision::Pass,
            Edge::Repeat => Decision::Swallow,
            Edge::Up => {
                self.0 = None;
                Decision::Swallow
            }
        }
    }
}

#[derive(Default)]
struct State {
    armed: bool,
    triggered: bool,
    press: Press,
}

pub(super) struct FinishListener {
    pub(super) owner: Instant,
    pub(super) keys: Vec<Hotkey>,
    state: Arc<Mutex<State>>,
}

impl FinishListener {
    pub(super) fn start(owner: Instant, keys: Vec<Hotkey>) -> Option<Self> {
        let state = Arc::new(Mutex::new(State {
            armed: true,
            ..State::default()
        }));
        let context = Context {
            keys: keys.clone(),
            state: state.clone(),
        };
        thread::Builder::new()
            .name("dictation-return".into())
            .spawn(move || context.listen())
            .map_err(|err| log::error!("Enter shortcut unavailable: {err}"))
            .ok()?;
        Some(Self { owner, keys, state })
    }

    pub(super) fn triggered(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .triggered
    }
}

impl Drop for FinishListener {
    fn drop(&mut self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).armed = false;
    }
}

struct Context {
    keys: Vec<Hotkey>,
    state: Arc<Mutex<State>>,
}

type Event = *mut c_void;
type Callback = extern "C" fn(*mut c_void, u32, Event, *mut c_void) -> Event;
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(
        location: u32,
        placement: u32,
        options: u32,
        mask: u64,
        callback: Callback,
        data: *mut c_void,
    ) -> CFMachPortRef;
    fn CGEventGetIntegerValueField(event: Event, field: u32) -> i64;
    fn CGEventGetFlags(event: Event) -> u64;
    fn CGEventTapIsEnabled(tap: CFMachPortRef) -> bool;
    fn CGEventTapEnable(tap: CFMachPortRef, enabled: bool);
    fn CGEventSourceKeyState(source: i32, key: u16) -> bool;
}

const KEY_DOWN: u32 = 10;
const KEY_UP: u32 = 11;
const AUTOREPEAT: u32 = 8;
const KEYCODE: u32 = 9;
// Shift, Control, Option, Command and Fn. Allow Caps Lock and numeric pad.
const MODIFIERS: u64 = 0x009e_0000;

extern "C" fn callback(_: *mut c_void, kind: u32, event: Event, data: *mut c_void) -> Event {
    if event.is_null() || !matches!(kind, KEY_DOWN | KEY_UP) {
        return event;
    }
    // SAFETY: CoreGraphics supplies a keyboard event. The private run loop
    // below holds the context alive until its only source is invalidated.
    let (ctx, code) = unsafe {
        (
            &*data.cast::<Context>(),
            CGEventGetIntegerValueField(event, KEYCODE),
        )
    };
    if !matches!(code, 0x24 | 0x4c) {
        return event;
    }
    // SAFETY: both fields are read from the current keyboard event.
    let (repeat, flags) = unsafe {
        (
            CGEventGetIntegerValueField(event, AUTOREPEAT) != 0,
            CGEventGetFlags(event),
        )
    };
    let secure = crate::secure_input::is_enabled_now();
    let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
    match state.decide(&ctx.keys, code, kind == KEY_DOWN, repeat, flags, secure) {
        Decision::Pass => event,
        Decision::Swallow | Decision::Finish => ptr::null_mut(),
    }
}

#[cfg(test)]
pub(super) fn test_decision(
    keys: &[Hotkey],
    code: i64,
    down: bool,
    repeat: bool,
    modified: bool,
) -> Decision {
    State {
        armed: true,
        ..State::default()
    }
    .decide(
        keys,
        code,
        down,
        repeat,
        if modified { MODIFIERS } else { 0 },
        false,
    )
}

impl State {
    fn decide(
        &mut self,
        keys: &[Hotkey],
        code: i64,
        down: bool,
        repeat: bool,
        flags: u64,
        secure: bool,
    ) -> Decision {
        let key = match code {
            0x24 => Key::Return,
            0x4c => Key::KeypadEnter,
            _ => return Decision::Pass,
        };
        let edge = if !down {
            Edge::Up
        } else if repeat {
            Edge::Repeat
        } else {
            Edge::Down
        };
        let eligible = self.armed
            && !secure
            && flags & MODIFIERS == 0
            && keys.iter().any(|k| k.key == Some(key));
        let decision = self.press.handle(code, edge, eligible);
        if decision == Decision::Finish {
            self.triggered = true;
            self.armed = false;
        }
        decision
    }
}

impl Context {
    fn listen(self) {
        // SAFETY: this thread exclusively drives the session tap on its own
        // run loop. The borrowed context never moves while callbacks can run.
        // Both Create references are invalidated and released before return.
        unsafe {
            let data = ptr::from_ref(&self).cast_mut().cast();
            let tap = CGEventTapCreate(1, 0, 0, (1 << KEY_DOWN) | (1 << KEY_UP), callback, data);
            if tap.is_null() {
                log::warn!("Enter unavailable for this recording");
                return;
            }
            let source = CFMachPortCreateRunLoopSource(ptr::null(), tap, 0);
            if !source.is_null() {
                CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopDefaultMode);
                loop {
                    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 0);
                    let (armed, captured) = {
                        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                        (state.armed, state.press.0)
                    };
                    if armed && !CGEventTapIsEnabled(tap) {
                        CGEventTapEnable(tap, true);
                    }
                    // Keep swallowing only our own repeat/up after finishing.
                    // HID state bounds cleanup if Secure Input hid the release.
                    if !armed && !captured.is_some_and(|code| CGEventSourceKeyState(1, code as u16))
                    {
                        break;
                    }
                }
                CFRunLoopSourceInvalidate(source);
                CFRelease(source.cast());
            }
            CFMachPortInvalidate(tap);
            CFRelease(tap.cast());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_return_survives_secure_input_before_poll_once() {
        let owner = Instant::now();
        let keys = vec![Hotkey {
            modifiers: handy_keys::Modifiers::empty(),
            key: Some(Key::Return),
        }];
        let mut state = State {
            armed: true,
            ..State::default()
        };
        assert_eq!(
            state.decide(&keys, 0x24, true, false, 0, false),
            Decision::Finish
        );
        // Secure Input begins after the accepted down but before the manager polls.
        assert_eq!(
            state.decide(&keys, 0x24, false, false, 0, true),
            Decision::Swallow
        );
        let mut routes = super::super::DictationKeys {
            enter_owner: Some(owner),
            finish: Some(FinishListener {
                owner,
                keys,
                state: Arc::new(Mutex::new(state)),
            }),
            ..Default::default()
        };
        assert_eq!(routes.take_finish(), Some(owner));
        assert_eq!(routes.take_finish(), None);
        assert!(routes.enter_owner.is_none());
    }

    #[test]
    fn secure_gap_does_not_turn_repeats_into_finish_or_lose_an_unowned_up() {
        use Decision::*;
        let keys = [Hotkey {
            modifiers: handy_keys::Modifiers::empty(),
            key: Some(Key::Return),
        }];
        let mut state = State {
            armed: true,
            ..State::default()
        };
        let mut key =
            |down, repeat, flags, secure| state.decide(&keys, 0x24, down, repeat, flags, secure);
        assert_eq!(key(true, false, 1 << 17, false), Pass);
        assert_eq!(key(true, true, 0, true), Pass);
        assert_eq!(key(true, true, 0, false), Pass);
        assert_eq!(key(false, false, 0, false), Pass);
        assert_eq!(key(true, false, 0, true), Pass);
        assert_eq!(key(false, false, 0, false), Pass);
        assert_eq!(key(true, false, 0, false), Finish);
        assert_eq!(key(true, true, 0, false), Swallow);
        assert_eq!(key(false, false, 0, false), Swallow);
        assert_eq!(key(true, false, 0, false), Pass);
        assert!(state.triggered && !state.armed);
    }
}
