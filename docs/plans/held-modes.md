# Held shortcut integration

The owner requested the approved hold-switching behavior on current main through GitHub publication and manual review. Target hadhwaryu/heman-whisper at 77a906da4e3e7cc73661aaef71f89584fe90f161, integration 68efbd239a9649f18b97aed699e3d434. Preserve the original local work at f5ccf8b1948ed1bffe9b1a1c5ee6b6684fd20f35 and its one spent Shift correction. No automatic merge, deployment or permission changes.

1. Reproduce cancellation on the new base using modifier_shortcuts.rs. Verify both key orders, repeated taps, Shift timing, custom chords, typing and secure input. Explain the final release in README.md.
2. Integrate transcription_coordinator.rs with Enter-to-finish. Check that only a locked recording accepts Enter, a held recording keeps its original owner, and the last release stops once in the selected mode. Cover queued and live recording.
3. Run the Rust, keyboard, Bun, Python and simulated Brave tests, lint, type checking and secret scans. Obtain independent review on the clean commit before publishing for protected owner approval. Physical Mac recording and insertion require a separate check.
