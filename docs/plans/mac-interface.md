# Voice score · approved for local build

User approved the revised specification and implementation on published main 71afe82. The follow-up instruction authorizes integration with #24, independent review, publication, merge and local installation. Preserve installed app for rollback.

1. R7. Rust settings and shortcut modules. Test default migration and chord discrimination first, including typing, cancellation and custom shortcuts. Pass native tests.
2. R1–3. Dictate, status, navigation and shortcut controls. Start with browser assertions for order, feedback, configuration and recovery. Inspect light and dark renders at compact and wide sizes.
3. R4–5. Settings, vocabulary, history, onboarding and dialogs. Check keyboard and empty states with Playwright and inspect both themes.
4. R3. Overlay. Check synthetic level and lifecycle events, sizing, contrast and reduced motion.
5. R6. Refresh previews with synthetic data. Run frontend, native and package checks, back up and verify the installed build. Keep private content out of evidence.

## Verification record

The selected Voice score preview guided the native desktop UI. The 68 Playwright tests passed in a temporary mirror because the session worktree lives under .git, which Vite refuses to serve. Source and tests matched the worktree after the run. The 381 native library tests passed with 20 existing ignores. The 19 script tests, keyboard checks, color fallbacks, translation coverage, type checking, ESLint, formatting and dependency audit passed.

Light, dark and compact screenshots passed visual review. The browser fixture uses a sample model, so check the model name on the installed build. Mac packaging succeeded with the local signing identity. Command Line Tools use the Apple Intelligence stub. This build is for local use only.

## Integration with #24

Use main's per-recording cleanup engine and conflict handling. Preserve its Shift upgrade during Light, while using Option + Command for direct Smart activation. Test migration from both prior settings formats in Rust, then rerun the browser suite with the new keys and the mode-aware overlay. Refresh both README captures. Sign and install the reviewed build after confirming the merged Git tree matches it.
