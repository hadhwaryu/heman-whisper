# Dictation grammar
Approved scope from the user’s examples and fallback request.
1. Reproduce errors in cleanup_text and actions tests. Introduce narrow English corrections while preserving technical inputs and negative meaning.
2. Feed the Light draft to live Smart and retain it on failure. Exercise success, failure and offline behavior. Align the notice and docs.
3. Run native and browser tests, build for Mac and verify the saved bindings. No changes to the model, provider or prompt.

## Verification record
The original Light and offline Smart paths both reproduced “I didn't went there”. Regression tests cover corrections, rejected negation changes, protected fragments, local model refinement and fallback. Native suite passed 425 with 20 ignored, Chromium passed 81 and script tests passed 19.
Local model probe, synthetic set v1, Qwen3 4B Instruct 2507 Q4_K_M at temperature 0, existing default prompt. Compared raw and Light inputs for “I didn't went there”, “He don't know”, “She have completed it”, and “I was like thinking maybe we should actually do it tomorrow”. Both sets kept meaning and fixed all three grammatical errors. Light-first removed more filler from the fourth while keeping uncertainty. Eight local calls, 0.08–1.97 seconds each, no API charge. This tests the model separately from app validation. Reject lost negation, changed names or numbers, and answers to dictated questions.
