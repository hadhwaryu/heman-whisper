# Automatic paste recovery (proposed)

1. On Mac, retry preparation once when clipboard capture races a change or fails to read existing data, or when the insertion range is temporarily unavailable. Simulate transient and persistent failures and count actual dispatches. Never retry publication, key dispatch or a missing receipt.
2. Read only this take’s saved row. Require saving still enabled and the same recording, file and final text. Test missing, disabled, changed and unrelated entries. No new storage, logs, permissions or network calls.
3. Require the original app, window and editable field, empty selection and current uncancelled take on recovery. Fail closed on uncertainty. Test changed destinations and cancellation. Keep the existing failure notice and History access.
4. On a Mac, dictate synthetic text in TextEdit with a transient preparation failure. Check for one insertion, clipboard restoration and no submission. Switch fields or windows during recovery and confirm neither receives text. Repeat with saving disabled.
