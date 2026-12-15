# Transcribing one English correction

Heman Whisper [bc98824](https://github.com/hadhwaryu/heman-whisper/commit/bc98824c1f615526287e67383831c7b81a6fa7ed), debug app, macOS 27.2.1, Apple M4 Max, 36 GiB. Each Q8_0 speech model ran once per backend in a separate process. The clip lasted 3.58 seconds.

| Model | Backend | Load (ms) | First (ms) | Warm median (ms) | Peak RSS (MiB) |
| --- | --- | ---: | ---: | ---: | ---: |
| Parakeet Unified English 0.6B | Metal | 69 | 73 | 46 | 202.9 |
| Parakeet Unified English 0.6B | CPU | 111 | 96 | 85 | 1,195.9 |
| Qwen3-ASR 1.7B | Metal | 448 | 620 | 154 | 394.4 |
| Qwen3-ASR 1.7B | CPU | 145 | 454 | 434 | 2,542.6 |
| Whisper Medium English | Metal | 194 | 313 | 271 | 329.6 |
| Whisper Medium English | CPU | 86 | 1,496 | 1,604 | 1,165.3 |

[Raw runs](runs.json) include full model IDs, transcripts and all 11 times. Parakeet kept the correction in one sentence. Qwen3-ASR split it into three. This clip cannot establish accuracy across speakers, languages or other Macs.

## Repeat the comparison

[Build the Mac app](../../README.md#build-the-macos-app) and download the models in Preferences. From the repository root, create a synthetic clip and check your device indices. Voice availability and timing can vary by macOS version.

```sh
app="src-tauri/target/debug/bundle/macos/Heman Whisper.app/Contents/MacOS/heman-whisper"
say -v Samantha -r 155 -o lunch.aiff 'Lunch on Tuesday, actually no, Wednesday at three.'
afconvert -f WAVE -d LEI16@16000 -c 1 lunch.aiff lunch.wav
"$app" --list-devices
"$app" --list-models --json
```

On the test Mac index 0 selected Metal (MTL0) and 1 selected CPU. Adjust the indices to match your device list. Repeat with each downloaded model ID from the raw runs.

```sh
model='handy-computer/parakeet-unified-en-0.6b-gguf/parakeet-unified-en-0.6b-Q8_0.gguf'
for device in 0 1; do
  /usr/bin/time -l "$app" --transcribe-file lunch.wav --model "$model" \
    --device-index "$device" --repeat 11 --json
done
```

Check `bound_backend`. Set aside the first value of `transcribe_ms` and average the middle two of the remaining ten sorted values. The timer excludes model loading, microphone capture, streaming previews, cleanup and insertion. File sizes use decimal MB. Divide the maximum resident set size in bytes from macOS time by 1,048,576 for MiB. This process peak includes loading and can omit GPU allocations. It cannot predict total memory requirements.
