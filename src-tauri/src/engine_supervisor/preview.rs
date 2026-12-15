//! A second decoder for display only. Never participates in finalization.
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use transcribe_cpp::{
    Model, ParakeetBufferedStreamOptions, RunOptions, StreamExtension, StreamOptions, StreamText,
};

pub(super) struct Preview {
    frames: SyncSender<Vec<f32>>,
    updates: Receiver<StreamText>,
    showing: bool,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

// A new recording never waits for an old preview to tear down.
static BUSY: AtomicBool = AtomicBool::new(false);
struct Lease;
impl Drop for Lease {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

// The preview waits for one 160 ms chunk plus 80 ms of right context.
// Keep the primary decoder on its model defaults.
pub(super) const RIGHT_MS: i32 = 80;
const CHUNK_MS: i32 = 160;

impl Preview {
    pub(super) fn start(path: std::path::PathBuf, run: RunOptions, right_ms: i32) -> Option<Self> {
        if BUSY.swap(true, Ordering::AcqRel) {
            return None;
        }
        let lease = Lease;
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let (frames, rx) = sync_channel::<Vec<f32>>(16);
        let (tx, updates) = sync_channel(1);
        std::thread::Builder::new()
            .name("live-preview".into())
            .spawn(move || {
                let _lease = lease;
                // transcribe.cpp holds an exclusive stream lease per model handle.
                // Map the same local weights independently, off the primary thread.
                let Ok(model) = Model::load_with(&path, &Default::default()) else {
                    return;
                };
                let Ok(mut session) = model.session() else {
                    return;
                };
                let options = StreamOptions {
                    family: Some(StreamExtension::ParakeetBuffered(
                        ParakeetBufferedStreamOptions {
                            left_ms: Some(5600),
                            chunk_ms: Some(CHUNK_MS),
                            right_ms: Some(right_ms),
                        },
                    )),
                    ..Default::default()
                };
                let Ok(mut stream) = session.stream(&run, &options) else {
                    return;
                };
                while let Ok(frame) = rx.recv() {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(update) = stream.feed(&frame) else {
                        break;
                    };
                    if update.committed_changed || update.tentative_changed {
                        let text = stream.text();
                        if !text.full.trim().is_empty() && tx.try_send(text).is_err() {
                            break;
                        }
                    }
                }
            })
            .ok()?;
        Some(Self {
            frames,
            updates,
            showing: false,
            cancelled,
        })
    }
    // Failure or backlog retires this decoder for the rest of the recording.
    pub(super) fn feed(
        slot: &mut Option<Self>,
        frame: &[f32],
        primary: Option<StreamText>,
    ) -> Option<StreamText> {
        let Some(p) = slot else { return primary };
        if p.frames.try_send(frame.to_vec()).is_err() {
            *slot = None;
            return primary;
        }
        match p.updates.try_recv() {
            Ok(text) => {
                p.showing = true;
                Some(text)
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                *slot = None;
                primary
            }
            Err(_) if p.showing => None,
            Err(_) => primary,
        }
    }
}

#[test]
fn live_window_keeps_compute_cadence() {
    assert_eq!(CHUNK_MS, 160);
    assert_eq!(CHUNK_MS + RIGHT_MS, 240);
}

#[test]
fn disconnected_preview_returns_primary_text() {
    let (frames, _rx) = sync_channel(1);
    let (_, updates) = sync_channel(1);
    let mut slot = Some(Preview {
        frames,
        updates,
        showing: true,
        cancelled: Arc::default(),
    });
    let primary = StreamText {
        full: "order number 47".into(),
        ..Default::default()
    };
    assert_eq!(
        Preview::feed(&mut slot, &[0.0], Some(primary))
            .unwrap()
            .full,
        "order number 47"
    );
    assert!(slot.is_none());
}

#[test]
fn full_queue_restores_primary() {
    let (frames, _rx) = sync_channel(0);
    let (_, updates) = sync_channel(1);
    let mut slot = Some(Preview {
        frames,
        updates,
        showing: true,
        cancelled: Arc::default(),
    });
    assert!(Preview::feed(&mut slot, &[], Some(StreamText::default())).is_some());
    assert!(slot.is_none());
}

// Set PREVIEW_AUDIO to synthetic mono 16 kHz PCM16 WAV and PREVIEW_MODEL to the local Q8 model.
#[test]
#[ignore = "requires local model and synthetic speech"]
fn preview_replay() {
    use std::time::{Duration, Instant};
    let model = Model::load_with(
        std::path::Path::new(&std::env::var("PREVIEW_MODEL").unwrap()),
        &Default::default(),
    )
    .unwrap();
    let mut session = model.session().unwrap();
    let audio = hound::WavReader::open(std::env::var("PREVIEW_AUDIO").unwrap())
        .unwrap()
        .samples::<i16>()
        .map(|x| x.unwrap() as f32 / 32768.)
        .collect::<Vec<_>>();
    let mut reference = None;
    let windows = std::env::var("PREVIEW_WINDOWS")
        .unwrap_or_else(|_| format!("0,160,{RIGHT_MS},{RIGHT_MS},160,0"));
    let markers = std::env::var("PREVIEW_MARKERS")
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for right in windows.split(',').map(|v| v.parse::<i32>().unwrap()) {
        let mut seen = vec![None; markers.len()];
        let mut stream = session
            .stream(&Default::default(), &Default::default())
            .unwrap();
        let mut fast = (right > 0).then(|| {
            Preview::start(
                std::env::var("PREVIEW_MODEL").unwrap().into(),
                Default::default(),
                right,
            )
            .unwrap()
        });
        let start = Instant::now();
        let mut times = Vec::new();
        for (i, frame) in audio.chunks(512).enumerate() {
            std::thread::sleep(
                Duration::from_millis(i as u64 * 32).saturating_sub(start.elapsed()),
            );
            let update = stream.feed(frame).unwrap();
            let primary =
                (update.committed_changed || update.tentative_changed).then(|| stream.text());
            if let Some(t) = Preview::feed(&mut fast, frame, primary) {
                for (word, time) in markers.iter().zip(&mut seen) {
                    if t.full
                        .split(|c: char| !c.is_alphabetic())
                        .any(|w| w.eq_ignore_ascii_case(word))
                    {
                        time.get_or_insert(start.elapsed().as_millis());
                    }
                }
                times.push((
                    start.elapsed().as_millis(),
                    t.full.split_whitespace().count(),
                ));
            }
        }
        let stop = Instant::now();
        assert_eq!(fast.is_some(), right > 0);
        drop(fast);
        stream.finalize().unwrap();
        let text = stream.text().full;
        println!(
            "replay right={right} finalize={}ms words={} markers={seen:?} times={times:?}",
            stop.elapsed().as_millis(),
            text.split_whitespace().count()
        );
        assert!(!text.is_empty());
        assert_eq!(reference.get_or_insert(text.clone()), &text);
        std::thread::sleep(Duration::from_millis(100));
    }
}
