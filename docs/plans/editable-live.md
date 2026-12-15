# Editable Live transcript (archived)

> Superseded by [read-only Live preview](../features/live-preview.md). This document records the retired design. Make corrections in the destination app after insertion.
Session b840a863f2f049ae936c3959ac05a13e on hadhwaryu/heman-whisper main de4d591. The owner's direct request to build the discussed behavior covers specification, plan and implementation through verification. Focus and transcript handling require human review before publication. No delivery grant or changes to permission policy.

1. Test then implement editing and streamed revisions in src/overlay. Verify selection, deletion, undo, late speech and session reset with synthetic text.
2. Test then connect Mac panel focus and finalization in overlay.rs and actions.rs. Edited segments must survive cleanup, release keyboard focus and retain all destination checks. Check cancellation, mode changes and empty output.
3. Run frontend and Rust checks and document remaining device tests from the feature specification.

The owner subsequently requested approval and merge. This existing session requires the protected manual route for publication and owner review. The newer continuous draft on main keeps one editable transcript across mode changes and only finalizes on stop. Verify against 9fa7a2b with the full suites. No installation or permission changes.
