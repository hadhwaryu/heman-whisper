# Privacy in WhisperPace

## Before you speak

The Apple Silicon build uses a speech model on your Mac. Downloading models contacts their hosts and uses disk space. You can try dictation offline after setup. The local speech path requires no WhisperPace account.

The optional Smart setup in the [guide](README.md#optional-smart-cleanup) passes transcript text to a local service on your Mac at `127.0.0.1:11434`. Use a model and service you trust. The service controls its own logs and network behavior. A local endpoint alone cannot guarantee that a third-party service keeps data on this computer.

## Permissions and insertion

- **Microphone** lets the app capture speech. On Mac, pressing a dictation modifier can start the microphone before you let go. The app keeps the first samples temporarily in memory while checking the shortcut. If you use the key for typing instead, it discards those samples without transcription, History or paste. Check the active input before recording.
- **Accessibility** lets the app respond to global shortcuts and insert text in other apps. Grant access only to a copy you trust. You can revoke either permission in **System Settings → Privacy & Security**.
- **Clipboard** insertion temporarily puts text on the system clipboard. The app attempts to restore the previous content if it still owns the clipboard. Clipboard managers and synchronization tools may retain copies. A clipboard change or focus switch can interrupt insertion.
- **Destination** apps can store, sync or transmit the text you insert. Use a blank local document for testing and avoid dictating secrets.

## Local history

New Mac profiles start with **History → Save new dictation** on. The app saves audio, the original transcript and cleaned text for the latest 50 unstarred dictations in the local app data directory. Existing profiles keep their saved preferences. A recording may be saved even when insertion fails.

Turn saving off to stop adding new dictations. Existing entries and imports remain. **Entries to keep** limits unstarred dictations. Starred entries and imports are excluded from that count. Deleting an entry removes it from History. The app also tries to delete the local recording. If macOS blocks deletion, the audio file can remain after the entry disappears. To verify removal, check the `recordings` folder in the app data directory. Other copies, including backups, original imported files and text already pasted elsewhere, can remain.

## Reporting problems

GitHub issues and pull requests are public. Reproduce problems with invented phrases. Keep personal recordings, transcripts, settings files, clipboard contents, raw logs, credentials and private screenshots out of reports. See [Contributing](CONTRIBUTING.md).

## Draft recovery and storage errors

After a paste attempt or interrupted recording with usable text, the main window can offer **Copy draft**. Check the destination first to avoid duplicating text. One draft stays in memory for up to 60 seconds, even with History off. Copying, dismissal, cancellation, a new take or quitting clears it. Copying deliberately replaces the clipboard. A partial draft may omit speech.

If saving a History preference fails, saving pauses in the running app. Check the switch after restart before speaking. Startup retries marked file deletions and preserves recordings still referenced by History. An unresolved warning means audio may remain on disk.
