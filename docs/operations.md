# Operations — discovery required
Record verified build, test, and packaging commands for the Heman Whisper release here. Check Xcode, command line tools, Rust/Cargo, Node/package manager and available disk/RAM. Do not install dependencies or alter security settings without applicable approval. Document model download, microphone/accessibility permissions, local installation, signing/notarization status, update/rollback and troubleshooting. Validate on actual Mac; cloud CI alone cannot prove system-wide insertion or microphone behavior.


## Smart cleanup development build

The application source in this branch is based on Handy v0.10.3. The upstream MIT license ships with the source. Build on Apple Silicon macOS with Rust, Bun, and the Xcode Command Line Tools. Run `bun install --frozen-lockfile` followed by `bun run tauri build --debug --bundles app` from the repository root. The debug bundle is ad-hoc signed for local testing.

Grant Microphone and Accessibility permissions when testing an installed build. Select a local speech model, then set up Ollama on loopback and explicitly pull `qwen3:4b-instruct-2507-q4_K_M` for Smart cleanup. The default endpoint is `http://127.0.0.1:11434/v1`. Set a Raw Dictation Shortcut in Post Processing settings to bypass cleanup for one recording.

The local debug bundle passed signature and architecture checks. The source worktree passed 359 Rust tests, with 20 ignored, and six focused Bun checks. A synthetic speech recording was transcribed and its transcript was evaluated against the local model. Live TextEdit insertion and release-to-insertion timing for this build are pending.

Auto Dictation shows “AI cleanup…” while it refines the transcript. Live Ollama cleanup has two seconds to finish before the original transcript is inserted. The regular shortcut checks the loopback model catalog before attempting automatic cleanup. If the selected model is unavailable or the catalog check exceeds 400 ms, it uses Raw for that recording. CLI and SIGUSR2 still start Raw recordings and can stop a recording started by the regular shortcut. Already clean questions ending in a question mark bypass cleanup. For questions with a leading filler or duplicated opening, the app accepts an edit only when it retains the remaining wording.

Live TextEdit insertion and release-to-insertion timing remain open. Evaluation also found that cleanup can remove intentional emphasis or uncertainty in statements. See the [Smart cleanup plan](plans/smart-cleanup.md).

### Recording overlay smoke test

Try the standard Smart shortcut and the one-recording Raw shortcut with both Minimal and Live overlays. The overlay acknowledges the shortcut with “Opening microphone…” and starts the timer when audio arrives. Smart shows “Listening with AI” on a darker background. Raw shows “Listening.” Check both top and bottom placement and cancel once the timer starts.
