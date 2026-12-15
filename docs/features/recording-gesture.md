# Recording gesture feedback

Proposed for the existing Auto shortcut experience.

1. Keep Auto as the default. Explain tap and hold at the selector and retain explicit Hold and Toggle choices. Verify defaults, migration and settings rendering.
2. While listening, distinguish a held shortcut from hands-free dictation using the coordinator's decision. A quick tap becomes hands-free. Releasing at or past the threshold finishes once. Cover both sides of 300 ms and explicit modes in coordinator tests.
3. Preserve the same recording through Light and Smart changes and Shift. Reset feedback after cancellation or finish. Verify switching, cancellation, processing and original-field paste guards with regression tests.

Only the current gesture goes to the local overlay. No new secrets, transcript inputs, storage or external writes. No changes to focus checks or key timing.

Manual check on Mac — In TextEdit hold and release, then tap twice. Check the indicator, one insertion per take, Escape and a focus change before finishing.
