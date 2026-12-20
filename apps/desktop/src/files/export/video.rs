// Send raw samples directly to the encoder. Never use a shell or write frame files.
use std::{
    io::{Read, Seek, Write},
    process::{Child, Command, Stdio},
};
pub(crate) fn executable() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("HOME") {
        let bin = std::path::PathBuf::from(dir).join(".micron/tools/ffmpeg");
        if bin.is_file() {
            return bin;
        }
    }
    "ffmpeg".into()
}
pub(super) struct Encoder {
    process: Child,
    output: std::fs::File,
}
impl Encoder {
    pub fn new(ext: &str, w: u32, h: u32, fps: i32) -> Result<Self, String> {
        let output = tempfile::tempfile().map_err(|e| e.to_string())?;
        let mut cmd = Command::new(executable());
        cmd.args([
            "-nostdin",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{w}x{h}"),
            "-r",
            &fps.to_string(),
            "-i",
            "pipe:0",
            "-an",
            "-threads",
            "4",
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
            "-pix_fmt",
            "yuv420p",
        ]);
        match ext {
            "mp4" => cmd.args([
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-movflags",
                "frag_keyframe+empty_moov",
            ]),
            "webm" => cmd.args([
                "-c:v",
                "libvpx-vp9",
                "-deadline",
                "realtime",
                "-cpu-used",
                "5",
            ]),
            _ => return Err("Unknown format".into()),
        };
        let process = cmd
            .args(["-f", ext, "pipe:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::from(output.try_clone().map_err(|e| e.to_string())?))
            .spawn()
            .map_err(|_| "FFmpeg unavailable".to_string())?;
        Ok(Self { process, output })
    }
    pub fn push(&mut self, rgba: &[u8]) -> Result<(), String> {
        self.process
            .stdin
            .as_mut()
            .ok_or("No encoder input")?
            .write_all(rgba)
            .map_err(|e| e.to_string())
    }
    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        if !self.process.wait().map_err(|e| e.to_string())?.success() {
            return Err("Video encoding failed".into());
        }
        self.output.rewind().map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        Read::by_ref(&mut self.output)
            .take(268435457)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.is_empty() || data.len() > 268435456 {
            return Err("Invalid video length".into());
        }
        Ok(data)
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        if !matches!(self.process.try_wait(), Ok(Some(_))) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }
}
#[test]
#[ignore = "requires FFmpeg with libx264 and libvpx-vp9"]
fn motion_video_roundtrip() {
    use super::*;
    let mut l = Layer::new("Dot", 0);
    l.w = 31;
    l.h = 17;
    let mut k = motion::Key::from_layer(&l, 0);
    l.style.keys.push(k);
    k.ms = 1000;
    k.x = 10;
    l.style.keys.push(k);
    for ext in ["mp4", "webm"] {
        let data = encode_motion(
            &[l.clone()],
            None,
            None,
            1000,
            motion::Playback::Once,
            ext,
            24,
        )
        .unwrap();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(&data).unwrap();
        let decoded = Command::new(executable())
            .args(["-loglevel", "error", "-i"])
            .arg(file.path())
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
            .output()
            .unwrap();
        assert!(decoded.status.success());
        assert_eq!(decoded.stdout.len(), 42 * 18 * 4 * 24);
    }
}
