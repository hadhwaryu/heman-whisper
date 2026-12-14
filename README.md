# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="docs/images/wordmark-light.svg" width="100%" alt="Heman Whisper"></picture>

<p align="center"><strong>Speak freely. Type less.</strong><br>
Dictate into Mac apps with on-device speech recognition.<br>
Apple silicon · Open-source beta · No account required</p>

<p align="center"><strong><a href="#build-the-macos-app">Build the app</a></strong> · <a href="https://hadhwaryu.github.io/heman-whisper/">Try the demo</a> · <a href="#troubleshooting">Get help</a></p>

**Tap Option for Light** or **tap Command for Smart**. Wait for **Listening**, speak, then **tap the same key again** to finish.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/tour/comparison.png">
  <img src="docs/images/tour/dictation.gif" alt="Two simulated recordings. Tap Option for Light or tap Command for Smart. Wait for Listening, speak, then tap the same key again to finish.">
</picture>

**Light** keeps your words, including the correction. “Lunch on Tuesday, actually no, Wednesday at three.”

**Smart** applies the correction. “Lunch on Wednesday at three.”

The demo simulates two recordings of the same sentence. Smart uses an [optional local model](#optional-smart-cleanup).

[Still image](docs/images/dictate-light.png) · [Captioned MP4](docs/images/tour/dictation.mp4) · [Compare modes](#dictation-preview)

## Getting started

The beta is available as source code. If you prefer an installer, [watch for releases](https://github.com/hadhwaryu/heman-whisper/releases).

### Build the macOS app

First, [install and check the build tools](BUILD.md#prerequisites). Then run these commands in Terminal. The first build can take several minutes.

```sh
git clone https://github.com/hadhwaryu/heman-whisper.git
cd heman-whisper
bun install --frozen-lockfile
bun run tauri build --debug --bundles app
open "src-tauri/target/debug/bundle/macos/Heman Whisper.app"
```

The last command opens the local debug app using Cargo’s default build folder. Keep it separate from any installed version. [Updating an existing installation](docs/operations.md#macos-update-verification) takes additional steps.

### Try your first dictation

1. Open **System Settings → Privacy & Security**. Allow **Microphone** to capture speech and **Accessibility** to handle shortcuts and paste at your cursor. [How permissions work](PRIVACY.md)
2. Download and select a speech model in the app. Light Cleanup works with this model alone.
3. Click in a blank TextEdit document. Tap **Option** once and let go. Wait for **Listening**, then say “Meet me at the library at three.”
4. Tap **Option** again. Keep TextEdit focused until the sentence appears.

![Tap Option for Light or Command for Smart, wait for Listening, speak and tap the same key again](assets/diagrams/first-dictation.svg)

To try **Smart Cleanup**, [set up the extra model](#optional-smart-cleanup). Tap **Command**, wait for **Listening**, say “Lunch on Tuesday, actually no, Wednesday at three,” then tap **Command** again. Check that the result says Wednesday.

These are the defaults on a new Mac profile. If you’ve used Heman Whisper before, check **Dictate** for your saved shortcuts.

<details>
<summary>Other ways to dictate</summary>

**Hold to talk.** Hold either shortcut, wait for **Listening**, speak and release to finish.

**Switch while speaking.** During Light, press **Shift** to switch just this recording to Smart. Releasing Shift keeps Smart active. Finish with the key you started with.

</details>

<details>
<summary>Upgrading from a version with Raw mode</summary>

A saved Smart shortcut takes priority over a former Raw shortcut. If only the Raw shortcut was customized, it now starts Smart Cleanup.

</details>

<details>
<summary>Using the fallback shortcut handler</summary>

The default macOS handler watches modifier changes locally. With the fallback handler, choose the mode before speaking. Use **Option + Space** for Light or **Option + Shift + Space** for Smart. Mid-recording switching requires the default handler.

</details>

<details>
<summary>See setup, recording and the result</summary>

**First launch** · Follow the setup prompts to enable dictation.

![Setup on a new profile](docs/images/tour/setup.png)

**Result** · Review the sentence before sharing it.

![Illustrated document with the sample sentence inserted](docs/images/tour/result.png)

</details>

## Dictation preview

Light keeps the spoken correction. [Smart](#optional-smart-cleanup) can apply it. Here’s how each mode handles the lunch example.

| Mode | Default shortcut | Example result |
| --- | --- | --- |
| Light Cleanup | Option | Lunch on Tuesday, actually no, Wednesday at three. |
| Smart Cleanup | Command | Lunch on Wednesday at three. |

Review dates, names and numbers before sending.

<details>
<summary>See the comparison and recording indicators</summary>

![Light keeps both days and Smart keeps Wednesday](docs/images/tour/comparison.png)

![Listening in Light mode](docs/images/tour/listening.png)

![Listening in Smart mode after tapping Command](docs/images/tour/smart-listening.png)

![Smart refining the dictation](docs/images/tour/processing.png)

</details>

A green **LIGHT** or purple **SMART** badge appears first. Start speaking when **Listening** appears beside it. After you stop, the app shows **Cleaning up…** for Light or **Refining…** for Smart. Add recurring names in **Vocabulary** to give supported speech models hints in either mode.

### Optional Smart cleanup

Start [Ollama](https://ollama.com/) on your Mac and download the local cleanup model.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

The default endpoint is `http://127.0.0.1:11434/v1`. Light Cleanup works without Ollama. Its grammar rules target English prose. It leaves explicitly detected non-English text unchanged.

Smart can change emphasis or uncertainty. Choose Light when those details matter. See the [cleanup evaluation](docs/plans/smart-cleanup.md).

## Privacy and permissions

- Speech recognition runs on your Mac. Download models before going offline. The optional setup above sends text to Ollama on your Mac, which has its own logging and network settings.
- New Mac profiles save audio and transcripts locally for the latest 50 unstarred dictations. To stop saving, turn off **History → Save new dictation**. Turning it off leaves earlier recordings and transcripts in place.
- Pasting temporarily changes the clipboard. The app tries to restore it, but clipboard managers may keep a copy. The receiving app may also sync your text.

[Review permissions, retention and deletion](PRIVACY.md)

## Troubleshooting

| What happened | What to try |
| --- | --- |
| The build stops with “command not found” | [Check the tools](BUILD.md#prerequisites), reopen Terminal and return to the project folder. |
| Nothing happens when I press the keys | Leave password fields and release all keys. Secure Input pauses modifier-only shortcuts. Check the keys in Dictate. If another app uses them, change them in **Preferences → Shortcuts**. |
| The app hears silence | Check **System Settings → Sound → Input** for a moving level meter and confirm Microphone access. |
| The sentence never appears | Check Accessibility for the copy you opened. Try a blank TextEdit document and keep it focused. Secure fields, terminals and focus changes can block insertion. |
| Smart leaves my words unchanged | Try the [lunch correction](#dictation-preview). Clean sentences may stay the same. Check that Ollama is running and `ollama list` shows the [cleanup model](#optional-smart-cleanup). If cleanup fails or times out, the app uses the Light Cleanup result. |
| Dictation fails offline | Reconnect and finish downloading the speech model. Only Smart needs the extra cleanup model. |

## How dictation works

<p align="center"><img src="assets/diagrams/local-dictation.svg" width="480" alt="Tap Option for Light or Command for Smart. Speak after Listening appears, then tap the same key again. Both paths check the destination before pasting."></p>

Smart Cleanup waits up to 400 ms for the local model check. If the model is unavailable, cleanup fails or cleanup takes longer than two seconds, the Light Cleanup result goes through the same destination check.

[Architecture](docs/architecture.md) · [Paste behavior](docs/plans/reliable-paste.md) · [Release checklist](docs/public-beta-release.md)

## Contributing

[Run the app and tests](BUILD.md#build-and-run) · [Contribution guide](CONTRIBUTING.md) · [Project overview](START_HERE.md)

[Report a problem](https://github.com/hadhwaryu/heman-whisper/issues/new/choose) with your macOS version, chip, model, shortcut and destination app. Use a made-up phrase. Leave private audio, transcripts and clipboard contents out of public reports.

## License and credits

Heman Whisper builds on [Handy v0.10.3](https://github.com/cjpais/Handy) by CJ Pais and contributors. The [MIT license](LICENSE) retains Handy’s original 2025 copyright notice. Heman Whisper’s Mac beta includes the dictation workflow, local cleanup and destination checks described above. Downloaded models have their own licenses.
