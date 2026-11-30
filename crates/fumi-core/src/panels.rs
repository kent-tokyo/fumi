//! Comic panel detection by recursive XY cuts along background gutters.
//!
//! Pages are split at full-width rows and then full-height columns of the
//! background colour (the colour of the page margins), recursively. The
//! panels come back in reading order: top to bottom, and within a row
//! right to left for right-to-left books. Diagonal or overlapping panels are
//! not separated; such a region stays one panel.

/// A panel as fractions of the page: x, y, width, height in 0..=1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy)]
struct Rect {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

struct Page<'a> {
    gray: &'a [u8],
    width: usize,
    bg: u8,
    tol: u8,
}

impl Page<'_> {
    fn is_bg(&self, x: usize, y: usize) -> bool {
        self.gray[y * self.width + x].abs_diff(self.bg) <= self.tol
    }

    /// Whether row `y` of `r` is (almost) all background.
    fn blank_row(&self, r: Rect, y: usize) -> bool {
        let ink = (r.x..r.x + r.w).filter(|&x| !self.is_bg(x, y)).count();
        ink <= r.w / 400
    }

    fn blank_col(&self, r: Rect, x: usize) -> bool {
        let ink = (r.y..r.y + r.h).filter(|&y| !self.is_bg(x, y)).count();
        ink <= r.h / 400
    }

    /// `r` without its blank margins, or `None` when it is all blank.
    fn trim(&self, mut r: Rect) -> Option<Rect> {
        while r.h > 0 && self.blank_row(r, r.y) {
            r.y += 1;
            r.h -= 1;
        }
        while r.h > 0 && self.blank_row(r, r.y + r.h - 1) {
            r.h -= 1;
        }
        while r.w > 0 && self.blank_col(r, r.x) {
            r.x += 1;
            r.w -= 1;
        }
        while r.w > 0 && self.blank_col(r, r.x + r.w - 1) {
            r.w -= 1;
        }
        (r.w > 0 && r.h > 0).then_some(r)
    }

    /// Splits a trimmed rect at blank bands of at least `gap` lines.
    fn cut(&self, r: Rect, vertical: bool, gap: usize) -> Vec<Rect> {
        let len = if vertical { r.w } else { r.h };
        let blank = |i: usize| {
            if vertical {
                self.blank_col(r, r.x + i)
            } else {
                self.blank_row(r, r.y + i)
            }
        };
        let mut pieces = Vec::new();
        let mut start = 0;
        let mut i = 0;
        while i < len {
            if blank(i) {
                let b = i;
                while i < len && blank(i) {
                    i += 1;
                }
                if i - b >= gap && b > start {
                    pieces.push((start, b));
                    start = i;
                }
            } else {
                i += 1;
            }
        }
        pieces.push((start, len));
        pieces
            .into_iter()
            .filter(|(a, b)| b > a)
            .map(|(a, b)| {
                if vertical {
                    Rect {
                        x: r.x + a,
                        w: b - a,
                        ..r
                    }
                } else {
                    Rect {
                        y: r.y + a,
                        h: b - a,
                        ..r
                    }
                }
            })
            .collect()
    }

    fn split(&self, r: Rect, rtl: bool, depth: u32, min: (usize, usize), out: &mut Vec<Rect>) {
        let Some(r) = self.trim(r) else { return };
        if depth < 8 {
            let gap = |n: usize| (n / 100).max(2);
            for vertical in [false, true] {
                let mut pieces = self.cut(
                    r,
                    vertical,
                    gap(if vertical { self.width } else { r.h.max(r.w) }),
                );
                if pieces.len() > 1 {
                    if vertical && rtl {
                        pieces.reverse();
                    }
                    for p in pieces {
                        self.split(p, rtl, depth + 1, min, out);
                    }
                    return;
                }
            }
        }
        // Specks (page numbers, stray marks) are not panels.
        if r.w >= min.0 && r.h >= min.1 {
            out.push(r);
        }
    }
}

