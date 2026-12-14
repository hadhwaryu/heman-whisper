# Signing description check delivery

Revision 1 · feat/cosmetic-signing into main

The user requested implementation and separate publication in heman-whisper. Scope ends at a review-ready PR. Leave application settings, signing, CI, approval rules and PR #36 unchanged.

One slice under scripts/cosmetic-signing. Run test_policy.py against the missing module first, then add policy.py and REVIEW.md. Require the full Python suite to pass and the mixed branding diff to fail classification. Scan the staged patch and independently review the commit before publication.
