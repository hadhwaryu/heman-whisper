# Product brief

Heman Whisper is a system-wide dictation app for Apple Silicon Macs. Use a global shortcut to speak into a supported app, then review the inserted text. The design processes speech and text locally by default, with no mandatory account or cloud API.

On Mac, tap Control for Light Cleanup or Option for Smart Cleanup. Speak as you press the key. Tap the other key to switch modes for the whole draft. Tap the active key again to finish and paste once. Pressing Shift during Light applies Smart while keeping the Light shortcut to finish. Check Dictate for saved shortcuts on existing profiles.

With a supported streaming model and Noise reduction off, Live shows a read-only preview. Keep keyboard focus in the destination and edit the text there after insertion. The preview can change as you speak. The selected cleanup mode applies to the final transcript.

Light makes minimal local edits and keeps spoken corrections. Smart starts with the Light draft and can resolve corrections and organize thoughts while preserving intent, facts and technical vocabulary. If refinement fails, the Light draft goes through the same destination check. See the [cleanup modes specification](features/cleanup-modes.md).

The first release targets personal dictation on macOS. See the [MVP specification](features/mvp.md) for acceptance criteria.
