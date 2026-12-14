# Workspace polish implementation plan

Approved for [the approved specification](../features/workspace-polish.md) on feat/workspace-polish, based on 9f900e4.

Use the green brand, system type, quiet surfaces and clear keyboard focus. Sidebar.tsx currently renders a header. Keep compact navigation at the native 720 × 600 minimum so the editor has room. Use the approved sidebar at wider sizes. Preserve navigation order, handlers, translated labels, routes and test hooks.

## Approach

Install from bun.lock with bun install --frozen-lockfile. Establish baseline checks and capture both appearances with synthetic state before changes. Apply Hallmark in app scope. For each slice, extend the listed tests first, demonstrate the new check fails for the intended reason, implement, rerun and inspect both appearances. Preserve existing coverage. Stop and isolate regressions before continuing.

| Slice | Implementation files | Test and acceptance |
| --- | --- | --- |
| 1. Shell and controls (R3, R5) | src/styles/theme.css, src/App.css, src/App.tsx, src/components/Sidebar.tsx, src/components/ui/Button.tsx and SettingsGroup.tsx | tests/app.spec.ts checks keyboard focus, selected destination and navigation fit at 720 × 600 and 1440 × 900. All destinations remain reachable with long labels and RTL. |
| 2. Dictate (R1, R2) | src/components/Dictate.tsx, src/components/PracticeTranscript.tsx, src/App.css | tests/app.spec.ts checks readiness and configured keycaps above the editor for Raw, Smart, both and neither. Verify checking, unverified access, missing model, failed load and retry. Only the relevant recovery action receives emphasis. Verify typing, Clear, model and history indicators. |
| 3. Settings and lists (R3, R5) | Under src/components/settings, CustomWords.css, history/HistorySettings.css, models/ModelsSettings.tsx and ShortcutInput.tsx, plus src/App.css | tests/app.spec.ts, tests/history-redesign.spec.ts and tests/vocabulary-redesign.spec.ts check aligned rows, wrapping, keyboard edits and reachable actions across existing empty, error and populated views. Confirm settings still persist through existing commands. |
| 4. Setup and dialogs (R3, R5) | src/components/onboarding/OnboardingFlow.tsx, model-setup.css and screenTransitions.css in that directory, src/components/ui/Dialog.css | tests/app.spec.ts checks access recovery, model retry, resume, reduced motion, initial focus, Escape and focus restoration. Setup actions stay visible or scroll into view at minimum size. |
| 5. Recording (R4, R5) | src/overlay/RecordingOverlay.css and src/overlay/RecordingOverlay.tsx | tests/recording-overlay.spec.ts and tests/recording-overlay-redesign.spec.ts check legible recording and processing states, audio feedback, reduced motion and cancellation. Keep timing and event handling unchanged. |

## Completion

Run bun run lint, bun run build, bun run check:translations, bun run check:color-fallbacks, bun run test:keyboard and bun run test:playwright. Run Hallmark sloplint with --scope app --render against the Vite app on port 1420. Verify captures actually show the intended states using the Playwright desktop mocks where required. Inspect light, dark, RTL, contrast, keyboard navigation and reduced motion.

On a supported Mac verify setup, practice, Clear, Vocabulary and return navigation, then recording over light and dark windows with harmless input. Report unavailable native checks separately. No backend, permission, retention or model changes. No publication or release. Keep the original checkout and other feature worktrees untouched.
