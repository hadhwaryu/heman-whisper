# Reliable paste after updates (approved)

The installed app reported no verified editable field at recording start before and after the timer update. Reproduce with synthetic text before changing behavior. Check Accessibility trust, unavailable editor focus and Secure Input separately.

1. When Accessibility is unavailable, show a specific recovery action before dictation and recheck after permission changes. Test denial and recovery without reinstalling.
2. Capture an eligible field at start and verify the same field before insertion. Test initial transient lookup failure, permanent failure, changed focus, disabled controls, password fields, Secure Input and excluded terminals. Never guess a destination or send a duplicate paste.
3. Explain a blocked insertion and preserve existing local recovery and clipboard behavior. Test each failure message, clipboard restoration and no automatic submission.
4. Require an installed upgrade smoke check for release. Verify signature continuity, then dictate twice into blank TextEdit and the affected editor before and after replacing a test build. Confirm exact insertion once per attempt, no permission reset, clipboard restoration and no insertion after switching fields. Record any permission prompt or unverified case as a release blocker.

Inputs are existing macOS trust, focus and dictation state. Outputs are local status, reason codes and existing verified insertion. No new secrets, transcript logging, network calls or persistent data. Excludes changing system permissions, signing credentials, recognition models and publishing.
