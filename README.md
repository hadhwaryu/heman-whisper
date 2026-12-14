<img src="public/heman-whisper-green.png" width="88" alt="">

# Heman Whisper

Dictate into a note, a browser text box or a code review on an Apple Silicon Mac. Hold your shortcut, speak at your normal pace, then release it. Speech recognition runs locally. An optional second model can tidy up grammar before the text appears.

**Public beta in preparation.** The source is available under the MIT license. There is no public installer yet. For download announcements, choose **Watch → Custom → Releases** on [GitHub](https://github.com/hadhwaryu/heman-whisper) or check [Releases](https://github.com/hadhwaryu/heman-whisper/releases). This build has no automatic update channel.

[Build from source](BUILD.md) · [Privacy](PRIVACY.md) · [Contribute](CONTRIBUTING.md)

![Heman Whisper workspace with sample data](site/assets/workspace.png)

## Try your first dictation

1. [Build the app](BUILD.md) and open it. Grant Microphone for recording and Accessibility for global shortcuts and insertion. Download a speech model while online.
2. Check **Dictation shortcuts**. A new macOS configuration starts with **Option + Space**. For one-key dictation, bind **Left Option** and choose push-to-talk.
3. Focus a blank TextEdit document. Hold your shortcut and say “The tests passed.” Release it and wait for the text. Try “Please send the report tomorrow.” Check that the sentences have a space between them.
4. Repeat in a browser text field. Keep the field focused until insertion finishes. Review the text before sending it.

If the shortcut does nothing, check for conflicts and verify the running copy in **System Settings → Privacy & Security → Accessibility**. If no speech is detected, check Microphone access and your input device. Avoid secure fields and terminals.

## Optional Smart cleanup

For the local Ollama setup, install [Ollama](https://ollama.com/), start it and download the cleanup model separately.

```sh
ollama pull qwen3:4b-instruct-2507-q4_K_M
```

The local model endpoint is `http://127.0.0.1:11434/v1`. With the model available the regular shortcut can clean up repetitions, punctuation and grammar. If cleanup is unavailable or times out, you may see the original transcript. Already clean sentences may stay unchanged.

Here’s an example of the intended behavior. Actual wording varies by model.

| Stage              | Text                                                                                              |
| ------------------ | ------------------------------------------------------------------------------------------------- |
| Speech recognition | Can you, can you explain how temporal handles retries? I think the timeout is 15 seconds, not 50. |
| Smart cleanup      | Can you explain how Temporal handles retries? I think the timeout is 15 seconds, not 50.          |

Recognition can miss words. Cleanup can change emphasis or remove uncertainty. Double-check names, numbers and negations. Try **Custom Words** for terms you use often.

## Project

Heman Whisper is a fork of [Handy](https://github.com/cjpais/Handy) v0.10.3 by CJ Pais and contributors. The [MIT license](LICENSE) covers the project code. Models and dependencies have their own terms.

[Architecture](docs/architecture.md) · [Security design](docs/security.md) · [Operations](docs/operations.md) · [Beta release checklist](docs/public-beta-release.md) · [Website and launch copy](docs/public-beta-site.md)
