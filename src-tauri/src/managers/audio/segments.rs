//! Hold frames while macOS distinguishes a dictation key from a typing chord.
//! The recorder stays on the same stream across confirmed segment boundaries.
use std::time::Instant;

// At most three seconds of provisional 16 kHz mono audio.
const LIMIT: usize = 3 * 16_000;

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
    current: Option<T>,
    received: bool,
    pending: Option<Pending>,
}

impl<T: FrameTarget> Segments<T> {
    pub fn active(current: T) -> Self {
        Self {
            current: Some(current),
            received: false,
            pending: None,
        }
    }

    pub fn pending(at: Instant) -> Self {
        Self {
            current: None,
            received: false,
            pending: Some(Pending::new(at)),
        }
    }

    pub fn mark(&mut self, at: Instant) {
        self.flush();
        self.pending = Some(Pending::new(at));
    }

    pub fn has_received_audio(&self) -> bool {
        self.received
    }

    pub fn push(&mut self, frame: &[f32], valid: usize) {
        self.received |= valid > 0;
        if let Some(pending) = &mut self.pending {
            if pending.samples + frame.len() <= LIMIT {
                pending.frames.push((frame.to_vec(), valid));
                pending.samples += frame.len();
                return;
            }
            // Abandoned switch: stay in the original recording. An unconfirmed
            // start can never emit frames, even if the key-up is lost.
            if self.current.is_none() {
                return;
            }
            self.flush();
        }
        if let Some(current) = &mut self.current {
            current.receive(frame, valid);
        }
    }

    fn matches(&self, at: Instant) -> bool {
        self.pending.as_ref().is_some_and(|p| p.at == at)
    }

    pub fn replace(&mut self, at: Instant, mut next: T) -> Result<Option<T>, T> {
        if !self.matches(at) {
            return Err(next);
        }
        if let Some(prior) = self.current.as_mut() {
            next.inherit_readiness(prior);
        }
        let previous = self.current.replace(next);
        self.flush();
        Ok(previous)
    }

    pub fn discard(&mut self, at: Instant) {
        if self.matches(at) {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if let (Some(pending), Some(current)) = (self.pending.take(), &mut self.current) {
            for (frame, valid) in pending.frames {
                current.receive(&frame, valid);
            }
        }
    }

    pub fn finish(mut self) -> Option<T> {
        self.flush();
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
}
