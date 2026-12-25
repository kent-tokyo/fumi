//! `container.xml` and the package document.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::xml::{attr, local, push_ref};
use crate::{Error, ManifestItem, Metadata, Package, PageSpread, SpineItem, Spread, resolve};
use fumi_core::PageProgression;

/// Finds the first `<rootfile full-path>` in `META-INF/container.xml`.
pub(crate) fn rootfile(container: &str) -> Result<String, Error> {
    let mut r = Reader::from_str(container);
    loop {
        match r.read_event() {
            Ok(Event::Start(e) | Event::Empty(e))
                if local(e.name().into_inner()) == b"rootfile" =>
            {
                if let Some(p) = attr(&e, "full-path") {
                    return Ok(resolve("", &p));
                }
            }
            Ok(Event::Eof) => return Err(Error::Missing("rootfile in container.xml")),
            Err(e) => return Err(Error::Xml(e.to_string())),
            _ => {}
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Field {
    None,
    Title,
    Creator,
    Language,
    Identifier,
    Layout,
    Spread,
}

struct RawItemref {
    idref: String,
    /// EPUB CFI step of the `<itemref>` within `<spine>`.
    step: usize,
    linear: bool,
    properties: Vec<String>,
}

pub(crate) fn parse(opf: &str, opf_path: &str) -> Result<Package, Error> {
    let mut r = Reader::from_str(opf);
    let mut pkg = Package {
        opf_path: opf_path.to_owned(),
        ..Package::default()
    };
    let mut meta = Metadata::default();
    let mut unique_id = String::new();
    let mut identifiers: Vec<(Option<String>, String)> = Vec::new();
    let mut cover_id: Option<String> = None;
    let mut itemrefs = Vec::new();
    let mut field = Field::None;
    let mut field_id: Option<String> = None;
    let mut text = String::new();
    let mut in_metadata = false;
    // Element depth (the root is 1) and element children of the root, for
    // EPUB CFI steps.
    let mut depth = 0usize;
    let mut root_children = 0usize;
    let mut in_spine = false;

    loop {
        let ev = r.read_event().map_err(|e| Error::Xml(e.to_string()))?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                if depth == 1 {
                    root_children += 1;
                }
                if !empty {
                    depth += 1;
                }
                match local(e.name().into_inner()) {
                    b"package" => {
                        pkg.version = attr(e, "version").unwrap_or_default();
                        unique_id = attr(e, "unique-identifier").unwrap_or_default();
                    }
                    b"metadata" => in_metadata = !empty,
                    b"title" if in_metadata => field = Field::Title,
                    b"creator" if in_metadata => field = Field::Creator,
                    b"language" if in_metadata => field = Field::Language,
                    b"identifier" if in_metadata => {
                        field = Field::Identifier;
                        field_id = attr(e, "id");
                    }
                    b"meta" if in_metadata => {
                        let name = attr(e, "name");
                        let content = attr(e, "content");
                        match (name.as_deref(), content) {
                            (Some("cover"), Some(c)) => cover_id = Some(c),
                            (Some("primary-writing-mode"), Some(c)) => {
                                meta.primary_writing_mode = Some(c);
                            }
                            _ => {}
                        }
                        if !empty {
                            match attr(e, "property").as_deref() {
                                Some("rendition:layout") => field = Field::Layout,
                                Some("rendition:spread") => field = Field::Spread,
                                _ => {}
                            }
                        }
                    }
                    b"item" => {
                        let href = attr(e, "href").unwrap_or_default();
                        pkg.manifest.push(ManifestItem {
                            id: attr(e, "id").unwrap_or_default(),
                            path: resolve(opf_path, &href),
                            media_type: attr(e, "media-type").unwrap_or_default(),
                            properties: split(attr(e, "properties")),
                            media_overlay: attr(e, "media-overlay").filter(|v| !v.is_empty()),
                            fallback: attr(e, "fallback").filter(|v| !v.is_empty()),
                        });
                    }
                    b"spine" => {
                        pkg.spine_cfi_step = 2 * root_children;
                        in_spine = !empty;
                        pkg.page_progression = attr(e, "page-progression-direction")
                            .and_then(|v| PageProgression::from_epub_attr(&v));
                    }
                    b"itemref" if in_spine => itemrefs.push(RawItemref {
                        idref: attr(e, "idref").unwrap_or_default(),
                        step: 2 * (itemrefs.len() + 1),
                        linear: attr(e, "linear").as_deref() != Some("no"),
                        properties: split(attr(e, "properties")),
                    }),
                    _ => {}
                }
                if empty && !matches!(field, Field::Layout | Field::Spread) {
                    field = Field::None;
                }
                text.clear();
            }
            Event::Text(t) if field != Field::None => text.push_str(&t.xml10_content()),
            Event::CData(t) if field != Field::None => text.push_str(&t.xml10_content()),
            Event::GeneralRef(r) if field != Field::None => push_ref(&mut text, &r),
            Event::End(e) => {
                depth = depth.saturating_sub(1);
                let name = local(e.name().into_inner()).to_vec();
                if name == b"spine" {
                    in_spine = false;
                }
                let value = text.split_whitespace().collect::<Vec<_>>().join(" ");
                match field {
                    Field::Title if meta.title.is_empty() => meta.title = value,
                    Field::Creator => meta.creators.push(value),
                    Field::Language if meta.language.is_empty() => meta.language = value,
                    Field::Identifier => identifiers.push((field_id.take(), value)),
                    Field::Layout => pkg.fixed_layout = value == "pre-paginated",
                    Field::Spread => pkg.spread = Spread::from_property(&value),
                    _ => {}
                }
                field = Field::None;
                text.clear();
                if name == b"metadata" {
                    in_metadata = false;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    meta.identifier = identifiers
        .iter()
        .find(|(id, _)| id.as_deref() == Some(unique_id.as_str()))
        .or(identifiers.first())
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    pkg.metadata = meta;

    pkg.cover_image = pkg
        .manifest
        .iter()
        .position(|m| m.properties.iter().any(|p| p == "cover-image"))
        .or_else(|| cover_id.and_then(|id| pkg.manifest.iter().position(|m| m.id == id)));

    // Each entry searches the manifest, so bound the product of their sizes.
    itemrefs.truncate(((1 << 26) / pkg.manifest.len().max(1)).max(1024));
    for it in itemrefs {
        let Some(manifest) = spine_target(&pkg.manifest, &it.idref) else {
            continue;
        };
        let has = |p: &str| it.properties.iter().any(|x| x == p);
        let spread = if has("page-spread-left") || has("rendition:page-spread-left") {
            Some(PageSpread::Left)
        } else if has("page-spread-right") || has("rendition:page-spread-right") {
            Some(PageSpread::Right)
        } else if has("rendition:page-spread-center") {
            Some(PageSpread::Center)
        } else {
            None
        };
        // Of two layout properties, the first one counts.
        let fixed_layout = it
            .properties
            .iter()
            .find_map(|p| match p.as_str() {
                "rendition:layout-pre-paginated" => Some(true),
                "rendition:layout-reflowable" => Some(false),
                _ => None,
            })
            .unwrap_or(pkg.fixed_layout);
        pkg.spine.push(SpineItem {
            manifest,
            linear: it.linear,
            cfi_step: it.step,
            spread,
            fixed_layout,
        });
    }

    if pkg.spine.is_empty() {
        return Err(Error::Missing("spine"));
    }
    Ok(pkg)
}

/// Whether a spine item of this media type can be shown: content documents
/// and images.
fn showable(media_type: &str) -> bool {
    let t = media_type.trim().to_ascii_lowercase();
    matches!(
        t.as_str(),
        "application/xhtml+xml" | "image/svg+xml" | "text/html" | "text/x-oeb1-document"
    ) || (t.starts_with("image/") && t != "image/psd" && t != "image/vnd.adobe.photoshop")
}

/// The manifest item to show for spine entry `idref`. A foreign item (one
/// whose media type is not a content document) is replaced by the first
/// item of its `fallback` chain that can be shown. A foreign item with a
/// fallback chain that ends without one is left out of the reading order;
/// one without any fallback is kept as before (older books mislabel their
/// documents).
fn spine_target(manifest: &[ManifestItem], idref: &str) -> Option<usize> {
    let first = manifest.iter().position(|m| m.id == idref)?;
    if showable(&manifest[first].media_type) || manifest[first].fallback.is_none() {
        return Some(first);
    }
    let mut at = first;
    for _ in 0..manifest.len().min(crate::MAX_FALLBACKS) {
        let next = manifest[at].fallback.as_deref()?;
        at = manifest.iter().position(|m| m.id == next)?;
        if showable(&manifest[at].media_type) {
            return Some(at);
        }
    }
    None
}

fn split(v: Option<String>) -> Vec<String> {
    v.map(|s| s.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default()
}
