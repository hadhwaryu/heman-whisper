# Light and Smart Cleanup

Approved · macOS · supersedes the user-facing Raw and Auto choices in the MVP.

| ID | Observable behavior | Verification |
|---|---|---|
| R1 | New installs use Option for Light and Command for Smart. Respect customized base shortcuts and support Shift with that base. Migrate existing primary and secondary bindings by role, flag conflicts and explain the change in Settings. | Test fresh settings, customized bindings, legacy defaults, conflicts and restart. |
| R2 | Choose once per recording. Recognize either modifier order. Pressing Shift during Light upgrades that recording to Smart without restarting capture. Releasing Shift leaves Smart active. Stop with the original shortcut or release in hold mode. Stop, cancel and errors reset the choice. | Exercise both key orders, repeat events, toggle and hold, cancel, failure and a second recording. Check ordinary Option typing. |
| R3 | Light works locally without a language model. Apply conservative punctuation, capitalization, obvious accidental duplicates and minor grammar fixes. Keep wording, emphasis, uncertainty and spoken corrections. | Compare fixtures with the model offline. Keep both days in “Tuesday, actually no, Wednesday at three.” |
| R4 | Smart may organize sentences, remove fillers and resolve clear corrections. Preserve voice, facts, uncertainty, negation, names and technical terms. Never answer dictated questions. | Evaluate paired fixtures including “Wednesday at three”, numbers, technical questions and ambiguous corrections. |
| R5 | Keep the existing overlay layout and waveform. Show green “LIGHT Listening” or purple “SMART Listening” immediately, including on upgrade. Show “Cleaning up…” or “Refining…” during cleanup. | Test live state transitions and inspect both themes, sizing and text cues without color. |
| R6 | Use Light Cleanup and Smart Cleanup in onboarding, settings, shortcut help and current documentation. Update previews and diagrams. Raw remains internal. | Check labels, accessibility text, translations, screenshots and README against actual shortcuts. |
| R7 | Preserve the original recognition result for the current recording. On unavailable Smart, timeout or cleanup failure, indicate fallback and send the Light result through the same safe insertion checks. | Inject failures, change focus, verify no duplicate paste, sensitive field insertion or terminal submission. |

Inputs are existing shortcut events, Shift state and local transcripts. Outputs are overlay state, migrated local preferences and text in the verified destination. Keep existing local model limits, permissions and retention controls. No new secrets, external writes, cloud services, transcript logs, permanent mode switch, separate verbatim shortcut or platform expansion.

Manual acceptance on Mac — dictate a correction with Option, repeat with Command, then upgrade halfway through with Shift. Check the color, label, uninterrupted audio, correction and next Light recording. Repeat with Smart unavailable and check the original text and fallback notice.
Manual acceptance on Mac — dictate a correction with Option, repeat with Option + Command, then upgrade halfway through with Shift. Check the color, label, uninterrupted audio, correction and next Light recording. Repeat with Smart unavailable and check the Light result and fallback notice.
