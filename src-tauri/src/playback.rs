#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_main_can_resolve_entry_ids() {
        assert_eq!(entry("main", "/42"), Some(42));
        for path in ["/42", "/recordings/known.wav", "/%2Fknown.wav"] {
            assert_eq!(entry("recording_overlay", path), None);
        }
        assert_eq!(entry("main", "/recordings/known.wav"), None);
    }

    #[test]
    fn playback_is_bounded_and_seekable() {
        assert_eq!(bounds("bytes=0-1", 512), Some((0, 1)));
        assert_eq!(bounds("bytes=500-", 512), Some((500, 511)));
        assert_eq!(bounds("bytes=512-", 512), None);
        assert_eq!(bounds("bytes=0-", u64::MAX), Some((0, CHUNK - 1)));
    }
}

use crate::managers::history::HistoryManager;
use std::{
    io::{Read, Seek, SeekFrom},
    sync::Arc,
};
use tauri::{
    http::{Request, Response},
    AppHandle, Manager,
};

const CHUNK: u64 = 2 * 1024 * 1024;

pub fn entry(label: &str, path: &str) -> Option<i64> {
    if label != "main" {
        return None;
    }
    path.strip_prefix('/')?.parse().ok().filter(|id| *id > 0)
}

// WebKit probes with bytes=0-1, then requests successive ranges.
fn bounds(range: &str, len: u64) -> Option<(u64, u64)> {
    let last = len.checked_sub(1)?;
    let (left, right) = range.strip_prefix("bytes=")?.split_once('-')?;
    let start: u64 = if left.is_empty() {
        len.saturating_sub(right.parse().ok()?)
    } else {
        left.parse().ok()?
    };
    let end = if right.is_empty() || left.is_empty() {
        last
    } else {
        last.min(right.parse().ok()?)
    };
    (start <= end).then(|| (start, end.min(start.saturating_add(CHUNK - 1))))
}

pub fn serve(app: &AppHandle, id: Option<i64>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let file = id
        .and_then(|id| {
            app.try_state::<Arc<HistoryManager>>()?
                .playback_path(id)
                .ok()
        })
        .and_then(|path| {
            let mut opts = std::fs::OpenOptions::new();
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::custom_flags(&mut opts, libc::O_NOFOLLOW);
            opts.read(true).open(path).ok()
        });
    file.and_then(|file| stream(file, &request))
        .unwrap_or_else(|| Response::builder().status(404).body(vec![]).unwrap())
}

fn stream(mut file: std::fs::File, request: &Request<Vec<u8>>) -> Option<Response<Vec<u8>>> {
    let len = file.metadata().ok()?.len();
    let response = Response::builder()
        .header("Content-Type", "audio/wav")
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", "no-store");
    if request.method() == "HEAD" {
        return response.header("Content-Length", len).body(vec![]).ok();
    }
    if request.method() != "GET" {
        return None;
    }
    let range = request
        .headers()
        .get("range")
        .map(|h| h.to_str().unwrap_or(""));
    let Some((start, end)) = bounds(range.unwrap_or("bytes=0-"), len) else {
        return response
            .status(416)
            .header("Content-Range", format!("bytes */{len}"))
            .body(vec![])
            .ok();
    };
    let response = if range.is_some() || len > CHUNK {
        response
            .status(206)
            .header("Content-Range", format!("bytes {start}-{end}/{len}"))
    } else {
        response
    };
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut data = vec![0; (end - start + 1) as usize];
    file.read_exact(&mut data).ok()?;
    response
        .header("Content-Length", data.len())
        .body(data)
        .ok()
}

#[test]
fn main_can_fetch_audio_and_seek() {
    use std::io::Write;
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(b"RIFFtest").unwrap();
    let request = Request::get("/42")
        .header("Range", "bytes=4-")
        .body(vec![])
        .unwrap();
    let response = stream(file, &request).unwrap();
    assert_eq!(response.status(), 206);
    assert_eq!(response.body(), b"test");
}
