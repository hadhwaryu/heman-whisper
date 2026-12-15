# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="docs/images/wordmark-light.svg" width="100%" alt="Heman Whisper"></picture>

<p align="center"><strong>Dictate straight into the Mac app you’re using.</strong><br>
Apple silicon · Local speech recognition · Build from source · Beta · MIT</p>

<p align="center"><a href="#getting-started"><strong>Build for Mac</strong></a> · <a href="https://hadhwaryu.github.io/heman-whisper/">Try the demo</a> · <a href="#privacy-and-permissions">Privacy</a> · <a href="#how-dictation-works">Workflow</a> · <a href="#developer-architecture">Architecture</a> · <a href="#troubleshooting">Help</a></p>

Say **“Lunch on Tuesday, actually no, Wednesday at three.”** Choose whether to keep the correction or just the final plan.

| Mode and default key | Example text at your cursor |
| --- | --- |
| **Light Cleanup** · <kbd>⌃ Control</kbd> | Lunch on Tuesday, actually no, Wednesday at three. |
| **Smart Cleanup** · <kbd>⌥ Option</kbd> | Lunch on Wednesday at three. |

Speak as you tap either key. Tap the other key to switch modes and keep speaking. The final mode applies to the whole draft. Tap the active key again to finish and paste once. The tour simulates both recordings on a new Mac profile.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/tour/comparison.png">
  <img src="docs/images/tour/dictation.gif" alt="Two simulated recordings. Tap Control for Light or tap Option for Smart. Speak, then tap the same key again to finish.">
</picture>

[Static comparison](docs/images/tour/comparison.png) · [Captioned video](docs/images/tour/dictation.mp4) · [Dictate window](docs/images/dictate-light.png)

## Why Heman Whisper?

