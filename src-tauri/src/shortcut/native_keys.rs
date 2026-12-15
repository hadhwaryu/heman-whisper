//! Native keyboard shortcuts
//!
//! This module provides an alternative to Tauri's global-shortcut plugin
//! using the native keyboard library for more control over keyboard events.
//!
//! ## Architecture
//!
//! The implementation uses a dedicated manager thread that owns the `HotkeyManager`:
//!
//! ```text
//! ┌─────────────────┐     commands      ┌──────────────────────┐
//! │   Main Thread   │ ───────────────▶ │   Manager Thread     │
//! │                 │   (via channel)   │                      │
//! │ - register()    │                   │ - owns HotkeyManager │
//! │ - unregister()  │                   │ - polls for events   │
//! └─────────────────┘                   │ - dispatches actions │
//!                                       └──────────────────────┘
//! ```
//!
//! This design ensures thread-safety since `HotkeyManager` is only accessed
//! from a single thread. Commands (register/unregister) are sent via an mpsc
//! channel and responses are synchronously awaited.
//!
//! ## Recording Mode
//!
//! For UI key capture, a separate `KeyboardListener` is created on-demand and
//! polled from a dedicated recording thread. Events are emitted to the frontend
//! via Tauri's event system.

use handy_keys::{Hotkey, HotkeyId, HotkeyManager, HotkeyState, KeyboardListener};
use log::{debug, error, info};
use serde::Serialize;
use specta::Type;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use tauri::{AppHandle, Emitter, Manager};

use crate::settings::{self, get_settings, ShortcutBinding};

use super::handler::handle_shortcut_event;

