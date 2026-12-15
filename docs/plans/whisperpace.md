# WhisperPace rename plan

Session 5802671c45264d2f8bae3de67d17c127 · revision 2 · WhisperPace main at e929a9e06007a0cf3c5a4246bd455a708695c92f

The owner confirmed WhisperPace and requested removal of all visible references to the former name, including in build instructions and plan summaries. Preserve working URLs and upgrade compatibility. Local implementation and verification only. Packaging and configuration require human review for publication. Preserve the compatibility and attribution exceptions in the [specification](../features/whisperpace.md).

1. Update identity tests first and confirm the old product fails. Align root manifests, native and web sources, locales, package scripts, Nix files and brand assets. Check that the new name builds and the existing profile identifier stays stable.
2. Update README, Markdown, site, diagrams, wordmarks and affected tour media. Check text, links, rendered branding and accessibility descriptions. Keep real hosting addresses working.
3. Audit remaining tracked references and filenames. Run Bun tests, lint, frontend build, Rust tests, logo check and relevant documentation checks. Record any unavailable platform checks. No installer replacement, remote writes or signing changes.
