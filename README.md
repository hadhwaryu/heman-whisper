# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="docs/images/wordmark-light.svg" width="100%" alt="Heman Whisper"></picture>

<p align="center"><strong>Dictate into Mac apps with on-device speech recognition.</strong><br>
Hold <kbd>Option</kbd>, speak, then release to insert text at your cursor.<br>
<strong>Apple silicon Macs · Beta · Build from source</strong></p>

<p align="center"><a href="#getting-started">Build the app</a> · <a href="#dictation-preview">Compare Light and Smart</a> · <a href="BUILD.md#build-and-run">Run in development</a> · <a href="#troubleshooting">Get help</a></p>

![Dictate with Light and Smart Cleanup](docs/images/dictate-light.png)

[Earlier captioned tour (MP4)](docs/images/tour/dictation.mp4) · [Current shortcuts](#try-your-first-dictation) · [Interactive demo](https://hadhwaryu.github.io/heman-whisper/)

The video shows an earlier version with different shortcuts and labels.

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

![Hold Option while speaking in TextEdit, then release](assets/diagrams/first-dictation.svg)

<details>
<summary>See setup, recording and the result</summary>

**First launch** · Follow the setup prompts to enable dictation.

![Setup on a new profile](docs/images/tour/setup.png)

**Result** · Review the sentence before sharing it.

![Illustrated document with the sample sentence inserted](docs/images/tour/result.png)

</details>

## Dictation preview

**Raw** keeps the speech recognizer’s wording. **Smart** can remove repeated words and fix grammar. Here’s an illustrative example.

| Mode | Result |
| --- | --- |
| Raw | Can you, can you move lunch to Friday, not Thursday? |
| Smart | Can you move lunch to Friday, not Thursday? |

<details>
<summary>See the Raw and Smart comparison</summary>

![Smart removes the repeated “Can you” and keeps “Friday, not Thursday.”](docs/images/tour/comparison.png)

</details>

Check names, numbers and words like “not.” Cleanup can change emphasis or remove uncertainty. Use Raw when the exact wording matters.

### Optional Smart cleanup

Start [Ollama](https://ollama.com/) on your Mac and download the local cleanup model.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

The default endpoint is `http://127.0.0.1:11434/v1`. Light Cleanup works without Ollama. Its grammar rules target English prose. It leaves explicitly detected non-English text unchanged.

## Dictation preview

The mode badge appears with **Starting…** while the shortcut and microphone are getting ready. Wait for **Listening** before speaking. The green **LIGHT Listening** indicator means the app will tidy your wording locally without a language model. Purple **SMART Listening** means the local model can also resolve spoken corrections and reorganize the draft. During cleanup you’ll see **Cleaning up…** or **Refining…** respectively. For recurring names, add **Custom Words** to give supported speech models vocabulary hints in either mode.

For example, say “Schedule the meeting for Tuesday, actually no, Wednesday at three.”
Try the same shortcut in TextEdit and say “Can you, can you move lunch to Friday, not Thursday?” With the default settings, Auto Dictation checks for the local model and can remove the repeated opening.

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

- Speech recognition runs on your Mac. Download models before going offline. The optional setup above sends text to Ollama on your Mac, which has its own logging and network settings.
- New profiles start with history off. Check **History → Save new dictation** on an existing installation. Turning it off leaves earlier recordings and transcripts in place.
- Pasting temporarily changes the clipboard. The app tries to restore it, but clipboard managers may keep a copy. The receiving app may also sync your text.

[Review permissions, retention and deletion](PRIVACY.md)

## Troubleshooting

| What happened | What to try |
| --- | --- |
| The build stops with “command not found” | [Check the tools](BUILD.md#prerequisites), reopen Terminal and return to the project folder. |
| Nothing happens when I press the keys | Leave password fields and release all keys. Secure Input pauses modifier-only shortcuts. Check the keys in Dictate. If another app uses them, change them in **Preferences → Shortcuts**. |
| The app hears silence | Check **System Settings → Sound → Input** for a moving level meter and confirm Microphone access. |
| The sentence never appears | Check Accessibility for the copy you opened. Try a blank TextEdit document and keep it focused. Secure fields, terminals and focus changes can block insertion. |
| Smart leaves my words unchanged | Check that Ollama is running and `ollama list` shows the downloaded model. Clean sentences may need no changes. |
| Dictation fails offline | Reconnect and finish downloading the speech model. Only Smart needs the extra cleanup model. |

## How dictation works

<p align="center"><img src="assets/diagrams/local-dictation.svg" width="480" alt="Local recognition feeds Light or optional Smart cleanup. Both paths check the destination before pasting."></p>

Smart Cleanup waits up to 400 ms for the local model check. If the model is unavailable, cleanup fails or cleanup takes longer than two seconds, the original transcript goes through the same destination check.

[Architecture](docs/architecture.md) · [Paste behavior](docs/plans/reliable-paste.md) · [Release checklist](docs/public-beta-release.md)

## Contributing

[Run the app and tests](BUILD.md#build-and-run) · [Contribution guide](CONTRIBUTING.md) · [Project overview](START_HERE.md)

[Report a problem](https://github.com/hadhwaryu/heman-whisper/issues/new/choose) with your macOS version, chip, model, shortcut and destination app. Use a made-up phrase. Leave private audio, transcripts and clipboard contents out of public reports.

## License and credits

Heman Whisper builds on [Handy v0.10.3](https://github.com/cjpais/Handy) by CJ Pais and contributors. The [MIT license](LICENSE) retains Handy’s original 2025 copyright notice. Heman Whisper’s Mac beta includes the dictation workflow, local cleanup and destination checks described above. Downloaded models have their own licenses.