/// Handle dictation keys on the physical event stream. The regular hotkey
/// manager reports release when *any* modifier stops matching, even when
/// the user is still holding the base key. Other commands keep that behavior.
#[cfg(target_os = "macos")]
#[derive(Default)]
struct DictationKeys {
    finish: Option<FinishListener>,
    enter_owner: Option<std::time::Instant>,
    bindings: HashMap<String, Hotkey>,
    routes: Vec<(&'static str, Hotkey)>,
    held: Option<(&'static str, Hotkey, std::time::Instant)>,
}

#[cfg(target_os = "macos")]
impl DictationKeys {
    fn registered(&mut self, id: &str, shortcut: &str) {
        if let Ok(key) = shortcut.parse::<Hotkey>() {
            self.bindings.insert(id.to_owned(), key);
        }
    }

    fn unregister(&mut self, id: &str) {
        self.bindings.remove(id);
    }

    fn desired(&self, cancel: Option<&str>) -> Option<String> {
        self.bindings.get("transcribe_with_post_process")?;
        let base = self.bindings.get("transcribe")?;
        base.key?;
        let shortcut = settings::shifted_shortcut(&base.to_handy_string())?;
        let alias = shortcut.parse::<Hotkey>().ok()?;
        let conflicts = |key: &Hotkey| super::overlaps(&alias, key);
        if self.bindings.values().any(conflicts)
            || cancel
                .and_then(|s| s.parse::<Hotkey>().ok())
                .as_ref()
                .is_some_and(conflicts)
        {
            return None;
        }
        Some(shortcut)
    }

    fn finish_keys(&self, cancel: Option<&str>) -> Vec<Hotkey> {
        let mut keys = Vec::new();
        // Shortcut capture suspends both dictation bindings.
        if self.enter_owner.is_some()
            && (self.bindings.contains_key("transcribe")
                || self.bindings.contains_key("transcribe_with_post_process"))
        {
            let cancel = cancel.and_then(|s| s.parse::<Hotkey>().ok());
            for key in [handy_keys::Key::Return, handy_keys::Key::KeypadEnter] {
                let enter = Hotkey {
                    modifiers: handy_keys::Modifiers::empty(),
                    key: Some(key),
                };
                if !self
                    .bindings
                    .values()
                    .chain(cancel.iter())
                    .any(|h| super::overlaps(&enter, h))
                {
                    keys.push(enter);
                }
            }
        }
        keys
    }

    fn update_routes(&mut self, cancel: Option<&str>) {
        self.routes.clear();
        for id in ["transcribe", "transcribe_with_post_process"] {
            if let Some(&key) = self.bindings.get(id).filter(|key| key.key.is_some()) {
                self.routes.push((id, key));
            }
        }
        if let Some(alias) = self.desired(cancel).and_then(|s| s.parse::<Hotkey>().ok()) {
            self.routes.push(("transcribe_with_post_process", alias));
        }
    }

    fn reconcile(&mut self, listener: &KeyboardListener, app: &AppHandle) {
        let settings = get_settings(app);
        let cancel = settings
            .bindings
            .get("cancel")
            .map(|b| b.current_binding.as_str());
        self.update_routes(cancel);
        let keys = self.finish_keys(cancel);
        if keys.is_empty() {
            if let Some(finish) = &mut self.finish {
                finish.disarm();
            }
        } else if let Some(owner) = self.enter_owner {
            if !self
                .finish
                .as_ref()
                .is_some_and(|f| f.owner == Some(owner) && f.keys == keys)
            {
                self.finish = FinishListener::start(owner, keys);
            }
        }
        // Only registered, nonmodifier dictation combinations are swallowed.
        // The tap observes Shift and Option themselves without blocking them.
        if let Some(blocked) = listener.blocking_hotkeys() {
            let mut blocked = blocked.lock().unwrap_or_else(|poison| poison.into_inner());
            blocked.clear();
            blocked.extend(self.routes.iter().map(|(_, key)| *key));
        }
    }

    fn poll_finish(&mut self, app: &AppHandle, secure: bool) {
        let Some(finish) = self.finish.as_mut() else {
            return;
        };
        while let Some(event) = finish.listener.try_recv() {
            if FinishListener::pressed(&mut finish.down, &finish.keys, event) && !secure {
                if let (Some(owner), Some(coordinator)) = (
                    finish.owner,
                    app.try_state::<crate::TranscriptionCoordinator>(),
                ) {
                    self.enter_owner = None;
                    finish.disarm();
                    coordinator.finish_enter(owner);
                }
            }
        }
        if secure {
            finish.down = [false; 2];
        }
        if finish.owner.is_none() && !finish.down.contains(&true) {
            self.finish = None;
        }
    }

    fn cancel_hidden_release(&mut self, app: &AppHandle) {
        if let Some(at) = self.interrupt_hold() {
            if let Some(coordinator) = app.try_state::<crate::TranscriptionCoordinator>() {
                coordinator.cancel_chord(at);
            }
        }
    }

    fn interrupt_hold(&mut self) -> Option<std::time::Instant> {
        self.held.take().map(|(_, _, pressed_at)| pressed_at)
    }

    fn edge(
        &mut self,
        now: std::time::Instant,
        event: handy_keys::KeyEvent,
    ) -> Option<(&'static str, Hotkey, bool)> {
        let physical = event.key?;
        if !event.is_key_down {
            let (id, hotkey, _) = self.held?;
            if hotkey.key != Some(physical) {
                return None;
            }
            self.held = None;
            return Some((id, hotkey, false));
        }
        // Repeats can arrive with a different modifier mask. Retain only
        // the matched shortcut that owns this press, never ordinary typing.
        if self.held.is_some() {
            return None;
        }
        let &(id, hotkey) = self
            .routes
            .iter()
            .find(|(_, h)| h.key == Some(physical) && h.modifiers.matches(event.modifiers))?;
        self.held = Some((id, hotkey, now));
        Some((id, hotkey, true))
    }
}

// A finish can only originate in the listener created for this take.
// handy-keys queues events after releasing the blocking-set lock, so adding
// Return to an existing listener could reuse an already delivered keystroke.
#[cfg(target_os = "macos")]
struct FinishListener {
    listener: KeyboardListener,
    owner: Option<std::time::Instant>,
    keys: Vec<Hotkey>,
    down: [bool; 2],
}

#[cfg(target_os = "macos")]
impl FinishListener {
    fn start(owner: std::time::Instant, keys: Vec<Hotkey>) -> Option<Self> {
        let blocked = Arc::new(Mutex::new(keys.iter().copied().collect()));
        let listener = KeyboardListener::new_with_blocking(blocked)
            .map_err(|err| error!("Enter shortcut unavailable: {err}"))
            .ok()?;
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceKeyState(source: i32, key: u16) -> bool;
        }
        // SAFETY: query only Return and keypad Enter in the HID state table.
        // An already held key can repeat into a newly installed listener.
        let down = unsafe {
            [
                CGEventSourceKeyState(1, 0x24),
                CGEventSourceKeyState(1, 0x4c),
            ]
        };
        Some(Self {
            listener,
            owner: Some(owner),
            keys,
            down,
        })
    }

    fn disarm(&mut self) {
        self.owner = None;
        if let Some(blocked) = self.listener.blocking_hotkeys() {
            // The tap keeps swallowing repeats and release of a blocked press.
            blocked.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
    }

    fn pressed(down: &mut [bool; 2], keys: &[Hotkey], event: handy_keys::KeyEvent) -> bool {
        let index = match event.key {
            Some(handy_keys::Key::Return) => 0,
            Some(handy_keys::Key::KeypadEnter) => 1,
            _ => return false,
        };
        let repeat = std::mem::replace(&mut down[index], event.is_key_down);
        event.is_key_down
            && !repeat
            && event.modifiers.is_empty()
            && keys.iter().any(|key| key.key == event.key)
    }
}

/// Commands that can be sent to the hotkey manager thread
enum ManagerCommand {
    #[cfg(target_os = "macos")]
    EnterOwner(Option<std::time::Instant>),
    Register {
        binding_id: String,
        hotkey_string: String,
        response: Sender<Result<(), String>>,
    },
    Unregister {
        binding_id: String,
        response: Sender<Result<(), String>>,
    },
    Shutdown,
}

/// State for the native keyboard shortcut manager
pub struct NativeKeysState {
    /// Channel to send commands to the manager thread (wrapped in Mutex for Sync)
    command_sender: Mutex<Sender<ManagerCommand>>,
    /// Handle to the manager thread (wrapped in Mutex for Sync, allows proper join on drop)
    thread_handle: Mutex<Option<JoinHandle<()>>>,
    /// Recording listener for UI key capture (only active during recording)
    recording_listener: Mutex<Option<KeyboardListener>>,
    /// Flag indicating if we're in recording mode
    is_recording: AtomicBool,
    /// The binding ID being recorded (if any)
    recording_binding_id: Mutex<Option<String>>,
    /// Flag to stop recording loop
    recording_running: Arc<AtomicBool>,
}

/// Key event sent to frontend during recording mode
#[derive(Debug, Clone, Serialize, Type)]
pub struct FrontendKeyEvent {
    /// Currently pressed modifier keys
    pub modifiers: Vec<String>,
    /// The key that was pressed (if any)
    pub key: Option<String>,
    /// Whether this is a key down event
    pub is_key_down: bool,
    /// The full hotkey string (e.g., "option+space")
    pub hotkey_string: String,
}

impl NativeKeysState {
    #[cfg(target_os = "macos")]
    pub(crate) fn set_enter_owner(&self, owner: Option<std::time::Instant>) {
        if let Ok(sender) = self.command_sender.lock() {
            let _ = sender.send(ManagerCommand::EnterOwner(owner));
        }
    }

    /// Create a new NativeKeysState
    pub fn new(app: AppHandle) -> Result<Self, String> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<ManagerCommand>();

        // Start the manager thread
        let app_clone = app.clone();
        // Create the manager here rather than inside the thread so a startup
        // failure (e.g. missing Accessibility permission) reaches the caller,
        // which can then fall back to the Tauri implementation.
        let manager = HotkeyManager::new_with_blocking()
            .map_err(|e| format!("Failed to create HotkeyManager: {e}"))?;
        #[cfg(target_os = "macos")]
        let listener = KeyboardListener::new_with_blocking(Default::default())
            .map_err(|e| format!("Failed to observe modifier shortcuts: {e}"))?;
        let thread_handle = thread::spawn(move || {
            Self::manager_thread(
                cmd_rx,
                app_clone,
                manager,
                #[cfg(target_os = "macos")]
                listener,
            );
        });

        Ok(Self {
            command_sender: Mutex::new(cmd_tx),
            thread_handle: Mutex::new(Some(thread_handle)),
            recording_listener: Mutex::new(None),
            is_recording: AtomicBool::new(false),
            recording_binding_id: Mutex::new(None),
            recording_running: Arc::new(AtomicBool::new(false)),
        })
    }

    /// The main manager thread - owns the HotkeyManager and processes commands
    fn manager_thread(
        cmd_rx: Receiver<ManagerCommand>,
        app: AppHandle,
        manager: HotkeyManager,
        #[cfg(target_os = "macos")] listener: KeyboardListener,
    ) {
        info!("native keyboard manager thread started");

        // Maps binding IDs to HotkeyIds and hotkey strings
        let mut binding_to_hotkey: HashMap<String, HotkeyId> = HashMap::new();
        let mut hotkey_to_binding: HashMap<HotkeyId, (String, String)> = HashMap::new(); // (binding_id, hotkey_string)

        #[cfg(target_os = "macos")]
        let mut modifiers = super::modifier_shortcuts::ModifierShortcuts::default();
        #[cfg(target_os = "macos")]
        let mut preview = None;
        #[cfg(target_os = "macos")]
        let mut alias = DictationKeys::default();
        loop {
            while let Some(event) = manager.try_recv() {
                if let Some((binding_id, hotkey_string)) = hotkey_to_binding.get(&event.id) {
                    debug!(
                        "native keyboard event: binding={}, hotkey={}, state={:?}",
                        binding_id, hotkey_string, event.state
                    );
                    let is_pressed = event.state == HotkeyState::Pressed;
                    handle_shortcut_event(&app, binding_id, hotkey_string, is_pressed);
                }
            }

            #[cfg(target_os = "macos")]
            {
                let sync_capture = |before, after: Option<std::time::Instant>| {
                    if before != after {
                        if let Some(c) = app.try_state::<crate::TranscriptionCoordinator>() {
                            if let Some(at) = after {
                                if let Some(rm) = app.try_state::<Arc<crate::managers::audio::AudioRecordingManager>>() {
                                    rm.mark_boundary(at);
                                }
                            }
                            c.provisional(before, after);
                        }
                    }
                };
                while let Some(event) = listener.try_recv() {
                    let now = std::time::Instant::now();
                    let secure = crate::secure_input::is_enabled_now();
                    let before = modifiers.provisional_press();
                    if let Some(action) = modifiers.observe(event, now, secure) {
                        modifiers.dispatch(&app, action, now);
                    } else if event.is_key_down && event.key.is_none() {
                        modifiers.arm_new_gesture(&app, now);
                    }
                    sync_capture(before, modifiers.provisional_press());
                    if secure {
                        alias.cancel_hidden_release(&app);
                    } else if let Some((binding, hotkey, pressed)) = alias.edge(now, event) {
                        if let Some(coordinator) =
                            app.try_state::<crate::TranscriptionCoordinator>()
                        {
                            let settings = get_settings(&app);
                            coordinator.send_input_at(
                                binding,
                                &hotkey.to_handy_string(),
                                pressed,
                                settings.shortcut_activation,
                                std::time::Duration::from_millis(settings.hold_threshold_ms),
                                now,
                            );
                        }
                    }
                }
                let now = std::time::Instant::now();
                // Secure Input can swallow the only remaining key-up event.
                let secure = crate::secure_input::is_enabled_now();
                alias.poll_finish(&app, secure);
                if secure {
                    alias.cancel_hidden_release(&app);
                }
                let before = modifiers.provisional_press();
                if let Some(action) = modifiers.tick(now, secure) {
                    modifiers.dispatch(&app, action, now);
                }
                sync_capture(before, modifiers.provisional_press());
                // Drain the whole input batch first so a typing chord that
                // arrived together never presents a standalone modifier.
                let pending = modifiers.pending_preview();
                if pending != preview {
                    preview = pending;
                    crate::overlay::preview_shortcut(&app, pending);
                }
            }
            // Check for commands (non-blocking with timeout)
            match cmd_rx.recv_timeout(std::time::Duration::from_millis(10)) {
                Ok(cmd) => match cmd {
                    ManagerCommand::Register {
                        binding_id,
                        hotkey_string,
                        response,
                    } => {
                        #[cfg(target_os = "macos")]
                        if matches!(
                            binding_id.as_str(),
                            "transcribe" | "transcribe_with_post_process"
                        ) {
                            if let Err(e) = validate_shortcut(&hotkey_string) {
                                let _ = response.send(Err(e));
                                continue;
                            }
                            modifiers.register(&binding_id, &hotkey_string);
                            alias.registered(&binding_id, &hotkey_string);
                            alias.reconcile(&listener, &app);
                            let _ = response.send(Ok(()));
                            continue;
                        }
                        let result = Self::do_register(
                            &manager,
                            &mut binding_to_hotkey,
                            &mut hotkey_to_binding,
                            &binding_id,
                            &hotkey_string,
                        );
                        #[cfg(target_os = "macos")]
                        {
                            if result.is_ok() {
                                alias.registered(&binding_id, &hotkey_string);
                            }
                            alias.reconcile(&listener, &app);
                        }
                        let _ = response.send(result);
                    }
                    ManagerCommand::Unregister {
                        binding_id,
                        response,
                    } => {
                        #[cfg(target_os = "macos")]
                        {
                            let before = modifiers.provisional_press();
                            if let Some(action) = modifiers.unregister(&binding_id) {
                                modifiers.dispatch(&app, action, std::time::Instant::now());
                            }
                            if before != modifiers.provisional_press() {
                                if let Some(c) = app.try_state::<crate::TranscriptionCoordinator>()
                                {
                                    c.provisional(before, None);
                                }
                            }
                        }
                        let result = Self::do_unregister(
                            &manager,
                            &mut binding_to_hotkey,
                            &mut hotkey_to_binding,
                            &binding_id,
                        );
                        #[cfg(target_os = "macos")]
                        {
                            alias.unregister(&binding_id);
                            alias.reconcile(&listener, &app);
                        }
                        let _ = response.send(result);
                    }
                    #[cfg(target_os = "macos")]
                    ManagerCommand::EnterOwner(owner) => {
                        alias.enter_owner = owner;
                        alias.reconcile(&listener, &app);
                    }
                    ManagerCommand::Shutdown => {
                        info!("native keyboard manager thread shutting down");
                        break;
                    }
                },
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // No command, continue
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    info!("Command channel disconnected, shutting down");
                    break;
                }
            }
        }

        info!("native keyboard manager thread stopped");
    }

