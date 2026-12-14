# MVP specification — proposed handoff
Convert this into the actual heman-dev spec format after discovery. Product scope agreed; formal gates not yet executed.

| ID | Requirement | Acceptance evidence |
|---|---|---|
| R1 | Configurable global shortcut starts/stops recording | Shortcut and conflict tests; Mac smoke test |
| R2 | Offline speech recognition after model download | Transcribe with network disabled |
| R3 | Insert text into active supported app | Browser, editor, chat and terminal smoke tests; focus-change and clipboard tests; avoid unsafe insertion into sensitive fields |
| R4 | [Light Cleanup](cleanup-modes.md) keeps spoken corrections without a language model | Offline output and shortcut tests |
| R5 | Smart Cleanup removes filler, repetitions and false starts, fixes grammar and punctuation without inventing facts or answering dictated questions | Verify preservation of names, numbers, dates, negation and intent |
| R6 | Configurable technical vocabulary | Dictionary persistence and recognition/correction tests |
| R7 | Live refinement failure or timeout keeps Light edits and preserves the raw transcript in enabled history | Inject failure and timeout; verify fallback |
| R8 | Audio and transcripts local by default | Offline test, outbound traffic check, retention review |
| R9 | Heman Whisper branding and distinct identifiers | Inspect package metadata, UI and notices |
| R10 | Installable macOS app with permissions and model setup documented | Build and launch on target Mac |

Out of scope: meetings, speaker diarization, translation, advanced personalization, shared runtime, Windows/Linux expansion. App-aware profiles and selected-text commands deferred.

Security: see ../security.md. Verify requirements against the macOS build. Treat model output as text. Open questions include licenses, model/runtime choice, packaging/signing, and hardware measurements. Resolve through discovery before locking implementation.
