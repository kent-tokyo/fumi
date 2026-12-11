//! EPUB 3 navigation documents and EPUB 2 NCX.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::xml::{attr, attr_qualified, local, push_ref};
use crate::{NavPoint, resolve};

/// Parses `<nav epub:type="toc">` of an EPUB 3 navigation document.
pub(crate) fn parse_nav(xhtml: &str, path: &str) -> Vec<NavPoint> {
    let mut r = Reader::from_str(xhtml);
    let mut nav_depth = 0usize; // >0 while inside the toc <nav>
    let mut stack: Vec<Vec<NavPoint>> = vec![Vec::new()];
    let mut current: Vec<NavPoint> = Vec::new(); // open <li> entries
    let mut in_label = false;

    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(e) => {
                let name = local(e.name().into_inner()).to_vec();
                if nav_depth == 0 {
                    if name == b"nav"
                        && attr_qualified(&e, "epub:type")
                            .or_else(|| attr(&e, "type"))
                            .is_some_and(|t| t.split_whitespace().any(|x| x == "toc"))
                    {
                        nav_depth = 1;
                    }
                    continue;
                }
                match name.as_slice() {
                    b"nav" => nav_depth += 1,
                    b"ol" => stack.push(Vec::new()),
                    b"li" => current.push(NavPoint::default()),
                    b"a" => {
                        if let Some(p) = current.last_mut() {
                            p.href = attr(&e, "href")
                                .map(|h| resolve(path, &h))
                                .unwrap_or_default();
                            in_label = true;
                        }
                    }
                    b"span" if current.last().is_some_and(|p| p.label.is_empty()) => {
                        in_label = true
                    }
                    _ => {}
                }
            }
            // An image link is labelled by its alternative text.
            Event::Empty(e) if in_label && local(e.name().into_inner()) == b"img" => {
                if let (Some(p), Some(alt)) = (current.last_mut(), attr(&e, "alt")) {
                    p.label.push_str(&alt);
                }
            }
            Event::Text(t) if in_label => {
                if let Some(p) = current.last_mut() {
                    p.label.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(g) if in_label => {
                if let Some(p) = current.last_mut() {
                    push_ref(&mut p.label, &g);
                }
            }
            Event::End(e) if nav_depth > 0 => match local(e.name().into_inner()) {
                b"a" | b"span" => in_label = false,
                b"ol" => {
                    let children = stack.pop().unwrap_or_default();
                    if let Some(p) = current.last_mut() {
                        p.children = children;
                    } else if let Some(top) = stack.last_mut() {
                        top.extend(children);
                    }
                    if stack.is_empty() {
                        stack.push(Vec::new());
                    }
                }
                b"li" => {
                    if let Some(mut p) = current.pop() {
                        p.label = p.label.split_whitespace().collect::<Vec<_>>().join(" ");
                        if let Some(top) = stack.last_mut() {
                            top.push(p);
                        }
                    }
                }
                b"nav" => {
                    nav_depth -= 1;
                    if nav_depth == 0 {
                        break;
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    stack.into_iter().next().unwrap_or_default()
}

/// Parses the `<navMap>` of an EPUB 2 NCX.
pub(crate) fn parse_ncx(ncx: &str, path: &str) -> Vec<NavPoint> {
    let mut r = Reader::from_str(ncx);
    let mut open: Vec<NavPoint> = Vec::new();
    let mut root: Vec<NavPoint> = Vec::new();
    let mut in_text = false;

    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => match local(e.name().into_inner()) {
                b"navPoint" if matches!(ev, Event::Start(_)) => open.push(NavPoint::default()),
                b"text" if !open.is_empty() => in_text = matches!(ev, Event::Start(_)),
                b"content" => {
                    if let (Some(p), Some(src)) = (open.last_mut(), attr(e, "src")) {
                        p.href = resolve(path, &src);
                    }
                }
                _ => {}
            },
            Event::Text(t) if in_text => {
                if let Some(p) = open.last_mut() {
                    p.label.push_str(t.xml10_content().trim());
                }
            }
            Event::GeneralRef(g) if in_text => {
                if let Some(p) = open.last_mut() {
                    push_ref(&mut p.label, &g);
                }
            }
            Event::End(e) => match local(e.name().into_inner()) {
                b"text" => in_text = false,
                b"navPoint" => {
                    if let Some(p) = open.pop() {
                        match open.last_mut() {
                            Some(parent) => parent.children.push(p),
                            None => root.push(p),
                        }
                    }
                }
                b"navMap" => break,
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    root
}