    /// Register a hotkey
    fn do_register(
        manager: &HotkeyManager,
        binding_to_hotkey: &mut HashMap<String, HotkeyId>,
        hotkey_to_binding: &mut HashMap<HotkeyId, (String, String)>,
        binding_id: &str,
        hotkey_string: &str,
    ) -> Result<(), String> {
        let hotkey: Hotkey = hotkey_string
            .parse()
            .map_err(|e| format!("Failed to parse hotkey '{}': {}", hotkey_string, e))?;

        let id = manager
            .register(hotkey)
            .map_err(|e| format!("Failed to register hotkey: {}", e))?;

        binding_to_hotkey.insert(binding_id.to_string(), id);
        hotkey_to_binding.insert(id, (binding_id.to_string(), hotkey_string.to_string()));

        debug!(
            "Registered native keyboard shortcut: {} -> {:?}",
            binding_id, hotkey
        );
        Ok(())
    }

    /// Unregister a hotkey
    fn do_unregister(
        manager: &HotkeyManager,
        binding_to_hotkey: &mut HashMap<String, HotkeyId>,
        hotkey_to_binding: &mut HashMap<HotkeyId, (String, String)>,
        binding_id: &str,
    ) -> Result<(), String> {
        if let Some(id) = binding_to_hotkey.remove(binding_id) {
            manager
                .unregister(id)
                .map_err(|e| format!("Failed to unregister hotkey: {}", e))?;
            hotkey_to_binding.remove(&id);
            debug!("Unregistered native keyboard shortcut: {}", binding_id);
        }
        Ok(())
    }

