# Permanent WhisperPace identity

Proposed for main at 74af976. The owner requested one permanent application identity across builds and removal of former branding.

1. A default build produces WhisperPace with identifier `com.hadhwaryu.whisperpace`. Verify the source configuration and inspect the built Mac bundle without a configuration override.
2. Signing, update validation, cosmetic signing policy and live verification tools recognize the same identifier. Test rejection of wrong identities, signers and mismatched requirements. Preserve the existing trust, signature and distribution gates.
3. Remove former brand strings from tracked code, tests and documentation, including portable markers and login compatibility. Test both portable readers and login-agent ownership checks. Confirm a case-insensitive tracked-file scan is clean. Older portable profiles and startup items are no longer detected automatically.
4. Preserve the existing WhisperPace profile. Do not import data or permissions from previous identities. Manually compare the installed and built identifiers and check for stale app registrations. Keep real dictation and reinstall outside verification.

Inputs are repository configuration, public bundle metadata and synthetic fixtures. Outputs are source changes, local test results and an isolated build. No new secrets, network services or uploads. Exclude Git history rewriting, shared Git storage relocation, deletion of unrelated worktrees and changes to key trust. Device cleanup requires separate verification of each target.
