//! `container.xml` and the package document.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::xml::{attr, local, push_ref};
use crate::{Error, ManifestItem, Metadata, Package, PageSpread, SpineItem, resolve};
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
}

struct RawItemref {
    idref: String,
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

    loop {
        let ev = r.read_event().map_err(|e| Error::Xml(e.to_string()))?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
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
                        if attr(e, "property").as_deref() == Some("rendition:layout") && !empty {
                            field = Field::Layout;
                        }
                    }
                    b"item" => {
                        let href = attr(e, "href").unwrap_or_default();
                        pkg.manifest.push(ManifestItem {
                            id: attr(e, "id").unwrap_or_default(),
                            path: resolve(opf_path, &href),
                            media_type: attr(e, "media-type").unwrap_or_default(),
                            properties: split(attr(e, "properties")),
                        });
                    }
                    b"spine" => {
                        pkg.page_progression = attr(e, "page-progression-direction")
                            .and_then(|v| PageProgression::from_epub_attr(&v));
                    }
                    b"itemref" => itemrefs.push(RawItemref {
                        idref: attr(e, "idref").unwrap_or_default(),
                        linear: attr(e, "linear").as_deref() != Some("no"),
                        properties: split(attr(e, "properties")),
                    }),
                    _ => {}
                }
                if empty && field != Field::Layout {
                    field = Field::None;
                }
                text.clear();
            }
            Event::Text(t) if field != Field::None => text.push_str(&t.xml10_content()),
            Event::CData(t) if field != Field::None => text.push_str(&t.xml10_content()),
            Event::GeneralRef(r) if field != Field::None => push_ref(&mut text, &r),
            Event::End(e) => {
                let name = local(e.name().into_inner()).to_vec();
                let value = text.trim().to_owned();
                match field {
                    Field::Title if meta.title.is_empty() => meta.title = value,
                    Field::Creator => meta.creators.push(value),
                    Field::Language if meta.language.is_empty() => meta.language = value,
                    Field::Identifier => identifiers.push((field_id.take(), value)),
                    Field::Layout => pkg.fixed_layout = value == "pre-paginated",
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

    for it in itemrefs {
        let Some(manifest) = pkg.manifest.iter().position(|m| m.id == it.idref) else {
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
        let fixed_layout = if has("rendition:layout-pre-paginated") {
            true
        } else if has("rendition:layout-reflowable") {
            false
        } else {
            pkg.fixed_layout
        };
        pkg.spine.push(SpineItem {
            manifest,
            linear: it.linear,
            spread,
            fixed_layout,
        });
    }

    if pkg.spine.is_empty() {
        return Err(Error::Missing("spine"));
    }
    Ok(pkg)
}

fn split(v: Option<String>) -> Vec<String> {
    v.map(|s| s.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default()
}
