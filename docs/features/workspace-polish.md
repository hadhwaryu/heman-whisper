# Heman Whisper workspace redesign

Approved against 9f900e4

A frequent Mac user should be able to glance at Dictate, see whether they can speak, and identify the right keys. Keep the green icon and brand palette. Use system typography, a quiet neutral sidebar, clear selection, and one continuous working surface in light and dark modes.

## Observable requirements and evidence

1. Dictate pairs readiness with the configured Raw and Smart keycaps directly above a spacious practice editor. Keep Clear, the model name and history state where applicable. Verify raw-only, smart-only, both, and absent bindings in app.spec.ts.
2. Make the existing recovery action the strongest control when access or model setup fails. Preserve missing-shortcut guidance. Exercise checking, unverified access, missing model, error, retry and ready states with mocked stores. Never show false readiness.
3. Use consistent navigation, headings, aligned controls and visible keyboard focus through onboarding, models, shortcuts, vocabulary, history, preferences and dialogs. Keep all destinations, localized copy and handlers. Exercise navigation and onboarding in app.spec.ts and run history and vocabulary suites for empty, populated and existing failure states.
4. Keep the compact recording overlay readable over light and dark apps. Preserve existing timing, microphone feedback, processing and cancellation behavior. Verify both overlay suites and manually check on macOS with reduced motion.
5. At the smallest supported window and a large desktop size, keep actions reachable and long translations readable, including RTL. Verify keyboard order, contrast, reduced motion, light and dark screenshots, Hallmark app checks and project color fallback checks.

## Boundaries

First inspect src/styles/theme.css, src/App.css, src/App.tsx, src/components/Sidebar.tsx, Dictate.tsx and PracticeTranscript.tsx in that component directory, and src/overlay/RecordingOverlay.css. Confirm the complete file list in the plan. Preserve routes, component trees and test hooks.

Existing inputs are settings, model and access state, audio level, shortcuts and user text. Outputs change only in presentation. No new secrets, downloads, external writes, telemetry, transcript retention, permissions or runtime changes. Use synthetic test content. Exclude new features, release packaging and publication.

## Manual acceptance

Open Dictate with no model, check the setup path, then use an installed model. Identify the active shortcuts, dictate a harmless phrase into practice, clear it and navigate by keyboard to Vocabulary and back. Check the overlay during recording and processing. Repeat in dark mode and confirm focus and status remain legible.
