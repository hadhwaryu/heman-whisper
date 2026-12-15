# Edit while listening on Mac (archived)

> Superseded by [read-only Live preview](../features/live-preview.md). This document records the retired design. Make corrections in the destination app after insertion.

Proposed · revision 1 · main de4d591 · session b840a863f2f049ae936c3959ac05a13e

The owner requested inline correction and continued speech before insertion. Apply only to the current unsent Live segment. Leave other overlays, platforms and previously pasted text alone.

1. Show without taking focus. Clicking text places a visible caret and supports selection, typing, arrows, Backspace, forward Delete, Option–Delete, Command–A and Command–Z. Keep listening and keep the caret visible even after deleting everything. Test keyboard navigation, scrolling, undo, Unicode, composition and typing chords without triggering mode changes.
2. Insert subsequent speech once at the caret, replacing a selection. Preserve surrounding words and spacing. Protect edits to tentative and stable words through partial revisions, late final words and repeated edits. Test mid-sentence insertion, repeated phrases, delayed results and stopping immediately after typing.
3. After a manual correction, use the edited draft verbatim for that segment in both Light and Smart. Indicate that choice while editing. Untouched dictation retains normal cleanup. Test finalization, mode switches, empty drafts (no paste), cancellation and stale events. If edits cannot be confirmed, report failure and never substitute unedited speech.
4. Release overlay focus and verify the original field before any paste. Never force another application forward. Preserve clipboard restoration and existing recovery when verification fails. Test changed fields, app switches, secure input, denied access, segment ordering and cancellation. No automatic submission, settings or extra confirmation.

Treat keyboard input and local speech as untrusted plain text. Keep draft state in memory for this segment only. Preserve existing history preferences and raw audio retention. No new secrets, logs, network calls, permissions or external writes beyond existing checked insertion and history.

Manual check in a disposable Mac editor and Codex draft field with synthetic speech. Dictate “use Angular today”, select Angular, delete it, say “React” and finish. Expect “use React today” once in the original field. Repeat with undo, delete-all, Smart, a changed destination and a fresh recording. Verify no stale text or wrong-field paste.
