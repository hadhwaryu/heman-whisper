# Mac installation defaults

Approved spec in [install defaults](../features/install-defaults.md). The user requested build and merge for hadhwaryu/heman-whisper from main ba2d95a, refreshed to 8dc0d83 before verification. Strict delivery applies because enabling local audio retention changes privacy policy. Publish a reviewed PR only. Human review and manual merge required.

1. In src-tauri/src/settings.rs and shortcut/modifier_shortcuts.rs, first test new Mac bindings, saved pairs and Command+C/V. Set fresh Light to Option and Smart to Command. Pass when each modifier selects its own mode, ordinary chords produce no dictation and prior migration outcomes remain intact.
2. In settings.rs and commands/history.rs, test fresh retention and legacy settings first. Enable the existing 50-entry policy only for new Mac preferences. Keep missing legacy fields, paused history, zero limits and custom policies safe. Verify pruning and disabling without deleting previous entries.
3. Test setup and History in tests/app.spec.ts, beta.spec.ts and history-redesign.spec.ts. Align setup, workspace strings, README, PRIVACY.md, security and product docs with both defaults. Explain local audio and transcript saving and how to switch it off. Verify rendered settings and relaunch behavior against the spec.

Run Rust and frontend checks, build the Mac app, perform available isolated smoke checks and document any gaps. Require independent review of the final commit before publication. Preserve existing CI and protections.
