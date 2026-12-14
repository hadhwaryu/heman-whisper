# English-only dictation
Owner requested implementation of the English default for hadhwaryu/heman-whisper main d9d9cd8, session 4eb50e97bc7949dda36d4e7f30600917. Build and verify locally. Publication and merge unspecified.

1. Test fresh and legacy settings through settings.rs defaults and migration. Preserve deliberate overrides after restart.
2. Test fixed English routing in language_detection and transcription including unsupported models. Check the Qwen3-ASR request without changing model weights.
3. Test synthetic Chinese, Spanish and English fixtures through transcription and actions. Reject clear mismatches before cleanup and fall back to validated Light text after Smart. Preserve technical English. No translation or general noise classifier.
4. Run Rust tests and diff checks. Manual Mac acceptance follows the spec. No personal recordings.

## Delivery update

The owner subsequently requested publication of both changes together in one PR to main. Merge requires human review. The Mac installation predates integration with the background noise update.

This publication targets main at c36e1ae after PR 41 and includes the speech verification plan. The owner authorized publication and manual review handoff only. The owner performs the merge.
