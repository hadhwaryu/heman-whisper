# Heman Whisper dialog redesign implementation plan

Status: Approved

Spec: [Dialog redesign](../features/dialog-redesign.md)

Use the committed MVP as the baseline. The MVP worktree contains pending branding edits in files this feature also touches. Keep that worktree untouched. Before combining the changes, review overlaps in the navigation, global theme, and About screen and retain the approved assets and branding.

## 1. Open on Dictate and reorganize navigation

Files: `src/App.tsx`, `src/components/Sidebar.tsx`, `src/App.css`, `src/styles/theme.css`, settings components and locale strings, `tests/app.spec.ts`.

Start with Playwright cases for the default landing view, navigation to every existing settings destination, saved mode and shortcut, and recovery links. Replace the left rail with Dictate, Vocabulary, and Settings. Pull the existing shortcut and vocabulary controls into their new destinations. Use the settings and model stores as the source for mode, shortcut, and readiness. Treat loading or failed status checks separately from a confirmed ready state. Retain the existing platform permission recovery entry point and route missing models to model settings.

Done when a returning user can see readiness on open, reach the specific action for each blocker, and access every existing control under its new location. Verify that the smallest supported window keeps the primary action and keyboard focus visible.

## 2. Make first run a three-task flow

Files: `src/components/onboarding/OnboardingFlow.tsx`, `OnboardingShell.tsx`, `onboardingStore.ts`, affected onboarding screens and locale strings, `tests/app.spec.ts`.

Start with Playwright cases for access denial and recovery, first model download and retry, interrupted setup, and completing a practice dictation. Put access first, collect language and model choice on the recognition task, and move model-ready users directly into practice. Keep the existing permission callbacks, download progress, retry handling, and practice shortcut wiring. Normalize saved steps from existing installs into the new tasks without dropping saved choices or download state. Keep preview mode free of live side effects.

Done when all three tasks can be completed in order, users can resume from a saved legacy or current step, and returning users with missing permissions go straight to recovery.

## 3. Apply the prompt layout and keyboard behavior

Files: `src/components/ui/Dialog.tsx`, `src/components/whats-new/WhatsNewModal.tsx`, in-app confirmation callers and locale strings where applicable, `tests/app.spec.ts`.

Start with keyboard tests for open, initial focus, Tab and Shift+Tab wrapping, Escape on dismissible prompts, and restoration to the opener. Apply the shared title, body, and action layout. Start focus on the cancel action for destructive prompts. Keep native system dialogs in place.

Done when the existing prompt paths have clear actions and users can dismiss supported prompts with the keyboard without triggering a destructive operation.

## Verification

Run each new Playwright case against the old behavior before implementing its slice. Run the affected frontend checks after each slice. Before delivery run the full Playwright suite, frontend build, lint, keyboard tests, translation and color checks. Review the actual UI and verify first run, permission recovery, model handling, shortcut, Raw and Smart dictation, and insertion on an Apple Silicon macOS build. Record any check the environment prevents.


## Verification record

- Eight Playwright tests passed against the production frontend, served from a local static server because Vite denies development serving from a worktree inside Git metadata. The tests mock the desktop command bridge.
- Reviewed the Dictate and permission screens in Chromium at 720 × 600. Verified the release notes keyboard loop and focus restoration on model deletion cancellation.
- The frontend build, lint, keyboard tests, five Heman-specific Bun checks, base translation parity, and color fallback check passed. New workspace copy uses the English fallback.
- Live microphone input, global shortcut handling, Raw and Smart processing, and insertion into another app require an interactive macOS smoke test.
- The isolated macOS package built successfully. The executable is arm64, the expected bundle ID is present, and strict signature verification passed. The package is ad-hoc signed.
