# Codex paste and automatic transcript recovery (proposed)

Owner request, revision 1. Local macOS implementation and tests against main 17d5874. No publication, installation replacement, or permission changes.

1. Recognize the focused Codex composer at recording start. Allow a bounded accessibility refresh for transient missing information only while the original destination remains verifiable. Check the same app, window, editable field, empty selection and secure-input protections before a single paste. Test delayed accessibility, wrong focus, secure fields, unavailable permission and dispatch count.
2. On blocked or failed paste, automatically show this take’s exact final text in WhisperPace with Copy and Dismiss, even with History off. If delivery is uncertain, advise checking the destination before copying. Never resend automatically. Test hidden main window, missing initial target, uncertain delivery, and successful paste without a prompt.
3. Use the existing in-memory recovery lifetime of 60 seconds. Invalidate on dismissal, cancellation or new recording. Test expiry, stale events and no new persistence. Only explicit Copy replaces clipboard contents in recovery. No new secrets, logs, network calls or History queries.
4. Manually test a synthetic phrase in an empty Codex composer, verify one insertion without submission, then change focus and verify no insertion and immediate recovery of the exact phrase without navigating to History. Leave existing drafts untouched.