/// Finds the panels of a page from its RGBA pixels (`width` × `height`,
/// 4 bytes per pixel; a downscaled copy of about 500 px is plenty). Returns
/// nothing when the page is one panel or no gutters are found.
pub fn detect(rgba: &[u8], width: usize, height: usize, rtl: bool) -> Vec<Panel> {
    if width < 8 || height < 8 || rgba.len() < width * height * 4 {
        return Vec::new();
    }
    let gray: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .take(width * height)
        .map(|p| ((u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8) as u8)
        .collect();
    // The background is the most common shade along the page edges.
    let mut hist = [0u32; 256];
    for x in 0..width {
        hist[usize::from(gray[x])] += 1;
        hist[usize::from(gray[(height - 1) * width + x])] += 1;
    }
    for y in 0..height {
        hist[usize::from(gray[y * width])] += 1;
        hist[usize::from(gray[y * width + width - 1])] += 1;
    }
    let bg = (0..256).max_by_key(|&i| hist[i]).unwrap_or(255) as u8;
    let page = Page {
        gray: &gray,
        width,
        bg,
        tol: 40,
    };
    let mut rects = Vec::new();
    let min = ((width / 12).max(4), (height / 16).max(4));
    page.split(
        Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        },
        rtl,
        0,
        min,
        &mut rects,
    );
    if rects.len() < 2 {
        return Vec::new();
    }
    let (fw, fh) = (width as f32, height as f32);
    rects
        .into_iter()
        .map(|r| Panel {
            x: r.x as f32 / fw,
            y: r.y as f32 / fh,
            w: r.w as f32 / fw,
            h: r.h as f32 / fh,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white page with black-bordered grey boxes.
    fn page(w: usize, h: usize, boxes: &[(usize, usize, usize, usize)]) -> Vec<u8> {
        let mut px = vec![255u8; w * h * 4];
        for &(bx, by, bw, bh) in boxes {
            for y in by..by + bh {
                for x in bx..bx + bw {
                    let edge = x == bx || y == by || x == bx + bw - 1 || y == by + bh - 1;
                    let v = if edge { 0 } else { 180 };
                    px[(y * w + x) * 4..(y * w + x) * 4 + 3].fill(v);
                }
            }
        }
        px
    }

    #[test]
    fn rows_then_columns_in_reading_order() {
        // A wide top panel, then two side by side, then one at the bottom.
        let px = page(
            200,
            300,
            &[
                (10, 10, 180, 80),
                (10, 100, 85, 90),
                (105, 100, 85, 90),
                (10, 200, 180, 90),
            ],
        );
        let ltr = detect(&px, 200, 300, false);
        assert_eq!(ltr.len(), 4);
        assert!((ltr[0].x - 0.05).abs() < 0.01 && (ltr[0].w - 0.9).abs() < 0.01);
        assert!(ltr[1].x < ltr[2].x);
        let rtl = detect(&px, 200, 300, true);
        assert!(rtl[1].x > rtl[2].x, "right panel first");
        assert!((rtl[3].y - 200.0 / 300.0).abs() < 0.01);
    }

    #[test]
    fn one_panel_or_blank_is_nothing() {
        assert!(detect(&page(100, 100, &[(5, 5, 90, 90)]), 100, 100, false).is_empty());
        assert!(detect(&page(100, 100, &[]), 100, 100, false).is_empty());
        assert!(detect(&[0; 16], 2, 2, false).is_empty());
    }

    #[test]
    fn dark_gutters_and_specks() {
        // Black page, white panels, and a page number too small to count.
        let (w, h) = (100, 200);
        let mut px = vec![0u8; w * h * 4];
        for (bx, by, bw, bh) in [(5, 5, 90, 90), (5, 105, 90, 80), (48, 192, 4, 4)] {
            for y in by..by + bh {
                for x in bx..bx + bw {
                    px[(y * w + x) * 4..(y * w + x) * 4 + 3].fill(250);
                }
            }
        }
        let p = detect(&px, w, h, false);
        assert_eq!(p.len(), 2, "{p:?}");
    }
}
