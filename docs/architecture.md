# Architecture — proposed
Global shortcut → audio capture/VAD → local ASR → Light Cleanup (local text rules) or Smart Cleanup (local model) → safe text insertion. Keep mode per recording, allow a one-way upgrade to Smart and keep the original transcript separate from the Light fallback. Validate the target field before insertion.

Candidate ASR: Parakeet TDT 0.6B v3, Whisper Large v3 Turbo, Whisper Small. Candidate refinement: Qwen3 4B/8B quantized or better supported lightweight models. Candidate refinement runtimes: llama.cpp, MLX, Ollama. These are hypotheses, not validated selections. Compare licenses, accuracy, memory, cold/warm latency and compatibility. Benchmark short dictation against aspirational <2 seconds after recording stops; measure ASR, refinement and insertion separately. Prioritize meaning preservation.

Validate component choices against macOS permissions, offline operation, and package size. Keep any required dependency and model notices with the release package.

## Local dictation in the Mac beta

![Local recognition, optional Smart cleanup, Light fallback and the focus check before paste](../assets/diagrams/local-dictation.svg)

Light uses local rules. Smart falls back to Light Cleanup if the cleanup model is unavailable. Smart cleanup gets up to two seconds. Both routes use the [same paste checks](plans/reliable-paste.md). See [privacy and permissions](../PRIVACY.md) for clipboard and history behavior.

The [original Archify export](../assets/diagrams/dictation-architecture.svg) records the early design. It groups vocabulary under Smart. In the current app, supported speech models can use hints in both modes.
