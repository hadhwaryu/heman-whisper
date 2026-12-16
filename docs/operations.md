# Operations — discovery required
Record verified build, test, and packaging commands for the WhisperPace release here. Check Xcode, command line tools, Rust/Cargo, Node/package manager and available disk/RAM. Do not install dependencies or alter security settings without applicable approval. Document model download, microphone/accessibility permissions, local installation, signing/notarization status, update/rollback and troubleshooting. Validate on actual Mac; cloud CI alone cannot prove system-wide insertion or microphone behavior.


## Smart cleanup development build

The upstream MIT license ships with the source. Build on Apple Silicon macOS with Rust, Bun, and the Xcode Command Line Tools. Run `bun install --frozen-lockfile` followed by `bun run tauri build --debug --bundles app` from the repository root. The debug bundle is ad-hoc signed for local testing.

Grant Microphone and Accessibility permissions when testing an installed build. Select a local speech model. For Smart Cleanup, set up Ollama on loopback and explicitly pull `qwen3:4b-instruct-2507-q4_K_M`. The default endpoint is `http://127.0.0.1:11434/v1`.

The earlier Smart development build passed signature and architecture checks. Repeat these checks for each new build.

Light Cleanup runs without Ollama. For Smart Cleanup, verify that an unavailable model, timeout or failed refinement returns the original transcript through the normal destination check.

Live TextEdit insertion and release-to-insertion timing remain open. Evaluation also found that cleanup can remove intentional emphasis or uncertainty in statements. See the [Smart cleanup plan](plans/smart-cleanup.md).

### Shortcut compatibility

On macOS the default keyboard backend observes modifier events locally. Check ordinary Option typing with a delay between pressing Option and typing a letter. Verify that the microphone does not stay on and that no text is pasted. Repeat with a custom Smart binding, testing both orders of Shift and Control. The fallback Tauri backend requires a non-modifier key. Use its separate shortcuts to select cleanup before speaking.

### Recording overlay smoke test

In a blank TextEdit document, start Live with a streaming model and Noise reduction off. Click and scroll the preview. Confirm the document keeps keyboard focus and the preview has no insertion point. Finish in each mode, verify one insertion and edit the result in TextEdit.

Verify that Command+C and Command+V do not trigger dictation. On a new Mac profile, test two separate recordings in Minimal and Live overlays. Tap Control for Light or Option for Smart. Speak on key-down, then tap the same key again. Compare the first two words after idle and with a warm microphone. Test Control → Option and Option → Control during speech. Confirm the timer and Live preview continue with no paste. Switch back and forth, then tap the active key again. Verify one paste containing all speech with the final cleanup mode. Repeat and cancel before finishing to verify nothing is pasted. Repeat after changing focus and check that no text goes to the wrong field. Check the timer resets between recordings. Verify green “LIGHT Listening” and purple “SMART Listening”. In a separate test, press Shift halfway through Light and check that the timer continues, the label updates and releasing Shift keeps Smart active. Confirm “Cleaning up…” or “Refining…” after recording. Test both placements, cancel and check that the next ordinary recording starts in Light.

## macOS application identity

The default bundle identifier is `com.hadhwaryu.whisperpace`. Build without an identifier override. Check the packaged app with `plutil -extract CFBundleIdentifier raw WhisperPace.app/Contents/Info.plist`. Profiles and macOS permissions belong to this identity. A first install under this ID starts fresh and does not import recordings, settings or login items from a different identity. Review startup items manually and complete permission setup in the app. Use the current portable marker for portable installations.

For a Developer ID installation, follow the update checks below. Do not replace it with a local development build.

## macOS update verification

Run `bun run check:mac-update "/path/to/WhisperPace.app"` before replacing the user installation. Stop on any failure. The check verifies the candidate signature, Developer ID team, installed designated requirement and Gatekeeper assessment. It never writes to Applications. A first migration from ad-hoc signing requires a separately coordinated install and new permission grants. Keep unsigned development bundles separate.

