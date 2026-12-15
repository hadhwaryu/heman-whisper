# Dictation reliability and recovery

Proposed for Apple Silicon macOS. The owner's request covers all 17 findings in the architecture review of main at 46c9023. Each ID maps to a regression in [the implementation plan](../plans/architecture-safety.md).

## Required outcomes

1. R1 and R2. Incomplete capture never auto-inserts. Each take has at most one dispatch and a truthful outcome. A clipboard read alone cannot prove insertion. Never read field content for verification. Offer explicit copy of available interrupted or unconfirmed drafts in the main window with a warning, without automatically replacing the clipboard. With History off, keep one draft in memory for at most 60 seconds, clearing on dismissal, cancellation, new take or exit. No recovery for cancelled takes.
2. D1 and R3. Preserve the original recognition result. Accept only explainable edits to the Light draft, including unambiguous spoken corrections. Unsupported changes, failures and expiration of a single two-second Smart deadline return Light through the same destination checks. Ignore late results.
3. S1 and M2. Serialize preference changes. Confirm successful durable History changes before reporting success. A failed disable pauses capture to History immediately and warns that a restart may restore the previous choice. Failed enable stays paused. Preserve existing profiles.
4. S2, D2 and D3. Retention preserves stars and imports, removes eligible records deterministically, reconciles owned audio after crashes and keeps visible History consistent. Surface outstanding deletion failures.
5. S3. Restrict desktop permissions, asset access and content sources to required functions. Overlay receives only what it needs.
6. P1, P2 and P3. Bound live backlog, capture and imports. Propose a configurable 15-minute default take limit with warning 60 seconds before stopping. A limit stop requires review. Measure listening and insertion separately.
7. O1 and O2. Exercise regressions and meaning preservation on proposed changes. Preserve manual candidate checks for hardware, signing and offline operation.
8. M1 and M3. Isolate session ownership and document the current architecture. Preserve keyboard gestures, focus, offline Light, vocabulary, read-only Live, existing retention defaults and cancellation.

## Boundaries and manual acceptance

Inputs include recorder status, timing, clipboard ownership, Accessibility metadata and storage errors. Outputs include local notices, transient recovery text, updated settings and recording lifecycle metadata. No new secrets, telemetry, remote inference, transcript logs, real user fixtures, protection changes, installation or publication. CI would run only after separately authorized publication. No cross-platform expansion.

On a disposable Mac profile, dictate synthetic corrections in TextEdit and Brave. Disconnect input mid-phrase, change fields, cancel, copy during paste and repeat with History disabled. Verify actual destination text, single dispatch, recovery expiry, clipboard ownership and no new saved data. Relaunch after a successful disable and after simulated storage failure. Repeat offline and with delayed Smart. Record only status and timing.
