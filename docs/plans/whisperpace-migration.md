# WhisperPace repository migration plan

The owner requested a coordinated migration of the existing repository to WhisperPace. Target main through a manually reviewed pull request. No automatic merge, protection changes or profile migration.

1. Extend the branding regression test to inspect URL targets and clone instructions. Confirm failure before editing links.
2. Update the guides, site, app links, Nix metadata, release notes and related fixtures. Run the project suites and verify that compatibility identifiers and workflow definitions remain unchanged.
3. Coordinate the repository rename with local tooling and Pages. Compare repository ID, main commit, active rules and linked checkout revisions. Check the simulation and its assets, then verify a fresh clone and CI.

Keep the previous paths and Pages revision available for recovery. Stop if identity or enforcement differs. Restore the previous name and remote together if the new identity cannot be validated.
