# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="docs/images/wordmark-light.svg" width="100%" alt="Heman Whisper"></picture>

<div align="center">
  <p><strong>Dictate on your Mac with Light or Smart Cleanup.</strong></p>
  <p><kbd>macOS · Apple silicon</kbd> <kbd>Source build</kbd> <a href="LICENSE"><kbd>MIT license</kbd></a></p>
  <p>
    <a href="#getting-started"><strong>Build for Mac</strong></a> ·
    <a href="https://hadhwaryu.github.io/heman-whisper/">Interactive demo</a> ·
    <a href="#dictation-preview">Light vs. Smart</a> ·
    <a href="#privacy-and-permissions">Privacy</a> ·
    <a href="#troubleshooting">Troubleshooting</a>
  </p>
</div>

**Beta status** — You can build from source now. The public installer is still in preparation. To follow [releases](https://github.com/hadhwaryu/heman-whisper/releases), choose **Watch → Custom → Releases** on GitHub. Updates are manual.

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/dictate-dark.png">
    <img src="docs/images/dictate-light.png" width="900" alt="Dictate on macOS with Light Cleanup and Smart Cleanup shortcuts">
  </picture>
  <p><em>Check Dictate for the shortcuts configured on your Mac.</em></p>
</div>

## Getting started

This is a development build for Apple Silicon Macs. You’ll need Git, Xcode Command Line Tools, stable Rust with Cargo, Bun, Node.js 22.12 or later, and CMake on your path. See the [build guide](BUILD.md) for prerequisites and development commands. Ollama is optional.

### Build the macOS app

```sh
git clone https://github.com/hadhwaryu/heman-whisper.git
cd heman-whisper
bun install --frozen-lockfile
bun run tauri build --debug --bundles app
```

Open `src-tauri/target/debug/bundle/macos/Heman Whisper.app` in Finder. Keep this local debug build separate from any installed release. See [macOS signing and updates](docs/operations.md#macos-update-verification) before replacing an installation.

### Try your first dictation

1. Grant **Microphone** and **Accessibility** access in System Settings → Privacy & Security.
2. Download a speech model and select it in the app. Check your shortcut in **Dictate**.
3. Place the cursor in a blank TextEdit document. Say “Meet me at the library at three” using either gesture below. Keep the document focused until the sentence appears.

| With the default Option shortcut | Start | Finish |
| --- | --- | --- |
| Tap to toggle | Tap once | Tap again |
| Hold to talk | Hold while speaking | Release |

Start with **Option** for Light Cleanup or **Shift + Option** for Smart Cleanup. If you change your mind while speaking, press **Shift** to upgrade the current recording. Releasing Shift keeps Smart active. The next ordinary recording starts in Light again.

Existing installations may have custom bindings. A saved Smart shortcut takes priority over a former Raw shortcut. If only a Raw shortcut was customized, it now starts Smart Cleanup.

The default macOS shortcut handler watches modifier changes locally. Press Shift during a Light recording to upgrade it. The fallback shortcut handler uses **Option + Space** and **Option + Shift + Space** and requires choosing the mode at the start.

### Optional Smart cleanup

Start [Ollama](https://ollama.com/) on your Mac and download the local cleanup model.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

The default endpoint is `http://127.0.0.1:11434/v1`. Light Cleanup works without Ollama. Its grammar rules target English prose. It leaves explicitly detected non-English text unchanged.

## Dictation preview

The green **Listening · Light** indicator means the app will tidy your wording locally without a language model. Purple **Listening · Smart** means the local model can also resolve spoken corrections and reorganize the draft. During cleanup you’ll see **Cleaning up…** or **Refining…** respectively. For recurring names, add **Custom Words** to give supported speech models vocabulary hints in either mode.

For example, say “Schedule the meeting for Tuesday, actually no, Wednesday at three.”

| Mode | Example output |
| --- | --- |
| **Light Cleanup** | Schedule the meeting for Tuesday, actually no, Wednesday at three. |
| **Smart Cleanup** | Schedule the meeting for Wednesday at three. |

Light keeps the spoken correction. Smart can act on it. Review dates, names and numbers before sending.

<details>
<summary>Timing and limitations</summary>

In a previous synthetic benchmark using Whisper and Qwen3 4B, cleanup took 2.50 seconds on a cold request. The median across ten warm requests was 264 ms. These measurements cover only the cleanup step.

In other trials, Smart sometimes removed emphasis or uncertainty. Choose Light when those details matter. See the [cleanup evaluation](docs/plans/smart-cleanup.md).

</details>

## Privacy and permissions

- **Microphone** captures your speech. Recognition runs on your Mac. Model downloads require an internet connection.
- **Accessibility** lets the app handle shortcuts and paste into the original field. A focus change, a secure field or a recognized terminal can block insertion.
- **Clipboard** contents are temporarily replaced during paste. Heman Whisper tries to restore them, but clipboard managers may retain copies.
- **History** starts off. If you enable it, the app can save recordings and transcripts locally.

Read the [privacy guide](PRIVACY.md) for retention, deletion and local model settings. Review text before sending, especially names, numbers and negations.

## Troubleshooting

| Symptom | First check |
| --- | --- |
| The shortcut does nothing | Option and Shift + Option pause during macOS Secure Input. Leave the password field, release all keys and try again. Check for a conflicting macOS shortcut. |
| Recording starts but there’s no speech | Check Microphone access and the selected input device. |
| Text doesn’t appear | Check Accessibility access for the build you launched. Retry in a blank TextEdit document without switching fields. |
| Smart returns the original words | A clean question may pass through unchanged. Check that Ollama is running and the configured model is available. |
| Offline dictation fails | Finish downloading the speech model and any optional cleanup model before disconnecting. |

<details>
<summary>What happens if Smart Cleanup is unavailable?</summary>

Smart checks for the local cleanup model. If it is unavailable, times out or fails, the original transcript goes through the same destination check. The raw transcript is an internal fallback.

![Local recognition followed by Light or Smart Cleanup and a destination check before insertion](assets/diagrams/dictation-architecture.svg)

[Architecture notes](docs/architecture.md) · [Mac paste checks](docs/plans/reliable-paste.md) · [Operations](docs/operations.md)

</details>

<details>
<summary>Release plans and technical documentation</summary>

The [beta checklist](docs/public-beta-release.md) covers distribution signing, offline use and clean Mac testing. See the [requirements](docs/features/mvp.md), [backlog](docs/backlog.md) and [security notes](docs/security.md) for planned work.

</details>

## Contributing

[Report a problem](https://github.com/hadhwaryu/heman-whisper/issues/new/choose) with your macOS version, chip, model, mode and steps to reproduce. Use a made-up phrase and compare what you said with what appeared. Leave private recordings, transcripts and clipboard contents out of public reports.

For code changes, read the [contribution guide](CONTRIBUTING.md) and [project overview](START_HERE.md). Include the checks you ran and distinguish automated tests from live Mac dictation.

## Acknowledgments

Heman Whisper builds on [Handy](https://github.com/cjpais/Handy) v0.10.3 by CJ Pais and contributors. The earlier benchmark used Whisper for speech recognition and Qwen3 4B through Ollama for cleanup. The architecture diagram was rendered with Archify.

## License

[MIT License](LICENSE) · Copyright © 2025 CJ Pais

Downloaded models have their own license terms. Check those terms before redistributing model files.
