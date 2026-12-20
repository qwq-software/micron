//! Per-import resource policy. Imports ignore process proxies and editor credentials. Address checks apply to the actual connector input,
//! including every redirect, not a separate preflight DNS lookup.
use super::vector::{Artwork, Vector};
use super::{Bitmap, INVALID, Images, LARGE, Node, Result};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use ureq::unversioned::{
    resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
    transport::{DefaultConnector, NextTimeout},
};
use url::Url;

const CSS_LIMIT: usize = 512 << 10;
const IMAGE_LIMIT: usize = 12 << 20;
#[derive(Debug)]
struct Public;
// A synthetic DNS address alone is not evidence of a tunnel. UDP connect
// selects the local route without sending a datagram. Require the same
// synthetic range on that interface, a named HTTPS origin and verified TLS.
fn tunnel(uri: &ureq::http::Uri, addr: std::net::SocketAddr) -> bool {
    let synthetic = |ip| matches!(ip,IpAddr::V4(v) if matches!(v.octets(),[198,18|19,..]));
    if !synthetic(addr.ip()) || addr.port()!=443 || uri.scheme_str()!=Some("https")
        || !uri.host().is_some_and(|h| matches!(url::Host::parse(h),Ok(url::Host::Domain(d)) if d.contains('.') && !d.ends_with('.') && !d.ends_with(".local") && !d.ends_with(".localhost"))) {return false}
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect(addr)?;
            socket.local_addr()
        })
        .is_ok_and(|local| synthetic(local.ip()) && local.ip() != addr.ip())
}
fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v) => {
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_documentation()
                && !matches!(
                    v.octets(),
                    [0 | 224..=255, ..]
                        | [100, 64..=127, ..]
                        | [192, 0, 0, _]
                        | [192, 88, 99, _]
                        | [198, 18 | 19, ..]
                )
        }
        IpAddr::V6(v) => {
            matches!(v.segments()[0], 0x2000..=0x3fff)
                && !matches!(
                    v.segments(),
                    [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] | [0x3fff, ..]
                )
        }
    }
}
impl Resolver for Public {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> std::result::Result<ResolvedSocketAddrs, ureq::Error> {
        let addrs = DefaultResolver::default().resolve(uri, config, timeout)?;
        if addrs
            .iter()
            .any(|addr| !public(addr.ip()) && !tunnel(uri, *addr))
        {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(addrs)
    }
}
fn remote(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url
            .host_str()
            .is_some_and(|h| h.contains('.') || h.starts_with('['))
}
fn join(base: Option<&Url>, raw: &str) -> Option<Url> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 8192 || raw.starts_with('#') || raw.contains('\\') {
        return None;
    }
    let mut url = if raw.starts_with("//") {
        Url::parse(&format!("https:{raw}")).ok()?
    } else {
        Url::options().base_url(base).parse(raw).ok()?
    };
    if url.scheme() == "file"
        && (!base.is_some_and(|b| b.scheme() == "file")
            || url.host().is_some()
            || Url::parse(raw).is_ok())
    {
        return None;
    }
    url.set_fragment(None);
    Some(url)
}
#[derive(Clone)]
struct File {
    location: Url,
    bytes: Arc<[u8]>,
}
pub(super) struct Resources {
    agent: ureq::Agent,
    until: Instant,
    root: Option<PathBuf>,
    base: Option<Url>,
    files: HashMap<Url, Option<File>>,
    artwork: HashMap<Url, Option<Artwork>>,
    included: HashSet<Url>,
    remaining: usize,
    pub(super) missed: usize,
    pub(super) images: Images,
}
impl Resources {
    pub(super) fn new(path: Option<&Path>, nodes: &[Node]) -> Self {
        let path = path.and_then(|p| p.canonicalize().ok());
        let root = path.as_deref().and_then(Path::parent).map(Path::to_owned);
        let local = path.and_then(|p| Url::from_file_path(p).ok());
        let base = nodes
            .iter()
            .find(|n| n.tag() == "base")
            .and_then(|n| n.attr("href"))
            .and_then(|s| join(local.as_ref(), &s))
            .or(local);
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(5)))
            .build();
        Self {
            agent: ureq::Agent::with_parts(config, DefaultConnector::default(), Public),
            until: Instant::now() + Duration::from_secs(25),
            root,
            base,
            remaining: 32 << 20,
            files: HashMap::new(),
            artwork: HashMap::new(),
            included: HashSet::new(),
            missed: 0,
            images: Images::default(),
        }
    }
    fn fetch(&self, mut url: Url, max: usize) -> Option<File> {
        if url.scheme() == "file" {
            let path = url.to_file_path().ok()?;
            if path.components().any(|c|matches!(c,std::path::Component::Normal(s) if s.to_string_lossy().contains(':'))){return None}
            let path = path.canonicalize().ok()?;
            if !path.starts_with(self.root.as_ref()?) || !path.is_file() {
                return None;
            }
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(
                ext.as_str(),
                "css" | "jpg" | "jpeg" | "png" | "webp" | "gif" | "svg"
            ) {
                return None;
            }
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .ok()?
                .take(max as u64 + 1)
                .read_to_end(&mut bytes)
                .ok()?;
            return (bytes.len() <= max).then(|| File {
                location: url,
                bytes: bytes.into(),
            });
        }
        for _ in 0..4 {
            if !remote(&url) {
                return None;
            }
            let timeout = self
                .until
                .checked_duration_since(Instant::now())?
                .min(Duration::from_secs(5));
            let mut response = self
                .agent
                .get(url.as_str())
                .config()
                .timeout_global(Some(timeout))
                .build()
                .call()
                .ok()?;
            if response.status().is_redirection() {
                let next = join(
                    Some(&url),
                    response.headers().get("location")?.to_str().ok()?,
                )?;
                if url.scheme() == "https" && next.scheme() != "https" {
                    return None;
                }
                url = next;
                continue;
            }
            if !response.status().is_success() {
                return None;
            }
            let bytes = response
                .body_mut()
                .with_config()
                .limit(max as u64)
                .read_to_vec()
                .ok()?;
            return Some(File {
                location: url,
                bytes: bytes.into(),
            });
        }
        None
    }
    fn get(&mut self, url: Url, max: usize) -> Option<File> {
        if let Some(file) = self.files.get(&url) {
            return file.clone().filter(|f| f.bytes.len() <= max);
        }
        if self.files.len() >= 96 || self.remaining == 0 {
            return None;
        }
        let result = self.fetch(url.clone(), max.min(self.remaining));
        if let Some(file) = &result {
            self.remaining -= file.bytes.len()
        }
        self.files.insert(url, result.clone());
        result
    }
    pub(super) fn sheet(&mut self, nodes: &[Node]) -> Result<Sheet> {
        let mut sheet = Sheet::default();
        let base = self.base.clone();
        for n in nodes {
            if n.attr("disabled").is_some() || n.attr("media").is_some_and(|s| s == "print") {
                continue;
            }
            match n.tag() {
                "style" => self.append(&mut sheet, &n.text(), base.as_ref(), 0)?,
                "link"
                    if n.attr("rel").is_some_and(|s| {
                        s.split_whitespace()
                            .any(|w| w.eq_ignore_ascii_case("stylesheet"))
                    }) =>
                {
                    if let Some(href) = n.attr("href") {
                        self.include(&mut sheet, &href, base.as_ref(), 0)?;
                    }
                }
                _ => {}
            }
        }
        Ok(sheet)
    }
    fn include(
        &mut self,
        sheet: &mut Sheet,
        href: &str,
        base: Option<&Url>,
        depth: usize,
    ) -> Result<()> {
        if depth > 5 {
            return Err(LARGE);
        }
        let Some(url) = join(base, href) else {
            self.missed += 1;
            return Ok(());
        };
        if self.included.len() >= 96 {
            self.missed += 1;
            return Ok(());
        }
        if !self.included.insert(url.clone()) {
            return Ok(());
        }
        if let Some(file) = self.get(url, CSS_LIMIT)
            && let Ok(css) = std::str::from_utf8(&file.bytes)
        {
            self.append(sheet, css, Some(&file.location), depth)?;
        } else {
            self.missed += 1
        }
        Ok(())
    }
    fn append(
        &mut self,
        sheet: &mut Sheet,
        css: &str,
        base: Option<&Url>,
        depth: usize,
    ) -> Result<()> {
        let mut css = css.trim_start_matches('\u{feff}').trim_start();
        loop {
            if let Some(comment) = css.strip_prefix("/*")
                && let Some((_, tail)) = comment.split_once("*/")
            {
                css = tail.trim_start();
                continue;
            }
            if !css.starts_with("@import") && !css.starts_with("@charset") {
                break;
            }
            let Some((head, tail)) = css.split_once(';') else {
                break;
            };
            css = tail.trim_start();
            if let Some(name) = head.strip_prefix("@import") {
                let name = name.trim();
                let href = css_url(name).or_else(|| {
                    name.strip_prefix(['\'', '"'])
                        .and_then(|s| s.split(['\'', '"']).next())
                });
                if let Some(href) = href {
                    self.include(sheet, href, base, depth + 1)?
                }
            }
        }
        if css.len() + sheet.text.len() > CSS_LIMIT {
            return Err(LARGE);
        }
        sheet.text.push_str(&super::css::normalize(css));
        sheet.text.push('\n');
        sheet.ends.push((sheet.text.len(), base.cloned()));
        Ok(())
    }
    pub(super) fn image(&mut self, raw: &str, base: Option<&Url>) -> Option<Bitmap> {
        let result = if raw.starts_with("data:image/") {
            self.images.load(raw.to_owned()).ok()
        } else {
            join(base.or(self.base.as_ref()), raw)
                .and_then(|u| self.get(u, IMAGE_LIMIT))
                .and_then(|f| self.images.decode(&f.bytes).ok())
        };
        if result.is_none() {
            self.missed += 1
        }
        result
    }
}
#[derive(Default)]
pub(super) struct Sheet {
    pub(super) text: String,
    ends: Vec<(usize, Option<Url>)>,
}
impl Sheet {
    pub(super) fn base(&self, value: &str) -> Option<&Url> {
        let offset = (value.as_ptr() as usize).checked_sub(self.text.as_ptr() as usize)?;
        self.ends
            .get(self.ends.partition_point(|(end, _)| *end <= offset))?
            .1
            .as_ref()
    }
}
pub(super) fn css_url(value: &str) -> Option<&str> {
    let raw = value.split_once("url(")?.1.trim_start();
    let value = match raw.chars().next()? {
        c @ ('\'' | '"') => raw[1..].split_once(c)?.0,
        _ => raw.split_once(')')?.0.trim(),
    };
    (!value.is_empty()).then_some(value)
}

