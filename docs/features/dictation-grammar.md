# Live dictation grammar
Approved per the requested grammar changes.

1. Light corrects common English verb errors including “didn't went”, “he don't know” and “she have completed”. Test plain and curly contractions, negative fragments, commands and language boundaries.
2. Smart refines the Light draft. Test that negation, people, uncertainty and numbers survive, and reject unsafe edits.
3. When refinement fails or is unavailable, insert the Light result and report fallback. Test offline and rejected outputs. Keep recognition history and insertion checks intact.

Manual check: dictate “I didn’t went there” in both modes and expect “I didn’t go there.” Repeat offline. Existing transcript inputs and text destinations only. No new secrets, external writes, models or shortcuts. File transcription and retries are unchanged.
