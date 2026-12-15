# Read-only Live preview

Session 2cecf877118d4006bede5c30af55b309 on hadhwaryu/heman-whisper main e929a9e06007a0cf3c5a4246bd455a708695c92f. The owner selected the proposed change to remove Live editing across the app and guides. Verify locally. Publication, installation and permission changes are outside this update.

1. The lead replaces editor interaction tests with read-only preview checks in Brave. In src/overlay display committed and tentative speech, preserve scrolling, cancellation and finishing, and remove draft editing and the Edited indicator. Keep focus in the destination.
2. The lead tests panel focus and the cleanup path in scripts/tests. Remove native editor commands, state, shortcut exceptions and the bypass in src-tauri. Verify final mode, cancellation, stale events, original destination checks and history with the Rust suite.
3. The guide worker owns README, diagrams, product and feature guides, related historical notes, site copy and guide tests. Explain how to watch Live and edit in the destination after insertion. Verify links, illustrations and guide tests. Preserve unrelated history and the earlier hotfix branch.
4. The lead reruns local suites, lint, build and secret scan. Physical microphone and cross-app checks require a separate device test.
