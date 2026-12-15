# Live preview speed plan

Session e759726936de4daea393026b2cce55ce in hadhwaryu/heman-whisper. Base feat/live-preview at 52f2c0d1894f549f2b6b22d96b1fa9b3f5e2468f matches the installed build. The user wants faster feedback without losing accuracy or the ending. Keep the previous session and unrelated mode-switch work separate.

1. Benchmark the three window sizes using the cached model on synthetic recordings. Log timing and resource tradeoffs by window, including errors and missed markers. Select only a measured improvement.
2. Start with failing preset and fallback tests in src-tauri/src/engine_supervisor/preview.rs. Adjust preview scheduling there and the selection in worker.rs only. Compare paired replays with the original primary stream. Keep exact final output and avoid sustained overhead. Reject regressions.
3. Run Rust and Bun tests, lint, build, formatting and Brave overlay checks. Verify the local signature before upgrading a qualifying build with rollback. Test synthetic dictation in an empty Codex input without sending. Confirm the ending, insertion and clipboard restoration. Leave the current app installed if no candidate qualifies. No push, PR or merge.