- **Stay in your draft.** Place the cursor in a supported text field. Heman Whisper checks that the original field is still focused and safe before pasting.
- **Work offline.** Download a speech model once. Light handles punctuation and common English grammar on your Mac without an account, API key or extra language model.
- **Choose how much to edit.** Light keeps spoken corrections. [Smart](#optional-smart-cleanup) can resolve them with a second local model. Choose Light when a hesitation or a qualification matters.
- **Help it recognize names.** Add a recurring name or technical term to **Vocabulary**. Supported speech models use those hints in both modes.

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

<p align="center"><img src="assets/diagrams/first-dictation.svg" width="500" alt="Click in TextEdit. Tap Control for Light or Option for Smart. Speak, then tap the same key again without changing focus."></p>

> [!IMPORTANT]
> New Mac profiles save audio, original transcripts and cleaned text locally for the latest 50 unstarred dictations. To skip saving your first recording, turn off **History → Save new dictation** before you speak.

1. In **System Settings → Privacy & Security**, allow **Microphone** for recording and **Accessibility** for shortcuts and paste.
2. Download and select a speech model in Heman Whisper. If you’ve used the app before, check **Dictate** for your saved shortcuts.
3. Click in a blank TextEdit document. Tap **Control** and say “Meet me at the library at three.”
4. Tap **Control** again. Keep TextEdit focused. You should see the sentence at your cursor.

[If the sentence doesn’t appear](#troubleshooting)

### Optional Smart cleanup

For the default Smart setup, start [Ollama](https://ollama.com/) on your Mac and download the model.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

The default endpoint is `http://127.0.0.1:11434/v1`. In TextEdit, tap **Option**, repeat the lunch example above, then tap **Option** again. Check that Wednesday is the only day left. Model output varies. Review names, dates, numbers and changes in meaning before sending.

## Recording controls

On Mac, tap **Control** for Light or **Option** for Smart. Once the badge shows **Listening**, press **Return** or **keypad Enter** when you finish speaking to stop and paste once. If a previous dictation is still processing, wait for the new recording to become active first. You can still tap the active shortcut again. With the default settings, the text stays in the field for review. This shortcut uses the native keyboard handler.

Look for the green **LIGHT** or purple **SMART** badge. The app requests audio as soon as you press the key. **Listening** confirms that samples are arriving. A microphone waking from idle can still take a moment. After you finish, **Cleaning up…** means Light is applying its rules. **Refining…** means Smart is working on the Light draft.

<details>
<summary>Other ways to dictate</summary>

**Hold to talk.** Hold either shortcut, speak and release to finish. With the default Mac shortcuts, keep **Control** down and tap **Option** to switch to Smart. Tap **Option** again to return to Light. You can also start with **Option** and tap **Control**. To change hands, press the other shortcut before releasing the first. The badge shows the mode for the whole draft. Release the last key to paste once.

**Use Shift.** Press **Shift** during Light to apply Smart to the whole draft. Releasing Shift keeps Smart active. Tap the Light shortcut to finish.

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

<details>
<summary>See the comparison and recording indicators</summary>

![Light keeps both days and Smart keeps Wednesday](docs/images/tour/comparison.png)

![Listening in Light mode](docs/images/tour/listening.png)

![Listening in Smart mode after tapping Option](docs/images/tour/smart-listening.png)

![Smart refining the dictation](docs/images/tour/processing.png)

</details>

## Privacy and permissions

- Pressing a dictation key can briefly activate the microphone while the app checks for a shortcut. If you’re typing a key combination instead, the app discards the temporary audio without transcribing or saving it.
- Speech recognition runs on your Mac. Download models before going offline. The optional setup above sends text to Ollama on your Mac, which has its own logging and network settings.
- **History** can retain a recording even if paste fails. Starred entries and imports don’t count toward the limit in **Entries to keep**. Turning saving off leaves earlier entries in place.
- Pasting temporarily changes the clipboard. The app tries to restore it, but clipboard managers may keep a copy. The receiving app may also sync your text.

[Review permissions, retention and deletion](PRIVACY.md)

## How dictation works

Use **Control** for Light and **Option** for Smart on either side of the keyboard. The previous default pair updates together. Check **Dictate** for custom shortcuts.

For example, tap **Control** and say “Lunch on Tuesday.” Tap **Option** and say “Actually, Wednesday at three.” Tap **Option** again to let Smart resolve the correction across the whole recording. If you want to keep both days, tap **Control** to return to Light, then **Control** again to finish. The app checks the original field before pasting once.

Both modes use the same on-device speech model. Supported models use names and terms from **Vocabulary** as hints. Local rules then produce a **Light draft**, correcting punctuation and common English grammar while leaving explicitly detected non-English text unchanged.

<p align="center"><picture>
  <source media="(max-width: 640px)" srcset="assets/diagrams/local-dictation.svg">
  <img src="assets/diagrams/dictation-architecture.svg" width="800" alt="Control starts Light. Option starts Smart. Tap the other key to change cleanup for the whole recording. Tap the active key to finish and paste once. Shift upgrades Light during recording. Smart checks its proposed edit and falls back to Light if needed. Both paths check the original field before paste. Failed recognition can be retried from saved audio.">
</picture></p>

<p align="center"><a href="assets/diagrams/dictation-architecture.svg">Open the full workflow</a> · <a href="assets/diagrams/local-dictation.svg">Phone-friendly view</a></p>

**What happens if something goes wrong?**

| What happened | What to expect |
| --- | --- |
| Speech recognition failed | If History saved the audio and entry, choose **History → Re-transcribe**. A successful retry updates the entry. Copy the text from there. |
| Smart skipped an edit, failed or timed out | The app keeps the Light Cleanup result. The default Ollama setup allows 400 ms for the model check and up to two seconds for live refinement. |
| Smart changed a detail | The app checks for changes to details such as names, numbers and negation. If a check fails, it keeps the Light draft. Review the result before sending. |
| You switched fields | The app skips the paste. It may already have saved the transcript in History, where you can copy it. |

## Developer architecture

Follow **Mac shortcuts** down the middle for live dictation. The left side shows how the React interface sends Vocabulary changes and History retries to Rust through Tauri. The right side shows the optional Smart provider.

<p align="center"><a href="assets/diagrams/developer-architecture.svg"><img src="assets/diagrams/developer-architecture.svg" width="850" alt="React invokes Tauri commands for saved words and retry jobs. The Rust coordinator controls microphone capture. Local recognition feeds cleanup, which validates optional Smart edits. Rust handles History and checks the macOS field before pasting."></a></p>

[Open the developer diagram](assets/diagrams/developer-architecture.svg) · [Architecture notes](docs/architecture.md) · [Build and test](BUILD.md#build-and-run)

- **Recognition.** The [transcription manager](src-tauri/src/managers/transcription.rs) uses a live result when available or processes the recorded samples in a batch.
- **Refinement.** The [Rust cleanup code](src-tauri/src/actions.rs) sends text to the configured provider. The [default setup](#optional-smart-cleanup) uses Ollama on this Mac. The backend also supports Apple Intelligence when configured and available on Apple silicon.
- **Storage.** When saving is enabled, the app writes WAV files separately from the SQLite [History index](src-tauri/src/managers/history.rs). A [retry job](src-tauri/src/managers/transcription_jobs.rs) reads the saved file and updates the entry without pasting.
- **Insertion.** The [macOS paste code](src-tauri/src/paste_tx/macos.rs) checks focus and attempts to restore the clipboard if it still owns it.

[Cleanup evaluation](docs/plans/smart-cleanup.md) · [Paste behavior](docs/plans/reliable-paste.md) · [Release checklist](docs/public-beta-release.md)

## Troubleshooting

| What happened | What to try |
| --- | --- |
| The build stops with “command not found” | [Check the tools](BUILD.md#prerequisites), reopen Terminal and return to the project folder. |
| Nothing happens when I press the keys | Leave password fields and release all keys. Secure Input pauses modifier-only shortcuts. Check the keys in Dictate. If another app uses them, change them in **Preferences → Shortcuts**. |
| The app hears silence | Check **System Settings → Sound → Input** for a moving level meter and confirm Microphone access. |
| The sentence never appears | If saving was on, open **History** and copy the transcript. Check Accessibility for the copy you opened. Try a blank TextEdit document and keep it focused. Secure fields, terminals and focus changes can block insertion. |
| Smart leaves my words unchanged | Try the [lunch correction](#optional-smart-cleanup). Clean sentences may stay the same. Check that Ollama is running and `ollama list` shows the [cleanup model](#optional-smart-cleanup). If cleanup fails or times out, the app uses the Light Cleanup result. |
| Dictation fails offline | Reconnect and finish downloading the speech model. Only Smart needs the extra cleanup model. |

## Contributing

[Run the app and tests](BUILD.md#build-and-run) · [Contribution guide](CONTRIBUTING.md) · [Project overview](START_HERE.md)

[Report a problem](https://github.com/hadhwaryu/heman-whisper/issues/new/choose) with your macOS version, chip, model, shortcut and destination app. Use a made-up phrase. Leave private audio, transcripts and clipboard contents out of public reports.

## License and credits

Heman Whisper builds on work by CJ Pais and contributors. The [MIT license](LICENSE) retains the original 2025 copyright notice. Heman Whisper’s Mac beta includes the dictation workflow, local cleanup and destination checks described above. Downloaded models have their own licenses.
