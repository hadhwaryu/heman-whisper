# Immediate mode feedback

Approved follow-up to cleanup modes.

1. Show a visual preview of the selected modifier shortcut before the hold threshold. Request provisional audio at key-down as described in [dictation handoff](dictation-handoff.md). Test with pending holds, typing and Secure Input.
2. Put a prominent green LIGHT or purple SMART badge beside the current phase. Use distinct backgrounds and waveform colors in compact and live overlays. Test before and after microphone readiness, upgrades, contrast and fit.
3. Respect custom bindings. Keep Shift upgrade and use Control for Light and Option for Smart by default on Mac. Check persisted shortcuts after restart.
4. Keep the badge and meter stationary from key press through the first audio callback. Do not flash a startup message or close the preview between recognition of the gesture and capture. Verify both tap and hold and both overlay sizes.

Only existing local key states and overlay events are used. No new secrets or network calls. Manually check both shortcuts and Command+C on Mac.
