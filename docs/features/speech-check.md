# Reject unintelligible dictation
Proposed revision 1. Owner requests a local fix, installation and repeat verification.
1. Silence, static, taps and muffled syllables must produce empty results in English mode before paste. Test synthetic audio files and a temporary TextEdit field.
2. Keep clear English, including short commands. Verify one control in each run and additional short utterances.
3. Prevent filler-only output reaching cleanup. Test short real words and preserve non-English overrides.
Inputs are existing 16 kHz samples and local transcript. No new services, settings, logging of audio or text, or retention changes. No speaker identification. Test clips are synthetic. Install only with existing signature and rollback copy.
