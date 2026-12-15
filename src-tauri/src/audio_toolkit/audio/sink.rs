use std::sync::{mpsc, Arc};

use handy_recorder::{AudioChunk, Sink};

use crate::audio_toolkit::{
    audio::AudioVisualiser,
    constants,
    vad::{VadFrame, VoiceActivityDetector},
};

/// How 16 kHz mono frames should be filtered for one recording session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VadPolicy {
    /// Bypass VAD and forward every frame.
    Disabled,
    /// Current offline-tuned VAD profile.
    Offline,
    /// VAD profile with a longer post-speech tail for streaming-capable models.
    Streaming,
}

/// A single VAD engine plus the two hangover-tail lengths its smoothing wrapper
/// should use. The offline and streaming policies are never active
/// concurrently, so one detector is reconfigured per recording rather than
/// kept as two resident engines.
pub struct CaptureVad {
    detector: Box<dyn VoiceActivityDetector>,
    offline_hangover_frames: usize,
    streaming_hangover_frames: usize,
}

impl CaptureVad {
    pub fn new(
        detector: Box<dyn VoiceActivityDetector>,
        offline_hangover_frames: usize,
        streaming_hangover_frames: usize,
    ) -> Self {
        assert!(
            detector.frame_samples() > 0,
            "VAD frame size must be non-zero"
        );
        Self {
            detector,
            offline_hangover_frames,
            streaming_hangover_frames,
        }
    }

    /// Samples per detector frame; the recorder delivers chunks of this size.
    pub fn frame_samples(&self) -> usize {
        self.detector.frame_samples()
    }

    /// Post-speech hangover tail (in detector frames) for the given policy.
    /// `Disabled` never reaches the detector, so it maps to the offline value.
    fn hangover_for(&self, policy: VadPolicy) -> usize {
        match policy {
            VadPolicy::Streaming => self.streaming_hangover_frames,
            VadPolicy::Offline | VadPolicy::Disabled => self.offline_hangover_frames,
        }
    }
}

/// Receives spectrum levels for the recording overlay.
pub type LevelCallback = Arc<dyn Fn(Vec<f32>) + Send + Sync + 'static>;
/// Receives each 16 kHz mono frame that passes the recording's VAD policy, in
/// order. Used to feed live streaming transcription as audio arrives.
pub type AudioFrameCallback = Arc<dyn Fn(&[f32]) + Send + Sync + 'static>;

/// What a finished recording hands back.
pub struct CapturedAudio {
    /// 16 kHz mono samples that passed the VAD policy.
    pub samples: Vec<f32>,
    /// Recognition-only samples aligned with the original history audio.
    pub enhanced: Option<Vec<f32>>,
    /// Every sample received (pre-VAD) was exactly zero, e.g. a muted mic.
    /// False when no audio arrived at all.
    pub input_silent: bool,
    /// The detector the recording borrowed, for the next one.
    pub vad: CaptureVad,
}

/// One recording's consumer of 16 kHz mono audio from the audio recorder. Runs on
/// the recorder's delivery thread, never the real-time audio thread, so it
/// can run VAD inline. Chunks are exactly one VAD frame long.
pub struct CaptureSink {
    vad: CaptureVad,
    policy: VadPolicy,
    visualizer: AudioVisualiser,
    on_levels: LevelCallback,
    on_audio: AudioFrameCallback,
    /// Signalled on the first chunk: the device is delivering audio. Silence
    /// counts; readiness is not speech.
    ready: Option<mpsc::Sender<()>>,
    samples: Vec<f32>,
    remaining: usize,
    interrupted: bool,
    warned: bool,
    on_budget: Option<Box<dyn Fn(bool) + Send + Sync>>,
    heard_sound: bool,
    noise_reduction: bool,
    unfiltered: Option<Vec<f32>>,
}

/// Spectrum window at 16 kHz: 32 ms, near the overlay's ~30 Hz refresh.
const VISUALIZER_WINDOW: usize = 512;
const VISUALIZER_BUCKETS: usize = 16;

// Bound additional raw capture to one minute of mono 16 kHz dictation.
// The ordinary detector runs alongside it so longer takes lose no speech.
const MAX_ENHANCED_SAMPLES: usize = 60 * 16000;

impl CaptureSink {
    /// A sink for one recording. Resets the detector and applies the policy's
    /// hangover tail, so no state carries over from the previous recording.
    pub fn new(
        mut vad: CaptureVad,
        policy: VadPolicy,
        on_levels: LevelCallback,
        on_audio: AudioFrameCallback,
        ready: mpsc::Sender<()>,
    ) -> Self {
        if policy != VadPolicy::Disabled {
            let hangover = vad.hangover_for(policy);
            vad.detector.set_hangover_frames(hangover);
            vad.detector.reset();
        }
        Self {
            vad,
            policy,
            visualizer: AudioVisualiser::new(
                constants::WHISPER_SAMPLE_RATE,
                VISUALIZER_WINDOW,
                VISUALIZER_BUCKETS,
                400.0,
                4000.0,
            ),
            on_levels,
            on_audio,
            ready: Some(ready),
            samples: Vec::new(),
            remaining: usize::MAX,
            interrupted: false,
            warned: false,
            on_budget: None,
            heard_sound: false,
            noise_reduction: false,
            unfiltered: None,
        }
    }

    /// On a cold device the user can switch modes before the first frame.
    /// Forward the original cue to the new segment without firing it early.
    pub(crate) fn inherit_pending_readiness(&mut self, prior: &mut Self) {
        if prior.ready.is_some() {
            std::mem::swap(&mut self.ready, &mut prior.ready);
        }
    }

