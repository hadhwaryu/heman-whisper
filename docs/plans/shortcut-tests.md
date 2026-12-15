# Shortcut test integration

The owner requested a fresh integration of the tests from 5370425 on
hadhwaryu/whisperpace main at 8567a2a, independent review and publication
for the owner to merge. No automated merge or production changes.

1. Run the original keyboard suite against disposable copies of keyboard.ts
   with faults in key selection, modifier detection and keycap labels (R1–R2),
   composition checks and Space handling (R3–R4).
2. Restore src/lib/utils/keyboard.test.ts from 5370425. Confirm each of the
   seven faults now fails an assertion and the unchanged module passes.
3. Run Bun, lint, build, Rust library tests, simulated UI tests in Brave
   and a secret scan. Review the clean commit against the exact main revision.
4. Publish after independent approval and manual-route attestation. Check CI
   and hand off the protected review prompt and GitHub merge to the owner.
