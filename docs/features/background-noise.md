# Background noise reduction for Mac dictation

Proposed · Revision 1 · Personal dictation

Focus on the nearby person dictating into the selected microphone. A quieter TV or conversation can still contain recognizable words. Measure those errors separately and disclose limitations when voices overlap at similar levels.

1. Offer an optional Noise reduction switch, initially off. Verify persistence, identical behavior with it off and a consistent choice throughout Light, Smart and mid-recording upgrades.
2. Reduce noise during speech before local recognition. Compare identical synthetic phrases with and without processing using a fixed offline model. Require fewer total word errors on traffic, fan and household noise mixes, with no increase on clean and soft speech. Check first and last words, numbers and negations.
3. Favor foreground speech. Mix in distinct TV dialogue and a second voice 10 dB quieter. Require fewer background words in aggregate without increasing missed foreground words. Report equal-volume overlap separately. Check silence and traffic alone produce no pasted text. Do not claim reliable speaker identification.
4. On processing failure use the original audio for recognition once. Inject failures and test cancellation, repeated recordings and unchanged paste checks. Measure added delay after stopping on Apple Silicon.
5. Use existing microphone input only. Output enhanced samples in memory for recognition. Verify offline operation and unchanged history choices. No extra saved audio, voice profiles, secrets, permissions, external writes, or audio logging.

Manual check on a test profile with consent

Dictate “Do not move the meeting from Tuesday to Friday” in quiet, near traffic noise and with a TV reading different text. Repeat with the switch off. Compare missed words, inserted TV words and response time. Repeat in both cleanup modes.

Excluded from this scope are meeting transcription, voice enrollment, speaker labels and changes to text cleanup. Revisit the approach if competing speech tests fail.
