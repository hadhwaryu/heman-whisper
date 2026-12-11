# Heman Whisper

Local-first voice dictation for macOS on Apple Silicon.

> Design-stage project. This repository currently contains architecture, product specifications and synthetic evaluation seeds; it does not yet ship an installable application or verified benchmarks.

## Planned experience

```mermaid
flowchart LR
 A[Global shortcut] --> B[Local audio capture]
 B --> C[Offline speech recognition]
 C --> D{Output mode}
 D -->|Raw| F[Safe text insertion]
 D -->|Smart| E[Local text refinement]
 E --> F
 C -. raw fallback .-> F
```

The intended MVP includes a global shortcut, offline recognition, raw and smart dictation modes, a technical vocabulary, and safe insertion into supported applications. Upstream implementation and model/runtime choices are still being evaluated.

## Documentation

- [Product brief](docs/product.md)
- [Proposed architecture](docs/architecture.md)
- [MVP requirements](docs/features/mvp.md)
- [Security and privacy](docs/security.md)
- [Evaluation seeds](evaluations/README.md)

No recordings, real transcripts, or credentials belong in this repository. Upstream code and model licenses must be reviewed before distribution. Build and installation instructions will be added when verified.
