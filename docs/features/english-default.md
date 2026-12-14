# English-only dictation by default

Proposed · Revision 1 · Requested by the owner after unexpected Chinese output.

| Requirement | Regression test |
| --- | --- |
| 1. Start new Mac profiles in English. Once on upgrade, switch Auto profiles with only English preferred or no preferences to English. Preserve explicit language choices and multilingual profiles. | Load fresh, existing and migrated fixtures twice. Verify later deliberate Auto selections survive restart. |
| 2. In English mode request fixed English recognition in Light and Smart, including after a model change. Avoid silent fallback to Auto. | Inspect recognition options for Qwen3-ASR and check unsupported models fail clearly. |
| 3. Reject clearly non-English transcripts locally before cleanup or insertion. Leave clipboard and destination untouched on rejection. | Inject Chinese and Spanish sentences, blank output and mixed English with a Chinese sentence. Verify no paste or clipboard write. |
| 4. Check final output too. If Smart introduces non-English text, use the validated English Light draft. | Inject invalid refinement and exercise timeout fallback. Preserve short English, accented names, technical vocabulary, paths, numbers and punctuation. |

Use existing settings and transcript inputs. No new secrets, services, telemetry or external writes. Keep existing history preferences and destination checks. Exclude translation, removal of manual language controls and general detection of invented English speech. Language identification on short phrases can be ambiguous.

On a Mac, upgrade an English-preferred Auto profile, restart and verify English stays selected. In both modes dictate “Send José the API key name tomorrow” into a scratch field. Check that a rejected non-English result leaves the field and clipboard unchanged. Use synthetic samples only.
