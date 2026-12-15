//! Only the Live overlay may return a draft, once, for the active take.
mod state;
use super::*;
use state::Editor;
use std::sync::Mutex;
use tauri::{Emitter, WebviewWindow};
use tokio::sync::oneshot;

static EDITOR: Lazy<Mutex<Editor>> = Lazy::new(Default::default);
struct Request {
    id: u64,
    reply: oneshot::Sender<Option<String>>,
}
static REQUEST: Mutex<Option<Request>> = Mutex::new(None);

pub(super) fn open(enabled: bool) {
    let mut editor = EDITOR.lock().unwrap();
    editor.take();
    if enabled {
        editor.open(RECORDING_SESSION.load(Ordering::SeqCst));
    }
}

pub(crate) fn focused() -> bool {
    EDITOR.lock().unwrap().focused
}

pub(super) fn take() -> Option<u64> {
    EDITOR.lock().unwrap().take()
}

fn check(window: &WebviewWindow) -> Result<(), ()> {
    (cfg!(target_os = "macos") && window.label() == "recording_overlay")
        .then_some(())
        .ok_or(())
}

#[tauri::command]
pub(crate) fn begin_live_edit(window: WebviewWindow) -> Result<u64, ()> {
    check(&window)?;
    EDITOR.lock().unwrap().begin().ok_or(())
}

#[tauri::command]
pub(crate) fn end_live_focus(window: WebviewWindow) -> Result<(), ()> {
    check(&window)?;
    EDITOR.lock().unwrap().blur();
    Ok(())
}

#[tauri::command]
pub(crate) fn finish_live_edit(
    window: WebviewWindow,
    id: u64,
    text: Option<String>,
) -> Result<(), ()> {
    check(&window)?;
    respond(&mut REQUEST.lock().unwrap(), id, text)
}

fn respond(pending: &mut Option<Request>, id: u64, text: Option<String>) -> Result<(), ()> {
    if text
        .as_ref()
        .is_some_and(|s| s.len() > 1024 * 1024 || s.contains('\0'))
    {
        return Err(());
    }
    pending
        .take_if(|r| r.id == id)
        .ok_or(())?
        .reply
        .send(text)
        .map_err(|_| ())
}

#[derive(Clone, Serialize)]
struct Finish<'a> {
    id: u64,
    raw: &'a str,
}

async fn draft(app: &AppHandle, id: u64, raw: &str) -> Result<Option<String>, ()> {
    if RECORDING_SESSION.load(Ordering::SeqCst) != id {
        return Err(());
    }
    let window = app.get_webview_window("recording_overlay").ok_or(())?;
    let (reply, receive) = oneshot::channel();
    *REQUEST.lock().unwrap() = Some(Request { id, reply });
    let result = if window
        .emit_to("recording_overlay", "live-edit-finish", Finish { id, raw })
        .is_ok()
    {
        tokio::time::timeout(Duration::from_secs(2), receive)
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or(())
    } else {
        Err(())
    };
    REQUEST.lock().unwrap().take_if(|r| r.id == id);
    if RECORDING_SESSION.load(Ordering::SeqCst) != id {
        return Err(());
    }
    #[cfg(target_os = "macos")]
    {
        let handle = app.clone();
        let (done, wait) = oneshot::channel();
        app.run_on_main_thread(move || {
            if RECORDING_SESSION.load(Ordering::SeqCst) == id {
                crate::overlay::release_editor(&handle);
                let _ = done.send(());
            }
        })
        .map_err(|_| ())?;
        tokio::time::timeout(Duration::from_secs(1), wait)
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
    }
    result
}

pub(super) async fn output(
    app: &AppHandle,
    editor: Option<u64>,
    settings: &AppSettings,
    raw: &str,
    mode: Cleanup,
    language: Option<&str>,
) -> Result<ProcessedTranscription, ()> {
    if let Some(id) = editor {
        if let Some(text) = draft(app, id, raw).await? {
            return Ok(ProcessedTranscription {
                post_processed_text: Some(text.clone()),
                final_text: text,
                post_process_prompt: None,
                post_process_failed: false,
            });
        }
    }
    Ok(process_live_output(settings, raw, mode, language).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_matching_reply_can_consume_a_pending_edit() {
        let (reply, mut receive) = oneshot::channel();
        let mut pending = Some(Request { id: 12, reply });
        assert!(respond(&mut pending, 11, None).is_err());
        assert!(respond(&mut pending, 12, Some("a\0b".into())).is_err());
        assert!(respond(&mut pending, 12, Some(String::new())).is_ok());
        assert_eq!(receive.try_recv(), Ok(Some(String::new())));
        assert!(respond(&mut pending, 12, None).is_err());
    }
}
