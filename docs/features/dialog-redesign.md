# Heman Whisper dialog redesign

Status: Approved

Open Heman Whisper to see whether dictation is ready, which shortcut starts it, and whether it uses Raw or Smart mode. Use a light, warm workspace with plum accents, prominent typography, and top-level navigation organized around user tasks.

| ID | Requirement | Acceptance check |
|---|---|---|
| UI1 | Open on Dictate, with the current shortcut, Raw or Smart mode, and a readiness status. Link a blocked status to the specific permission or model action needed. | Exercise ready, missing model, and missing permission states. Verify shortcut and mode display reflect saved settings. |
| UI2 | Group settings under Dictate, Vocabulary, and Settings in a top navigation bar. Put model, audio, privacy, and advanced controls inside Settings and retain access to existing history and About controls. | Walk every existing settings destination from the new navigation and verify saved values survive reopening. |
| UI3 | Organize first run around three tasks: Allow access, Set up speech recognition, and Try dictation. Show the required actions and their status on each step. Keep model choice available from the recognition step. | Run fresh setup, permission denial and recovery, model failure and retry, interrupted setup, and successful dictation. Verify returning users with missing permissions reach recovery directly. |
| UI4 | Give in-app prompts a shared layout with a descriptive title, a clear primary action, and cancellation where supported. Give destructive actions explicit labels and safe initial focus. | Test keyboard entry, tab order, Escape where dismissible, focus restoration, and cancellation without side effects. |
| UI5 | Keep existing command and settings integrations, local processing, and platform permission prompts. | Verify Raw and Smart dictation, insertion, and local model behavior in an Apple Silicon macOS smoke test. |

The recording overlay, transcription engine, insert behavior, and operating-system dialogs are outside this pass. The redesign introduces no new data inputs, secrets, network services, or external writes. Use existing settings, permission, and model status as inputs.

Manual acceptance: Launch the macOS build with a clean profile, finish setup, dictate into another app, then reopen Heman Whisper and change the shortcut and a vocabulary entry using the new navigation. Check visual hierarchy and keyboard focus at the smallest supported window size.
