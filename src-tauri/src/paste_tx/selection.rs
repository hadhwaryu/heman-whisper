//! Read-only AX selection metadata. Do not read or modify text.
use super::{attribute, CFGetTypeID, CFTypeID, CFTypeRef, OwnedCf};

pub(super) fn can_insert(selection: Option<(isize, isize)>) -> bool {
    matches!(selection, Some((0.., 0)))
}

// Read only the selection length. Never retrieve selected text or set it.
pub(super) fn selection_range(element: &OwnedCf) -> Option<(isize, isize)> {
    use core_foundation_sys::base::CFRange;
    extern "C" {
        fn AXValueGetTypeID() -> CFTypeID;
        fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut CFRange) -> bool;
    }
    const CF_RANGE: u32 = 4;
    let value = attribute(element, "AXSelectedTextRange").ok()?;
    let mut range = CFRange::init(-1, -1);
    // SAFETY: check the retained AXValue before copying a CFRange into
    // matching storage. A different AXValue kind fails the copy.
    unsafe {
        if CFGetTypeID(value.0) != AXValueGetTypeID()
            || !AXValueGetValue(value.0, CF_RANGE, &mut range)
        {
            return None;
        }
    }
    Some((range.location, range.length))
}

#[test]
fn delayed_paste_requires_a_verified_empty_selection() {
    assert!(can_insert(Some((3, 0))));
    assert!(!can_insert(Some((3, 2))));
    assert!(!can_insert(Some((-1, 0))));
    assert!(!can_insert(None));
}
