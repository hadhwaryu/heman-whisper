# Smart cleanup for everyday dictation

Status: Approved on December 13, 2026

The MVP feature branch already contains a local Smart cleanup path and a prompt that preserves meaning. This follow-up makes light editing the normal experience once the local model is ready. Use the existing dictation and post-processing path.

| ID | Observable behavior | Acceptance evidence |
|---|---|---|
| S1 | For a fresh setup, use Smart after the user completes local model setup. Until then, use Raw. Preserve an explicit Raw preference across upgrades and restarts. | Test fresh setup before and after model readiness, a restart, and migration from existing settings. |
| S2 | Smart fixes grammar, capitalization, and punctuation. It removes filler, accidental repetitions, and abandoned starts. It applies a replacement when the speaker clearly self-corrects and keeps deliberate emphasis. | Evaluate synthetic examples for each edit, including an ambiguous correction and intentional repetition. |
| S3 | Smart preserves the original language, tone, names, technical terms, dates, numbers, negation, and uncertainty. It returns only the edited dictation and keeps dictated questions as questions. | Check the current evaluation cases and add examples with technical terms, uncertain wording, comparisons, and dictated instructions. Score factual preservation separately from fluency. |
| S4 | A keyboard shortcut lets the user choose Raw for the next dictation. The next regular dictation uses the saved mode. | From Smart, dictate once via the Raw shortcut and once via the regular shortcut. Compare the Raw result with the existing Raw path and verify the saved mode. |
| S5 | When the local model is unavailable, times out, errors, or returns blank text, insert the original transcript through the existing safe insertion path. | Exercise each failure with networking disabled. Verify the transcript is inserted at most once and existing destination checks still apply. |

## Examples

| Dictated | Expected Smart output |
|---|---|
| “Um can you can you explain how Temporal handles retries?” | “Can you explain how Temporal handles retries?” |
| “Let’s meet Tuesday, actually Wednesday at 10 a.m.” | “Let’s meet Wednesday at 10 a.m.” |
| “I think the timeout is 15 seconds, not 50.” | “I think the timeout is 15 seconds, not 50.” |

## Inputs, outputs, and scope

Inputs are the local transcript, existing vocabulary settings, model readiness, saved dictation mode, and the shortcut used. Output is the final text for the existing insertion path. Store the mode preference locally. Use the existing local model setup and retention rules. No new secrets or external writes. Tone presets, app-aware rewriting, and selected-text editing are outside this proposal.

## Manual acceptance

On the target Mac, complete local model setup and disconnect networking. Dictate the examples into a supported editor using Smart and then Raw. Confirm that the question stays a question and the duration and uncertainty survive. Try again with the local model stopped and verify that Raw still inserts once. Record cold and warm time from release to insertion alongside the Raw baseline.
