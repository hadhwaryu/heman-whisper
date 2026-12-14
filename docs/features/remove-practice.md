# Direct dictation without practice

Approved · Based on f14061a. Supersedes the practice requirements in the workspace and product redesigns.

People dictate into other apps. The home screen should answer “Am I ready?” and “Which shortcut do I use?” without asking for a sample recording.

| Requirement | Acceptance check |
| --- | --- |
| R1. Remove the practice editor, Focus transcript and Clear. Center a compact readiness message and configured Smart and Raw keycaps with a short instruction to place the cursor in the destination app. Keep model and history indicators secondary. | Playwright checks no editor or practice controls, both shortcuts, either shortcut alone, no bindings, keyboard navigation and no clipping at 720 × 600 in both themes. |
| R2. Keep permission, missing model, download, retry and shortcut recovery actions. Show the relevant next action when blocked. | Exercise each state and confirm the ready message only appears when usable. |
| R3. Remove first-run practice and skip prompts. Go to setup review after prerequisites. Preserve language, model, shortcut editing and launch preferences. Resume saved practice steps safely without requiring speech. | Test fresh and resumed setup, Back, shortcut editing, interrupted downloads and completion. Check localized labels and progress. |
| R4. Replace both README screenshots with actual updated UI captures using example settings. Remove the old beta screenshot link, practice caption and alt text. Keep the badges and put a concise first-dictation example near the top. | Render light and dark at desktop and phone widths. Check links, image descriptions and no practice references. |

No new inputs, secrets, writes to external services or transcript storage. Preserve existing onboarding settings and permission checks. No changes to recognition, cleanup, cross-app insertion, overlay, history policy, website or installed app. No publishing or merging in this scope.

Manual check on macOS: finish setup without speaking, confirm shortcuts on Dictate, focus TextEdit and dictate a harmless phrase. Verify it appears once in TextEdit. Return to Dictate and confirm no transcript is displayed.