    /// Register a shortcut binding
    pub fn register(&self, binding: &ShortcutBinding) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.command_sender
            .lock()
            .map_err(|_| "Failed to lock command_sender")?
            .send(ManagerCommand::Register {
                binding_id: binding.id.clone(),
                hotkey_string: binding.current_binding.clone(),
                response: tx,
            })
            .map_err(|_| "Failed to send register command")?;

        rx.recv()
            .map_err(|_| "Failed to receive register response")?
    }

    /// Unregister a shortcut binding
    pub fn unregister(&self, binding: &ShortcutBinding) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.command_sender
            .lock()
            .map_err(|_| "Failed to lock command_sender")?
            .send(ManagerCommand::Unregister {
                binding_id: binding.id.clone(),
                response: tx,
            })
            .map_err(|_| "Failed to send unregister command")?;

        rx.recv()
            .map_err(|_| "Failed to receive unregister response")?
    }

    /// Start recording mode for a specific binding
    pub fn start_recording(&self, app: &AppHandle, binding_id: String) -> Result<(), String> {
        if self.is_recording.load(Ordering::SeqCst) {
            return Err("Already recording".into());
        }

        // Create a new keyboard listener for recording
        let listener = KeyboardListener::new()
            .map_err(|e| format!("Failed to create keyboard listener: {}", e))?;

        {
            let mut recording = self
                .recording_listener
                .lock()
                .map_err(|_| "Failed to lock recording_listener")?;
            *recording = Some(listener);
        }
        {
            let mut binding = self
                .recording_binding_id
                .lock()
                .map_err(|_| "Failed to lock recording_binding_id")?;
            *binding = Some(binding_id);
        }

        self.is_recording.store(true, Ordering::SeqCst);
        self.recording_running.store(true, Ordering::SeqCst);

        // Start a thread to emit key events to the frontend
        let app_clone = app.clone();
        let recording_running = Arc::clone(&self.recording_running);
        thread::spawn(move || {
            Self::recording_loop(app_clone, recording_running);
        });

        debug!("Started native keyboard recording mode");
        Ok(())
    }

    /// Recording loop - emits key events to frontend during recording
    fn recording_loop(app: AppHandle, running: Arc<AtomicBool>) {
        while running.load(Ordering::SeqCst) {
            let event = {
                let state = match app.try_state::<NativeKeysState>() {
                    Some(s) => s,
                    None => break,
                };
                let listener = state.recording_listener.lock().ok();
                listener.as_ref().and_then(|l| l.as_ref()?.try_recv())
            };

            if let Some(key_event) = event {
                // Convert to frontend-friendly format
                let frontend_event = FrontendKeyEvent {
                    modifiers: modifiers_to_strings(key_event.modifiers),
                    key: key_event.key.map(|k| k.to_string().to_lowercase()),
                    is_key_down: key_event.is_key_down,
                    hotkey_string: key_event
                        .as_hotkey()
                        .map(|h| h.to_handy_string())
                        .unwrap_or_default(),
                };

                // Emit to frontend
                if let Err(e) = app.emit("native-keys-event", &frontend_event) {
                    error!("Failed to emit key event: {}", e);
                }
            } else {
                thread::sleep(std::time::Duration::from_millis(10));
            }
        }

        debug!("Recording loop ended");
    }

    /// Stop recording mode
    pub fn stop_recording(&self) -> Result<(), String> {
        self.is_recording.store(false, Ordering::SeqCst);
        self.recording_running.store(false, Ordering::SeqCst);

        {
            let mut recording = self
                .recording_listener
                .lock()
                .map_err(|_| "Failed to lock recording_listener")?;
            *recording = None;
        }
        {
            let mut binding = self
                .recording_binding_id
                .lock()
                .map_err(|_| "Failed to lock recording_binding_id")?;
            *binding = None;
        }

        debug!("Stopped native keyboard recording mode");
        Ok(())
    }
}

