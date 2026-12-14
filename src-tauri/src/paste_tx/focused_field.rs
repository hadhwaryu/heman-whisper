use core_foundation_sys::base::{CFEqual, CFGetTypeID, CFRelease, CFTypeID, CFTypeRef};
use core_foundation_sys::number::{kCFBooleanFalse, kCFBooleanTrue};
use core_foundation_sys::string::{kCFStringEncodingUTF8, CFStringCreateWithBytes, CFStringRef};
use objc2_app_kit::NSWorkspace;
use std::ptr;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementGetPid(element: CFTypeRef, pid: *mut i32) -> i32;
    fn AXUIElementGetTypeID() -> CFTypeID;
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, timeout: f32) -> i32;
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

pub(crate) struct FocusedField {
    element: OwnedCf,
    pid: i32,
}

impl FocusedField {
    pub(crate) fn capture() -> Option<Self> {
        if crate::secure_input::is_enabled_now() || unsafe { AXIsProcessTrusted() } == 0 {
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
            Some(Self { element, pid })
        })
    }

    pub(super) fn check_same_focus(&self) -> Result<(), &'static str> {
        let current = Self::capture().ok_or("No verified editable field is focused")?;
        // SAFETY: both objects own live AX elements.
        if current.pid != self.pid || unsafe { CFEqual(self.element.0, current.element.0) } == 0 {
            return Err("The focused field changed");
        }
        Ok(())
    }

    pub(crate) fn paste(self, text: String, app: &tauri::AppHandle) -> Result<(), String> {
        super::macos::paste_into_field(self, text, app)
    }

    pub(super) fn send_paste_chord(&self) -> Result<(), &'static str> {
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
        self.check_same_focus()?;
        // SAFETY: both keyboard events are live. Posting only to the verified PID
        // prevents app switches from redirecting the chord to a different process.
        unsafe {
            CGEventSetFlags(down.0, COMMAND_FLAG);
            CGEventSetFlags(up.0, COMMAND_FLAG);
            CGEventPostToPid(self.pid, down.0);
            CGEventPostToPid(self.pid, up.0);
        }
        Ok(())
    }
}
