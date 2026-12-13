<div align="center">
  <img src="assets/branding/heman-whisper-purple.png" width="124" height="124" alt="Heman Whisper logo">
  <h1>Heman Whisper</h1>
  <p><strong>Local-first, system-wide voice dictation for Apple Silicon Macs</strong></p>
  <p>Speak into your editor, browser, or chat app with a global shortcut.<br>
  Keep the original transcript in Raw mode or clean it up in Smart mode.</p>
  <p>
    <a href="#how-dictation-works">Dictation</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#privacy-and-permissions">Privacy</a> ·
    <a href="#setup-and-troubleshooting">Setup</a> ·
    <a href="#validation-and-release">Validation</a>
  </p>
</div>

> **Pre-release starter kit.** The repository contains the product design and synthetic evaluation cases. The macOS app, release package, and end-to-end verification are pending.

## How dictation works

1. **Set up once.** Install the macOS app when a build is available, grant the required permissions, download a speech model, and configure a global shortcut. The MVP targets Apple Silicon, with the M4 Max as the initial validation machine.
2. **Choose where to type.** Place the cursor in a supported text field. The first smoke-test targets are a browser, editor, chat app, and terminal.
3. **Start and stop recording.** Use the configured shortcut to open and close a recording. For example, dictate a code review comment in your editor or draft a message in chat.
4. **Read the inserted text.** Raw mode inserts the speech engine’s output. Smart mode cleans up filler, repetitions, false starts, grammar, and punctuation. If refinement fails or times out, the planned fallback uses the raw transcript. In a terminal, insertion stops at the prompt so you control execution.

### Raw and Smart modes

| Mode | Use it when | Output |
| --- | --- | --- |
| **Raw** | You want to keep the recognizer’s wording or check how it heard a phrase. | The recognizer’s transcript, with refinement bypassed. |
| **Smart** | You’re drafting a message, note, or review comment from natural speech. | Cleaned text that preserves facts, intent, technical terms, and dictated questions. |

Custom vocabulary is planned for names and domain terms such as “Confluent Cloud,” “Temporal,” and “idempotency.” The MVP calls for testing vocabulary persistence and how entries affect recognition or correction.

### Example dictations

These synthetic examples show the expected Smart output. The input column models the transcript going into refinement.

| Example | Transcript | Expected Smart output |
| --- | --- | --- |
| Remove filler | Okay so basically what I want to do is like we need to migrate this Kafka cluster to Confluent Cloud and we should be able to do it without any downtime right. | We need to migrate this Kafka cluster to Confluent Cloud without downtime. |
| Follow a spoken correction | Let's schedule the meeting for Tuesday no actually Wednesday at 10 AM. | Let's schedule the meeting for Wednesday at 10 AM. |
| Preserve a question | Can you explain how Temporal handles workflow retries and idempotency? | Can you explain how Temporal handles workflow retries and idempotency? |
| Preserve negation and numbers | The timeout is 15 seconds, not 50 seconds. | The timeout is 15 seconds, not 50 seconds. |

[Evaluation cases](evaluations/cases.jsonl)

## Architecture

Once the speech model is downloaded, the proposed dictation path runs on the Mac. Smart mode can fall back to the original transcript, and both modes pass through the same destination check before insertion. Handy is the preferred upstream candidate for recording, shortcuts, runtime, and paste integration.

```mermaid
flowchart TD
    subgraph Mac["Apple Silicon Mac · proposed runtime"]
        direction TB
        subgraph Input["1 · Capture"]
            Shortcut["Global shortcut"] --> Permission{"Microphone access?"}
            Permission -->|Granted| Capture["Record audio and detect speech"]
            Permission -->|Denied| Blocked["Recording unavailable"]
        end

        subgraph Speech["2 · Transcribe"]
            Model["Downloaded speech model"] -.-> ASR["On-device speech recognition"]
            ASR --> Transcript["Keep raw transcript for this dictation"]
        end

        subgraph Text["3 · Choose output"]
            Mode{"Raw or Smart?"}
            Mode -->|Raw| Output["Select final text"]
            Mode -->|Smart| Refine["Local refinement with custom vocabulary"]
            Refine -->|Success| Output
            Refine -->|Error or timeout| Fallback["Recover original transcript"]
            Fallback --> Output
        end

        subgraph Destination["4 · Insert"]
            Check{"Original focus and safe field?"}
            Check -->|Yes| Insert["Insert text and restore clipboard if used"]
            Check -->|No| Stop["Withhold insertion"]
        end

        Capture --> ASR
        Transcript --> Mode
        Output --> Check
        Insert --> App["Text in the active app"]
    end

    classDef primary fill:#593595,stroke:#b897f0,color:#fff
    classDef decision fill:#eaddff,stroke:#9566d2,color:#2f1850
    classDef fallback fill:#ffedc4,stroke:#a66915,color:#492900
    classDef endpoint fill:#dff3e9,stroke:#51997b,color:#173c2e
    class Shortcut,Capture,ASR,Transcript,Refine,Output,Insert primary
    class Permission,Mode,Check decision
    class Blocked,Fallback,Stop fallback
    class App endpoint
```

