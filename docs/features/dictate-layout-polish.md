# Dictate layout polish

Approved · Mac desktop · Operate · baseline b414050

A returning user should see whether dictation is available and immediately match a mode to the keys to press in another app. Preserve the green waveform, restrained light and dark surfaces, existing text and native window conventions.

The stored previews show mode labels competing with the neighboring keycaps. The current flex layout wraps whole pairs independently. History off occupies a separate tier with its own short rule, so toggling retention can shift the centered group.

## Observable requirements and tests

| ID | Experience | Verification |
| --- | --- | --- |
| R1 | Center the waveform, readiness heading and hint as one group. Tighten the icon gap and give the shortcut list more separation than the heading and hint. | Compare light and dark captures at the default and minimum supported window sizes. Verify the hint wraps without clipping. |
| R2 | Show a compact two-column list beneath the hint. Align mode names on the left and start all key combinations on the same vertical line. Keep the mode names legible at normal text contrast. Keycaps remain static keyboard hints. | In tests/app.spec.ts check aligned edges, configured order, one or two bindings, long labels and custom keys. At narrow widths stack each label above its keys if necessary. No horizontal scroll. |
| R3 | Place the existing History off text alongside the model in the Dictate footer, without a second divider. Keep the model selector and version visible. | Toggle history in fixtures. Assert the hint and shortcuts stay in place, status disappears when enabled, and footer items never overlap. Check other pages for unchanged footers. |
| R4 | Give setup or recovery actions the shortcut list’s place when unavailable. Keep checking, permission, model, error and missing shortcut states distinct. | Exercise each state in app.spec.ts. Verify no misleading shortcuts, keyboard focus visibility and correct destinations or retry. |
| R5 | Preserve navigation, selected state and focus across Dictate, Vocabulary, History and Preferences. | Walk all four pages with keyboard at minimum and default sizes in both themes. Check text contrast of at least 4.5 to 1 for small labels and 3 to 1 for focus indicators. |

## Boundaries

Use existing status, bindings and retention settings. Render only existing localized values. No new inputs, persisted outputs, secrets, external writes or dependencies. No changes to recording, model selection, shortcut assignments, cleanup, history policy, website or overlay. Keep mode names data-driven so the separate Light and Smart work can use the same layout without importing it here.

## Manual acceptance

Open Dictate in each appearance, resize to the smallest supported window and identify each mode and shortcut. Switch history on and off with synthetic data. Check the central group stays steady. Navigate to Shortcuts by keyboard and confirm a changed binding appears on return. Inspect a missing-model fixture and confirm setup is the clear next action.
