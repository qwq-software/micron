//! Keep external converters on the editor's canonical defaults and validation rules.
use micron_document::document::{Document, Layer, validate};
use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::stdout().lock();
    match std::env::args().nth(1).as_deref() {
        Some("import") => {
            let mut bytes = Vec::new();
            io::stdin()
                .lock()
                .take(micron_fig::LIMIT as u64 + 1)
                .read_to_end(&mut bytes)?;
            serde_json::to_writer(out, &micron_fig::import(&bytes)?)?;
        }
        Some("defaults") => serde_json::to_writer(out, &(Document::blank(), Layer::new("", 0)))?,
        Some(mode @ ("unpack" | "export" | "convert")) => {
            let mut bytes = Vec::new();
            io::stdin()
                .lock()
                .take(micron_fig::LIMIT as u64 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() > micron_fig::LIMIT {
                return Err("Input too large".into());
            }
            match mode {
                "export" => out.write_all(&micron::encode_fig(&micron::read_project(
                    io::Cursor::new(bytes),
                )?)?)?,
                "convert" => {
                    out.write_all(&micron::encode_project(&micron_fig::import(&bytes)?)?)?
                }
                _ => serde_json::to_writer(out, &micron::read_project(io::Cursor::new(bytes))?)?,
            }
        }
        Some("pack") => {
            let doc: Document =
                serde_json::from_reader(io::stdin().lock().take(micron_fig::LIMIT as u64))?;
            validate(&doc)?;
            out.write_all(&micron::encode_project(&doc)?)?;
        }
        _ => return Err("Expected defaults, import, convert, export, pack or unpack".into()),
    }
    Ok(())
}
