use core_foundation_sys::base::{CFEqual, CFGetTypeID, CFRelease, CFTypeID, CFTypeRef};
use core_foundation_sys::string::{kCFStringEncodingUTF8, CFStringCreateWithBytes, CFStringRef};
use std::ptr;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementGetTypeID() -> CFTypeID;
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, timeout: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        result: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementIsAttributeSettable(
        element: CFTypeRef,
        attribute: CFStringRef,
        result: *mut u8,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
}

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

pub(crate) struct FocusedField(OwnedCf);

impl FocusedField {
    pub(crate) fn capture() -> Option<Self> {
        // SAFETY: these AX functions take no arguments.
        if crate::secure_input::is_enabled_now() || unsafe { AXIsProcessTrusted() } == 0 {
            return None;
        }
        let system = unsafe { AXUIElementCreateSystemWide() };
        if system.is_null() {
            return None;
        }
        let system = OwnedCf(system);
        // Bound calls to unresponsive applications.
        if unsafe { AXUIElementSetMessagingTimeout(system.0, 0.25) } != AX_SUCCESS {
            return None;
        }
        let element = attribute(&system, "AXFocusedUIElement").ok()?;
        if unsafe { CFGetTypeID(element.0) != AXUIElementGetTypeID() } {
            return None;
        }
        if unsafe { AXUIElementSetMessagingTimeout(element.0, 0.25) } != AX_SUCCESS {
            return None;
        }
        let role = attribute(&element, "AXRole").ok()?;
        if !equals_string(&role, "AXTextField") && !equals_string(&role, "AXTextArea") {
            return None;
        }
        match attribute(&element, "AXSubrole") {
            Ok(subrole) if equals_string(&subrole, "AXSecureTextField") => return None,
            Ok(_) | Err(AX_ATTRIBUTE_UNSUPPORTED | AX_NO_VALUE) => {}
            Err(_) => return None,
        }
        let key = cf_string("AXSelectedText")?;
        let mut settable = 0;
        let result =
            unsafe { AXUIElementIsAttributeSettable(element.0, key.0.cast(), &mut settable) };
        (result == AX_SUCCESS && settable != 0).then_some(Self(element))
    }

    pub(crate) fn insert(self, text: &str) -> Result<(), &'static str> {
        let key = cf_string("AXSelectedText").ok_or("Could not prepare insertion")?;
        let value = cf_string(text).ok_or("Could not prepare transcript")?;
        let current = Self::capture().ok_or("No verified editable field is focused")?;
        // SAFETY: both fields own AX elements and key/value are CFStrings.
        if unsafe { CFEqual(self.0 .0, current.0 .0) } == 0 {
            return Err("The focused field changed");
        }
        // Write to the original object. A concurrent focus change cannot redirect this
        // operation to a different field, and no keystroke or pasteboard is involved.
        let result = unsafe { AXUIElementSetAttributeValue(self.0 .0, key.0.cast(), value.0) };
        if result == AX_SUCCESS {
            Ok(())
        } else {
            Err("The original field refused insertion")
        }
    }
}
