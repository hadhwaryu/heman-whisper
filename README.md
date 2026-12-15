# <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg"><img src="docs/images/wordmark-light.svg" width="100%" alt="WhisperPace"></picture>

<p align="center">
  <strong>Dictate on your Mac. Fix a word before it lands in your document.</strong>
</p>

<p align="center">
  <a href="#build-the-macos-app"><img src="assets/diagrams/badge-mac.svg" width="132" alt="macOS on Apple silicon"></a>
  <a href="#getting-started"><img src="assets/diagrams/badge-beta.svg" width="96" alt="Source beta"></a>
  <a href="LICENSE"><img src="assets/diagrams/badge-license.svg" width="96" alt="MIT license"></a>
</p>

<p align="center">
  <a href="#getting-started"><strong>Get started</strong></a> ·
  <a href="https://hadhwaryu.github.io/heman-whisper/">Try the simulation</a> ·
  <a href="#recording-controls">Shortcuts</a> ·
  <a href="#correct-a-word-while-you-speak">Edit in Live</a> ·
  <a href="#speech-models">Models</a> ·
  <a href="#privacy-and-permissions">Privacy</a> ·
  <a href="#troubleshooting">Help</a>
</p>

WhisperPace turns speech into text on Apple silicon Macs. Speak into the app you’re using, correct names in the live preview, or let an optional editor remove a false start. Once you download a speech model, basic dictation works offline without an account or API key.

