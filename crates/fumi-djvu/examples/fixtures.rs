//! Writes `testdata/scan.djvu`: two pages with a text layer (Japanese and
//! English), an outline, a title and a link.

use djvu_rs::annotation::{Annotation, AreaRect, MapArea, Shape};
use djvu_rs::djvu_encode::PageEncoder;
use djvu_rs::djvu_mut::DjVuDocumentMut;
use djvu_rs::metadata::DjVuMetadata;
use djvu_rs::text::{Rect, TextLayer, TextZone, TextZoneKind};
use djvu_rs::{Bitmap, DjVuBookmark};

fn zone(
    kind: TextZoneKind,
    rect: (u32, u32, u32, u32),
    text: &str,
    children: Vec<TextZone>,
) -> TextZone {
    TextZone {
        kind,
        rect: Rect {
            x: rect.0,
            y: rect.1,
            width: rect.2,
            height: rect.3,
        },
        text: text.into(),
        children,
    }
}

fn page(lines: &[(&[&str], u32)]) -> Vec<u8> {
    let (w, h) = (600, 800);
    let mut bitmap = Bitmap::new(w, h);
    let mut zones = Vec::new();
    let mut all = String::new();
    for (words, y) in lines {
        let mut x = 60;
        let mut in_line = Vec::new();
        let start = all.len();
        for word in *words {
            let width = 30 * word.chars().count() as u32;
            // A black box stands in for the scanned word.
            for py in *y..*y + 30 {
                for px in x..x + width - 6 {
                    bitmap.set(px, py, true);
                }
            }
            in_line.push(zone(
                TextZoneKind::Word,
                (x, *y, width - 6, 30),
                word,
                Vec::new(),
            ));
            all.push_str(word);
            all.push(' ');
            x += width + 12;
        }
        let line = all[start..].to_owned();
        zones.push(zone(
            TextZoneKind::Line,
            (60, *y, x - 60, 30),
            &line,
            in_line,
        ));
    }
    let layer = TextLayer {
        text: all.clone(),
        zones: vec![zone(TextZoneKind::Page, (0, 0, w, h), &all, zones)],
    };
    PageEncoder::from_bitmap(&bitmap)
        .with_dpi(150)
        .with_text_layer(layer)
        .encode()
        .unwrap()
}

fn main() {
    let one = page(&[(&["銀河", "鉄道の", "夜"], 100), (&["Hello", "world"], 160)]);
    let two = page(&[(&["第二章"], 100), (&["goodbye"], 160)]);
    let merged = djvu_rs::djvm::merge(&[&one, &two]).unwrap();
    let mut doc = DjVuDocumentMut::from_bytes(&merged).unwrap();
    doc.set_bookmarks(&[
        DjVuBookmark {
            title: "第一章".into(),
            url: "#1".into(),
            children: Vec::new(),
        },
        DjVuBookmark {
            title: "第二章".into(),
            url: "#2".into(),
            children: Vec::new(),
        },
    ])
    .unwrap();
    doc.set_metadata(&DjVuMetadata {
        title: Some("銀河鉄道の夜".into()),
        author: Some("宮沢賢治".into()),
        ..DjVuMetadata::default()
    })
    .unwrap();
    // The link box: on page one, over the second line, to page two.
    let link = MapArea::new(Shape::Rect(AreaRect {
        x: 60,
        y: 800 - 190,
        width: 200,
        height: 30,
    }))
    .with_url("#2".into());
    doc.page_mut(0)
        .unwrap()
        .set_annotations(&Annotation::default(), &[link]);
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/scan.djvu"),
        doc.try_into_bytes().unwrap(),
    )
    .unwrap();
}
