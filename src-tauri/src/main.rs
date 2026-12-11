#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use http_range::HttpRange;
use std::{
    borrow::Cow,
    fs::{self, OpenOptions},
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder,
    http::{Request, Response, StatusCode, header},
    ipc::{InvokeBody, Request as InvokeRequest},
    webview::NewWindowResponse,
};

const FEEDBACK: &str = "https://app.devin.ai/sessions/b69756d9fbb44613ad7db76967c9297a";

fn sample_video_range(request: Request<Vec<u8>>, response: &mut Response<Cow<'static, [u8]>>) {
    if request.uri().path() != "/samples/motion.mp4" {
        return;
    }
    response
        .headers_mut()
        .insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, "video/mp4".parse().unwrap());
    let Some(range) = request.headers().get(header::RANGE) else {
        return;
    };
    let total = response.body().len();
    let ranges = range
        .to_str()
        .ok()
        .and_then(|value| HttpRange::parse(value, total as u64).ok())
        .unwrap_or_default();
    let (status, content_range, bytes) = match ranges.as_slice() {
        [range] if range.length > 0 => {
            let start = range.start as usize;
            let end = start + range.length as usize;
            (
                StatusCode::PARTIAL_CONTENT,
                format!("bytes {start}-{}/{total}", end - 1),
                response.body()[start..end].to_vec(),
            )
        }
        _ => (
            StatusCode::RANGE_NOT_SATISFIABLE,
            format!("bytes */{total}"),
            Vec::new(),
        ),
    };
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(header::CONTENT_RANGE, content_range.parse().unwrap());
    response
        .headers_mut()
        .insert(header::CONTENT_LENGTH, bytes.len().into());
    *response.body_mut() = Cow::Owned(bytes);
}

#[tauri::command]
fn save_export(app: AppHandle, request: InvokeRequest<'_>) -> Result<(), String> {
    let extension = match request
        .headers()
        .get("x-collage-extension")
        .and_then(|v| v.to_str().ok())
    {
        Some(ext @ ("png" | "mp4" | "webm")) => ext,
        _ => return Err("Unsupported export format.".into()),
    };
    let bytes: Cow<'_, [u8]> = match request.body() {
        InvokeBody::Raw(bytes) => Cow::Borrowed(bytes),
        InvokeBody::Json(value) => Cow::Owned(
            value
                .as_array()
                .and_then(|array| {
                    array
                        .iter()
                        .map(|value| u8::try_from(value.as_u64()?).ok())
                        .collect::<Option<Vec<_>>>()
                })
                .ok_or("Invalid export data.")?,
        ),
    };
    let downloads = app
        .path()
        .download_dir()
        .or_else(|_| app.path().home_dir().map(|path| path.join("Downloads")))
        .map_err(|_| "Could not find the Downloads folder.")?;
    fs::create_dir_all(&downloads).map_err(|err| format!("Could not open Downloads: {err}"))?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = downloads.join(format!("collage-studio-{time}.{extension}"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|err| format!("Could not save the export: {err}"))?;
    if let Err(err) = file.write_all(&bytes) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(format!("Could not save the export: {err}"));
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![save_export])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Collage Studio")
                .inner_size(1280.0, 900.0)
                .on_navigation(|url| {
                    let local = (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
                        || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost"));
                    local && matches!(url.path(), "" | "/" | "/index.html")
                })
                .on_new_window(|url, _| {
                    if url.as_str() == FEEDBACK {
                        let _ = open::that_detached(FEEDBACK);
                    }
                    NewWindowResponse::Deny
                })
                .on_web_resource_request(sample_video_range)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Could not run Collage Studio");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_video_supports_byte_ranges() {
        for (range, status, content_range, body) in [
            ("bytes=1-2", 206, "bytes 1-2/4", &b"bc"[..]),
            ("bytes=2-", 206, "bytes 2-3/4", &b"cd"[..]),
            ("bytes=-2", 206, "bytes 2-3/4", &b"cd"[..]),
            ("bytes=4-", 416, "bytes */4", &b""[..]),
        ] {
            let request = Request::builder()
                .uri("tauri://localhost/samples/motion.mp4")
                .header(header::RANGE, range)
                .body(Vec::new())
                .unwrap();
            let mut response = Response::new(Cow::Borrowed(&b"abcd"[..]));
            sample_video_range(request, &mut response);
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()[header::CONTENT_RANGE], content_range);
            assert_eq!(response.body().as_ref(), body);
        }
    }
}
