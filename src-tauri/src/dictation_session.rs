#[test]
fn recovery_policy() {
    assert_eq!(dispatch(true, true), Decision::Interrupted);
    assert_eq!(dispatch(false, false), Decision::Blocked);
    assert_eq!(dispatch(false, true), Decision::SendOnce);
    let mut slot = Slot::default();
    let now = Instant::now();
    slot.begin(1);
    assert!(slot.offer(1, "first".into(), now));
    assert!(!slot.offer(1, "duplicate".into(), now));
    assert_eq!(slot.read(1, now + Duration::from_secs(60)), None);
    slot.begin(2);
    assert!(!slot.offer(1, "late".into(), now));
    assert!(slot.offer(2, "second".into(), now));
    assert_eq!(slot.read(2, now), Some("second"));
    slot.begin(3);
    assert_eq!(slot.read(2, now), None);
    slot.begin(0);
    assert!(!slot.offer(3, "cancelled".into(), now));
}

use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Decision {
    Interrupted,
    Blocked,
    SendOnce,
}
pub fn dispatch(interrupted: bool, target: bool) -> Decision {
    if interrupted {
        Decision::Interrupted
    } else if !target {
        Decision::Blocked
    } else {
        Decision::SendOnce
    }
}

#[derive(Default)]
struct Slot {
    session: u64,
    status: &'static str,
    draft: Option<(Instant, String)>,
}
impl Slot {
    fn begin(&mut self, session: u64) {
        self.session = session;
        self.draft = None;
        self.status = "";
    }
    fn offer(&mut self, session: u64, text: String, now: Instant) -> bool {
        if self.draft.is_some() || self.session != session || session == 0 {
            return false;
        }
        self.draft = Some((now + Duration::from_secs(60), text));
        true
    }
    fn snapshot(&self, now: Instant) -> Option<DraftSnapshot> {
        let (until, _) = self.draft.as_ref()?;
        let remaining = until.checked_duration_since(now)?.as_millis() as u32;
        if remaining == 0 {
            return None;
        }
        Some((
            self.session,
            self.status.to_owned(),
            self.preview(self.session, self.status, now)
                .map(str::to_owned),
            remaining,
        ))
    }
    fn preview(&self, session: u64, status: &str, now: Instant) -> Option<&str> {
        match status {
            "interrupted" | "unconfirmed" => self.read(session, now),
            _ => None,
        }
    }
    fn read(&self, session: u64, now: Instant) -> Option<&str> {
        self.draft
            .as_ref()
            .filter(|(until, _)| self.session == session && now < *until)
            .map(|(_, text)| text.as_str())
    }
}

use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;

static SLOT: LazyLock<Mutex<Slot>> = LazyLock::new(Default::default);
pub fn begin(app: &AppHandle, session: u64) {
    if let Ok(mut slot) = SLOT.lock() {
        slot.begin(session);
    }
    let _ = app.emit_to("main", "draft-state", ());
}
pub fn offer(app: &AppHandle, session: u64, text: String, status: &'static str) {
    let Ok(mut slot) = SLOT.lock() else { return };
    if !slot.offer(session, text, Instant::now()) {
        return;
    }
    slot.status = status;
    let preview = slot.preview(session, status, Instant::now());
    let present = preview.is_some();
    let _ = app.emit_to("main", "draft-state", ());
    drop(slot);
    if present {
        #[cfg(target_os = "macos")]
        let _ = app.show();
        crate::show_main_window(app);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        if let Ok(mut slot) = SLOT.lock() {
            if slot.session == session {
                slot.begin(0);
                let _ = app.emit_to("main", "draft-state", ());
            }
        }
    });
}

// Notifications carry no transcript. Only the main window can fetch the live slot.
type DraftSnapshot = (u64, String, Option<String>, u32);

#[tauri::command]
#[specta::specta]
pub fn current_draft(window: WebviewWindow) -> Option<DraftSnapshot> {
    if window.label() != "main" {
        return None;
    }
    SLOT.lock().ok()?.snapshot(Instant::now())
}

#[tauri::command]
#[specta::specta]
pub fn recover_draft(window: WebviewWindow, session: u64, copy: bool) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Unavailable".into());
    }
    let mut slot = SLOT.lock().map_err(|_| "Unavailable")?;
    let text = slot.read(session, Instant::now()).ok_or("Draft expired")?;
    if copy {
        window
            .clipboard()
            .write_text(text.to_owned())
            .map_err(|_| "Copy failed")?;
    }
    slot.begin(0);
    drop(slot);
    let _ = window.emit_to("main", "draft-state", ());
    Ok(())
}

#[test]
fn automatically_present_only_failed_current_drafts() {
    let mut slot = Slot::default();
    let now = Instant::now();
    slot.begin(3);
    assert!(slot.offer(3, "exact final".into(), now));
    assert_eq!(slot.preview(3, "unconfirmed", now), Some("exact final"));
    assert_eq!(slot.preview(3, "interrupted", now), Some("exact final"));
    assert_eq!(slot.preview(3, "dispatched", now), None);
    assert_eq!(slot.preview(2, "unconfirmed", now), None);
    assert_eq!(
        slot.preview(3, "unconfirmed", now + Duration::from_secs(60)),
        None
    );
    slot.begin(0);
    assert_eq!(slot.preview(3, "unconfirmed", now), None);
}

#[test]
fn snapshot_preserves_remaining_lifetime_and_invalidates_on_new_take() {
    let mut slot = Slot::default();
    let now = Instant::now();
    slot.begin(1);
    assert!(slot.offer(1, "exact".into(), now));
    slot.status = "unconfirmed";
    assert_eq!(
        slot.snapshot(now + Duration::from_secs(59)),
        Some((1, "unconfirmed".into(), Some("exact".into()), 1000))
    );
    assert!(slot.snapshot(now + Duration::from_secs(60)).is_none());
    slot.status = "dispatched";
    assert!(slot.snapshot(now).unwrap().2.is_none());
    slot.begin(2);
    assert!(slot.snapshot(now).is_none());
    assert!(slot.offer(2, "new".into(), now));
    slot.begin(0);
    assert!(slot.snapshot(now).is_none());
}
