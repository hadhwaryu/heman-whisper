# Listening timer implementation plan

Completed · verification record · [Approved specification](../features/listening-tenths.md)

The compact and live overlays share a listening row. Keep their existing recording-ready signal, which represents the first microphone samples. Measure time from that event so microphone setup and delayed rendering do not distort the duration.

## 1. Start and count in tenths (R1, R2)

In tests/recording-overlay.spec.ts and tests/recording-overlay-redesign.spec.ts, install and pause the Playwright clock before readiness. Update both whole-second expectations and first reproduce the missing fractional digit. Test both recording and streaming with no mic-level events. Keep the existing startup, AI and waveform checks.

In src/overlay/RecordingOverlay.tsx, record performance.now() on readiness and calculate whole elapsed tenths from that origin on a 100 ms schedule. Use the schedule only to refresh the display. Keep the clock update local to the timer so streaming text does not rerender on every tick.

Pass when setup shows no timer, Listening begins at 00:00.0, and 99 ms, 100 ms, 1 s, 11.24 s and 60 s show 00:00.0, 00:00.1, 00:01.0, 00:11.2 and 01:00.0. Simulate a delayed callback with a clock jump and verify immediate catch-up.

## 2. Stop and restart safely (R4)

In tests/recording-overlay.spec.ts, exercise release into processing, live finishing, cancellation followed by hide, dismissal and rapid restart. Check for stale callbacks after teardown using the controlled clock. Reproduce any failure before editing src/overlay/RecordingOverlay.tsx. Preserve existing lifecycle guards where they already pass.

Dispose of scheduled updates when listening ends or the timer unmounts. Pass when advancing time after exit causes no timer updates, setup remains untimed and each new capture starts at zero with one running timer. Preserve the transcript while finishing and the existing cancel command.

## 3. Emphasize seconds (R3)

First add failing layout and accessibility checks in tests/recording-overlay-redesign.spec.ts. In src/overlay/RecordingOverlay.tsx and src/overlay/RecordingOverlay.css, split the display into quieter minutes, bold seconds and a smaller baseline-aligned decimal with one digit. Use tabular numerals and existing theme colors. Expose a single readable timer with live announcements off.

Pass when 00:09.9 to 00:10.0 and 00:59.9 to 01:00.0 leave the waveform and cancel button in place. Check both overlay sizes, Raw and Smart labels, clipping, computed font styles and the accessibility tree.

## Verification

- Run the affected Playwright specs after each slice. Run bun run build, bun run lint, bun run test:keyboard and bun run test:playwright after integration. Check formatting on changed files and review the diff.
- On macOS, use a build from this branch in a temporary test location. Verify the running executable path before testing. Hold the shortcut over a blank TextEdit document, pause silently, speak, release, repeat and cancel. Verify the first tenth, stable controls and reset in compact and live modes. Report native observations separately from simulated tests. Leave the installed app intact.
- Keep changes confined to the overlay, tests and documentation. Preserve capture, transcription, cleanup, paste and privacy behavior. No new settings, storage, dependencies or native events.

Delivery scope covers the listening timer on main at 590dfb7, including implementation, tests, independent review, fixes and one PR. Merge requires eligibility under Heman Dev 3.1.

## Verification record

- R1 and R2 passed with controlled time in both modes. The original display omitted fractions. A fixed refresh interval also missed the minute boundary after a simulated delay, so the next refresh now aligns to the capture start.
- R3 passed the layout and accessibility checks. Reducing waveform spacing kept the AI label visible without changing native window dimensions.
- R4 passed release, cancel, late readiness, restart and outstanding timeout checks. Independent review prompted a paused lifecycle clock and explicit cleanup assertions.
- All 34 browser tests passed, as did the production frontend build, lint, keyboard tests and strict type checking for both overlay specs. Rust passed 364 tests with 20 ignored. The dependency audit matched the unchanged base, including 59 advisories.
- The signed debug build on Apple Silicon showed 00:00.0 and 00:01.2 over TextEdit using synthesized Left Option events. Escape dismissed the timer. The active model used the compact path. Live mode was exercised through the simulated desktop bridge only.
