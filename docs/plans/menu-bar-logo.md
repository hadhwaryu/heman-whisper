# Menu bar logo

The user requested applying the corrected green five-bar reference locally and remembering it. Scope covers this spec, implementation and local installation only.

- Document the canonical asset in AGENTS.md. Test the decoded 64 px tray_idle PNG masks in scripts/tests/menu-bar-logo.swift before replacing the idle and warning variants under src-tauri/resources. Require symmetric bar heights, matching theme masks and a separate warning indicator.
- Stage a copy of the installed app with only those assets changed. Preserve its signing identity and entitlements, verify the signature and resources, retain a backup and relaunch. No publication.

## Completion

The logo checks passed. The signed local update was installed and relaunched with a backup retained. The subsequent request authorizes pushing this fix for review. Merge and release remain outside scope.
