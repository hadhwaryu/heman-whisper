# Listening timer in tenths

Approved · Recording overlay

Show that capture has begun within the first second. A single fractional digit keeps the seconds easy to scan.

| ID  | Observable requirement                                                                                                                              | Verification                                                                                                                    |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| R1  | Hide the timer during microphone setup. Show 00:00.0 with Listening when the first samples arrive, even during silence.                             | Simulate setup, readiness and silence in the overlay.                                                                           |
| R2  | Show elapsed tenths from a monotonic clock. Delayed updates catch up.                                                                               | Advance a controlled clock through 99 ms, 100 ms, 1 s, 11.24 s and 60 s. Expect 00:00.0, 00:00.1, 00:01.0, 00:11.2 and 01:00.0. |
| R3  | Use bold seconds, quieter minutes and a smaller baseline-aligned fraction. Keep digit widths stable and avoid repeated screen reader announcements. | Inspect computed styles, accessibility tree and control positions across rollovers in compact and streaming layouts.            |
| R4  | Stop counting on release, cancel or dismissal. Start each new capture at zero.                                                                      | Exercise processing, cancel and restart with a controlled clock and check that no stale timer runs.                             |

Manual Mac check — Hold the shortcut, pause silently, speak, release and repeat. Verify the first tenth, stable waveform and controls, and a fresh zero on restart.

Uses existing capture state and local clock only. Output is visual elapsed time. No new audio access, secrets, storage, network or external writes. No precision setting, model changes, shortcut changes or paste changes.
