# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="docs/images/wordmark-light.svg" width="100%" alt="Heman Whisper"></picture>

<p align="center">
  <strong>Dictate into the Mac app you’re using.</strong>
</p>

<p align="center">
  <a href="#build-the-macos-app"><img src="assets/diagrams/badge-mac.svg" width="132" alt="macOS on Apple silicon"></a>
  <a href="#getting-started"><img src="assets/diagrams/badge-beta.svg" width="96" alt="Source beta"></a>
  <a href="LICENSE"><img src="assets/diagrams/badge-license.svg" width="96" alt="MIT license"></a>
</p>

<p align="center">
  <a href="#getting-started"><strong>Get started</strong></a> ·
  <a href="https://hadhwaryu.github.io/heman-whisper/">Try the simulation</a> ·
  <a href="#correct-a-word-while-you-speak">Edit in Live</a> ·
  <a href="#speech-models">Models</a> ·
  <a href="#privacy-and-permissions">Privacy</a> ·
  <a href="#troubleshooting">Help</a>
</p>

After setup, place your cursor in a text field. Tap **Control** to speak and tap it again to paste. With a speech model downloaded, Light works offline without an account or API key.

## One sentence, two ways to write it

Say **“Lunch on Tuesday, actually no, Wednesday at three.”** Light keeps the change of plan. Smart can leave just the new date.

| Mode and default key | Example text at your cursor |
| --- | --- |
| **Light Cleanup**<br><kbd>⌃&nbsp;Control</kbd> | Lunch on Tuesday, actually no, Wednesday at three. |
| **Smart Cleanup**<br><kbd>⌥&nbsp;Option</kbd> | Lunch on Wednesday at three. |

