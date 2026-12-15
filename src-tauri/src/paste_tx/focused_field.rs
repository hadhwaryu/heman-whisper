use core_foundation_sys::base::{CFEqual, CFGetTypeID, CFRelease, CFTypeID, CFTypeRef};
use core_foundation_sys::number::{kCFBooleanFalse, kCFBooleanTrue};
use core_foundation_sys::string::{kCFStringEncodingUTF8, CFStringCreateWithBytes, CFStringRef};
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
};
use std::ptr;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementGetPid(element: CFTypeRef, pid: *mut i32) -> i32;
    fn AXUIElementGetTypeID() -> CFTypeID;
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, timeout: f32) -> i32;
    fn AXUIElementSetAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        result: *mut CFTypeRef,
    ) -> i32;

}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreateKeyboardEvent(source: CFTypeRef, key: u16, key_down: bool) -> CFTypeRef;
    fn CGEventSetFlags(event: CFTypeRef, flags: u64);
    fn CGEventPostToPid(pid: i32, event: CFTypeRef);
}

const ANSI_V: u16 = 9;
const COMMAND_FLAG: u64 = 1 << 20;

const AX_SUCCESS: i32 = 0;
const AX_ATTRIBUTE_UNSUPPORTED: i32 = -25205;
const AX_NO_VALUE: i32 = -25212;

/// Owns a Core Foundation reference returned by an AX Copy or Create call.
struct OwnedCf(CFTypeRef);

#[test]
fn escape_during_delayed_clipboard_or_ax_check_prevents_the_next_write() {
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };
    for escape_before in [0, 1, 2] {
        let current = Arc::new(AtomicU64::new(7));
        let guard = PasteGuard::new(current.clone());
        let mut writes = 0;
        for boundary in 0..2 {
            if boundary == escape_before {
                current.fetch_add(1, Ordering::AcqRel);
            }
            if guard.check().is_err() {
                break;
            }
            writes += 1;
        }
        assert_eq!(writes, escape_before);
    }
}

#[path = "selection.rs"]
mod selection;
use selection::{can_insert, selection_range};

// The reference is immutable. This wrapper owns one retain and only moves
// across threads, so release happens once after the last AX operation.
unsafe impl Send for OwnedCf {}

impl Drop for OwnedCf {
    fn drop(&mut self) {
        // SAFETY: every OwnedCf owns a non-null reference.
        unsafe { CFRelease(self.0) };
    }
}

fn cf_string(text: &str) -> Option<OwnedCf> {
    // SAFETY: bytes point to valid UTF-8 for the duration of this copying call.
    let value = unsafe {
        CFStringCreateWithBytes(
            ptr::null(),
            text.as_ptr(),
            text.len().try_into().ok()?,
            kCFStringEncodingUTF8,
            0,
        )
    };
    (!value.is_null()).then(|| OwnedCf(value.cast()))
}

fn attribute(element: &OwnedCf, name: &str) -> Result<OwnedCf, i32> {
    let key = cf_string(name).ok_or(AX_NO_VALUE)?;
    let mut value = ptr::null();
    // SAFETY: element is an AX element, key is a CFString and value is writable.
    let error = unsafe { AXUIElementCopyAttributeValue(element.0, key.0.cast(), &mut value) };
    match (error, value.is_null()) {
        (AX_SUCCESS, false) => Ok(OwnedCf(value)),
        (AX_SUCCESS, true) => Err(AX_NO_VALUE),
        (error, _) => Err(error),
    }
}

fn equals_string(value: &OwnedCf, text: &str) -> bool {
    cf_string(text).is_some_and(|string| {
        // SAFETY: CFEqual accepts both live CF references, including unlike types.
        unsafe { CFEqual(value.0, string.0) != 0 }
    })
}

const CODEX: &str = "com.openai.codex";
const CHROME: &str = "com.google.Chrome";

fn should_prepare(bundle: &str, trusted: bool) -> bool {
    trusted && matches!(bundle, CHROME | CODEX)
}

// Chrome may be registered with NSWorkspace before its AX server is ready.
// Retry only the setup request, never field selection or paste.
fn retry_chrome_setup(mut ready: impl FnMut() -> bool, mut wait: impl FnMut(std::time::Duration)) {
    for delay in [0, 120, 400, 1000] {
        if delay > 0 {
            wait(std::time::Duration::from_millis(delay));
        }
        if ready() {
            break;
        }
    }
}