Quit the previous instance and open the installed bundle from Finder. Directly running Contents/MacOS/whisperpace in a terminal can change permission attribution. Verify the signature again after startup. Confirm a blank TextEdit document receives the spoken phrase exactly once, repeat in the affected editor, confirm clipboard restoration, and verify switching fields blocks insertion. Repeat after a normal relaunch. Never count a clipboard read alone as a pass.

For a repeatable live check with speakers and Left Option configured as the push-to-talk shortcut, run `swift scripts/verify-mac-paste.swift` while the desktop is idle. This opens an empty TextEdit test document and plays synthetic speech. Use a test profile because dictation follows the configured history and retention policy. Confirm the result in the document, then close the test document. The test reads only the test field and does not print its contents.

### Local development on the migrated Mac

Use this path only for local builds on the Mac already enrolled with the existing local signing identity. Keep the Developer ID release gate above for distribution. A local signature does not provide notarization. Do not replace a Developer ID app with a local build.

Keep the private key in the login Keychain. The public certificate at `~/Library/Application Support/<bundle-id>/signing/local.pem` identifies the signer. Use the `identifier` from [the app configuration](../src-tauri/tauri.conf.json) for `<bundle-id>`. If either is missing, stop. Generating a replacement changes the identity macOS evaluates.

1. Build and test the app. Stage a **fresh** copy of the local build at `src-tauri/target/local/next/WhisperPace.app`. Never sign or merge files into the running installation.
2. Run `bun scripts/local-signing.ts sign "src-tauri/target/local/next/WhisperPace.app"`. Authenticate codesign locally if prompted. This signs with hardened runtime and the app's entitlements.
3. Run `bun scripts/local-signing.ts update "src-tauri/target/local/next/WhisperPace.app"`. Both the installed and staged app must verify against the exact same bundle identifier and leaf certificate. Stop on failure. Never use an ad-hoc signature as a fallback.
4. Quit the idle app, retain the previous bundle outside Applications for rollback, and install the new bundle as `WhisperPace.app` in the same folder. Run `bun scripts/local-signing.ts verify "$HOME/Applications/WhisperPace.app"` after installation and again after launch. Confirm microphone access, Accessibility and the shortcut survived. Check with `swift scripts/verify-consecutive-paste.swift` only when authorized to use the microphone, speakers, and TextEdit. The test prints its synthetic document's results. Local history follows the user's settings.

### Chrome first dictation after grant

Use an isolated test profile. Before granting Accessibility, note the installed app's process ID. Run `swift scripts/verify-first-paste.swift --chrome-only` after the grant, without any prior recording. This opens a local page in a temporary Chrome profile. To avoid a profile prompt interrupting the test, a prepared local page titled Whisper-<UUID> with an empty, autofocus textarea can be selected by setting WHISPER_TEST_PAGE_ID to its UUID. Keep the desktop idle until verification finishes. Verify the process ID was unchanged across grant and insertion, and confirm one start, a clipboard read, and restoration in the app log. A blocked target or changed focus must never trigger a blind paste.

## Dictation regression checks

Use a disposable profile and synthetic phrases. In Speech & sound, check the default 15-minute limit and repeat with two minutes. Confirm the one-minute warning and that a truncated take requires review. Disconnect the microphone during a correction. Test blocked and unconfirmed paste with History off. Verify copy, dismissal, expiry and a new take. Reopen History after simulated save and deletion failures. See [the test matrix](plans/architecture-safety.md).

For timing, measure shortcut to listening feedback and stop to visible insertion in an empty test field. Record milliseconds in a private JSON array with one object per trial, for example `{"mode":"Light","state":"warm","listening":90,"insertion":820}`. Use null for unconfirmed insertion. Do not substitute clipboard read time. Record Mac, OS, model and build separately. Collect 30 trials each for Light and Smart, cold and warm. Run `bun scripts/dictation-latency.ts /path/to/timings.json`. The report requires confirmation and flags listening P95 over 150 ms or warm insertion over 1 s Light and 2 s Smart. These are targets, not observed measurements.

Run the [evaluation checks](../evaluations/README.md) with reviewed synthetic outputs. CI runs deterministic checks. A signed candidate still requires native smoke tests and a clean offline launch under the [release checklist](public-beta-release.md).