impl Resources {
    pub(super) fn artwork(&mut self, raw: &str) -> Option<Artwork> {
        if raw.starts_with("data:image/") {
            return self.images.convert(&Images::data_bytes(raw).ok()?);
        }
        let url = join(self.base.as_ref(), raw)?;
        if let Some(art) = self.artwork.get(&url) {
            return art.clone();
        }
        let file = self.get(url.clone(), IMAGE_LIMIT)?;
        let art = self.images.convert(&file.bytes);
        self.artwork.insert(url, art.clone());
        art
    }
    pub(super) fn inline_svg(&mut self, node: &Node) -> Option<Artwork> {
        use html5ever::serialize::{SerializeOpts, TraversalScope, serialize};
        let mut bytes = Vec::new();
        serialize(
            &mut bytes,
            &markup5ever_rcdom::SerializableHandle::from(node.handle.clone()),
            SerializeOpts {
                traversal_scope: TraversalScope::IncludeNode,
                ..Default::default()
            },
        )
        .ok()?;
        self.images.convert(&bytes)
    }
}
impl Images {
    pub(super) fn convert(&mut self, bytes: &[u8]) -> Option<Artwork> {
        let prepared = super::css::motion::SvgMotion::prepare(bytes);
        let source = prepared.as_ref().map_or(bytes, |(_, v)| v.as_slice());
        if let Some(mut art) = svg_tree(source, self.fonts)
            .as_ref()
            .and_then(Vector::parse)
        {
            if let Some((motion, _)) = prepared {
                art.motion = motion;
            }
            return Some(Artwork::Vector(art));
        }
        self.decode(bytes).ok().map(Artwork::Raster)
    }
}
// Nested SVG image references must never bypass the importer's URL policy.
fn svg_tree(bytes: &[u8], fonts: Option<super::SvgFonts>) -> Option<resvg::usvg::Tree> {
    use resvg::usvg;
    if bytes.len() > 1 << 20 || !std::str::from_utf8(bytes).ok()?.contains("<svg") {
        return None;
    }
    let base = if bytes.windows(5).any(|s| s == b"<text") {
        fonts.map(|f| f(true)).unwrap_or_default()
    } else {
        usvg::Options::default()
    };
    let opt = usvg::Options {
        font_family: "Inter".into(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..base
    };
    let tree = usvg::Tree::from_data(bytes, &opt).ok()?;
    let size = tree.size().to_int_size();
    if size.width() > 4096 || size.height() > 4096 {
        return None;
    }
    Some(tree)
}
pub(super) fn decode(
    bytes: &[u8],
    fonts: Option<super::SvgFonts>,
    budget: micron_document::bitmaps::PixelBudget,
) -> Result<Bitmap> {
    use resvg::tiny_skia;
    if let Some(decoded) = budget.try_raster(bytes) {
        return decoded.map_err(|e| if e == LARGE { LARGE } else { INVALID });
    }
    let tree = svg_tree(bytes, fonts).ok_or(INVALID)?;
    let size = tree.size().to_int_size();
    budget.check(size.width(), size.height())?;
    let mut pix = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or(INVALID)?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pix.as_mut());
    let rgba = image::RgbaImage::from_raw(size.width(), size.height(), pix.take_demultiplied())
        .ok_or(INVALID)?;
    budget.png(rgba).map_err(|_| INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn webp_poster_round_trips_without_changing_alpha() {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let rgba = image::RgbaImage::from_pixel(2, 1, image::Rgba([12, 34, 56, 128]));
        rgba.write_to(&mut bytes, image::ImageFormat::WebP).unwrap();
        let bitmap = Images::default().decode(bytes.get_ref()).unwrap();
        assert!(bitmap.uri.starts_with("data:image/png;base64,"));
        assert_eq!(bitmap.pixels.as_ref(), rgba.as_raw().as_slice());
        let restored = Bitmap::try_from(bitmap.uri.to_string()).unwrap();
        assert_eq!(restored.pixels, bitmap.pixels);
    }

    #[test]
    fn public_destinations_only() {
        for addr in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.0.1",
            "169.254.169.254",
            "100.64.0.2",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "::ffff:192.168.0.1",
            "fc00::1",
        ] {
            assert!(!public(addr.parse().unwrap()), "{addr}")
        }
        assert!(!public("198.18.1.45".parse().unwrap()));
        for u in [
            "http://example.org/a",
            "https://198.18.1.45/a",
            "https://host.local/a",
        ] {
            assert!(!tunnel(
                &u.parse().unwrap(),
                "198.18.1.45:443".parse().unwrap()
            ))
        }
        assert!(public("1.1.1.1".parse().unwrap()));
        let base = Url::parse("https://example.org/main.css").unwrap();
        assert!(join(Some(&base), "file:///data.css").is_none());
        for raw in [
            "https://user:password@example.org",
            "http://example.org:81/a",
            "ftp://example.org/x",
        ] {
            assert!(!remote(&Url::parse(raw).unwrap()))
        }
    }
}
