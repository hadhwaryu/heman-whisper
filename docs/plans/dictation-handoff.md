# Mac dictation handoff

Session c257f3bd9c584d1e9affb28aac518c14 on hadhwaryu/heman-whisper main a04447602f6fbfc5884c7b1fd8878ce125070c71. Owner requested implementation of proposed capture, ordered switches, Control Light and Option Smart everywhere. Build and verify. Microphone and paste require human review. No publication or merge grant.

Use failing regressions first. Keep unrelated settings and other platforms intact.

1. Defaults worker owns settings.rs and its tests. Verify fresh, prior pair, custom, disabled and reset on Mac.
2. Guide worker owns user documentation, diagrams, frontend and guide tests. Check examples, keyboard labels, screenshots and onboarding against both modes. Exclude this spec and plan.
3. Audio worker owns audio manager and capture internals. Test provisional capture discard and adoption, contiguous segment boundaries, warm and cold lifecycle, errors and cancellation with synthetic samples.
4. Lead owns shortcut events, coordinator, actions and integration. Test rejected gestures, same key, bidirectional switches, ordered processing, destination checks and cancellation. Preserve Shift and hold behavior.
5. Lead reruns Rust and frontend checks, documentation tests and whitespace checks. Report untested Mac hardware acceptance explicitly.

## Publication and review

The owner authorized publishing this change for human review in session 951c1e6a994441f2acbe4da02efd0b70 from the same main revision. Preserve the original local session and its checks. The owner confirms the native review prompt and merges personally. Never merge automatically.

Round one on b92d791 identified unindexed canceled recordings, replacement of a new selection during delayed paste, and late audio boundaries. Cover cancellation, selected text and rapid switches with delayed processing before repeating verification and independent review.