Use Light when the correction itself matters. For just the final plan, [set up Smart](#optional-smart-cleanup). These are illustrative results. Check names, dates and numbers before sending.

<details open>
<summary>Compare Light and Smart · simulated dictation</summary>

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/tour/comparison.png">
  <img src="docs/images/tour/dictation.gif" alt="Two simulated recordings. Tap Control for Light or tap Option for Smart. Speak, then tap the same key again to finish.">
</picture>

[Static comparison](docs/images/tour/comparison.png) · [Captioned video](docs/images/tour/dictation.mp4) · [Dictate window](docs/images/dictate-light.png)

</details>

## Why Heman Whisper?

- **Keep your place.** If you move to another field before the paste, Whisper skips insertion. You can recover a saved transcript from History.
- **Fix a name mid-sentence.** In [Live](#correct-a-word-while-you-speak), select a word and speak its replacement. For recurring names, add a **Vocabulary** hint for supported models.
- **Change your mind as you talk.** Switch between Light and Smart without starting a second recording.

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

> [!IMPORTANT]
> New Mac profiles save audio, original transcripts and cleaned text locally for the latest 50 unstarred dictations. To skip saving your first recording, turn off **History → Save new dictation** before you speak.

1. In **System Settings → Privacy & Security**, allow **Microphone** for recording and **Accessibility** for shortcuts and paste.
2. Under **Choose your spoken languages**, select **English** and continue. Choose **Parakeet Unified English 0.6B** for English dictation with Live preview. Continue and let the download finish.
3. Review the shortcuts and choose **Open Dictate**. If you’ve already set up the app, use **Preferences → Models** to change models and check your shortcuts in **Dictate**.
4. Click in a blank TextEdit document. Tap **Control** and say “Lunch on Tuesday, actually no, Wednesday at three.”
5. Tap **Control** again. Keep TextEdit focused. Look for both days at your cursor. The exact punctuation and spelling of numbers may vary.

<details open>
<summary>Try another sentence in TextEdit</summary>

<p align="center">
  <img src="assets/diagrams/first-dictation.svg" width="340" alt="Place the cursor in TextEdit, tap Control or Option, speak, then tap the same key again to finish.">
</p>

</details>

[If the sentence doesn’t appear](#troubleshooting)

### Optional Smart cleanup

**Light needs only the speech model.** Smart can send the transcript to a second model for editing. The default local setup uses [Ollama](https://ollama.com/) and **Qwen3 4B Instruct**. Start Ollama and run `ollama list`. If `qwen3:4b-instruct-2507-q4_K_M` is missing, download it once.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

**Qwen3-ASR 1.7B** in the speech picker transcribes audio. Selecting it won’t install the Smart editor.

The default endpoint is `http://127.0.0.1:11434/v1`. In TextEdit, tap **Option**, repeat the same sentence without editing it, then tap **Option** again. Smart may keep only Wednesday. If the model is unavailable or the edit fails validation, you’ll see the Light result.

## Speech models

Open the selector at the bottom left of **Dictate**. The model marked **Active** transcribes your speech. The recording shows three installed models. You choose your first model during setup.

<details open>
<summary>Find the active model in Dictate</summary>

<p align="center">
  <a href="docs/images/tour/native-models.mp4">
    <img src="docs/images/tour/native-models.png" width="520" alt="Dictate in version 0.10.3. Control starts Light, Option starts Smart, and Parakeet Unified English 0.6B is active and supports streaming.">
  </a>
</p>

</details>

[Watch the native Mac recording](docs/images/tour/native-models.mp4) · 8 seconds, silent. The picker opens and closes without changing the active model.

### How fast is transcription?

On one **M4 Max with 36 GiB of memory**, Parakeet transcribed a 3.58-second synthetic English clip in **46 ms** with Metal. It produced “Lunch on Tuesday, actually no, Wednesday at 3.” before cleanup.

| Speech model | File | Metal | CPU |
| --- | ---: | ---: | ---: |
| Parakeet Unified English 0.6B | 731 MB | 46 ms | 85 ms |
| Qwen3-ASR 1.7B | 2,185 MB | 154 ms | 434 ms |
| Whisper Medium English | 831 MB | 271 ms | 1,604 ms |

Each time is the median of ten warm file transcriptions. Model loading, live capture, cleanup and paste are outside the timer. Peak process memory for Parakeet was **203 MiB on Metal** and **1,196 MiB on CPU**. GPU allocations can fall outside this measure.

[Compare memory, first runs and transcripts](docs/benchmarks/README.md) · [Raw measurements](docs/benchmarks/runs.json)

## Correct a word while you speak

Open **Preferences** and check three settings before you start.

- In **Models**, select a streaming model marked **Live preview**.
- In **Advanced → Overlay**, choose **Live**.
- In **Speech & sound**, turn off **Noise reduction**.

Imagine you’re inviting Maya to lunch and the preview says “Mia.” Select **Mia** in the Live preview and say **“Maya.”** You can also type the replacement. Look for **Edited**. New speech goes at the cursor in the preview. Tap the active shortcut to finish.

<details open>
<summary>Replace a name in the Live preview</summary>

<p align="center">
  <img src="assets/diagrams/live-correction.svg" width="460" alt="Illustrated edit. In Lunch with Mia at three, select Mia and say Maya. The edited draft reads Lunch with Maya at three.">
</p>

</details>

When you finish, the app keeps the entire edited segment as written, including words you added after the correction. Neither Light nor Smart cleans it up again. This changes only the pending text, never words already pasted. [How Live protects edits](docs/features/editable-live.md)

## Recording controls

The default **Auto** setting follows your gesture. A quick tap starts **Hands-free** dictation. Hold for 300 ms or longer and release to finish. The overlay shows **Holding** while you hold. You can also choose **Hold** or **Toggle** in Preferences.

On a new Mac profile, use <kbd>⌃ Control</kbd> for Light or <kbd>⌥ Option</kbd> for Smart. Either side works with the native shortcuts. If your keys differ, follow the bindings shown in **Dictate**. Switching mid-recording requires the native Mac handler.

| While dictating | What to do |
| --- | --- |
| Start | Tap **Control** for Light or **Option** for Smart and speak. **Listening** means audio is arriving. A sleeping microphone may take a moment to wake. |
| Switch | Tap the other key to switch modes. For unedited speech the last mode applies to the whole draft. |
| Finish | Tap the active key again to paste once. With native Mac shortcuts you can also press **Return** or **keypad Enter** in hands-free mode. By default the text stays in the field for review. |
| Start again | If the last recording is still processing, let the new recording become active before using Return. |

The green **LIGHT** and purple **SMART** badges show the selected mode. **Cleaning up…** means Light is applying local rules. **Refining…** means Smart is reviewing the Light draft.

<details open>
<summary>Other ways to dictate</summary>

**Hold to talk.** Hold either shortcut, speak and release to finish. With the default Mac shortcuts, keep **Control** down and tap **Option** to switch to Smart. Tap **Option** again to return to Light. You can also start with **Option** and tap **Control**. To change hands, press the other shortcut before releasing the first. The badge shows the cleanup mode for unedited speech. Release the last key to paste once.

**Use Shift.** If you tapped **Control** to start Light, pressing **Shift** changes only the cleanup mode to Smart. It leaves **Control** as the finish key, even after you release Shift.

</details>

<details open>
<summary>Upgrading from a version with Raw mode</summary>

A saved Smart shortcut takes priority over a former Raw shortcut. If only the Raw shortcut was customized, it now starts Smart Cleanup.

</details>

<details open>
<summary>Recording indicators · simulated examples</summary>

[First launch](docs/images/tour/setup.png) · [Light](docs/images/tour/listening.png) · [Smart](docs/images/tour/smart-listening.png) · [Refining](docs/images/tour/processing.png) · [Result](docs/images/tour/result.png)

</details>

## Privacy and permissions

- Pressing a dictation key can briefly activate the microphone while the app checks for a shortcut. If you’re typing a key combination instead, the app discards the temporary audio without transcribing or saving it.
- Speech recognition runs on your Mac. Download models before going offline. The optional setup above sends text to Ollama on your Mac, which has its own logging and network settings. If you configure a remote provider, text can leave your Mac.
- **History** can retain a recording even if paste fails. Starred entries and imports don’t count toward the limit in **Entries to keep**. Turning saving off leaves earlier entries in place.
- Pasting temporarily changes the clipboard. The app tries to restore it, but clipboard managers may keep a copy. The receiving app may also sync your text.

[Review permissions, retention and deletion](PRIVACY.md)

## How dictation works

For an **unedited recording**, the speech model runs on your Mac. Light adds punctuation and corrects common English grammar. It leaves explicitly detected non-English text alone. Smart can refine that draft with a second model. If the edit fails validation or takes too long, the Light draft survives.

<details open>
<summary>Follow the draft from speech to paste</summary>

<p align="center">
  <img src="assets/diagrams/cleanup-paths.svg" width="460" alt="Local speech recognition produces a draft. Automatic cleanup applies Light, then optionally Smart. Confirmed Live edits bypass both. Each path checks the original field before paste.">
</p>

</details>

A [confirmed Live edit](#correct-a-word-while-you-speak) takes a shorter path straight to the destination check. In either case, the original field must still be focused and safe for insertion.

## Developer architecture

Follow **Mac shortcuts** down the middle for an unedited recording. The left side shows how the React interface sends Vocabulary changes and History retries to Rust through Tauri. The right side shows the optional Smart provider.

<details open>
<summary>Explore the Mac app architecture</summary>

<p align="center">
  <a href="assets/diagrams/developer-architecture.svg">
    <img src="assets/diagrams/developer-architecture.svg" width="850" alt="React invokes Tauri commands for saved words and retry jobs. The Rust coordinator controls microphone capture. Local recognition feeds cleanup, which validates optional Smart edits. Rust handles History and checks the macOS field before pasting.">
  </a>
</p>

</details>

[Open the developer diagram](assets/diagrams/developer-architecture.svg) · [Architecture notes](docs/architecture.md) · [Build and test](BUILD.md#build-and-run)

- **Recognition.** The [transcription manager](src-tauri/src/managers/transcription.rs) uses a live result when available or processes the recorded samples in a batch.
- **Manual edits.** [Live finalization](src-tauri/src/actions/live_edit.rs) uses the edited segment directly when the overlay confirms it. If confirmation fails, it does not substitute the unedited transcript.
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
| Speech recognition failed | If History saved the audio, choose **History → Re-transcribe**. Copy the new text from the updated entry. A retry does not paste. |
| Smart changed a detail | Review names, numbers and negation. If the app rejects a proposed edit, it keeps the Light draft. The default Ollama setup allows 400 ms to check the model and two seconds for live refinement. |
| Smart leaves my words unchanged | Check for a manual Live edit first. Try the [lunch correction](#optional-smart-cleanup). Clean sentences may stay the same. Check that Ollama is running and `ollama list` shows the [cleanup model](#optional-smart-cleanup). If cleanup fails or times out, the app uses the Light Cleanup result. |
| Dictation fails offline | Reconnect and finish downloading the speech model. Light needs no extra cleanup model. |

## Contributing

[Run the app and tests](BUILD.md#build-and-run) · [Contribution guide](CONTRIBUTING.md) · [Project overview](START_HERE.md)

[Report a problem](https://github.com/hadhwaryu/heman-whisper/issues/new/choose) with your macOS version, chip, model, shortcut and destination app. Use a made-up phrase. Leave private audio, transcripts and clipboard contents out of public reports.

## License and credits

Heman Whisper builds on work by CJ Pais and contributors. The [MIT license](LICENSE) retains the original 2025 copyright notice. Heman Whisper’s Mac beta includes the dictation workflow, local cleanup and destination checks described above. Downloaded models have their own licenses.
