# WhisperPace architecture

## Current decisions for the Apple Silicon beta

- The Rust coordinator owns shortcut transitions. Each stop carries its own audio, interruption and silence results. A supervised transcribe.cpp child isolates native inference failures. Models remain local after download.
- The default capture limit is 15 minutes. Live drops an overloaded preview channel and falls back to batch recognition. File imports stream into private WAVs, with an eight-hour ceiling and a 64 MiB disk reserve. Background recognition selects language from the first minute and yields between chunks.
- Light is the fallback. Smart has two seconds including discovery, uses a local provider and rejects unexplained changes in word order or content. This conservative policy can reject valid paraphrases. No rule guarantees transcription accuracy.
- The Mac checks field identity, security and selection before one paste attempt. A clipboard read shows dispatch activity only. The main window offers explicit copy for up to 60 seconds. Cancellation and a new take invalidate recovery. A rapid follow-up can detach a take before the recorder reports frame loss. That take skips automatic paste and raises an interruption notice. A dispatched chord without a receipt raises a separate warning to check the destination.
- History pause changes require a store save acknowledgement. Retention uses SQLite transactions and orders ties by ID. A shared lock serializes insert and prune through marker cleanup and event delivery. Pending markers allow startup to remove unindexed recordings or preserve indexed files after interruption. No scan deletes unmarked files.
- The overlay only needs display preferences, a native channel for allowlisted events, cancellation and notice dismissal. The main window requests audio by History ID through the recording protocol. The native handler checks the webview label and serves ranges up to 2 MiB. The generic asset protocol is disabled. Native release acceptance and rollback follow [the release checklist](public-beta-release.md).

See [the regression matrix](plans/architecture-safety.md) and [current feature index](features/README.md).

## Local dictation in the Mac beta

Tap **Control** for Light or **Option** for Smart. The app requests microphone input on key-down, discarding provisional samples if the key is part of a typing shortcut. Tapping the other shortcut changes the cleanup mode while capture and live preview continue. Tap the active shortcut again to finish. The final mode applies to all speech in this recording. The app checks the original destination before a single paste. Existing profiles can have different shortcuts. Check **Dictate** for the saved keys.

![Tap Control for Light or Option for Smart. Local recognition and cleanup feed a shared destination check before paste.](../assets/diagrams/local-dictation.svg)

The [Live preview](features/live-preview.md) displays provisional recognition results without taking keyboard focus. Only the final recognition result feeds cleanup. The overlay cannot submit replacement text.

Supported speech models can use Vocabulary hints in either mode. Light applies local rules. Smart uses an optional local model to refine the Light draft. If the model is unavailable, refinement fails or it takes longer than two seconds, the app keeps the Light result. Both routes use the [same paste checks](plans/reliable-paste.md).

[Detailed architecture diagram adapted from Archify](../assets/diagrams/dictation-architecture.svg) · [Privacy and permissions](../PRIVACY.md)
