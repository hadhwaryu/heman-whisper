# Reliable paste implementation and verification

[Feature requirements](../features/reliable-paste.md) · [Mac update checks](../operations.md)

1. Distinguish missing Accessibility access from a missing or insecure field. Test transient focus lookup, changed focus, secure input and permission recovery. Capture the field before showing the overlay and check it again before insertion.
2. Initialize native input before enabling shortcuts. Keep the recording panel from taking keyboard focus. Prepare Chrome accessibility after grant, launch or activation with bounded retries. Never retry the paste itself.
3. Verify bundle identity before replacement and after launch. Keep local development signing separate from Developer ID checks. Preserve the previous installation for rollback.
4. Use synthetic microphone input and verify actual editor text, one insertion, the space between dictations, and clipboard restoration. Check the first dictation after granting permission separately from an upgrade that keeps permission.

## Local verification record

The installed update retained the grant. The first cold-profile Chrome dictation and the subsequent regular Chrome dictation each inserted the expected text once and restored the clipboard. The TextEdit pair passed at 155 and 175 words per minute with the Daniel voice. The audio diagnostic checks for a repeated block in retained synthetic recordings. It cannot reconstruct lost speech.

An earlier fresh-grant run missed a shortcut release and was cancelled. First dictation immediately after a fresh grant remains unverified on the final installation. Repeat that check on an isolated Mac before release. Do not reset a user's permissions to run it.
