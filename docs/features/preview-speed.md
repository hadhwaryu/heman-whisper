# Faster first words in Live preview

Proposed revision 1. Optimize the existing Mac Live preview for Parakeet Unified English while preserving the final words and accuracy.

1. Compare the installed 320 ms window with 160 and 80 ms using identical local synthetic audio. Measure first visible text, first complete word, median and p95 lag, provisional errors, CPU, peak memory and finalization. Prefer a repeatable improvement over a lower nominal window. Sub-500 ms first text and sub-150 ms median lag are goals, not guarantees.
2. Preserve the full-context decoder and exact final transcript. Verify abrupt endings, names, negation, numbers, sustained speech and bounded fallback. Retain the installed behavior if faster options materially regress quality, finalization or sustained resource use.
3. Keep final words visible, paste once, and preserve cancellation, shortcut and focus checks. Run overlay regressions and verify the ending and paste on Mac with synthetic speech in an empty unsent Codex draft for a qualifying local update.

No changes to audio collection, history, permissions, paste safeguards, model files, user settings or other branches. Use existing local inputs and outputs. No new secrets, persistent user data, external services or publication.