impl Drop for NativeKeysState {
    fn drop(&mut self) {
        // Signal recording to stop
        self.recording_running.store(false, Ordering::SeqCst);
        self.is_recording.store(false, Ordering::SeqCst);

        // Send shutdown command
        if let Ok(sender) = self.command_sender.lock() {
            let _ = sender.send(ManagerCommand::Shutdown);
        }

        // Wait for the manager thread to finish
        if let Ok(mut handle) = self.thread_handle.lock() {
            if let Some(h) = handle.take() {
                let _ = h.join();
            }
        }
    }
}

/// Convert native keyboard Modifiers to a list of strings
fn modifiers_to_strings(modifiers: handy_keys::Modifiers) -> Vec<String> {
    let mut result = Vec::new();

    if modifiers.contains(handy_keys::Modifiers::CTRL) {
        result.push("ctrl".to_string());
    }
    if modifiers.contains(handy_keys::Modifiers::OPT) {
        #[cfg(target_os = "macos")]
        result.push("option".to_string());
        #[cfg(not(target_os = "macos"))]
        result.push("alt".to_string());
    }
    if modifiers.contains(handy_keys::Modifiers::SHIFT) {
        result.push("shift".to_string());
    }
    if modifiers.contains(handy_keys::Modifiers::CMD) {
        #[cfg(target_os = "macos")]
        result.push("command".to_string());
        #[cfg(not(target_os = "macos"))]
        result.push("super".to_string());
    }
    if modifiers.contains(handy_keys::Modifiers::FN) {
        result.push("fn".to_string());
    }

    result
}

