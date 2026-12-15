//! Hold frames while macOS distinguishes a dictation key from a typing chord.
//! The recorder stays on the same stream across confirmed segment boundaries.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

// At most three seconds of provisional 16 kHz mono audio.
const LIMIT: usize = 3 * 16_000;
const MAX_MARKS: usize = 16;

// The native listener publishes timestamps only. It never waits for VAD,
// device startup, accessibility queries, or the coordinator to finish.
#[derive(Clone, Default)]
pub(super) struct Boundaries(Arc<Mutex<VecDeque<Instant>>>);

impl Boundaries {
    pub fn note(&self, at: Instant) {
        let mut marks = self.0.lock().unwrap();
        if marks.len() < MAX_MARKS {
            marks.push_back(at);
        }
    }
}

pub(super) trait FrameTarget {
    fn receive(&mut self, frame: &[f32], valid: usize);
    fn inherit_readiness(&mut self, _prior: &mut Self) {}
}

struct Pending {
    at: Instant,
    frames: Vec<(Vec<f32>, usize)>,
    samples: usize,
}

impl Pending {
    fn new(at: Instant) -> Self {
        Self {
            at,
            frames: Vec::new(),
            samples: 0,
        }
    }
}

pub(super) struct Segments<T> {
    queued: bool,
    current: Option<T>,
    received: bool,
    pending: VecDeque<Pending>,
    latest: Option<Instant>,
    boundaries: Option<Boundaries>,
}

impl<T: FrameTarget> Segments<T> {
    pub fn active(current: T) -> Self {
        Self {
            queued: false,
            current: Some(current),
            received: false,
            pending: VecDeque::new(),
            latest: None,
            boundaries: None,
        }
    }

    pub fn pending(at: Instant) -> Self {
        Self {
            queued: false,
            current: None,
            received: false,
            pending: VecDeque::from([Pending::new(at)]),
            latest: Some(at),
            boundaries: None,
        }
    }

    pub fn listen(mut self, boundaries: Boundaries, start: Instant) -> Self {
        self.latest = Some(start);
        self.boundaries = Some(boundaries);
        // Drain idle events immediately so only later presses can occupy slots.
        self.receive_marks();
        self
    }

    fn receive_marks(&mut self) {
        if let Some(boundaries) = &self.boundaries {
            let mut marks = boundaries.0.lock().unwrap();
            if marks.is_empty() {
                return;
            }
            let incoming = std::mem::take(&mut *marks);
            drop(marks);
            for at in incoming {
                self.mark(at);
            }
        }
    }

    pub fn mark(&mut self, at: Instant) {
        // The coordinator repeats the listener's timestamp. A delayed
        // command must never reset a boundary already seen by delivery.
        if self.latest.is_some_and(|latest| at <= latest) {
            return;
        }
        self.latest = Some(at);
        if self.pending.len() < MAX_MARKS {
            self.pending.push_back(Pending::new(at));
        }
    }

    // The listener may have published several edges before the coordinator
    // processes the new press. Leave this edge and every later frame pending.
    #[cfg(target_os = "macos")]
    pub fn detach_for_start(&mut self, at: Instant) -> Option<T> {
        self.receive_marks();
        self.mark(at);
        while self.pending.front().is_some_and(|p| p.at < at) {
            self.flush();
        }
        if !self.matches(at) {
            return None;
        }
        self.received = self
            .pending
            .iter()
            .any(|p| p.frames.iter().any(|(_, valid)| *valid > 0));
        self.current.take()
    }

    #[cfg(target_os = "macos")]
    pub fn stop_at_boundary(&mut self) -> Option<(Instant, T)> {
        self.receive_marks();
        let at = self.pending.front()?.at;
        self.detach_for_start(at).map(|prior| (at, prior))
    }

    pub fn has_received_audio(&self) -> bool {
        self.received
    }

    // Only a confirmed dictation can wait longer than the chord window.
    pub fn confirm_queue(&mut self, at: Instant) -> bool {
        self.queued = self.current.is_none() && self.matches(at);
        self.queued
    }

    pub fn push(&mut self, frame: &[f32], valid: usize) {
        self.received |= valid > 0;
        self.receive_marks();
        let buffered: usize = self.pending.iter().map(|p| p.samples).sum();
        if let Some(pending) = self.pending.back_mut() {
            // Leave one second for scheduling after the 60-second timeout.
            if buffered + frame.len() <= (if self.queued { 61 * 16000 } else { LIMIT }) {
                pending.frames.push((frame.to_vec(), valid));
                pending.samples += frame.len();
                return;
            }
            // Abandoned switch: stay in the original recording. An unconfirmed
            // start can never emit frames, even if the key-up is lost.
            if self.current.is_none() {
                return;
            }
            self.flush_all();
        }
        if let Some(current) = &mut self.current {
            current.receive(frame, valid);
        }
    }

