//! ZIP v3 is a local storage adapter. No ZIP member is extracted to the filesystem.
//! References cross pages by persistent ID and become dense indices only after validation.
use base64::{Engine, engine::general_purpose::STANDARD};
use micron_document::document::{self, Document, Layer, VERSION};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{self, Cursor, Read, Seek, Write},
    path::Path,
    sync::{Arc, LazyLock, Mutex, Weak},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};
mod cache;
pub mod history;
mod packed;
mod reader;
mod writer;
use cache::Cache;
use reader::{Reader, snapshot};
pub use reader::{card, read, read_with_history};
pub use writer::Encoder;
const MOVIE_MAX: u64 = document::Bitmap::VIDEO_LIMIT as u64 + 24 * MIB + 4;
pub const FONT_LIMIT: usize = 64 * 1024 * 1024;
pub const FACE_LIMIT: usize = 24 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
pub const MAX: u64 = document::MAX_PROJECT_BYTES as u64;
pub const INVALID_PROJECT: &str = "Invalid Micron ZIP project";
use INVALID_PROJECT as BAD;
const OLD: &str = "Unsupported Micron format version";
pub fn digest(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

pub fn hex_digest(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest(bytes) {
        use std::fmt::Write;
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
pub fn fresh() -> u64 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(0u64).max(1)
}
fn unique(ids: impl Iterator<Item = u64>) -> Vec<u64> {
    let mut used = HashSet::with_capacity(ids.size_hint().0);
    ids.map(|mut id| {
        while id == 0 || !used.insert(id) {
            id = fresh()
        }
        id
    })
    .collect()
}
// ID allocation is independent of names, page order, and compaction of deleted slots.
pub fn prepare(d: &mut Document) {
    if d.archive_id == 0 {
        d.archive_id = fresh()
    }
    let pages = unique(d.backgrounds.iter().map(|p| p.archive_id));
    for (p, id) in d.backgrounds.iter_mut().zip(pages) {
        p.archive_id = id;
    }
    let nodes = unique(d.layers.iter().map(|l| l.archive_id));
    for (l, id) in d.layers.iter_mut().zip(nodes) {
        if l.archive_id != id {
            l.archive_id = id;
        }
    }
}
fn parse_id(id: &str, prefix: &str) -> Result<u64, &'static str> {
    let hex = id.strip_prefix(prefix).ok_or(BAD)?;
    let n = u64::from_str_radix(hex, 16).map_err(|_| BAD)?;
    if n == 0 || hex != format!("{n:016x}") {
        return Err(BAD);
    }
    Ok(n)
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    format: String,
    version: u32,
    document_id: String,
    title: String,
    pages: Vec<PageRef>,
    thumbnail: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageRef {
    id: String,
    name: String,
    path: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    has_fig_source: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fonts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    collections: Vec<String>,
    #[serde(default = "document::statuses::defaults")]
    statuses: Vec<document::DevelopmentStatus>,
    page: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    nodes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    order: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    selection: Vec<String>,
    assets: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    background: document::Background,
    nodes: Vec<Node>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Node {
    id: String,
    parent: Option<String>,
    source: Option<String>,
    master_part: Option<String>,
    image_ref: Option<String>,
    component: Option<String>,
    properties: Option<Layer>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    target: Option<String>,
    interaction: Option<document::Interaction>,
}
type Writer = ZipWriter<Cursor<Vec<u8>>>;
#[cfg(test)]
mod tests;