**Source beta** · [Build the Mac app](#build-the-macos-app) or [try the browser simulation](https://hadhwaryu.github.io/heman-whisper/) without installing anything.

## One sentence, two ways to write it

Say **“Lunch on Tuesday, actually no, Wednesday at three.”** Both modes use the same speech model. The difference is what happens to the transcript.

| Mode and default key | Example text at your cursor |
| --- | --- |
| **Light Cleanup**<br><kbd>⌃&nbsp;Control</kbd> | Lunch on Tuesday, actually no, Wednesday at three. |
| **Smart Cleanup**<br><kbd>⌥&nbsp;Option</kbd> | Lunch on Wednesday at three. |

**Light** keeps the spoken correction. [Smart](#optional-smart-cleanup) can leave just the final plan. These examples are illustrative. Check names, dates and numbers before sending.

<details open>
<summary>Compare Light and Smart · simulated dictation</summary>

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/tour/comparison.png">
  <img src="docs/images/tour/dictation.gif" alt="Two simulated recordings. Tap Control for Light or tap Option for Smart. Speak, then tap the same key again to finish.">
</picture>

[Static comparison](docs/images/tour/comparison.png) · [Captioned video](docs/images/tour/dictation.mp4) · [Dictate window](docs/images/dictate-light.png)

</details>

## Why WhisperPace?

- **Switch mid-sentence.** Start with Light and switch to Smart without recording again.
- **Correct a name by voice.** Select a word in [Live](#correct-a-word-while-you-speak) and say its replacement.
- **Keep control of the destination.** If you switch fields, the app skips the paste. With saving enabled, recover the transcript from History.

## Getting started

| Before you start | What you need |
| --- | --- |
| Mac | Apple silicon. Intel Macs, Windows and Linux are outside this beta. |
| Installation | Build from source using the [required tools](BUILD.md#prerequisites). For an installer, [watch for releases](https://github.com/hadhwaryu/heman-whisper/releases). |
| First download | The recommended English speech model is 731 MB. Allow additional space for the build and tools. Ollama is optional. |
| Permissions | Microphone for recording and Accessibility for native shortcuts and paste. |

### Build the macOS app

The first build can take several minutes. Install the tools above before you start.

On the [WhisperPace repository page](https://github.com/hadhwaryu/heman-whisper), choose **Code → HTTPS** and copy the clone URL. In Terminal, replace `<clone-url>` with that URL.

```sh
git clone "<clone-url>" whisperpace
cd whisperpace
bun install --frozen-lockfile
bun run tauri build --debug --bundles app
open "src-tauri/target/debug/bundle/macos/WhisperPace.app"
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

## Recording controls

With **Auto**, tap for **Hands-free** dictation or hold for at least 300 ms and release to finish. The overlay shows **Holding** while you hold. Preferences also offers **Hold** and **Toggle**.

These are the defaults for a new Mac profile. Either side of the keyboard works. Check **Dictate** for custom keys. Switching modes during a recording requires native Mac shortcuts.

| While dictating | What to do |
| --- | --- |
| Start | Tap **Control** for Light or **Option** for Smart and speak. **Listening** means audio is arriving. A sleeping microphone may take a moment to wake. |
| Switch | Tap the other key to switch modes. For unedited speech the last mode applies to the whole draft. |
| Finish | Tap the active key again to paste once. With native Mac shortcuts you can also press **Return** or **keypad Enter** in hands-free mode. By default the text stays in the field for review. |
| Cancel | Press <kbd>Escape</kbd> while recording to discard the take instead of pasting it. |
| Start again | If the last recording is still processing, let the new recording become active before using Return. |

The green **LIGHT** and purple **SMART** badges show the selected mode. **Cleaning up…** means Light is applying local rules. **Refining…** means Smart is reviewing the Light draft.

<details>
<summary>Switch modes while holding a key or using Shift</summary>

**Hold to talk.** Hold either shortcut, speak and release to finish. With the default Mac shortcuts, keep **Control** down and tap **Option** to switch to Smart. Tap **Option** again to return to Light. You can also start with **Option** and tap **Control**. To change hands, press the other shortcut before releasing the first. The badge shows the cleanup mode for unedited speech. Release the last key to paste once.

**Use Shift.** If you tapped **Control** to start Light, pressing **Shift** changes only the cleanup mode to Smart. It leaves **Control** as the finish key, even after you release Shift.

</details>

<details>
<summary>Upgrading from a version with Raw mode</summary>

A saved Smart shortcut takes priority over a former Raw shortcut. If only the Raw shortcut was customized, it now starts Smart Cleanup.

</details>

<details open>
<summary>Recording indicators · simulated examples</summary>

[First launch](docs/images/tour/setup.png) · [Light](docs/images/tour/listening.png) · [Smart](docs/images/tour/smart-listening.png) · [Refining](docs/images/tour/processing.png) · [Result](docs/images/tour/result.png)

</details>

### Optional Smart cleanup

**Light needs only the speech model.** Smart can send the transcript to a second model for editing. The default local setup uses [Ollama](https://ollama.com/) and **Qwen3 4B Instruct**. Start Ollama and run `ollama list`. If `qwen3:4b-instruct-2507-q4_K_M` is missing, download it once.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

**Qwen3-ASR 1.7B** in the speech picker transcribes audio. Selecting it won’t install the Smart editor.

The default endpoint is `http://127.0.0.1:11434/v1`. In TextEdit, tap **Option**, repeat the same sentence without editing it, then tap **Option** again. Smart may keep only Wednesday. If the model is unavailable or the edit fails validation, you’ll see the Light result.

## Speech models

| If you want to… | Choose |
| --- | --- |
| Dictate in English and edit the live preview | **Parakeet Unified English 0.6B**. Start here. |
| Transcribe speech in multiple languages | **Qwen3-ASR 1.7B**. Check support for your languages in Models. |
| Try another English recognizer | **Whisper Medium English**. Compare it with Parakeet using the same sentence. |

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

To reproduce the warm runs, choose a model unload delay other than **Immediately**. Otherwise the app reloads the model between passes, outside the timer.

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

### Teach the app a recurring name

Open **Vocabulary**, enter `Project Aurora` in **Word or phrase** and press **Enter**. Check that it appears under **Saved words**. Then dictate “Send the Project Aurora notes to Maya” in TextEdit. Review the spelling. Models differ in how they use saved phrases, so a match isn’t guaranteed.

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

| Technology | Role |
| --- | --- |
| React | Displays Dictate, the Live preview, Vocabulary and History. |
| Tauri | Connects the interface to native commands and events. |
| Rust | Coordinates capture, recognition, cleanup and the final destination check. |
| SQLite | Indexes local History entries. Audio lives in separate WAV files. |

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

## Known limitations

- Secure fields, terminals and a change of focus can prevent insertion. Test in a blank TextEdit document first.
- Live editing requires streaming support and noise reduction turned off. Confirmed manual edits skip both cleanup modes.
- Smart can change a detail or leave the draft unchanged. Review the result before sending.

## Troubleshooting

### Setup and recording

| What happened | What to try |
| --- | --- |
| The build stops with “command not found” | [Check the tools](BUILD.md#prerequisites), reopen Terminal and return to the project folder. |
| Nothing happens when I press the keys | Leave password fields and release all keys. Secure Input pauses modifier-only shortcuts. Check the keys in Dictate. If another app uses them, change them in **Preferences → Shortcuts**. |
| The app hears silence | Check **System Settings → Sound → Input** for a moving level meter and confirm Microphone access. |

### Transcription and paste

| What happened | What to try |
| --- | --- |
| The sentence never appears | If saving was on, open **History** and copy the transcript. Check Accessibility for the copy you opened. Try a blank TextEdit document and keep it focused. Secure fields, terminals and focus changes can block insertion. |
| Dictation fails offline | Reconnect and finish downloading the speech model. Light needs no extra cleanup model. |
| Speech recognition failed | If History saved the audio, choose **History → Re-transcribe**. Copy the new text from the updated entry. A retry does not paste. |

### Smart cleanup

| What happened | What to try |
| --- | --- |
| Smart changed a detail | Review names, numbers and negation. If the app rejects a proposed edit, it keeps the Light draft. The default Ollama setup allows 400 ms to check the model and two seconds for live refinement. |
| Smart leaves my words unchanged | Check for a manual Live edit first. Try the [lunch correction](#optional-smart-cleanup). Clean sentences may stay the same. Check that Ollama is running and `ollama list` shows the [cleanup model](#optional-smart-cleanup). If cleanup fails or times out, the app uses the Light Cleanup result. |

## Contributing

[Development backlog](docs/backlog.md) · [Run the app and tests](BUILD.md#build-and-run) · [Contribution guide](CONTRIBUTING.md) · [Project overview](START_HERE.md)

[Report a problem](https://github.com/hadhwaryu/heman-whisper/issues/new/choose) with your macOS version, chip, model, shortcut and destination app. Use a made-up phrase. Leave private audio, transcripts and clipboard contents out of public reports.

## License

WhisperPace is developed and maintained by Himanshu Adhwaryu, with original enhancements to local dictation, intelligent cleanup, and macOS integration.

Licensed under the [MIT License](LICENSE). Downloaded models retain their respective licenses.

## Acknowledgments

Based on original work by CJ Pais and contributors.
