# Cleanup modes

Authorized for hadhwaryu/heman-whisper main cfa215b, isolated as codex/cleanup-base-cfa215b. Scope covers implementation, fixes, review, publication and eligible merge of the approved cleanup modes only. Application changes require human review and merge under heman-dev 3.2.

Start each behavior with a failing test at the indicated boundary.

1. R1–2. Rust settings, shortcuts and coordinator. Test bindings, upgrades, reset, conflicts and stop behavior at settings and input event boundaries.
2. R3–4, R7. Rust actions and cleanup. Test transcript output, preservation and fallback at the processing boundary.
3. R5–6. Recording overlay, settings and onboarding. Exercise rendered state and shortcuts with Playwright, including live transitions and themes.
4. R6. Update README, diagrams and product docs. Compare with actual labels and shortcuts. Run Rust and frontend suites, lint, build, security checks and independent review before publication.

## Verification notes

Use synthetic fixtures for both cleanup paths. Light uses local English rules. Smart keeps the existing prompt and local model configuration. Paired cases cover spoken corrections, numbers, uncertainty, technical terms and model failure. Check the original text on fallback. No live model benchmark is claimed.

The default macOS handler supports the Shift upgrade. The fallback Tauri handler requires a non-modifier key and a mode choice at start. Test physical keys and insertion in a separate macOS account before release. The macOS CLI toolchain uses Apple Intelligence stubs.

## Integration and dependency checks

GitHub main moved to b414050 during implementation. The base update only changed README.md. Keep its setup and troubleshooting layout.

The feature does not change either lockfile. Bun reported no known advisories. Cargo Audit reported 20 advisories in the existing lockfile. The high and critical findings with severity ratings concern zip and quick-xml. Cargo tree excludes zip on the tested Apple Silicon target. Tauri depends on quick-xml through plist. The cleanup paths do not parse XML or archives. This is not a dependency clearance for release. Review all findings and upstream upgrade compatibility separately by 2026-12-20, before distribution. Do not force upgrades in this shortcut change.

## Secure Input remediation

The user authorized a further remediation round after review. The updated base 71afe82 includes the Dictate layout and recovery changes. Keep shortcuts hidden in recovery and keycaps hidden before model setup.

When Secure Input hides letters, Option typing can look like a tap. Suppress modifier-only gestures, discard pending holds and cancel a matching active hold. Recheck queued starts before dispatch. Report the affected bindings as unavailable until Secure Input ends. Test hidden letters, mid-hold activation and recovery after release with synthetic events. For native acceptance, use an empty test password field and synthetic Option combinations. Confirm no microphone start, then verify ordinary dictation after leaving the field.

For keyed push-to-talk shortcuts, Secure Input can also hide the release. Clear the physical key owner and cancel only the matching unlocked hold. Test recovery with a different shortcut. Check generic Option against Left and Right Option for overlap and preserve distinct left and right assignments.
