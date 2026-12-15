use super::{AudioFrameCallback, CaptureSink, CaptureVad, LevelCallback, VadPolicy};
use crate::audio_toolkit::vad::{VadFrame, VoiceActivityDetector};
use handy_recorder::{AudioChunk, Sink};
use std::sync::{mpsc, Arc, Mutex};

/// Keeps frames whose first sample is non-zero, and records how the sink
/// configured it.
#[derive(Default)]
struct ScriptedVad {
    frame_samples: usize,
    hangover: Arc<Mutex<Option<usize>>>,
    resets: Arc<Mutex<usize>>,
}

impl VoiceActivityDetector for ScriptedVad {
    fn push_frame<'a>(&'a mut self, frame: &'a [f32]) -> anyhow::Result<VadFrame<'a>> {
        Ok(if frame[0] != 0.0 {
            VadFrame::Speech(frame)
        } else {
            VadFrame::Noise
        })
    }

    fn frame_samples(&self) -> usize {
        self.frame_samples
    }

    fn set_hangover_frames(&mut self, frames: usize) {
        *self.hangover.lock().unwrap() = Some(frames);
    }

    fn reset(&mut self) {
        *self.resets.lock().unwrap() += 1;
    }
}

const FRAME: usize = 4;

struct Harness {
    sink: CaptureSink,
    ready: mpsc::Receiver<()>,
    fed: Arc<Mutex<Vec<f32>>>,
    hangover: Arc<Mutex<Option<usize>>>,
    resets: Arc<Mutex<usize>>,
}

fn harness(policy: VadPolicy) -> Harness {
    let vad = ScriptedVad {
        frame_samples: FRAME,
        ..Default::default()
    };
    let hangover = Arc::clone(&vad.hangover);
    let resets = Arc::clone(&vad.resets);
    let fed = Arc::new(Mutex::new(Vec::new()));
    let on_audio: AudioFrameCallback = {
        let fed = Arc::clone(&fed);
        Arc::new(move |frame: &[f32]| fed.lock().unwrap().extend_from_slice(frame))
    };
    let on_levels: LevelCallback = Arc::new(|_| {});
    let (ready_tx, ready) = mpsc::channel();
    let sink = CaptureSink::new(
        CaptureVad::new(Box::new(vad), 10, 20),
        policy,
        on_levels,
        on_audio,
        ready_tx,
    );
    Harness {
        sink,
        ready,
        fed,
        hangover,
        resets,
    }
}

fn chunk(samples: &[f32], valid_frames: usize) -> AudioChunk<'_> {
    AudioChunk {
        samples,
        sample_rate: 16_000,
        channels: 1,
        valid_frames,
    }
}