/// Validate a shortcut string for the NativeKeys implementation.
/// NativeKeys is more permissive: allows modifier-only combos and the fn key.
pub fn validate_shortcut(raw: &str) -> Result<(), String> {
    if raw.trim().is_empty() {
        return Err("Shortcut cannot be empty".into());
    }
    // NativeKeys accepts modifier-only, key-only, and modifier+key combos
    // Just verify the string is parseable
    raw.parse::<Hotkey>()
        .map(|_| ())
        .map_err(|e| format!("Invalid keyboard shortcut: {}", e))
}

/// Initialize native keyboard shortcuts
pub fn init_shortcuts(app: &AppHandle) -> Result<(), String> {
    let state = NativeKeysState::new(app.clone())?;

    let default_bindings = settings::get_default_settings().bindings;
    let user_settings = settings::load_or_create_app_settings(app);

    // Register all bindings except cancel (which is dynamic)
    for (id, default_binding) in default_bindings {
        if id == "cancel" {
            continue;
        }

        let binding = user_settings
            .bindings
            .get(&id)
            .cloned()
            .unwrap_or(default_binding);

        if binding.current_binding.is_empty() {
            continue;
        }

        if let Err(e) = state.register(&binding) {
            error!(
                "Failed to register native keyboard shortcut {} during init: {}",
                id, e
            );
        }
    }

    app.manage(state);
    info!("native keyboard shortcuts initialized");
    Ok(())
}

/// Register a shortcut
pub fn register_shortcut(app: &AppHandle, binding: ShortcutBinding) -> Result<(), String> {
    let state = app
        .try_state::<NativeKeysState>()
        .ok_or("Keyboard shortcuts not initialized")?;
    state.register(&binding)
}

/// Unregister a shortcut
pub fn unregister_shortcut(app: &AppHandle, binding: ShortcutBinding) -> Result<(), String> {
    let state = app
        .try_state::<NativeKeysState>()
        .ok_or("Keyboard shortcuts not initialized")?;
    state.unregister(&binding)
}

/// Start key recording mode
#[tauri::command]
#[specta::specta]
pub fn start_native_keys_recording(app: AppHandle, binding_id: String) -> Result<(), String> {
    let settings = get_settings(&app);
    if settings.keyboard_implementation != settings::KeyboardImplementation::NativeKeys {
        return Err("The native backend is not the active keyboard implementation".into());
    }

    // While Secure Input is active the tap receives no KeyDown/KeyUp, so the
    // recorder would silently capture just the modifier and overwrite the
    // binding with it (issue #1578). Refuse instead; the frontend maps this
    // marker to a localized explanation, and the noted impact makes the
    // warning banner appear with the full story.
    if crate::secure_input::is_enabled_now() {
        crate::secure_input::note_recorder_blocked(&app);
        return Err("secure-input-active".into());
    }

    let state = app
        .try_state::<NativeKeysState>()
        .ok_or("Keyboard shortcuts not initialized")?;

    // Suspend every registered shortcut so a combo that overlaps an existing
    // binding can't fire it (or have its keys swallowed) mid-capture.
    super::suspend_all_shortcuts(&app);

    let result = state.start_recording(&app, binding_id);
    if result.is_err() {
        super::resume_all_shortcuts(&app);
    }
    result
}

