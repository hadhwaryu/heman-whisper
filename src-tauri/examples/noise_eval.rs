// Offline A/B check for synthetic test WAVs only.
use heman_whisper_lib::audio_toolkit::audio::{CaptureSink, CaptureVad, VadPolicy};
use heman_whisper_lib::audio_toolkit::vad::*;
use handy_recorder::{AudioChunk, Sink};
use std::sync::{mpsc, Arc};

// Match the app's default offline detector on both sides of the comparison.
fn capture(samples: &[f32], enabled: bool) -> anyhow::Result<Vec<f32>> {
    let detector = SileroVad::new(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/models/silero-vad-v6.2-F32.gguf"
        ),
        0.3,
    )?;
    let size = detector.frame_samples();
    let frames = |ms| frames_for_duration_ms(ms, size);
    let vad = SmoothedVad::new(
        Box::new(detector),
        frames(VAD_PREFILL_MS),
        frames(VAD_OFFLINE_HANGOVER_MS),
        frames(VAD_ONSET_MS),
    );
    let (tx, _rx) = mpsc::channel();
    let mut sink = CaptureSink::new(
        CaptureVad::new(
            Box::new(vad),
            frames(VAD_OFFLINE_HANGOVER_MS),
            frames(VAD_STREAMING_HANGOVER_MS),
        ),
        VadPolicy::Offline,
        Arc::new(|_| {}),
        Arc::new(|_| {}),
        tx,
    )
    .with_noise_reduction(enabled);
    for frame in samples.chunks(size) {
        let mut padded = vec![0.; size];
        padded[..frame.len()].copy_from_slice(frame);
        sink.process_chunk(AudioChunk {
            samples: &padded,
            sample_rate: 16000,
            channels: 1,
            valid_frames: frame.len(),
        });
    }
    let start = std::time::Instant::now();
    let result = sink.finish();
    if enabled {
        eprintln!("Filter {:?}", start.elapsed());
    }
    let mut kept = result.enhanced.unwrap_or(result.samples);
    if !kept.is_empty() && kept.len() < 16000 {
        kept.resize(20000, 0.);
    }
    Ok(kept)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    // The detector registers CPU-only backends. Keep it separate from Metal ASR.
    let model_path = args.next().expect("model");
    if model_path == "--capture" {
        use std::io::Write;
        let path = args.next().expect("fixture");
        let pcm = hound::WavReader::open(path)?
            .samples::<i16>()
            .map(|x| x.map(|v| v as f32 / 32768.))
            .collect::<Result<Vec<_>, _>>()?;
        let filtered = capture(&pcm, true)?;
        let pcm = capture(&pcm, false)?;
        let mut out = std::io::stdout().lock();
        out.write_all(&(pcm.len() as u64).to_le_bytes())?;
        for sample in pcm.into_iter().chain(filtered) {
            out.write_all(&sample.to_le_bytes())?;
        }
        return Ok(());
    }
    let model = transcribe_cpp::Model::load(&model_path)?;
    for line in std::fs::read_to_string(args.next().expect("manifest"))?.lines() {
        let path = line.split('\t').next().unwrap();
        let captured = std::process::Command::new(std::env::current_exe()?)
            .arg("--capture")
            .arg(path)
            .output()?;
        if !captured.status.success() {
            return Err(String::from_utf8_lossy(&captured.stderr)
                .into_owned()
                .into());
        }
        eprint!("{}", String::from_utf8_lossy(&captured.stderr));
        let n = u64::from_le_bytes(captured.stdout[..8].try_into()?) as usize;
        let pcm = captured.stdout[8..]
            .chunks_exact(4)
            .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
            .collect::<Vec<_>>();
        let decode = |input: &[f32]| -> Result<String, Box<dyn std::error::Error>> {
            if input.is_empty() {
                return Ok(String::new());
            }
            Ok(model
                .session()?
                .run(
                    input,
                    &transcribe_cpp::RunOptions {
                        family: Some(transcribe_cpp::RunExtension::Whisper(
                            transcribe_cpp::WhisperRunOptions {
                                seed: Some(42),
                                temperature_inc: Some(0.),
                                ..Default::default()
                            },
                        )),
                        ..Default::default()
                    },
                )?
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "))
        };
        let (raw, enhanced) = pcm.split_at(n);
        let baseline = decode(raw)?;
        println!("{path}\t{baseline}\t{}", decode(enhanced)?);
    }
    Ok(())
}
