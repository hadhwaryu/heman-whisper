# Live dictation preview

Live is a read-only view of speech in progress. Keep the destination focused and edit in your app after the text appears. The selected cleanup mode applies to the final transcript even if you scroll back or click the preview.

| Requirement | Overlay test |
| --- | --- |
| R1. Show up to two readable transcript lines on a dark rounded surface. Follow new words unless the reader scrolls back. | Stream short and long synthetic text at both screen edges. Check line height, newest words, scroll-back and return to bottom. |
| R2. Use a green recording indicator while listening. Preserve distinct Light and Smart badges, backgrounds and meters. | Check both modes, microphone readiness, Shift upgrade and removal of the indicator when recording stops. |
| R3. Keep available text steady during transcription and cleanup. Add a subtle shimmer to the working state and retain the existing fade on dismissal. | Simulate both phases, empty input, cancellation, notices and hide. Verify no shimmer or animated exit under reduced motion. |
| R4. Keep controls and notices legible and leave compact mode unchanged. | Run existing overlay tests and check long notices, timer and cancel at native window sizes. |
| R5. Prioritize faster provisional words for Parakeet Unified English Live. Compare 320 and 480 ms windows against the 2080 ms baseline. | Replay the same synthetic speech locally. Measure first words, median and p95 word lag, stop-to-paste time, CPU and memory. Require lower median and p95 lag without delaying paste. |
| R6. Keep the original full-context stream authoritative. Never paste speculative text. | Compare final recognition with baseline on identical audio including names, numbers, negations and abrupt endings. Require identical final transcripts. Bound preview work and fall back to original streaming on overload or failure. |
| R7. Show the finalized ending in the active preview before it disappears, including short utterances with no interim result. | Verify the last words visibly render through dismissal without delaying paste. Cover both modes, scrolled text, stale updates, rapid restart, cancellation, fallback and empty results. |
| R8. Keep the Live transcript read-only and leave keyboard focus in the destination. | Click and scroll the preview. Verify that it has no text input, speech continues, and both modes still finish in the original field. |

Use only existing local audio and transient text. No new inputs, secrets, storage, logging, network calls or external writes. Leave final recognition, cleanup, paste timing, focus checks, overlay preferences and native window dimensions unchanged.

On Mac, dictate several sentences into a scratch document in both modes. Check that the latest words remain readable, the target keeps focus, and finishing inserts once and dismisses smoothly. Repeat with reduced motion and cancel before paste.

Stop immediately after a distinctive final number. Confirm it appears in the overlay and in the destination. Compare with a longer pause. Use synthetic test material only.
