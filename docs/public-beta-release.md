# Heman Whisper public beta release checklist

Distribution is pending. Work from a clean, reviewed macOS checkout. This checklist covers direct Apple Silicon distribution through GitHub Releases. Record evidence for each candidate privately, including failures. Stop on any failed or missing check.

## Before enrollment

- [ ] Record the exact source commit and agree on a unique version. Reconcile package.json, the Tauri configuration, Cargo manifests and lockfiles before tagging. Confirm that triggering any inherited workflow is intentional.
- [ ] Run the [source build](../BUILD.md), `bun test scripts/tests`, `bun run test:playwright` and `cargo test --locked --manifest-path src-tauri/Cargo.toml`. Record tool versions, skipped checks and any failures.
- [ ] Review dependency advisories and runtime exposure, permissions, outbound requests, retention defaults, and model download integrity. Check bundled libraries, fonts, images and models against redistribution terms. Include the original MIT notice and required third-party notices in the distribution. Keep model weights out of the image unless explicitly cleared.
- [ ] Review the installer instructions and feedback links. Use synthetic recordings and redact usernames, logs, paths, keys and history from release evidence.

## After enrollment

1. Use a Developer ID Application certificate on the release Mac. Obtain the team ID independently from the owner's developer account. Keep signing material and notarization credentials in Keychain. The repository defaults to ad hoc signing. Override the signing identity for the release build only. Never distribute a debug or locally signed app.
2. Build the release app for `aarch64-apple-darwin` with the hardened runtime. Verify nested code and entitlements. Submit the signed app in a ZIP for notarization and staple the accepted ticket to the app. Package that app into the final read-only DMG, sign the DMG, submit it separately and staple its accepted ticket. Record both submission IDs. See [Apple's notarization guide](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
3. On a release Mac with Xcode tools and Gatekeeper enabled, set DMG, TEAM_ID and VERSION to the candidate path, expected team ID and exact CFBundleShortVersionString. Run the following from the repository root.

```sh
bun scripts/public-beta.ts "$DMG" "$TEAM_ID" "$VERSION"
```

The check assesses the image before mounting it read-only, verifies the enclosed Heman Whisper app, and prints the final SHA-256 on success. It never launches or installs the app. A successful check still requires the manual tests below.

## Acceptance on a separate Mac

- [ ] Download the exact staged image through a browser with quarantine intact, compare SHA-256, install through Finder and launch normally. Test the oldest and newest macOS versions planned for support. Record actual OS, chip, RAM and disk usage. Publish only tested requirements.
- [ ] Deny and then allow Microphone and Accessibility, download the chosen speech model and verify the first paste after granting permissions. Disconnect networking and repeat after restart.
- [ ] On a fresh profile, tap Control for Light and Option for Smart in separate recordings. Speak as you press each key, then tap it again to finish. Test both directions of switching and check the first words and paste order. Check the Light fallback with Smart unavailable.
- [ ] For the separate hold test, configure Left Option for push-to-talk. In TextEdit, hold only Left Option for each phrase at conversational speed. Say “The flowers are blooming” then “She have two tulips at home.” With Smart cleanup available, compare speech, raw transcript and pasted text. Check plurals, grammar, intent, one space between sentences and no duplicate paste. Repeat with another voice and a browser text field. Verify usable fallback with cleanup unavailable.
- [ ] Check cancellation, focus changes, secure fields, clipboard restoration and history deletion. Test upgrades from a previous Developer ID build with [the update checks](operations.md) when available. Test migration from a local signature separately and document permission prompts. Never bypass an identity failure.

## Publish and recover

After owner approval, mark the GitHub release as a prerelease. Include the validated DMG, SHA-256, source commit, tested configurations, model setup, privacy notes, known issues and reporting link. Recheck the downloaded bytes before linking from the site. Updates are manual.

For a bad release, remove the download link, mark the release withdrawn and notify testers. Preserve the affected version and hash in the incident record. Restore only a verified, compatible earlier release after checking data format compatibility and backing up local data. If none exists, advise testers to quit the app until a replacement is verified. Never reuse the broken version or disable macOS protections.