    /// The detector, from a sink that never recorded (its start failed).
    pub fn into_vad(self) -> CaptureVad {
        self.vad
    }

    /// Hands back the recording and the detector. Logs what VAD still held
    /// back when the recording stopped.
    pub fn finish(self) -> CapturedAudio {
        self.finish_unless_cancelled(|| false)
    }

    pub fn finish_unless_cancelled(mut self, cancel: impl Fn() -> bool) -> CapturedAudio {
        let enhanced = if let Some(raw) = self.unfiltered.take() {
            self.samples = raw;
            let audio = self.enhanced_take(&cancel);
            if audio.is_none() {
                self.samples.clear();
            }
            audio
        } else {
            None
        };
        // Diagnostic for audio still withheld when capture stopped; it is not
        // conclusive in either direction.
        if self.policy != VadPolicy::Disabled {
            if let Some(report) = self.vad.detector.tail_report() {
                log::debug!(
                    "VAD at stop: withheld tail {} frames (~{}ms, {} voiced), in_speech={}, onset_counter={}, hangover_counter={}",
                    report.withheld_frames,
                    report.withheld_frames * self.vad.frame_samples() * 1000
                        / constants::WHISPER_SAMPLE_RATE as usize,
                    report.withheld_voiced_frames,
                    report.in_speech,
                    report.onset_counter,
                    report.hangover_counter
                );
            }
        }
        CapturedAudio {
            samples: self.samples,
            enhanced,
            // `ready` is spent on the first chunk, so `None` means audio came.
            input_silent: self.ready.is_none() && !self.heard_sound,
            vad: self.vad,
        }
    }

    pub(crate) fn with_budget(
        mut self,
        samples: usize,
        notify: impl Fn(bool) + Send + Sync + 'static,
    ) -> Self {
        self.remaining = samples;
        self.on_budget = Some(Box::new(notify));
        self
    }

    // The recorder reports frame loss only on physical stop. A segment
    // detached from a continuing stream cannot prove completeness.
    pub(crate) fn detach_unverified(mut self) -> Self {
        self.mark_interrupted();
        self
    }

    pub(crate) fn interrupted(&self) -> bool {
        self.interrupted
    }
    pub(crate) fn mark_interrupted(&mut self) {
        self.interrupted = true;
    }

    pub fn with_noise_reduction(mut self, enabled: bool) -> Self {
        self.noise_reduction = enabled;
        self.unfiltered = enabled.then(Vec::new);
        self
    }

    // Repeat VAD using the noise floor estimated across the take.
    // A smoothed speech frame ends at the current frame and may include
    // pre-roll. Apply the very same ranges to the unfiltered history copy.
    fn enhanced_take(&mut self, cancel: &dyn Fn() -> bool) -> Option<Vec<f32>> {
        let mut filtered =
            crate::audio_toolkit::noise_reduction::prepare_unless_cancelled(&self.samples, cancel)?;
        if self.policy == VadPolicy::Disabled {
            return Some(filtered);
        }
        self.vad.detector.reset();
        let size = self.vad.frame_samples();
        let mut kept = 0;
        let mut last_end = 0;
        for end in (size..=filtered.len()).step_by(size) {
            if cancel() {
                return None;
            }
            let frame = &filtered[end - size..end];
            if let VadFrame::Speech(speech) = self
                .vad
                .detector
                .push_frame(frame)
                .unwrap_or(VadFrame::Speech(frame))
            {
                let start = end.saturating_sub(speech.len()).max(last_end);
                self.samples.copy_within(start..end, kept);
                filtered.copy_within(start..end, kept);
                kept += end - start;
                last_end = end;
            }
        }
        self.samples.truncate(kept);
        filtered.truncate(kept);
        Some(filtered)
    }
}

impl Sink for CaptureSink {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        if self.remaining == 0 {
            return;
        }
        let fits = chunk.valid_frames <= self.remaining;
        self.remaining = self.remaining.saturating_sub(chunk.valid_frames);
        if let Some(notify) = &self.on_budget {
            if !self.warned && self.remaining <= 60 * 16000 {
                self.warned = true;
                notify(false);
            }
            if self.remaining == 0 {
                self.interrupted = true;
                notify(true);
            }
        }
        if !fits {
            return;
        }
        if let Some(ready) = self.ready.take() {
            let _ = ready.send(());
        }
        if !self.heard_sound && !chunk.is_digital_silence() {
            self.heard_sound = true;
        }

        // Mono by construction: the recorder mixes down or picks one channel.
        let real = &chunk.samples[..chunk.valid_frames];
        if let Some(levels) = self.visualizer.feed(real) {
            (self.on_levels)(levels);
        }

        if let Some(raw) = self.unfiltered.as_mut() {
            let frame = if self.policy == VadPolicy::Disabled {
                real
            } else {
                chunk.samples
            };
            if raw.len() + frame.len() <= MAX_ENHANCED_SAMPLES {
                raw.extend_from_slice(frame);
            } else {
                self.unfiltered = None;
            }
        }
        if self.policy == VadPolicy::Disabled {
            self.samples.extend_from_slice(real);
            if !self.noise_reduction {
                (self.on_audio)(real);
            }
            return;
        }

        // The detector needs whole frames, so the final chunk goes in with its
        // zero padding; at most one frame of silence reaches the recording.
        match self
            .vad
            .detector
            .push_frame(chunk.samples)
            .unwrap_or(VadFrame::Speech(chunk.samples))
        {
            VadFrame::Speech(frame) => {
                self.samples.extend_from_slice(frame);
                if !self.noise_reduction {
                    (self.on_audio)(frame);
                }
            }
            VadFrame::Noise => {}
        }
    }
}

#[cfg(test)]
mod tests;
