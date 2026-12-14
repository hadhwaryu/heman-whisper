# Heman Whisper

<div align="center">
  <img src="public/heman-whisper-green.png" width="104" alt="">
  <p><strong>Dictate into your Mac apps. Keep your wording or let a local model clean it up.</strong></p>
  <p><kbd>macOS · Apple Silicon</kbd> <kbd>Development build</kbd> <a href="LICENSE"><kbd>MIT License</kbd></a></p>
  <p>
    <a href="#dictation-preview">Preview</a> ·
    <a href="#getting-started">Get started</a> ·
    <a href="#privacy-and-permissions">Privacy</a> ·
    <a href="#troubleshooting">Troubleshooting</a> ·
    <a href="#contributing">Contribute</a>
  </p>
</div>

Place the cursor in an editor, browser, or chat app and use a global shortcut to speak. Heman Whisper transcribes your speech locally and checks that the same field still has focus before pasting. After you download the models, you can use the local workflow without a cloud API key.

**Public beta in preparation.** The source is available now. There is no public installer or automatic update channel yet. Choose **Watch → Custom → Releases** on GitHub or check [Releases](https://github.com/hadhwaryu/heman-whisper/releases).

[Build from source](BUILD.md) · [Privacy guide](PRIVACY.md) · [Contribute](CONTRIBUTING.md) · [Beta release checklist](docs/public-beta-release.md) · [Website and launch copy](docs/public-beta-site.md)

## Dictation preview

![Heman Whisper workspace with sample data](site/assets/workspace.png)

A synthetic recording produced the following result with Whisper and Qwen3 4B on the same Mac.

| Stage | Text |
| --- | --- |
| **Raw transcript** | Can you, can you explain how temporal handles retries? I think the timeout is 15 seconds, not 50. |
| **Smart cleanup** | Can you explain how Temporal handles retries? I think the timeout is 15 seconds, not 50. |

Smart removed the repeated opening and capitalized “Temporal.” It kept the question, both numbers, and the word “not.”

<details>
<summary>Timing and limitations</summary>

Cleanup took 2.50 seconds on a cold request. The median across ten warm requests was 264 ms. These measurements cover only the cleanup step. End-to-end timing from shortcut release to insertion still needs verification.

In other trials, cleanup sometimes removed emphasis or uncertainty. Use Raw when those details matter. See the [cleanup evaluation](docs/plans/smart-cleanup.md).

</details>

## Getting started

This is a development build for Apple Silicon Macs. You’ll need Git, Xcode Command Line Tools, stable Rust with Cargo, Bun, Node.js 22.12 or later, and CMake on your path. Ollama is optional.

### Build the macOS app

```sh
git clone https://github.com/hadhwaryu/heman-whisper.git
cd heman-whisper
bun install --frozen-lockfile
bun run tauri build --debug --bundles app
```

Open `src-tauri/target/debug/bundle/macos/Heman Whisper.app` in Finder. Keep this local debug build separate from any installed release. See [macOS signing and updates](docs/operations.md#macos-update-verification) before replacing an installation.

### Try your first dictation

1. Grant **Microphone** and **Accessibility** access in macOS System Settings → Privacy & Security.
2. Download and select a speech model. Check the shortcut shown in **Dictate**. New macOS configurations start with **Option + Space**. For one-key dictation, assign **Left Option** and choose push-to-talk.
3. Open a blank TextEdit document. With push-to-talk enabled, hold your configured shortcut, say “Meet me at the library at three,” then release the key.
4. Keep the cursor in the document until the text appears. Check that the sentence appears once. Dictate a second sentence and check the spacing. Repeat in a browser text field.

### Optional Smart cleanup

Start Ollama on your Mac and download the model used in the example.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

The default endpoint is `http://127.0.0.1:11434/v1`. Use **Auto Dictation** for everyday writing. Set a **Raw Dictation Shortcut** to skip cleanup for a single recording without changing your usual mode.

## Choosing how to dictate

| When you want to… | Use |
| --- | --- |
| Keep the recognizer’s wording, including repetitions | **Raw** skips the language model. |
| Turn a spoken draft into a message | **Smart** can remove false starts and fix grammar and punctuation. Review the result before sending. |
| Improve recognition of recurring names or phrases | Add entries such as “kal subah” to **Custom Words**. Supported models use vocabulary hints in both modes. |

## Privacy and permissions

- **Microphone** captures speech during dictation. The speech model runs on your Mac.
- **Accessibility** lets the app check the destination and paste text. Known terminal apps, secure fields, and changed destinations block insertion.
- **Clipboard** access supports pasting. The app attempts to restore the previous clipboard contents afterward.
- **History** is off by default. If you enable it, review the retention settings before dictating sensitive text.

Model downloads require a connection. Smart cleanup uses a loopback endpoint on your Mac. See the [security and privacy notes](docs/security.md) for the safeguards and verification requirements.

## How it works

Auto checks for the local cleanup model. If the check takes longer than 400 ms or the model is unavailable, the app uses Raw for that recording. If cleanup fails or exceeds two seconds, the original transcript goes through the same destination check.

![Dictation flow from microphone through local speech recognition, optional Smart cleanup and Raw fallback to the destination check](assets/diagrams/dictation-architecture.svg)

[Architecture notes](docs/architecture.md) · [Mac paste checks](docs/plans/reliable-paste.md) · [Operations](docs/operations.md)

## Troubleshooting

| Symptom | First check |
| --- | --- |
| The shortcut does nothing | Check the assigned keys and look for a conflicting macOS shortcut. |
| Recording starts but there’s no speech | Check Microphone access and the selected input device. |
| Text doesn’t appear | Check Accessibility access for the build you launched. Retry in a blank TextEdit document without switching fields. |
| Smart returns the original words | A clean question may pass through unchanged. Check that Ollama is running and the configured model is available. |
| Offline dictation fails | Finish downloading the speech model and any optional cleanup model before disconnecting. |

## Roadmap

The next verification steps are live microphone-to-insertion tests across apps, offline checks, end-to-end latency measurements, and distribution signing. The [MVP requirements](docs/features/mvp.md) and [backlog](docs/backlog.md) describe the wider scope and acceptance criteria.

## Contributing

For a bug report, include your macOS version, Mac chip, speech model, dictation mode, and steps to reproduce with a made-up phrase. Describe the expected and actual text. Leave private recordings, transcripts, and clipboard contents out of reports.

For a code change, start with the [project guide](START_HERE.md) and [product brief](docs/product.md). Keep the pull request focused and list the checks you ran. For dictation changes, distinguish automated checks from live Mac tests.

## Acknowledgments

Heman Whisper builds on [Handy](https://github.com/cjpais/Handy) v0.10.3 by CJ Pais and contributors. The preview uses Whisper for speech recognition and Qwen3 4B through Ollama for cleanup. The architecture diagram was rendered with Archify.

## License

[MIT License](LICENSE) · Copyright © 2025 CJ Pais

Downloaded models have their own license terms. Check those terms before redistributing model files.
