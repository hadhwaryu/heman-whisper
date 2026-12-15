# Editable Live transcript
Session b840a863f2f049ae936c3959ac05a13e on hadhwaryu/heman-whisper main de4d591. The owner's direct request to build the discussed behavior covers specification, plan and implementation through verification. Focus and transcript handling require human review before publication. No delivery grant or changes to permission policy.

1. Test then implement editing and streamed revisions in src/overlay. Verify selection, deletion, undo, late speech and session reset with synthetic text.
2. Test then connect Mac panel focus and finalization in overlay.rs and actions.rs. Edited segments must survive cleanup, release keyboard focus and retain all destination checks. Check cancellation, mode changes and empty output.
3. Run frontend and Rust checks and document remaining device tests from the feature specification.