#[test]
fn readiness_fires_once_on_the_first_chunk() {
    let mut h = harness(VadPolicy::Disabled);
    assert!(h.ready.try_recv().is_err());

    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));

    assert!(h.ready.try_recv().is_ok());
    // The sender is gone after the first chunk, so a second signal can't come.
    assert_eq!(h.ready.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn readiness_waiter_wakes_when_a_recording_ends_without_audio() {
    let h = harness(VadPolicy::Offline);
    let _ = h.sink.finish();
    assert!(h.ready.recv().is_err());
}

#[test]
fn disabled_vad_keeps_every_real_sample_and_drops_padding() {
    let mut h = harness(VadPolicy::Disabled);
    h.sink.process_chunk(chunk(&[1.0, 0.0, 2.0, 0.0], FRAME));
    // Final chunk: one real frame, three of zero padding.
    h.sink.process_chunk(chunk(&[3.0, 0.0, 0.0, 0.0], 1));

    let expected = vec![1.0, 0.0, 2.0, 0.0, 3.0];
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(h.sink.finish().samples, expected);
    assert_eq!(
        *h.resets.lock().unwrap(),
        0,
        "a disabled policy leaves VAD alone"
    );
}

#[test]
fn a_recording_of_only_zeros_is_silent_input() {
    let mut h = harness(VadPolicy::Offline);
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    assert!(h.sink.finish().input_silent);
}

#[test]
fn a_recording_stopped_before_any_audio_is_not_silent_input() {
    // A quick tap that ends before the device delivers its first chunk says
    // nothing about the microphone.
    let h = harness(VadPolicy::Offline);
    assert!(!h.sink.finish().input_silent);
}

#[test]
fn sound_counts_even_when_vad_drops_it() {
    let mut h = harness(VadPolicy::Offline);
    // Noise to the detector (its first sample is zero), but not silence.
    h.sink.process_chunk(chunk(&[0.0, 0.01, 0.0, 0.0], FRAME));
    let captured = h.sink.finish();
    assert!(captured.samples.is_empty());
    assert!(!captured.input_silent);
}

#[test]
fn vad_keeps_speech_frames_only() {
    let mut h = harness(VadPolicy::Offline);
    h.sink.process_chunk(chunk(&[1.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[2.0; FRAME], FRAME));

    let expected = [[1.0; FRAME], [2.0; FRAME]].concat();
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(h.sink.finish().samples, expected);
}

#[test]
fn each_recording_resets_the_detector_with_its_policys_hangover() {
    let offline = harness(VadPolicy::Offline);
    assert_eq!(*offline.hangover.lock().unwrap(), Some(10));
    assert_eq!(*offline.resets.lock().unwrap(), 1);

    let streaming = harness(VadPolicy::Streaming);
    assert_eq!(*streaming.hangover.lock().unwrap(), Some(20));
    assert_eq!(*streaming.resets.lock().unwrap(), 1);
}

#[test]
fn finish_returns_the_detector_for_the_next_recording() {
    let h = harness(VadPolicy::Offline);
    let captured = h.sink.finish();
    assert_eq!(captured.vad.frame_samples(), FRAME);
    assert_eq!(captured.vad.hangover_for(VadPolicy::Streaming), 20);
}

#[test]
fn enhanced_take_defers_detection_and_keeps_original_history_samples() {
    let mut h = harness(VadPolicy::Offline);
    h.sink = h.sink.with_noise_reduction(true);
    let raw = [0.2, 0.1, 0.05, 0.1];
    for _ in 0..500 {
        h.sink.process_chunk(chunk(&raw, FRAME));
    }
    assert!(h.fed.lock().unwrap().is_empty());
    let result = h.sink.finish();
    assert_eq!(result.samples, raw.repeat(500));
    let enhanced = result.enhanced.unwrap();
    assert_eq!(enhanced.len(), result.samples.len());
    assert_ne!(enhanced, result.samples);
}

#[test]
fn short_take_fallback_keeps_only_detected_frames_with_history_aligned() {
    let mut h = harness(VadPolicy::Offline);
    h.sink = h.sink.with_noise_reduction(true);
    for value in [0., 0.2, 0., 0.4] {
        h.sink.process_chunk(chunk(&[value; FRAME], FRAME));
    }
    let result = h.sink.finish();
    assert_eq!(
        result.samples,
        [vec![0.2; FRAME], vec![0.4; FRAME]].concat()
    );
    assert_eq!(result.enhanced.as_ref(), Some(&result.samples));
}

#[test]
fn enhanced_take_without_vad_preserves_real_samples_only() {
    let mut h = harness(VadPolicy::Disabled);
    h.sink = h.sink.with_noise_reduction(true);
    h.sink.process_chunk(chunk(&[0., 0.2, 0., 0.], 2));
    let result = h.sink.finish();
    assert_eq!(result.samples, vec![0., 0.2]);
    assert_eq!(result.enhanced.as_ref(), Some(&result.samples));
}

#[test]
fn long_silent_take_releases_the_noise_buffer_and_preserves_ordinary_vad() {
    let mut h = harness(VadPolicy::Offline);
    h.sink = h.sink.with_noise_reduction(true);
    h.sink.process_chunk(chunk(&[0.2; FRAME], FRAME));
    for _ in 0..=super::MAX_ENHANCED_SAMPLES / FRAME {
        h.sink.process_chunk(chunk(&[0.; FRAME], FRAME));
    }
    h.sink.process_chunk(chunk(&[0.4; FRAME], FRAME));
    assert!(h.sink.unfiltered.is_none());
    let result = h.sink.finish();
    assert!(result.enhanced.is_none());
    assert_eq!(
        result.samples,
        [vec![0.2; FRAME], vec![0.4; FRAME]].concat()
    );
}

#[test]
fn cancelling_mid_filter_discards_both_buffers() {
    let mut h = harness(VadPolicy::Offline);
    h.sink = h.sink.with_noise_reduction(true);
    for _ in 0..4000 {
        h.sink.process_chunk(chunk(&[0.2; FRAME], FRAME));
    }
    let checks = std::cell::Cell::new(0);
    let result = h.sink.finish_unless_cancelled(|| {
        checks.set(checks.get() + 1);
        checks.get() > 2
    });
    assert!(result.samples.is_empty() && result.enhanced.is_none());
    assert!(checks.get() > 2);
}

#[test]
fn limit_flags_take_and_stops_feeding_at_boundary() {
    let mut h = harness(VadPolicy::Disabled);
    let events = Arc::new(Mutex::new(Vec::new()));
    let seen = events.clone();
    h.sink = h
        .sink
        .with_budget(8, move |end| seen.lock().unwrap().push(end));
    for _ in 0..4 {
        h.sink.process_chunk(chunk(&[0.5; 4], 4));
    }
    assert!(h.sink.interrupted());
    assert_eq!(h.fed.lock().unwrap().len(), 8);
    assert_eq!(*events.lock().unwrap(), [false, true]);
}

#[test]
fn detached_take_requires_review_without_recorder_completion() {
    let sink = harness(VadPolicy::Disabled).sink;
    assert!(!sink.interrupted());
    assert!(sink.detach_unverified().interrupted());
}
