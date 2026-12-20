use super::*;

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn read(path: &Path) -> Result<Bitmap, &'static str> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(|_| "Cannot read media")?;
    let movie = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "mp4" | "mov" | "webm"));
    let limit = if movie {
        Bitmap::VIDEO_LIMIT
    } else {
        24 * 1024 * 1024
    };
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read media")?;
    if !movie {
        return Bitmap::load(&bytes);
    }
    if bytes.len() > limit {
        return Err("Video too large");
    }
    let (_, ext) = Bitmap::movie_type(&bytes).ok_or("Invalid video")?;
    // Only feed the decoder a private snapshot, never a mutable external path.
    let dir = tempfile::tempdir().map_err(|_| "Invalid video")?;
    let input = dir.path().join(format!("source.{ext}"));
    std::fs::write(&input, &bytes).map_err(|_| "Invalid video")?;
    let mut b = poster(&input, &dir.path().join("frame.png")).ok_or("Invalid video")?;
    b.attach_video(bytes)?;
    Ok(b)
}

#[cfg(not(target_arch = "wasm32"))]
fn poster(path: &Path, output: &Path) -> Option<Bitmap> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{CString, c_char};
        unsafe extern "C" {
            fn micron_video_poster(src: *const c_char, dest: *const c_char) -> bool;
        }
        let src = CString::new(path.to_str()?).ok()?;
        let dst = CString::new(output.to_str()?).ok()?;
        // Both C strings live until the synchronous bridge returns.
        if unsafe { micron_video_poster(src.as_ptr(), dst.as_ptr()) } {
            return Bitmap::load(&std::fs::read(output).ok()?).ok();
        }
    }
    let ok = std::process::Command::new(crate::export::video::executable())
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-f",
            if path.extension()? == "webm" {
                "matroska"
            } else {
                "mov"
            },
            "-i",
        ])
        .arg(path)
        .args(["-frames:v", "1", "-y"])
        .arg(output)
        .status()
        .ok()?
        .success();
    if !ok {
        return None;
    }
    Bitmap::load(&std::fs::read(output).ok()?).ok()
}

pub(crate) fn player(b: &Bitmap, settings: document::Playback) -> Option<ui::element::Video> {
    let movie = b.video.as_ref()?;
    #[cfg(not(target_arch = "wasm32"))]
    let player = {
        let (_, ext) = Bitmap::movie_type(movie)?;
        let file = tempfile::Builder::new()
            .suffix(&format!(".{ext}"))
            .tempfile()
            .ok()?;
        std::fs::write(file.path(), movie).ok()?;
        let url = url::Url::from_file_path(file.path()).ok()?.to_string();
        // Retain the file for the lifetime of the mounted player.
        ui::element::video(move || {
            let _keep = &file;
            url.clone()
        })
    };
    #[cfg(target_arch = "wasm32")]
    let player = {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let (mime, _) = Bitmap::movie_type(movie)?;
        ui::element::video(format!("data:{mime};base64,{}", STANDARD.encode(movie)))
    };
    Some(
        player
            .paused(!settings.autoplay)
            .muted(!settings.sound)
            .repeat(settings.looping)
            .controls(!settings.autoplay || !settings.looping),
    )
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn movie_decodes_display_frame() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.mp4");
    std::fs::write(&path, include_bytes!("../../../tests/fixtures/clip.mp4")).unwrap();
    let bitmap = read(&path).unwrap();
    assert_eq!((bitmap.w, bitmap.h), (64, 36));
    assert!(bitmap.video.is_some());
    assert!(bitmap.pixels.iter().any(|&v| v != 0));
}
