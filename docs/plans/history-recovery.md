# History recovery

User requested automatic recovery with no duplicate paste or wrong window after reviewing the behavior in chat. This covers specification and implementation. Session 79c3b1858271486e8645739d52167e14, hadhwaryu/whisperpace main 46c90233a37cda7758d13c269d57a3e35f0ca2a7. Local implementation only under the privacy and focus review rules. Publication, installation and merge require separate human handling.

1. Test the recovery boundary in paste_tx first. Pass the committed row identity from actions through focused_field and reuse the History lookup. Require exact matching saved output, never the newest row.
2. In macos and focused_field, distinguish transient preparation errors from unsafe or ambiguous outcomes. Recheck original focus including window, cancellation, session and selection at dispatch. Test at most one send and no retry after publication, unsafe focus or missing History.
3. Check the Rust suite, formatting, existing script contracts and diff. Keep live Mac acceptance separate from simulated tests.