    fn matches(&self, at: Instant) -> bool {
        self.pending.front().is_some_and(|p| p.at == at)
    }

    pub fn replace(&mut self, at: Instant, mut next: T) -> Result<Option<T>, T> {
        self.receive_marks();
        if !self.matches(at) {
            return Err(next);
        }
        if let Some(prior) = self.current.as_mut() {
            next.inherit_readiness(prior);
        }
        let queued = std::mem::take(&mut self.queued);
        let previous = self.current.replace(next);
        if queued {
            self.flush_all();
        } else {
            self.flush();
        }
        Ok(previous)
    }

    pub fn discard(&mut self, at: Instant) {
        if self.queued {
            return;
        }
        self.receive_marks();
        if self.matches(at) {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if let (Some(pending), Some(current)) = (self.pending.pop_front(), &mut self.current) {
            for (frame, valid) in pending.frames {
                current.receive(&frame, valid);
            }
        }
    }

    fn flush_all(&mut self) {
        while !self.pending.is_empty() {
            self.flush();
        }
    }

    // Once the stop timeout has claimed the old recording, later marks
    // received during recorder shutdown must never enter its destination.
    #[cfg(target_os = "macos")]
    pub fn finish_stopped(self) -> Option<T> {
        self.current
    }

    pub fn finish(mut self) -> Option<T> {
        self.flush_all();
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl FrameTarget for Vec<f32> {
        fn receive(&mut self, frame: &[f32], valid: usize) {
            self.extend_from_slice(&frame[..valid]);
        }
    }

    #[test]
    fn stop_timeout_respects_listener_before_coordinator() {
        let stop = Instant::now();
        let next = stop + std::time::Duration::from_millis(100);
        let marks = Boundaries::default();
        let mut frames = Segments::active(vec![1.]).listen(marks.clone(), stop);
        marks.note(next);
        frames.push(&[2.], 1);
        let (at, previous) = frames.stop_at_boundary().unwrap();
        assert_eq!(previous, [1.]);
        assert_eq!(at, next);
        frames.push(&[3.], 1);
        assert!(frames.confirm_queue(next));
        frames.replace(next, Vec::new()).unwrap();
        assert_eq!(frames.finish().unwrap(), [2., 3.]);
    }

    #[test]
    fn trailing_buffer_handoff_keeps_late_control_and_option_separate() {
        let stop = Instant::now();
        let control = stop + std::time::Duration::from_millis(120);
        let option = control + std::time::Duration::from_millis(80);
        let marks = Boundaries::default();
        let mut frames = Segments::active(vec![1.]).listen(marks.clone(), stop);
        frames.push(&[2.], 1);
        marks.note(control);
        frames.push(&[3.], 1);
        marks.note(option);
        frames.push(&[4.], 1);
        let previous = frames.detach_for_start(control).unwrap();
        assert_eq!(previous, [1., 2.]);
        assert!(frames.confirm_queue(control));
        assert!(frames.replace(control, Vec::new()).unwrap().is_none());

        assert_eq!(frames.finish().unwrap(), [3., 4.]);
    }

    #[test]
    fn trailing_buffer_rejected_chord_cannot_reach_prior_recording() {
        let at = Instant::now();
        let mut frames = Segments::active(vec![1.]);
        frames.mark(at);
        frames.push(&[2.], 1);
        assert_eq!(frames.detach_for_start(at).unwrap(), [1.]);
        assert!(frames.has_received_audio());
        assert!(frames.finish().is_none());
    }

    #[test]
    fn only_confirmed_gesture_receives_first_frame() {
        let at = Instant::now();
        let mut audio = Segments::pending(at);
        audio.push(&[1., 2.], 2);
        assert!(audio
            .replace(at + std::time::Duration::from_millis(1), Vec::new())
            .is_err());
        assert!(audio.current.is_none());
        audio.replace(at, Vec::new()).unwrap();
        audio.push(&[3., 0.], 1);
        assert_eq!(audio.finish().unwrap(), [1., 2., 3.]);
    }

    #[test]
    fn split_replays_each_frame_once_and_ignores_stale_discard() {
        let at = Instant::now();
        let next = at + std::time::Duration::from_millis(1);
        let mut audio = Segments::active(vec![1.]);
        audio.mark(at);
        audio.push(&[2.], 1);
        assert_eq!(audio.replace(at, Vec::new()).unwrap().unwrap(), [1.]);
        audio.mark(next);
        audio.push(&[3.], 1);
        audio.discard(at);
        assert_eq!(audio.replace(next, Vec::new()).unwrap().unwrap(), [2.]);
        assert_eq!(audio.finish().unwrap(), [3.]);
    }

    #[test]
    fn mode_taps_keep_every_frame_in_the_same_live_draft() {
        let mut audio = Segments::active(Vec::new());
        let at = Instant::now();
        audio.push(&[1.], 1);
        for i in 2..=8 {
            let press = at + std::time::Duration::from_millis(i * 100);
            audio.mark(press);
            audio.push(&[i as f32], 1);
            // Native key-up clears the provisional boundary after dispatch.
            audio.discard(press);
            assert_eq!(audio.current.as_ref().unwrap().len(), i as usize);
        }
        assert_eq!(audio.finish().unwrap(), [1., 2., 3., 4., 5., 6., 7., 8.]);
    }

    #[test]
    fn typing_chord_keeps_speech_in_existing_take_only() {
        let at = Instant::now();
        let mut audio = Segments::active(vec![1.]);
        audio.mark(at);
        audio.push(&[2.], 1);
        audio.discard(at);
        assert_eq!(audio.finish().unwrap(), [1., 2.]);
        let mut rejected = Segments::<Vec<f32>>::pending(at);
        rejected.push(&[1.], 1);
        assert!(rejected.finish().is_none());
    }

    #[test]
    fn bound_pending_audio_without_truncating_active_takes() {
        let at = Instant::now();
        let mut audio = Segments::active(Vec::new());
        audio.mark(at);
        audio.push(&vec![1.; LIMIT], LIMIT);
        audio.push(&[2.], 1);
        assert_eq!(audio.finish().unwrap().len(), LIMIT + 1);
        let mut pending = Segments::<Vec<f32>>::pending(at);
        pending.push(&vec![1.; LIMIT], LIMIT);
        pending.push(&[2.], 1);
        pending.replace(at, Vec::new()).unwrap();
        assert_eq!(pending.finish().unwrap().len(), LIMIT);
    }

    #[test]
    fn cold_switch_signals_original_waiter_on_first_real_frame() {
        struct Target(Option<std::sync::mpsc::Sender<()>>);
        impl FrameTarget for Target {
            fn receive(&mut self, _: &[f32], _: usize) {
                if let Some(waiter) = self.0.take() {
                    waiter.send(()).unwrap();
                }
            }
            fn inherit_readiness(&mut self, prior: &mut Self) {
                self.0 = prior.0.take();
            }
        }
        let (waiter, ready) = std::sync::mpsc::channel();
        let at = Instant::now();
        let mut audio = Segments::active(Target(Some(waiter)));
        audio.mark(at);
        assert!(!audio.has_received_audio());
        audio.push(&[1.], 1);
        assert!(audio.has_received_audio());
        assert!(ready.try_recv().is_err());
        assert!(audio.replace(at, Target(None)).is_ok());
        assert!(ready.try_recv().is_ok());
    }

    #[test]
    fn consecutive_switches_preserve_boundaries_while_coordinator_is_busy() {
        let start = Instant::now();
        let one = start + std::time::Duration::from_millis(20);
        let two = one + std::time::Duration::from_millis(100);
        let marks = Boundaries::default();
        let mut audio = Segments::pending(start).listen(marks.clone(), start);
        audio.push(&[1.], 1);
        // The native listener sees both switches while the coordinator
        // is still resolving the first press's destination.
        marks.note(one);
        audio.push(&[2.], 1);
        marks.note(two);
        audio.push(&[3.], 1);
        audio.replace(start, Vec::new()).unwrap();
        audio.mark(one);
        assert_eq!(audio.replace(one, Vec::new()).unwrap().unwrap(), [1.]);
        audio.discard(one);
        audio.mark(two);
        assert_eq!(audio.replace(two, Vec::new()).unwrap().unwrap(), [2.]);
        assert_eq!(audio.finish().unwrap(), [3.]);
    }

    #[test]
    fn rejected_chord_does_not_erase_following_switch() {
        let start = Instant::now();
        let one = start + std::time::Duration::from_millis(20);
        let two = one + std::time::Duration::from_millis(100);
        let marks = Boundaries::default();
        marks.note(start);
        let mut audio = Segments::active(vec![1.]).listen(marks.clone(), start);
        marks.note(one);
        audio.push(&[2.], 1);
        marks.note(two);
        audio.push(&[3.], 1);
        audio.discard(one);
        assert_eq!(audio.replace(two, Vec::new()).unwrap().unwrap(), [1., 2.]);
        assert_eq!(audio.finish().unwrap(), [3.]);
    }

    #[test]
    fn stale_idle_events_cannot_crowd_out_first_switch() {
        let start = Instant::now();
        let marks = Boundaries::default();
        for _ in 0..MAX_MARKS {
            marks.note(start);
        }
        let mut audio = Segments::active(vec![1.]).listen(marks.clone(), start);
        let switch = start + std::time::Duration::from_millis(20);
        marks.note(switch);
        audio.push(&[2.], 1);
        assert_eq!(audio.replace(switch, Vec::new()).unwrap().unwrap(), [1.]);
        assert_eq!(audio.finish().unwrap(), [2.]);
    }
}