// Chromium can take seconds to publish its web accessibility tree. Request
// it on activation, before dictation. Never wait for a different field once
// the shortcut has fired, and never read page contents here.
fn prepare_chrome(app: &NSRunningApplication) {
    let Some(bundle) = app.bundleIdentifier() else {
        return;
    };
    if !should_prepare(&bundle.to_string(), FocusedField::accessibility_granted()) {
        return;
    }
    let pid = app.processIdentifier();
    if pid <= 0 {
        return;
    }
    std::thread::spawn(move || {
        // SAFETY: AX creates an owned reference for this application PID.
        let reference = unsafe { AXUIElementCreateApplication(pid) };
        if reference.is_null() {
            return;
        }
        let owner = OwnedCf(reference);
        let Some(key) = cf_string("AXEnhancedUserInterface") else {
            return;
        };
        // SAFETY: the application element is owned by this worker.
        unsafe { AXUIElementSetMessagingTimeout(owner.0, 0.4) };
        retry_chrome_setup(
            || {
                if !FocusedField::accessibility_granted() {
                    return true;
                }
                let Ok(value) = attribute(&owner, "AXEnhancedUserInterface") else {
                    return false;
                };
                // SAFETY: element, key, attribute and both CFBooleans are live.
                // Chrome can report an unsupported setter even when it succeeds.
                unsafe {
                    if CFEqual(value.0, kCFBooleanTrue.cast()) != 0 {
                        return true;
                    }
                    if CFEqual(value.0, kCFBooleanFalse.cast()) != 0 {
                        AXUIElementSetAttributeValue(owner.0, key.0.cast(), kCFBooleanTrue.cast());
                        log::debug!("Requested Chromium accessibility tree");
                    }
                }
                false
            },
            std::thread::sleep,
        );
    });
}

pub(crate) fn prepare_chrome_accessibility() {
    static WATCH: std::sync::Once = std::sync::Once::new();
    WATCH.call_once(|| {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let activated = block2::RcBlock::new(
            |note: std::ptr::NonNull<objc2_foundation::NSNotification>| {
                // SAFETY: NSNotificationCenter supplies a live notification during
                // this call. Use its application, as frontmostApplication can lag.
                let Some(info) = (unsafe { note.as_ref() }).userInfo() else {
                    return;
                };
                let Some(app) = info.objectForKey(unsafe { NSWorkspaceApplicationKey }) else {
                    return;
                };
                if let Some(app) = app.downcast_ref::<NSRunningApplication>() {
                    prepare_chrome(app);
                }
            },
        );
        // SAFETY: the workspace center retains these capture-free callbacks
        // for the process lifetime. Register only once across permission changes.
        unsafe {
            for name in [
                NSWorkspaceDidActivateApplicationNotification,
                NSWorkspaceDidLaunchApplicationNotification,
            ] {
                let _observer = center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    None,
                    None,
                    &activated,
                );
            }
        }
    });
    for bundle in [CHROME, CODEX] {
        for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(
            &objc2_foundation::NSString::from_str(bundle),
        )
        .iter()
        {
            prepare_chrome(&app);
        }
    }
}

pub(crate) struct FocusedField {
    element: OwnedCf,
    window: Option<OwnedCf>,
    session: u64,
    recovering: bool,
    codex: bool,
    pid: i32,
    guard: PasteGuard,
}

#[derive(Clone)]
pub(crate) struct PasteGuard {
    current: std::sync::Arc<std::sync::atomic::AtomicU64>,
    expected: u64,
}

impl PasteGuard {
    pub(crate) fn new(current: std::sync::Arc<std::sync::atomic::AtomicU64>) -> Self {
        let expected = current.load(std::sync::atomic::Ordering::Acquire);
        Self { current, expected }
    }

    fn check(&self) -> Result<(), &'static str> {
        if self.current.load(std::sync::atomic::Ordering::Acquire) == self.expected {
            Ok(())
        } else {
            Err("Dictation canceled before paste")
        }
    }
}

impl FocusedField {
    pub(crate) fn accessibility_granted() -> bool {
        // SAFETY: this is a read-only trust query with no arguments.
        unsafe { AXIsProcessTrusted() != 0 }
    }

