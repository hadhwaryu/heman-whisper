//! A completed segment has no ownership of the active microphone, overlay
//! or shortcut. Only the final stop may tear those resources down.
use super::*;

fn separated(mut text: String) -> String {
    if !text.is_empty() && !text.ends_with(char::is_whitespace) {
        text.push(' ');
    }
    text
}

#[test]
fn separates_segments_without_altering_empty_or_line_endings() {
    assert_eq!(separated("One.".into()) + "Two.", "One. Two.");
    assert_eq!(separated("One.\n".into()), "One.\n");
    assert_eq!(separated(String::new()), "");
}

pub(super) async fn process(
    app: AppHandle,
    generation: u64,
    mode: Cleanup,
    audio: (Vec<f32>, Option<Vec<f32>>),
    target: Option<FocusedField>,
) {
    let rm = app.state::<Arc<AudioRecordingManager>>();
    let cancelled = || rm.was_cancelled_since(generation);
    if cancelled() || audio.0.is_empty() {
        return;
    }
    let report =
        |code| notices::raise_without_overlay(&app, Notice::new(code, NoticeSource::Dictation));
    let tm = app.state::<Arc<TranscriptionManager>>();
    let hm = app.state::<Arc<HistoryManager>>();
    let settings = get_settings(&app);
    let route = DictationRoute {
        mode,
        retain_recording: settings.retains_recordings(),
    };
    let file = format!(
        "heman-whisper-{}-segment.wav",
        chrono::Utc::now().timestamp_micros()
    );
    let Some((result, saved)) = route
        .recognize(
            audio,
            cancelled,
            |samples| {
                let path = hm.recordings_dir().join(&file);
                let write = tauri::async_runtime::spawn_blocking(move || {
                    crate::audio_toolkit::save_wav_file(&path, &samples)?;
                    crate::audio_toolkit::verify_wav_file(&path, samples.len())
                });
                async move { matches!(write.await, Ok(Ok(()))) }
            },
            |samples| tm.transcribe_recording(samples),
        )
        .await
    else {
        return;
    };

    let smart = mode == Cleanup::Smart;
    let Ok(Transcription { text, language }) = result else {
        if saved {
            let _ = hm.save_entry(file, String::new(), smart, None, None, None);
        }
        report(NoticeCode::TranscriptionFailed);
        return;
    };
    let Some(output) = complete_unless_cancelled(
        process_live_output(
            &settings,
            &text,
            mode,
            language.as_ref().and_then(|l| l.language.as_deref()),
        ),
        cancelled,
    )
    .await
    else {
        return;
    };
    if cancelled() {
        return;
    }
    if saved
        && hm
            .save_entry(
                file,
                text,
                smart,
                output.post_processed_text,
                output.post_process_prompt,
                language,
            )
            .is_err()
    {
        error!("Unable to save switched dictation history");
    }
    if output.final_text.is_empty() {
        return;
    }
    if output.post_process_failed {
        report(NoticeCode::PostProcessFailed);
    }
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        if handle
            .state::<Arc<AudioRecordingManager>>()
            .was_cancelled_since(generation)
        {
            return Ok(());
        }
        // FocusedField::paste rechecks the original element before sending
        // the chord and waits for the application's paste receipt.
        verified_recording_target(target)?.paste(separated(output.final_text), &handle)
    })
    .await;
    if !cancelled() && !matches!(result, Ok(Ok(()))) {
        report(NoticeCode::PasteFailed);
    }
}
