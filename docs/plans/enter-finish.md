# Enter to finish

Session c5ce4c12852d40c2bd370d8a3a75bebd targets hadhwaryu/heman-whisper main at 9fa7a2bedf9637403eb21998c3fa0d8e9327ef3f. The owner requested implementation through merge and cleanup and authorized the manual prompt after CI. Native keyboard changes require independent approval before publication and owner review and protected human merge. Retire only this session after confirmation.

1. Test the recording coordinator with a locked take, mode changes, holds, stale events and cancellation. Route Enter through the same stop effect once, preserving cleanup and paste checks.
2. Test the native keyboard manager for conflicts and plain Enter only. Scope blocking to locked dictation. Document both finishes in README.
3. Run the Rust suite, keyboard and frontend checks, Mac build and secret scan. Review the exact commit before opening the PR. Keep manual Mac acceptance separate.
