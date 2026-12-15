# Live preview implementation plan

WhisperPace · feat/live-preview · session 44d3fc8b1f334f2ea7664f9d7fed2ebe<br>
Target hadhwaryu/heman-whisper main at de4d591ed0963274e85c8f80cd78e8668d914746

The owner approved [revision 2](../features/live-preview.md) and requested implementation. Prioritize faster words and a visible ending without changing final accuracy. The original delivery grant covers visual polish only. The expanded engine work requires separate human handling for publication. No installation, settings edits, downloaded models, personal audio, new persistence or external services.

## 1. Make the ending visible first (R7)

Start with failing Rust and Brave overlay tests for a short utterance without a partial result and a longer one missing its last number. In src-tauri/src/actions.rs, managers/transcription.rs and src/overlay/RecordingOverlay.tsx, use the completed recognition result after cancellation checks, including batch fallback. Bind updates to the recording and prevent a late partial or previous session from overwriting the ending. Reveal the bottom on completion and keep it visible through dismissal, even with reduced motion. Never wait for the display before pasting. Verify cancellation, empty results, rapid restart, scroll-back and both cleanup modes.

## 2. Accelerate the preview only (R5–R6)

Start with tests for routing, overload and isolation in src-tauri/src/engine_supervisor/{worker,protocol,supervisor}.rs and managers/transcription/live.rs. Only for Live Parakeet Unified English, create a second session sharing the loaded model. Feed it via a bounded nonblocking queue. Return provisional text separately from primary progress and finalization. Drop the fast path on failure or backlog, retain the original preview and stop extra work at recording end. Keep primary recognition, timing metadata, cleanup, history and insertion independent. Verify unsupported models and compact mode take the existing path.

Replay identical synthetic English audio through baseline and paired streams with 320 and 480 ms windows. Include short numbers, names, negation, long speech and abrupt stops. Measure first word, median and p95 word lag, CPU, peak memory and stop-to-paste timing across repeated warm runs. Accept only lower median and p95 lag, identical final text and no measurable paste regression. Keep the original path if neither qualifies.

## 3. Finish the display and verify (R1–R4)

Extend tests/recording-overlay*.spec.ts before editing src/overlay/RecordingOverlay.{tsx,css}. Check two visible lines, scroll pinning, both anchors, green listening cue, distinct modes, working shimmer, reduced motion, notices and compact geometry. Run Rust tests, frontend build, lint, formatting and overlay tests in external Brave. Check native focus and single insertion with synthetic speech on Mac when available. Report measured results and remaining gaps separately.
