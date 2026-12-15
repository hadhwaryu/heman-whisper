# Architecture — proposed
Global shortcut → audio capture/VAD → local ASR → Light Cleanup (local text rules) → optional Smart Cleanup (local model) → safe text insertion. Apply the final mode to the entire recording, allow a Shift upgrade to Smart and keep the original transcript separate from the Light fallback. Validate the target field before insertion.

Candidate ASR: Parakeet TDT 0.6B v3, Whisper Large v3 Turbo, Whisper Small. Candidate refinement: Qwen3 4B/8B quantized or better supported lightweight models. Candidate refinement runtimes: llama.cpp, MLX, Ollama. These are hypotheses, not validated selections. Compare licenses, accuracy, memory, cold/warm latency and compatibility. Benchmark short dictation against aspirational <2 seconds after recording stops; measure ASR, refinement and insertion separately. Prioritize meaning preservation.

Validate component choices against macOS permissions, offline operation, and package size. Keep any required dependency and model notices with the release package.

## Local dictation in the Mac beta

Tap **Control** for Light or **Option** for Smart. The app requests microphone input on key-down, discarding provisional samples if the key is part of a typing shortcut. Tapping the other shortcut changes the cleanup mode while capture and live preview continue. Tap the active shortcut again to finish. The final mode applies to all speech in this recording. The app checks the original destination before a single paste. Existing profiles can have different shortcuts. Check **Dictate** for the saved keys.

![Tap Control for Light or Option for Smart. Local recognition and cleanup feed a shared destination check before paste.](../assets/diagrams/local-dictation.svg)

The [Live preview](features/live-preview.md) displays provisional recognition results without taking keyboard focus. Only the final recognition result feeds cleanup. The overlay cannot submit replacement text.

Supported speech models can use Vocabulary hints in either mode. Light applies local rules. Smart uses an optional local model to refine the Light draft. If the model is unavailable, refinement fails or it takes longer than two seconds, the app keeps the Light result. Both routes use the [same paste checks](plans/reliable-paste.md).

[Detailed architecture diagram adapted from Archify](../assets/diagrams/dictation-architecture.svg) · [Privacy and permissions](../PRIVACY.md)