| Boundary | Design intent |
| --- | --- |
| Capture → recognition | Keep microphone audio on the Mac by default. Bound recording and resource use. |
| Recognition → refinement | Pass the transcript to Smart mode and keep the original available for fallback. Treat transcript and model output as untrusted text. |
| Insertion → destination | Account for focus changes, sensitive fields, and clipboard restoration. Never submit a terminal command automatically. |

The architecture notes track candidate models and runtimes. Model selection depends on licensing, compatibility, accuracy, memory, and latency. The short-dictation target is **under two seconds after recording stops**, with recognition, refinement, and insertion measured separately. That target is aspirational.

[Architecture notes](docs/architecture.md) · [MVP requirements](docs/features/mvp.md)

## Privacy and permissions

The MVP design keeps speech and text processing on-device by default, with no mandatory account or cloud API. Model downloads are an explicit setup step. Offline verification starts after setup, with networking disabled.

| Access or data | Purpose and planned safeguards |
| --- | --- |
| Microphone | Record dictation. Test permission denial and verify normal capture after permission is granted. |
| Accessibility and app focus | Support insertion into other apps as required by the selected implementation. Verify pending text cannot land in a different app or a sensitive field. |
| Clipboard | If the upstream insertion mechanism uses it, verify restoration and failure handling. |
| Audio and transcripts | Avoid retaining either by default. Keep personal recordings and transcripts out of the repository and logs. |

[Security and privacy design](docs/security.md)

## Setup and troubleshooting

### Available today

Start with the [project handoff](START_HERE.md) to follow upstream discovery, then review the [operations notes](docs/operations.md) for toolchain and packaging work. Build commands, model installation steps, and exact permission prompts depend on the upstream implementation and the first verified macOS package.

### First-run checklist for a future build

| Symptom | What to check |
| --- | --- |
| The shortcut does nothing | Confirm the app is running and try a shortcut that does not conflict with macOS or another app. |
| Recording starts but captures no speech | Check microphone permission and the active input device. |
| The app cannot transcribe offline | Finish the local model download while online, then repeat the trial with networking disabled. |
| Text does not appear | Check the app’s documented insertion permissions and retry in a supported field. Keep the destination focused through the end of dictation. |
| Smart output resembles Raw output | Confirm Smart mode is selected. A timeout or refinement error is designed to fall back to the raw transcript. |

## Validation and release

```mermaid
flowchart TD
    Upstream["Select and pin upstream"] --> Baseline["Build the upstream baseline"]
    Baseline --> MVP["Implement missing MVP behavior"]
    MVP --> Verify["Validate on Apple Silicon"]
    Verify --> Package["Build and launch the macOS package"]
```

| Release check | Evidence to collect |
| --- | --- |
| Recording and insertion | Shortcut conflict and permission tests. Smoke-test supported apps, focus changes, sensitive fields, clipboard restoration, and terminal insertion. |
| Offline behavior | Dictate with networking disabled after model setup. Review outbound traffic and retention. |
| Raw and Smart quality | Compare Raw output to the engine transcript. Score Smart on factual preservation, negation, terminology, filler removal, and whether it leaves questions intact. |
| Failure recovery | Force refinement errors and timeouts, then verify the raw fallback. |
| Performance | Record cold and warm latency, per-stage timings, and memory use on the target Mac. |
| Distribution | Build and launch the packaged app, verify branding and permissions, document signing status, and check upstream notices and model redistribution terms. |

The fixtures are available today as synthetic text inputs and expected outputs. App smoke tests, offline benchmarks, and packaging verification are pending.

[Evaluation guide](evaluations/README.md) · [Operations](docs/operations.md) · [Delivery backlog](docs/backlog.md)

## Project documentation

| Document | What it covers |
| --- | --- |
| [Product brief](docs/product.md) | Audience, scope, and upstream candidates |
| [MVP specification](docs/features/mvp.md) | Requirements and acceptance evidence |
| [Architecture](docs/architecture.md) | Proposed components, candidate models, and discovery criteria |
| [Security](docs/security.md) | Trust boundaries, local processing, and release review |
| [Operations](docs/operations.md) | Toolchain, installation, and packaging discovery |
| [Start here](START_HERE.md) | Repository handoff and development sequence |
