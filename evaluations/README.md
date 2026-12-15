# Evaluation seeds
Synthetic text examples only, not recorded audio or executed tests. Accept semantically equivalent outputs; explicitly score factual preservation, negation, technical terms, filler removal and unwanted answers. Expand with silence, noise, short/long dictation, accents, model failures and permission/focus/clipboard cases. Use synthetic or explicitly approved audio; never commit private recordings. Report actual latency and quality measurements, not assumed passes.

## Reproducible cleanup checks

Run `python3 -B -m unittest discover -s evaluations` for scorer controls. The Rust cleanup tests exercise the actual guard independently of model availability.

For a separate real-model run, supply each synthetic input to the configured local model through the live cleanup path and collect final strings in a private JSON object keyed by case ID. Run `python3 -B evaluations/score.py /path/to/results.json --model MODEL_VERSION`. The report includes the fixture SHA-256 and failing IDs. Missing results fail. This strict golden comparison flags changes for review. Record reviewed equivalent strings in the optional accepted array. Never accept factual changes for improved grammar. Empty and whitespace seeds cover empty decoded text only. Actual silence and noise need separate synthetic audio tests.
