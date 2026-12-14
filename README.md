<div align="center">
  <img src="public/heman-whisper-green.png" width="124" height="124" alt="Heman Whisper logo">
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

> **Apple Silicon development build.** The Smart cleanup source packages as a local macOS app. Live microphone-to-insertion testing of this revision is pending.

### Smart cleanup example

In a synthetic audio test, Whisper transcribed the recording locally. The configured Qwen3 4B model then cleaned up the transcript on the same Mac.

| Stage | Text |
| --- | --- |
| Speech recognition | Can you, can you explain how temporal handles retries? I think the timeout is 15 seconds, not 50. |
| Smart cleanup | Can you explain how Temporal handles retries? I think the timeout is 15 seconds, not 50. |

The warm median for local cleanup was 264 ms over ten requests, with a 2.50 s cold request. These timings cover model cleanup. Release-to-insertion timing is still open. Other examples showed that cleanup can remove intentional emphasis or uncertainty.

## How dictation works

1. **Set up once.** Install the macOS app when a build is available, grant the required permissions, download a speech model, and configure a global shortcut. The MVP targets Apple Silicon, with the M4 Max as the initial validation machine.
2. **Choose where to type.** Place the cursor in a supported text field. The initial smoke-test targets are supported fields in editors, browsers, and chat apps.
3. **Start and stop recording.** Use the configured shortcut to open and close a recording. For example, dictate a code review comment in your editor or draft a message in chat.
4. **Read the inserted text.** Raw mode inserts the speech engine’s output. Smart mode cleans up filler, repetitions, false starts, grammar, and punctuation. If refinement fails or times out, the app uses the raw transcript. Known terminal apps, secure fields, and changed destinations are blocked.

### Raw and Smart modes

| Mode | Use it when | Output |
| --- | --- | --- |
| **Raw** | You want to keep the recognizer’s wording or check how it heard a phrase. | The recognizer’s transcript, with refinement bypassed. |
| **Smart** | You’re drafting a message, note, or review comment from natural speech. | Cleaned text that preserves facts, intent, technical terms, and dictated questions. |

If you often dictate a phrase that comes out wrong, add it to **Custom Words**. For example, add “kal subah” for occasional Hindi in English dictation. Models with vocabulary hints can also correct close matches for listed phrases in the decoded text. This runs locally during transcription in both modes.

## Architecture

Once the speech model is downloaded, the proposed dictation path runs on the Mac. Smart mode can fall back to the original transcript, and both modes pass through the same destination check before insertion.

![Proposed on-device dictation architecture showing microphone permission, local recognition, Raw and Smart paths, transcript fallback, and the safe insertion check](assets/diagrams/dictation-architecture.svg)

*Proposed MVP architecture, rendered with Archify. Microphone permission denial stops recording. If focus has changed or the destination field is unsafe, the app withholds insertion.*

| Boundary | Design intent |
| --- | --- |
| Capture → recognition | Keep microphone audio on the Mac by default. Bound recording and resource use. |
| Recognition → refinement | Use the original transcript as the fallback for the current dictation if Smart mode fails. |
| Insertion → destination | Account for focus changes, sensitive fields, and clipboard restoration. Never submit a terminal command automatically. |

The architecture notes track candidate models and runtimes. Model selection depends on licensing, compatibility, accuracy, memory, and latency. The short-dictation target is **under two seconds after recording stops**, with recognition, refinement, and insertion measured separately. That target is aspirational.

[Architecture notes](docs/architecture.md) · [MVP requirements](docs/features/mvp.md)

## Privacy and permissions

The MVP design keeps speech and text processing on-device by default, with no mandatory account or cloud API. Model downloads are an explicit setup step. Offline verification starts after setup, with networking disabled.

| Access or data | Purpose and planned safeguards |
| --- | --- |
| Microphone | Record dictation. Test permission denial and verify normal capture after permission is granted. |
| Accessibility and app focus | Support insertion into other apps as required by the selected implementation. Verify pending text cannot land in a different app or a sensitive field. |
| Clipboard | On macOS, insertion temporarily uses the system clipboard and attempts to restore it while the app still owns it. A concurrent clipboard change can cause insertion to be skipped. |

[Security and privacy design](docs/security.md)

## Setup and troubleshooting

### First-run checklist for a future build

| Symptom | What to check |
| --- | --- |
| The shortcut does nothing | Confirm the app is running and try a shortcut that does not conflict with macOS or another app. |
| Recording starts but captures no speech | Check microphone permission and the active input device. |
| The app cannot transcribe offline | Finish the local model download while online, then repeat the trial with networking disabled. |
| Text does not appear | Check the app’s documented insertion permissions and retry in a supported field. Keep the destination focused through the end of dictation. |
| Smart output resembles Raw output | Confirm Smart mode is selected. A timeout or refinement error is designed to fall back to the raw transcript. |

## Validation and release

Release validation covers offline dictation, safe insertion into supported apps, and launching the packaged app on Apple Silicon.

| Release check | Evidence to collect |
| --- | --- |
| Recording and insertion | Shortcut conflict and permission tests. Smoke-test supported apps, focus changes, sensitive fields, clipboard restoration, and rejection of terminal destinations. |
| Offline behavior | Dictate with networking disabled after model setup. Review outbound traffic and retention. |
| Raw and Smart quality | Compare Raw output to the engine transcript. Score Smart on factual preservation, negation, terminology, filler removal, and whether it leaves questions intact. |
| Failure recovery | Force refinement errors and timeouts, then verify the raw fallback. |
| Performance | Record cold and warm latency, per-stage timings, and memory use on the target Mac. |
| Distribution | Build and launch the packaged app, verify branding and permissions, document signing status, and check upstream notices and model redistribution terms. |

App smoke tests, offline benchmarks, and packaging verification are pending.

[Operations](docs/operations.md) · [Delivery backlog](docs/backlog.md)

## Project documentation

| Document | What it covers |
| --- | --- |
| [Product brief](docs/product.md) | Audience, scope, and upstream candidates |
| [MVP specification](docs/features/mvp.md) | Requirements and acceptance evidence |
| [Architecture](docs/architecture.md) | Proposed components, candidate models, and discovery criteria |
| [Security](docs/security.md) | Trust boundaries, local processing, and release review |
| [Operations](docs/operations.md) | Toolchain, installation, and packaging discovery |
| [Start here](START_HERE.md) | Project guide and development sequence |
