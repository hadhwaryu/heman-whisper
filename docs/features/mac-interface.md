# Mac interface redesign

Approved for Voice score and the subsequent integration with Light and Smart Cleanup from #24. A person switching between writing and speaking should immediately know whether dictation is available, which keys to use and whether the microphone is active.

| Requirement | Acceptance evidence |
| --- | --- |
| R1. Use the selected layout across navigation, typography, controls, footers, dialogs and notices. Keep all four destinations and the model selector reachable. | Walk the app by keyboard at 720×600, 900×600 and wide sizes. Check long translations, RTL, visible focus, dark and light themes, 4.5 to 1 body text contrast and reduced motion. |
| R2. Lead with readiness and the actual configured Light and Smart keys, in that order. Replace unavailable key hints with appropriate recovery. | Test one, two and no bindings, custom keys, loading, denied access, model setup and retry. Verify the active model and retention state. |
| R3. Match the recording overlay and main window. Distinguish idle, listening, processing, cancellation and errors by text and appearance. Never imply live input when idle. | Drive synthetic events, verify elapsed time, genuine level feedback where available, compact and expanded overlay bounds and cancellation. |
| R4. Rework Vocabulary and History around entry, retrieval and privacy. | Test add, duplicate, remove, empty, paused, populated, copy, delete, failure and confirmation focus with synthetic data. |
| R5. Apply the design to every preferences pane, onboarding, model downloads, file drops and recovery. | Exercise persisted settings, disabled and advanced controls, shortcut capture, permission denial and interrupted downloads. Keep destructive actions distinguishable. |
| R6. Verify the built Mac application and refresh the local README previews from test data. | Run frontend and applicable native tests. Preserve the existing app for rollback. Inspect the installed candidate on macOS, including recording feedback, before reporting native success. Record any unavailable checks. |
| R7. Apply local Light Cleanup first and Smart Cleanup second. Keep the Shift upgrade during a recording. Default Light to Option alone and Smart to Option + Command on Mac. Preserve custom shortcuts, migrate only recognized defaults and report conflicts. | Verify fresh and upgraded settings, restart, either modifier order, tap and hold, cancellation, and no unintended Light recording from Smart or ordinary typing. Check actual event handling on macOS and preserve other platforms. |

## Direction contract

- THESIS. Voice score makes readiness and the next gesture visible together.
- OWN-WORLD. Deep navy and mint, Mac system text, restrained dividers and distinct keycaps in both appearances.
- STORY. Check readiness, choose Light or Smart and follow recording feedback without losing the destination.
- FIRST VIEWPORT. Four destinations above a wide status band with heading at left and a quiet waveform at right. Light above Smart, keys aligned at the trailing edge. The waveform responds only to real recording events.
- FORM. Voice score, fourth grounded direction, seed:51fd67cfc010d67d.
- FINISH. "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"

Use existing settings, local models and event inputs only. Outputs are presentation, test fixtures, documentation and a local Mac build. No new secrets, retention, new runtime network requests, telemetry, permission changes, or website changes. Leave real history and recordings out of previews. Publication and merge are separate from local verification.