/// Stop key recording mode
#[tauri::command]
#[specta::specta]
pub fn stop_native_keys_recording(app: AppHandle) -> Result<(), String> {
    let settings = get_settings(&app);
    if settings.keyboard_implementation != settings::KeyboardImplementation::NativeKeys {
        return Err("The native backend is not the active keyboard implementation".into());
    }

    let state = app
        .try_state::<NativeKeysState>()
        .ok_or("Keyboard shortcuts not initialized")?;

    // Restore shortcuts from settings regardless of how recording ended.
    // A commit has already registered the new binding via change_binding;
    // re-registering it here fails cleanly and is ignored.
    let result = state.stop_recording();
    super::resume_all_shortcuts(&app);
    result
}

#[cfg(all(test, target_os = "macos"))]
mod cleanup_alias_tests {
    use super::*;

    #[test]
    fn unblocked_callback_delivered_after_arming_never_finishes() {
        let mut keys = DictationKeys::default();
        let at = std::time::Instant::now();
        keys.registered("transcribe", "ctrl");
        let late = handy_keys::KeyEvent {
            key: Some(handy_keys::Key::Return),
            modifiers: handy_keys::Modifiers::empty(),
            is_key_down: true,
            changed_modifier: None,
        };
        // The original listener decided to pass this down, then paused before send.
        keys.enter_owner = Some(at);
        keys.update_routes(None);
        assert!(keys.edge(at, late).is_none());
    }

    #[test]
    fn queued_return_before_activation_cannot_finish() {
        use handy_keys::{Key, KeyEvent, Modifiers};
        let at = std::time::Instant::now();
        let mut keys = DictationKeys::default();
        keys.registered("transcribe", "ctrl");
        let down = KeyEvent {
            key: Some(Key::Return),
            modifiers: Modifiers::empty(),
            is_key_down: true,
            changed_modifier: None,
        };
        assert!(keys.finish_keys(None).is_empty());
        keys.enter_owner = Some(at);
        keys.update_routes(None);
        assert!(keys.edge(at, down).is_none());
        let routes = keys.finish_keys(None);
        let mut held = [true, false];
        assert!(!FinishListener::pressed(&mut held, &routes, down));
        let up = KeyEvent {
            is_key_down: false,
            ..down
        };
        assert!(!FinishListener::pressed(&mut held, &routes, up));
        assert!(FinishListener::pressed(&mut held, &routes, down));
    }

    #[test]
    fn enter_routes_only_plain_unassigned_keys_during_a_take() {
        use handy_keys::{Key, KeyEvent, Modifiers};
        let mut keys = DictationKeys::default();
        let at = std::time::Instant::now();
        let event = |key, modifiers, is_key_down| KeyEvent {
            key: Some(key),
            modifiers,
            is_key_down,
            changed_modifier: None,
        };
        let plain = Modifiers::empty();
        keys.enter_owner = Some(at);
        keys.update_routes(None);
        assert!(keys.finish_keys(None).is_empty(), "shortcut capture");
        keys.registered("transcribe", "ctrl");
        let mut held = [false; 2];
        let routes = keys.finish_keys(None);
        for key in [Key::Return, Key::KeypadEnter] {
            let down = event(key, plain, true);
            let up = event(key, plain, false);
            let mut press = |e| FinishListener::pressed(&mut held, &routes, e);
            for modifier in [Modifiers::CMD_LEFT, Modifiers::SHIFT_LEFT] {
                assert!(!press(event(key, modifier, true)));
                assert!(!press(down), "repeat after modifier release");
                assert!(!press(up));
            }
            assert!(press(down));
            assert!(!press(down));
            assert!(!press(up));
        }
        assert!(!FinishListener::pressed(
            &mut held,
            &keys.finish_keys(Some("return")),
            event(Key::Return, plain, true)
        ));
        keys.registered("transcribe", "return");
        assert!(!keys
            .finish_keys(None)
            .iter()
            .any(|k| k.key == Some(Key::Return)));
        keys.update_routes(None);
        assert_eq!(
            keys.edge(at, event(Key::Return, plain, true)).unwrap().0,
            "transcribe"
        );
    }