    pub(crate) fn capture(guard: PasteGuard) -> Option<Self> {
        if crate::secure_input::is_enabled_now() || !Self::accessibility_granted() {
            log::debug!(
                "Dictation target capture: Secure Input active or Accessibility unavailable"
            );
            return None;
        }
        let application = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let pid = application.processIdentifier();
        let bundle = application.bundleIdentifier()?;
        if matches!(
            bundle.to_string().as_str(),
            "com.apple.Terminal"
                | "com.googlecode.iterm2"
                | "com.mitchellh.ghostty"
                | "dev.warp.Warp-Stable"
                | "org.alacritty"
                | "com.github.wez.wezterm"
        ) {
            return None;
        }

        // Ask the frontmost application as well as the system. Some web editors
        // only expose the focused child on the application's Accessibility object.
        let candidates = [unsafe { AXUIElementCreateSystemWide() }, unsafe {
            AXUIElementCreateApplication(pid)
        }]
        .map(|reference| (!reference.is_null()).then(|| OwnedCf(reference)));
        candidates.into_iter().flatten().find_map(|owner| {
            unsafe { AXUIElementSetMessagingTimeout(owner.0, 0.4) };
            let element = attribute(&owner, "AXFocusedUIElement").ok()?;
            if unsafe { CFGetTypeID(element.0) != AXUIElementGetTypeID() } {
                return None;
            }
            let mut element_pid = 0;
            if unsafe { AXUIElementGetPid(element.0, &mut element_pid) } != AX_SUCCESS
                || element_pid != pid
            {
                return None;
            }
            let role = attribute(&element, "AXRole").ok()?;
            let explicit_editable = attribute(&element, "AXEditable").ok();
            let is_text_control =
                equals_string(&role, "AXTextField") || equals_string(&role, "AXTextArea");
            // SAFETY: the Core Foundation boolean constants are live for the process.
            let editable = unsafe {
                explicit_editable
                    .as_ref()
                    .map(|value| CFEqual(value.0, kCFBooleanTrue.cast()) != 0)
                    .unwrap_or(is_text_control)
            };
            if !editable {
                return None;
            }
            match attribute(&element, "AXSubrole") {
                Ok(subrole) if equals_string(&subrole, "AXSecureTextField") => return None,
                Ok(_) | Err(AX_ATTRIBUTE_UNSUPPORTED | AX_NO_VALUE) => {}
                Err(_) => return None,
            }
            if let Ok(enabled) = attribute(&element, "AXEnabled") {
                if unsafe { CFEqual(enabled.0, kCFBooleanFalse.cast()) } != 0 {
                    return None;
                }
            }
            Some(Self {
                window: attribute(&element, "AXWindow")
                    .ok()
                    .filter(|window| unsafe { CFGetTypeID(window.0) == AXUIElementGetTypeID() }),
                session: crate::actions::recording_session(),
                recovering: false,
                codex: bundle.to_string() == CODEX,
                element,
                pid,
                guard: guard.clone(),
            })
        })
    }

    pub(super) fn check_same_focus(&self) -> Result<(), &'static str> {
        self.verified_copy().map(drop)
    }

    pub(crate) fn verified_copy(&self) -> Result<Self, &'static str> {
        self.guard.check()?;
        let current =
            Self::capture(self.guard.clone()).ok_or("No verified editable field is focused")?;
        self.verify_destination(&current)?;
        self.check_current()?;
        Ok(current)
    }

    fn verify_destination(&self, current: &Self) -> Result<(), &'static str> {
        // SAFETY: both snapshots retain the elements and optional windows.
        if current.pid != self.pid || unsafe { CFEqual(self.element.0, current.element.0) } == 0 {
            return Err("The focused field changed");
        }
        match (&self.window, &current.window) {
            (Some(a), Some(b)) if unsafe { CFEqual(a.0, b.0) } != 0 => {}
            (None, None) if !self.recovering && !self.codex && !current.codex => {}
            _ => return Err("Cannot verify the original dictation window"),
        }
        if self.recovering && self.session != current.session {
            return Err("A new dictation started");
        }
        Ok(())
    }

    pub(crate) fn paste(
        self,
        text: String,
        app: &tauri::AppHandle,
        recover: impl FnOnce() -> Option<String>,
    ) -> Result<crate::clipboard::PasteOutcome, String> {
        super::macos::paste_into_field(self, text, app, recover)
    }

    pub(super) fn begin_recovery(&mut self) {
        self.recovering = true;
    }

    fn check_current(&self) -> Result<(), &'static str> {
        if self.recovering && crate::actions::recording_session() != self.session {
            return Err("A new dictation started");
        }
        self.guard.check()
    }

    pub(super) fn check_insertion(
        &self,
        app: &tauri::AppHandle,
    ) -> Result<(), super::recovery::PreparationError> {
        use super::recovery::PreparationError;
        self.check_same_focus()?;
        super::recovery::check_boundary(
            || {
                let range = selection_range(&self.element).ok_or(PreparationError::Transient(
                    "Selection temporarily unavailable",
                ))?;
                if !can_insert(Some(range)) {
                    return Err("Cannot verify an empty selection at the insertion point".into());
                }
                Ok(())
            },
            || self.check_same_focus(),
            || !self.recovering || crate::settings::get_settings(app).retains_recordings(),
            || self.check_current(),
        )
    }

    pub(super) fn send_paste_chord(
        &self,
        app: &tauri::AppHandle,
        published: isize,
    ) -> Result<(), &'static str> {
        // Prepare both events before dispatching either, so failure cannot leave a key held.
        let event = |pressed| {
            // SAFETY: a null source asks Core Graphics for its default event source.
            let event = unsafe { CGEventCreateKeyboardEvent(ptr::null(), ANSI_V, pressed) };
            (!event.is_null())
                .then(|| OwnedCf(event))
                .ok_or("Could not create the paste event")
        };
        let down = event(true)?;
        let up = event(false)?;
        self.check_insertion(app)
            .map_err(super::recovery::PreparationError::reason)?;
        // SAFETY: both keyboard events are live. Posting only to the verified PID
        // prevents app switches from redirecting the chord to a different process.
        unsafe {
            CGEventSetFlags(down.0, COMMAND_FLAG);
            CGEventSetFlags(up.0, COMMAND_FLAG);
        }
        self.check_current()?;
        let current = objc2_app_kit::NSPasteboard::generalPasteboard().changeCount();
        super::recovery::dispatch_if_owned(published, current, || unsafe {
            CGEventPostToPid(self.pid, down.0);
            CGEventPostToPid(self.pid, up.0);
        })
    }
}

