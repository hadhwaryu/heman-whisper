# Background noise reduction

Session af3e00017f1c489caf2e734032c8caf2 · revision 1 · hadhwaryu/heman-whisper main d9d9cd89d50d03a2f8e944de1b42b67a41efd9e8

Owner approved the spec and explicitly requested implementation, build and merge. Publish and correct only this feature after verification and independent review. Microphone processing requires strict human review and merge. No changes to permissions, retention, models or dependencies.

Build assignments (active through integration)

1. Settings worker owns src/, src-tauri/src/{settings.rs,shortcut/mod.rs,lib.rs} and settings tests. Persist noise_reduction as a default-off boolean and expose a Mac toggle. Test missing keys and round trips. No shared build outputs.
2. Lead owns actions.rs and audio_toolkit, temporary /tmp/hw-noise-* outputs and builds. Snapshot at start, use batch recognition for enhanced takes, preserve original history. Test bypass, fallback, signal attenuation and boundaries before integration.
3. Evaluation worker owns scripts/tests/noise* and /tmp/noise-eval-* fixtures. Compare fixed synthetic mixes offline via a lead-provided WAV recognizer. Require spec accuracy and false insertion checks. Report latency and any missed targets.

Lead reruns tests and frontend and Rust builds. No microphone or real user audio in automated checks. No worker Git, delivery or installation.

## Local implementation and verification

The settings and evaluation assignments are complete. The lead integrated the capture changes. The Mac Sound switch takes effect on the next recording. Enabled takes keep the ordinary speech detector running as a fallback. For takes up to one minute the app repeats detection after filtering, then recognizes speech once. Longer takes drop the extra buffer and use ordinary audio. This preserves speech that the original detector discarded in some noisy clips. History uses the corresponding original samples. The filter estimates persistent noise per frequency band, otherwise reducing quiet intervals relative to the foreground. A quieter intended speaker can be suppressed. Cancellation discards pending audio and interrupts filtering and the second detection pass outside the recorder lock.

On Apple Silicon with the installed Whisper Small model, the 50 synthetic development clips had 75 environmental word errors before filtering and 71 after. Traffic changed from 27 to 21, household from 21 to 17, fan from 27 to 33. Quieter competing voices contributed 54 background words before and 10 after. Missed foreground words in those mixes fell from 14 to 4. Clean, soft, silent and traffic-only checks had zero errors. Equal-level speech worsened from 44 to 46 word errors. Debug capture finalization took about 18–323 ms (median 41 ms) on these short clips, excluding recognition. These synthetic examples informed tuning and do not establish performance on real microphones.

To reproduce with an installed Whisper Small model, set MODEL to its absolute path and use an empty temporary directory for the generated fixtures.

```sh
fixtures=$(mktemp -d)
python3 -B scripts/tests/noise_eval.py generate "$fixtures"
cargo run --offline --locked --manifest-path src-tauri/Cargo.toml --example noise_eval -- "$MODEL" "$fixtures/manifest.tsv" > "$fixtures/results.tsv"
python3 -B scripts/tests/noise_eval.py score "$fixtures/manifest.tsv" "$fixtures/results.tsv"
```

The manual microphone and paste check in the spec remains for human validation. Do not rely on this filter to isolate people speaking at comparable volumes.
