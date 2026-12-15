# Recording gesture feedback

Session f0e0bcf0613642c49f569fd35fea531a on hadhwaryu/heman-whisper main at 2fd2bff8a2e40b2a65afe90cbe35e24abd867d96. The owner requested applying Auto, keeping both explicit modes, showing how recording is controlled and rechecking flows. Local implementation and verification only because the overlay and coordinator fall outside automatic publication. Preserve saved choices, timing, cleanup and paste rules.

1. Test shortcut transitions in transcription_coordinator.rs. Feed the current gesture to RecordingOverlay.tsx and style it in RecordingOverlay.css. Confirm tap, hold, switching and reset follow the same recording.
2. Test the selector and listening feedback. Clarify Auto in ShortcutActivation.tsx and use existing translations where possible. Verify frontend build, tests, Rust suite and paste regressions. Record any untested device flows separately.
