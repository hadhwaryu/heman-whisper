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

## macOS update verification

Run `bun run check:mac-update "/path/to/Heman Whisper.app"` before replacing the user installation. Stop on any failure. The check verifies the candidate signature, Developer ID team, installed designated requirement and Gatekeeper assessment. It never writes to Applications. A first migration from ad-hoc signing requires a separately coordinated install and new permission grants. Keep unsigned development bundles separate.

Quit the previous instance and open the installed bundle from Finder. Directly running Contents/MacOS/heman-whisper in a terminal can change permission attribution. Verify the signature again after startup. Confirm a blank TextEdit document receives the spoken phrase exactly once, repeat in the affected editor, confirm clipboard restoration, and verify switching fields blocks insertion. Repeat after a normal relaunch. Never count a clipboard read alone as a pass.

For a repeatable live check with speakers and Left Option configured as the push-to-talk shortcut, run `swift scripts/verify-mac-paste.swift` while the desktop is idle. This opens an empty TextEdit test document and plays synthetic speech. Use a test profile because dictation follows the configured history and retention policy. Confirm the result in the document, then close the test document. The test reads only the test field and does not print its contents.

### Local development on the migrated Mac

Use this path only for local builds on the Mac already enrolled with the Heman Whisper Local Signing identity. Keep the Developer ID release gate above for distribution. A local signature does not provide notarization. Do not replace a Developer ID app with a local build.

Keep the private key in the login Keychain. The public certificate at `~/Library/Application Support/com.hadhwaryu.hemanwhisper/signing/local.pem` identifies the signer. If either is missing, stop. Generating a replacement changes the identity macOS evaluates.

1. Build and test the app. Stage a **fresh** copy of the local build at `src-tauri/target/local/next/Heman Whisper.app`. Never sign or merge files into the running installation.
2. Run `bun scripts/local-signing.ts sign "src-tauri/target/local/next/Heman Whisper.app"`. Authenticate codesign locally if prompted. This signs with hardened runtime and the app's entitlements.
3. Run `bun scripts/local-signing.ts update "src-tauri/target/local/next/Heman Whisper.app"`. Both the installed and staged app must verify against the exact same bundle identifier and leaf certificate. Stop on failure. Never use an ad-hoc signature as a fallback.
4. Quit the idle app, retain the previous bundle outside Applications for rollback, and replace it at the same path. Run `bun scripts/local-signing.ts verify "$HOME/Applications/Heman Whisper.app"` after installation and again after launch. Confirm microphone access, Accessibility and the shortcut survived. Check with `swift scripts/verify-consecutive-paste.swift` only when authorized to use the microphone, speakers, and TextEdit. The test prints its synthetic document's results. Local history follows the user's settings.

### Chrome first dictation after grant

Use an isolated test profile. Before granting Accessibility, note the installed app's process ID. Run `swift scripts/verify-first-paste.swift --chrome-only` after the grant, without any prior recording. This opens a local page in a temporary Chrome profile. To avoid a profile prompt interrupting the test, a prepared local page titled Whisper-<UUID> with an empty, autofocus textarea can be selected by setting WHISPER_TEST_PAGE_ID to its UUID. Keep the desktop idle until verification finishes. Verify the process ID was unchanged across grant and insertion, and confirm one start, a clipboard read, and restoration in the app log. A blocked target or changed focus must never trigger a blind paste.