#[cfg(test)]
mod chrome_tests {
    use super::*;

    #[test]
    fn chrome_preparation_requires_a_grant_and_skips_other_apps() {
        assert!(!should_prepare("com.google.Chrome", false));
        assert!(!should_prepare("com.google.Chrome.helper", true));
        assert!(!should_prepare("com.apple.TextEdit", true));
        assert!(should_prepare("com.google.Chrome", true));
        assert!(should_prepare("com.openai.codex", true));
        assert!(!should_prepare("com.openai.codex", false));
        assert!(!should_prepare("com.openai.codex.helper", true));
    }

    #[test]
    fn chrome_launch_retries_unready_ax_but_stops_after_success() {
        let mut attempts = 0;
        retry_chrome_setup(
            || {
                attempts += 1;
                attempts == 3
            },
            |_| {},
        );
        assert_eq!(attempts, 3);
        let mut failed = 0;
        retry_chrome_setup(
            || {
                failed += 1;
                false
            },
            |_| {},
        );
        assert_eq!(failed, 4);
        let mut warm = 0;
        retry_chrome_setup(
            || {
                warm += 1;
                true
            },
            |_| panic!("already enabled"),
        );
        assert_eq!(warm, 1);
    }
}

#[test]
fn recovery_requires_the_original_app_window_field_and_session() {
    // Synthetic retained CF identities exercise the real comparison without
    // querying a user's focused app or posting keyboard events.
    let snapshot = |pid, window: Option<&str>, element, session| FocusedField {
        pid,
        window: window.and_then(cf_string),
        element: cf_string(element).unwrap(),
        session,
        recovering: true,
        codex: true,
        guard: PasteGuard::new(Default::default()),
    };
    let target = snapshot(11, Some("window"), "field", 1);
    assert!(target
        .verify_destination(&snapshot(11, Some("window"), "field", 1))
        .is_ok());
    for changed in [
        snapshot(12, Some("window"), "field", 1),
        snapshot(11, Some("other"), "field", 1),
        snapshot(11, None, "field", 1),
        snapshot(11, Some("window"), "other", 1),
        snapshot(11, Some("window"), "field", 2),
    ] {
        assert!(target.verify_destination(&changed).is_err());
    }
    let mut unknown = snapshot(11, None, "field", 1);
    assert!(unknown.verify_destination(&unknown).is_err());
    unknown.recovering = false;
    let mut initial = target;
    initial.recovering = false;
    assert!(initial.verify_destination(&initial).is_ok());
    assert!(initial
        .verify_destination(&snapshot(11, Some("other"), "field", 1))
        .is_err());
    assert!(
        unknown.verify_destination(&unknown).is_err(),
        "Codex needs a window even on initial dispatch"
    );
}
