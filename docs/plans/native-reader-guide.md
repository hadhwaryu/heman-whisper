# Native reader guide plan

For [revision 1](../features/native-reader-guide.md) on main, publish one PR with all guide files and media at the owner’s explicit request. The owner retains final review and merge. No automatic merge.

1. Check for missing model guidance, native media and measurements before editing.
2. Use only a synthetic clip for benchmarks. Inspect the silent native capture and pair it with a still and text equivalent in docs/images/tour.
3. Revise README.md and add accessible illustrations under assets/diagrams. Keep raw measurements and reproduction steps in docs/benchmarks.
4. Check figures, links, visual layout, branding, guide tests, build, lint, Rust library and Brave UI tests. Obtain independent reader and code reviews. To roll back, revert the single documentation change.
