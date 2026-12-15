# Speech verification
Session 4ada5de4ccdd49ee8311ed3798238f6c, hadhwaryu/heman-whisper at 7f5672d. Owner directed local build, Mac installation and repeat tests. No publication or merge.
1. Reproduce unwanted English on the original synthetic WAVs. In managers/transcription.rs check speech activity and articulation on shared batch and live input. Expect four empty results and the original clear sentence.
2. Test and reject filler-only English results before Smart or insertion. Preserve short commands.
3. Run Rust tests and signed release checks. Compare installed Qwen3-ASR Q8 results with the baseline and replay through TextEdit. Report missed speech and false positives.

## Delivery update

The owner subsequently requested publication of both changes together in one PR to main. Merge requires human review. The Mac installation predates integration with the background noise update.
