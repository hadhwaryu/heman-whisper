# Public beta preparation plan
Within the approved pre-enrollment scope, work independently on these slices.

1. Exercise a project-relative site/index.html in Playwright before implementation. Use the app’s green identity, a prominent interactive speech example, compact navigation and a stacked mobile layout. Verify keyboard, release status, source links, image loading and widths 320 to 1440.
2. Correct README, build and contribution guidance and issue templates. Check privacy claims against source and run identity tests.
3. Add a local release validation script and negative tests plus a release runbook. Require real final signing, notarization and clean install evidence before distribution.
4. Capture the app using existing Playwright fixtures into site/assets/workspace.png. Inspect for private data and readability.

Review diff and test results before handoff. Revert the branch changes to roll back. Keep the installed app and public release settings untouched.
