# Homepage redesign

Session ff74515185ff42d4bd69287c33763994 on WhisperPace main at 6dd926ca28f19e47260ba99d1fff954fecce5c39, refreshed against a05699a1eaee7fcadc7bd966b9b69c0003e21503 for the repository link migration. The owner requested implementation of the proposed comparison, Mac examples and refreshed design with Hallmark and delegated choices. This covers specification and build. Local verification only because the feature documents fall outside the routine route. No deployment, publication, app or dependency changes.

1. Extend tests/beta.spec.ts to show missing side-by-side examples, keyboard cycling and no-script output. Preserve all previous checks.
2. Recompose site/index.html, site/examples.js and the site stylesheets around the comparison, with responsive setup and disclosure sections. Keep existing assets and destinations. Confirm all sample results and test the static fallback.
3. Check the page in Brave with Hallmark, verify keyboard, narrow screens, dark and reduced motion, then run project tests, lint and build. Record any environment limitations.
