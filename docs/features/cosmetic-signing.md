# Windows signing description check

Proposed · revision 1

1. Recognize only the exact historical description migration for Heman Whisper. Test with test_label, test_wrong_product and argument mutations.
2. Reject additional settings, files and ambiguous input. Test with test_git, test_nested, test_type_change and test_malformed.
3. Read two full commit IDs from a trusted local checkout and report JSON without executing signing commands, using credentials or writing to GitHub. Verify manually with the mixed branding change in PR #36. Expect exit 2 and standalone_candidate false.

The caller must verify current branch tips separately. Git ancestry alone cannot establish freshness. See [usage](../../scripts/cosmetic-signing/REVIEW.md).
