# Heman Whisper full product redesign

Status: Approved

The previous dialog pass covered navigation, part of setup, and two prompts. This proposal expands the scope to every user-facing surface owned by Heman Whisper on macOS. The existing product brief defines the audience, capabilities, and local-first constraints.

## Design direction

A compact desktop instrument for speaking and writing. The main window opens with a working dictation area. Its upper strip carries readiness and the actual Raw and Smart shortcuts. Below, a writing surface helps the user try a phrase and see what happened, using the existing practice and result behavior. A short set of destinations exposes Vocabulary and Preferences. History is reachable from the main window when relevant to the user's retention policy.

Use cool graphite and slate surfaces, a restrained clear-blue accent for focus and selection, and distinct readable states for recording, processing, and errors. Support light and dark appearances. Use macOS system typography for controls and a monospaced face for shortcuts and measured values. Reuse the same recording indicator in the main window and the floating overlay. Show actual microphone level where the app already exposes it. Build the product's identity around its writing area, status strip, and field layout.

## Requirements

| ID | Requirement | Acceptance |
|---|---|---|
| P1 | Rebuild the main window, navigation, footer, tray entry points, and empty states around common tasks. Give speech, processing, and insertion distinct status language supported by the actual app state. | Open a configured and unconfigured profile. Locate and use the current shortcut, reach blocked setup, and navigate every user-facing destination with mouse and keyboard. |
| P2 | Redesign all preferences and field controls. Group them by speech and sound, shortcuts and insertion, Raw and Smart, models and languages, and privacy and storage. Give text fields, shortcut capture, toggles, menus, sliders, model rows, and validation messages a consistent alignment, spacing, and state vocabulary. Keep every existing control reachable under its existing availability rules. | Walk each existing preference from the new information architecture. Change and reopen a saved value. Verify disabled, loading, validation, and error states and the conditional appearance of advanced options. |
| P3 | Redesign first-run setup, permission recovery, model migration, model choice, progress and retry, and the practice step. Use one task per screen and make the next required action clear. | Exercise clean setup, denied permissions, an interrupted download, a legacy saved step, a simple practice dictation, and return to the main window. |
| P4 | Redesign Vocabulary, History, file-drop and transcription progress, update notices, release notes, confirmations, and About. Apply the new field and state patterns to empty lists and failed actions. | Add and remove a vocabulary entry, check enabled and disabled history, cancel a destructive prompt with focus restored, and inspect update and job failure states. |
| P5 | Redesign the floating recording UI for capture, processing, insertion where reported, cancellation where supported, and failure feedback. Carry the same visual cues from the main window into the overlay. | Capture and stop dictation over another app with the existing global shortcut. Observe overlay state changes and the typing result without a focus change. |
| P6 | Provide accessible interaction at the supported minimum macOS window size. Preserve native window and OS-owned permission behavior, the existing Heman Whisper brand name and approved app icon, saved user settings, shortcuts, and current local processing and retention semantics. | Inspect all representative surfaces in both appearances at 720 × 600 and at a larger size. Verify tab order, visible focus, readable contrast, reduced motion, and long labels. Run a native Raw and Smart dictation smoke test and confirm history-disabled use adds no retention. |

The transcription pipeline, model choices, application storage policy, and OS-owned controls stay within the existing product behavior. The redesign adds no service, account, telemetry, or requirement to store a transcript. Implement a code-led design proof covering Dictate, a dense preferences page, and the overlay early in the implementation plan so the layout and controls can be judged together before applying them to every screen.
