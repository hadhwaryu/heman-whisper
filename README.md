# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="docs/images/wordmark-light.svg" width="100%" alt="Heman Whisper"></picture>

<p align="center"><strong>Dictate into Mac apps with on-device speech recognition.</strong><br>
Hold <kbd>Option</kbd> + <kbd>Space</kbd>, speak, then release to insert text at your cursor.<br>
<strong>Apple silicon Macs · Beta · Build from source</strong></p>

<p align="center"><a href="#getting-started">Build the app</a> · <a href="#dictation-preview">Compare Raw and Smart</a> · <a href="BUILD.md#build-and-run">Run in development</a> · <a href="#troubleshooting">Get help</a></p>

[![Watch a captioned walkthrough of dictation into a sample document](docs/images/tour/poster.png)](docs/images/tour/dictation.mp4)

[24-second walkthrough (MP4)](docs/images/tour/dictation.mp4) · [Follow along in text](#try-your-first-dictation) · [Try the interactive demo](https://hadhwaryu.github.io/heman-whisper/)

The walkthrough uses the app’s interface with simulated recording and text insertion.

## Getting started

You need a speech model for your first dictation. You can download one in the app without creating an account. The extra model for [Smart cleanup](#optional-smart-cleanup) is optional.

Prefer an installer? There isn’t one yet. Follow [Releases](https://github.com/hadhwaryu/heman-whisper/releases) for updates.

### Build the macOS app

[Check the prerequisites](BUILD.md#prerequisites) once, then run these commands in Terminal. The first build can take several minutes.

```sh
git clone https://github.com/hadhwaryu/heman-whisper.git
cd heman-whisper
bun install --frozen-lockfile
bun run tauri build --debug --bundles app
open "src-tauri/target/debug/bundle/macos/Heman Whisper.app"
```

The last command opens the local debug app using Cargo’s default build folder. Keep it separate from any installed version. [Updating an existing installation](docs/operations.md#macos-update-verification) takes additional steps.

### Try your first dictation

1. Allow **Microphone** for recording and **Accessibility** for shortcuts and pasting. You can review both in **System Settings → Privacy & Security**.
2. Choose a speech model for your language and download it. Wait for the download to finish. In **Dictate**, check your shortcut.
3. Click in a blank TextEdit document. Hold **Option + Space** (the default), say “Meet me at the library at three,” then release the keys. Keep TextEdit focused until the sentence appears.

**Seeing Smart on the Dictate screen?** You can start speaking right away. If the cleanup model isn’t ready, the app inserts the original transcript.

<p align="center"><img src="assets/diagrams/first-dictation.svg" width="480" alt="Click in TextEdit, hold Option and Space while speaking, then release to insert the sentence."></p>

Prefer tapping? Tap once to start and again to stop. To change the keys or how they work, open **Preferences → Shortcuts**.

<details>
<summary>See setup, recording and the result</summary>

**First launch** · Follow the setup prompts to enable dictation.

![Setup on a new profile](docs/images/tour/setup.png)

**Ready** · Check your model and keys here. Your shortcuts may differ.

![Dictate screen](docs/images/tour/ready.png)

**While you speak** · The timer shows how long you’ve been recording.

![Listening overlay](docs/images/tour/listening.png)

**After you release** · Keep the document in focus while the app processes your speech.

![Processing overlay](docs/images/tour/processing.png)

**Result** · Review the sentence before sharing it.

![Illustrated document with the sample sentence inserted](docs/images/tour/result.png)

</details>

## Dictation preview

**Raw** keeps the speech recognizer’s wording. **Smart** can remove repeated words and fix grammar. Here’s an example from synthetic speech.

| Mode | Result |
| --- | --- |
| Raw | Can you, can you explain how temporal handles retries? I think the timeout is 15 seconds, not 50. |
| Smart | Can you explain how Temporal handles retries? I think the timeout is 15 seconds, not 50. |

<details>
<summary>See the Raw and Smart comparison</summary>

![Illustrated comparison of Raw and Smart wording](docs/images/tour/comparison.png)

</details>

Check names, numbers and words like “not.” Cleanup can change emphasis or remove uncertainty. Use Raw when the exact wording matters.

### Optional Smart cleanup

1. Install and start [Ollama](https://ollama.com/) on your Mac.
2. Download the cleanup model in Terminal.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

Try the same shortcut in TextEdit and say “Can you, can you explain how Temporal handles retries?” With the default settings, Auto Dictation checks for the local model and can remove the repeated opening.

### Customize dictation

- **Skip cleanup once.** Open **Preferences → Smart** and assign a **Raw Dictation Shortcut**. It starts unassigned. Use it for one recording without changing your usual shortcut.
- **Help the recognizer with names.** Add frequently missed terms in **Vocabulary**. Supported speech models use these hints in both modes.

<details>
<summary>See Vocabulary and Preferences</summary>

![Vocabulary screen for adding custom terms](docs/images/tour/vocabulary.png)

![Preferences in the Mac interface](docs/images/tour/preferences.png)

</details>

## Privacy and permissions

- Speech recognition runs on your Mac. Download models before going offline. The optional setup above sends text to Ollama on your Mac, which has its own logging and network settings.
- New profiles start with history off. Check **History → Save new dictation** on an existing installation. Turning it off leaves earlier recordings and transcripts in place.
- Pasting temporarily changes the clipboard. The app tries to restore it, but clipboard managers may keep a copy. The receiving app may also sync your text.

[Review permissions, retention and deletion](PRIVACY.md)

## Troubleshooting

| What happened | What to try |
| --- | --- |
| The build stops with “command not found” | [Check the tools](BUILD.md#prerequisites), reopen Terminal and return to the project folder. |
| Nothing happens when I press the keys | Check the keys in Dictate. If another app uses them, change them in **Preferences → Shortcuts**. |
| The app hears silence | Check **System Settings → Sound → Input** for a moving level meter and confirm Microphone access. |
| The sentence never appears | Check Accessibility for the copy you opened. Try a blank TextEdit document and keep it focused. Secure fields, terminals and focus changes can block insertion. |
| Smart leaves my words unchanged | Check that Ollama is running and `ollama list` shows the downloaded model. Clean sentences may need no changes. |
| Dictation fails offline | Reconnect and finish downloading the speech model. Only Smart needs the extra cleanup model. |

## How dictation works

<p align="center"><img src="assets/diagrams/local-dictation.svg" width="480" alt="Local recognition feeds Raw or optional Smart cleanup. Both paths check the destination before pasting."></p>

Auto Dictation waits up to 400 ms for the local model check. If the model is unavailable, cleanup fails or cleanup takes longer than two seconds, the original transcript goes through the same destination check.

[Architecture](docs/architecture.md) · [Paste behavior](docs/plans/reliable-paste.md) · [Release checklist](docs/public-beta-release.md)

## Contributing

[Run the app and tests](BUILD.md#build-and-run) · [Contribution guide](CONTRIBUTING.md) · [Project overview](START_HERE.md)

[Report a problem](https://github.com/hadhwaryu/heman-whisper/issues/new/choose) with your macOS version, chip, model, shortcut and destination app. Use a made-up phrase. Leave private audio, transcripts and clipboard contents out of public reports.

## License and credits

Heman Whisper builds on [Handy v0.10.3](https://github.com/cjpais/Handy) by CJ Pais and contributors. The [MIT license](LICENSE) retains Handy’s original 2025 copyright notice. Heman Whisper’s Mac beta includes the dictation workflow, local cleanup and destination checks described above. Downloaded models have their own licenses.
