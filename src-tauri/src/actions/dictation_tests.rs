use super::{verified_recording_target, Cleanup, DictationRoute, Transcription};
use crate::audio_toolkit::{CaptureSink, CaptureVad, EarshotVad, VadPolicy};
use handy_recorder::{AudioChunk, Sink};
use std::cell::Cell;
use std::sync::{mpsc, Arc};

fn capture(input: &[f32], enabled: bool) -> (Vec<f32>, Option<Vec<f32>>) {
    let mut sink = CaptureSink::new(
        CaptureVad::new(Box::new(EarshotVad::new(0.5).unwrap()), 0, 0),
        VadPolicy::Disabled,
        Arc::new(|_| {}),
        Arc::new(move |_| assert!(!enabled, "enhanced takes must not stream")),
        mpsc::channel().0,
    )
    .with_noise_reduction(enabled);
    for samples in input.chunks_exact(256) {
        sink.process_chunk(AudioChunk {
            samples,
            sample_rate: 16_000,
            channels: 1,
            valid_frames: samples.len(),
        });
    }
    let take = sink.finish();
    (take.samples, take.enhanced)
}

#[test]
fn upgraded_take_recognizes_filtered_audio_and_saves_only_the_original() {
    let input = vec![0.15; 4096];
    let audio = capture(&input, true);
    let route = DictationRoute::new("transcribe", true, true);
    assert_eq!(route.mode, Cleanup::Smart);
    let mut saved = None;
    let (result, persisted) = tauri::async_runtime::block_on(route.recognize(
        audio,
        || false,
        |raw| {
            saved = Some(raw);
            std::future::ready(true)
        },
        |filtered| {
            assert_ne!(filtered, input);
            Ok(Transcription {
                text: "hello".into(),
                language: None,
            })
        },
    ))
    .unwrap();
    assert!(persisted);
    assert_eq!(saved.unwrap(), input);
    let text = result.unwrap().text;
    assert_eq!(
        verified_recording_target(Some(42))
            .map(|field| (field, text))
            .unwrap(),
        (42, "hello".into())
    );
    assert!(verified_recording_target(None::<u8>).is_err());
}

#[test]
fn disabled_and_fallback_takes_recognize_once_without_saving_when_history_is_off() {
    for enabled in [false, true] {
        let mut input = vec![0.2; 4096];
        if enabled {
            input[99] = 1.2;
        }
        let route = DictationRoute::new("transcribe", false, false);
        assert_eq!(route.mode, Cleanup::Light);
        let mut calls = 0;
        let (result, persisted) = tauri::async_runtime::block_on(route.recognize(
            capture(&input, enabled),
            || false,
            |_| -> std::future::Ready<bool> { panic!("history disabled") },
            |samples| {
                calls += 1;
                assert_eq!(samples, input);
                Ok(Transcription {
                    text: "ok".into(),
                    language: None,
                })
            },
        ))
        .unwrap();
        assert!(result.is_ok());
        assert!(!persisted);
        assert_eq!(calls, 1);
    }
}

#[test]
fn cancellation_before_or_during_recognition_never_reaches_output() {
    for before in [true, false] {
        let cancelled = Cell::new(before);
        let route = DictationRoute::new("transcribe_with_post_process", false, true);
        let output = tauri::async_runtime::block_on(route.recognize(
            capture(&[0.1; 4096], true),
            || cancelled.get(),
            |_| {
                assert!(!before);
                std::future::ready(true)
            },
            |_| {
                assert!(!before);
                cancelled.set(true);
                Ok(Transcription {
                    text: "discard".into(),
                    language: None,
                })
            },
        ));
        assert!(cancelled.get());
        assert!(output.is_none());
    }
}