    #[test]
    fn secure_input_missing_key_up_releases_the_physical_owner() {
        use handy_keys::{Key, KeyEvent, Modifiers};
        let at = std::time::Instant::now();
        let down = KeyEvent {
            key: Some(Key::Space),
            modifiers: Modifiers::OPT_LEFT,
            is_key_down: true,
            changed_modifier: None,
        };
        let mut keys = DictationKeys::default();
        keys.registered("transcribe", "option+space");
        keys.registered("transcribe_with_post_process", "f14");
        keys.update_routes(None);
        assert!(keys.edge(at, down).is_some());
        // Secure Input swallows Space up, even if Option up arrives.
        assert_eq!(keys.interrupt_hold(), Some(at));
        assert_eq!(keys.interrupt_hold(), None);
        let smart = KeyEvent {
            key: Some(Key::F14),
            modifiers: Modifiers::empty(),
            ..down
        };
        assert_eq!(
            keys.edge(at, smart).unwrap().0,
            "transcribe_with_post_process"
        );
        assert!(keys
            .edge(
                at,
                KeyEvent {
                    is_key_down: false,
                    ..smart
                }
            )
            .is_some());
        assert!(keys.edge(at, down).is_some());
        assert!(keys
            .edge(
                at,
                KeyEvent {
                    is_key_down: false,
                    ..down
                }
            )
            .is_some());
        assert_eq!(keys.interrupt_hold(), None);
    }

    #[test]
    fn cleanup_alias_release_tracks_physical_base_for_explicit_alias_and_upgraded_holds() {
        use handy_keys::{Key, KeyEvent, Modifiers as M};
        let at = std::time::Instant::now();
        let f13 = |mods, down| KeyEvent {
            key: Some(Key::F13),
            modifiers: mods,
            is_key_down: down,
            changed_modifier: None,
        };
        let shift = |down| KeyEvent {
            key: None,
            modifiers: if down { M::SHIFT_LEFT } else { M::empty() },
            is_key_down: down,
            changed_modifier: Some(M::SHIFT_LEFT),
        };
        for smart in ["shift+f13", "f14"] {
            for shifted_first in [true, false] {
                let mut keys = DictationKeys::default();
                keys.registered("transcribe", "f13");
                keys.registered("transcribe_with_post_process", smart);
                keys.update_routes(None);
                let (owner, mods) = if shifted_first {
                    assert_eq!(keys.edge(at, shift(true)), None);
                    ("transcribe_with_post_process", M::SHIFT_LEFT)
                } else {
                    ("transcribe", M::empty())
                };
                let (id, shortcut, pressed) = keys.edge(at, f13(mods, true)).unwrap();
                assert_eq!((id, pressed), (owner, true));
                if !shifted_first {
                    assert_eq!(keys.edge(at, shift(true)), None);
                }
                assert_eq!(keys.edge(at, shift(false)), None);
                assert_eq!(
                    keys.edge(at, f13(M::empty(), true)),
                    None,
                    "repeat after Shift release"
                );
                assert_eq!(
                    keys.edge(at, f13(M::empty(), false)),
                    Some((owner, shortcut, false))
                );
                assert_eq!(keys.edge(at, f13(M::empty(), false)), None);
                assert!(
                    keys.edge(at, f13(M::empty(), true)).is_some(),
                    "next physical press"
                );
            }
        }
    }

    #[test]
    fn cleanup_alias_keeps_custom_smart_and_yields_to_explicit_shortcuts() {
        let mut keys = DictationKeys::default();
        keys.registered("transcribe", "f13");
        assert_eq!(keys.desired(None), None);
        keys.registered("transcribe_with_post_process", "f14");
        assert_eq!(keys.desired(None), Some("shift+f13".into()));
        assert_eq!(keys.desired(Some("Shift+F13")), None);
        keys.registered("other", "shift+f13");
        assert_eq!(keys.desired(None), None);
        keys.unregister("other");
        assert_eq!(keys.desired(None), Some("shift+f13".into()));
        keys.registered("transcribe_with_post_process", "shift+f13");
        assert_eq!(keys.desired(None), None);
        keys.registered("transcribe_with_post_process", "f14");
        keys.unregister("transcribe");
        assert_eq!(keys.desired(None), None);
        keys.registered("transcribe", "f13");
        keys.unregister("transcribe_with_post_process");
        assert_eq!(keys.desired(None), None);
    }

    #[test]
    fn cleanup_alias_only_for_base_with_non_modifier_and_without_shift() {
        let mut keys = DictationKeys::default();
        keys.registered("transcribe_with_post_process", "f14");
        for shortcut in ["option", "option+shift", "shift+f13"] {
            keys.registered("transcribe", shortcut);
            assert_eq!(keys.desired(None), None);
        }
        keys.registered("transcribe", "option+space");
        assert_eq!(keys.desired(None), Some("option+shift+space".into()));
        assert_eq!(keys.desired(Some("alt+shift+space")), None);
    }
}
