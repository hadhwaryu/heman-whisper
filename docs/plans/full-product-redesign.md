# Full product redesign implementation plan

Status: Approved

The approved [full product spec](../features/full-product-redesign.md) expands the original dialog work. Preserve that working baseline while building reusable controls and integrating the approved visual direction.

| Slice | Files and behavior | First check and completion |
|---|---|---|
| Design proof | Standalone local prototype showing Dictate, Speech & sound, and recording state alongside each other, with light and dark appearances. | Review hierarchy, keyboard use, state transitions, and layout at 720px. Use sample data and simulated recording. |
| Shared UI and first integrated surfaces | `src/styles/theme.css`, `src/components/ui`, `src/App.tsx`, `src/components/Dictate.tsx`, general settings, and `src/overlay`. Share semantic colors, field layout, focus, and recording state cues. Use existing settings and overlay events. | Add failing Playwright checks for the Dictate practice flow, saved Preferences values, and overlay phase labels on the normal entry points. Compare against the proof in light and dark appearances. |
| Remaining settings and content | `src/components/settings`, model pages and menu, Vocabulary, History, footer, tray labels, and update and job notices. | Cover navigation, edits, and availability of existing settings, including privacy rules. Review dense fields, overruns, and error recovery. |
| Setup and prompts | `src/components/onboarding`, shared dialog, updates, and confirmation callers. | Cover denial, retry, resume, and keyboard cancellation. Keep native permission boundaries and existing settings identifiers. |
| Verification | Playwright and existing frontend checks, arm64 package, native smoke test. | Verify native Raw and Smart dictation, overlay status over another app, focus-safe insertion, and disabled retention. Record any unavailable checks. |

## First integration checkpoint

- Dictate now has an editable practice field. Global shortcuts select Raw or Smart, and recording events drive the status strip. The preview's simulated recording button is replaced by a focus action.
- Speech & sound is the first Preferences page. Shortcuts and Languages have separate entries. Existing settings commands and option availability are preserved.
- Compact and Live recording overlays use the shared palette. The displayed state follows actual microphone readiness and processing events. The existing cancel and live text behavior is covered by tests.
- Thirteen Playwright cases passed against the compiled frontend with a mocked desktop bridge, including reloading a saved sound preference. The 720 × 600 Dictate and Preferences screens were reviewed in both appearances, and the compact overlay was reviewed at its native size. Build, lint, keyboard tests, base translation parity and color fallbacks passed.

## Preferences, Vocabulary, and History checkpoint

- Preferences uses the shared surface, field, dropdown, focus, and dialog treatments across categories. Insertion has its own page. Smart fields have accessible names and fit the minimum window width.
- Vocabulary has a labeled input, inline validation, and a saved-words list. History is directly accessible and distinguishes paused retention from a failed read. Existing transcript and file actions remain available. Destructive history deletion requires confirmation, with keyboard focus restored on cancellation.
- All 19 Playwright tests passed with the desktop bridge mocked. Build, lint, keyboard tests, base translation parity, color fallback checks, and diff validation passed. Reviewed Preferences in both appearances at 720 × 600, as well as populated History and Vocabulary renders. Additional copy uses the English fallback.

## Setup and prompts checkpoint

- Added the shared window header, progress navigation, and action footer to setup and recovery. Practice uses a real editable field and reviews languages, model, shortcut, and launch preference before opening Dictate.
- Model setup and migration show transfer and verification states, offer retry after interruption, and reuse the existing download and selection commands. Dialogs share a visual treatment and retain safe focus and cancellation.
- All 22 Playwright cases passed with the Tauri bridge mocked, covering readiness, permission recovery, interrupted downloads, practice completion, and confirmation focus. Reviewed the setup screens at 720 × 600. Frontend build, lint, keyboard tests, translation parity for existing locales, color fallbacks, and diff validation passed. New copy uses the English fallback.
- Live permission prompts, microphone, global shortcuts and text insertion still require a native macOS smoke test.

## Installed History controls

- History controls pause saving without deleting previous entries or discarding the count. Enabling an older count-based profile with a zero limit starts at 50. Reducing the count requests confirmation before the existing retention cleanup runs.
- Audited Dictate, Vocabulary, History, and Preferences plus all ten Preferences destinations at 720 × 600 in light and dark. All 24 browser tests and six targeted product checks passed. The production arm64 bundle retained the app identifier and purple icon, passed strict signature verification, and opened from the regular Applications path.
- The prior regular bundle was backed up and the separate preview bundle moved to Trash. Existing app data was retained. macOS requested Microphone and Accessibility reauthorization for the signed update.
