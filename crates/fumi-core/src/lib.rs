//! Core types shared by every fumi crate.
//!
//! This crate has a single pure-Rust dependency (`miniz_oxide`, plus `quick-xml`
//! with the `xml-tree` feature and `encoding_rs` with `encoding`) and never touches the DOM or a GUI, so it
//! builds for native targets and `wasm32-unknown-unknown` alike.

#![forbid(unsafe_code)]

pub mod base64;
pub mod charset;
mod compat_ideographs;
pub mod epub;
mod fingerprint;
pub mod glyph;
pub mod gutenberg;
pub mod heading;
pub mod image;
pub mod json;
mod natural;
pub mod panel_data;
pub mod panels;
pub mod search;
mod spread;
pub mod xml;
pub mod zip;

pub use fingerprint::{fingerprint, fingerprint_hex};
pub use natural::{natural_cmp, sort_natural};
pub use spread::{Slot, Spread, pair_spreads};

/// The direction in which pages advance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PageProgression {
    /// Left-to-right (left-bound books). The default.
    #[default]
    Ltr,
    /// Right-to-left (right-bound books: vertical CJK text, manga, Arabic,
    /// Hebrew).
    Rtl,
}

impl PageProgression {
    /// Parses an EPUB `page-progression-direction` value.
    pub fn from_epub_attr(value: &str) -> Option<Self> {
        match value.trim() {
            "ltr" => Some(Self::Ltr),
            "rtl" => Some(Self::Rtl),
            _ => None,
        }
    }
}

/// How text lines are laid out on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WritingMode {
    /// Horizontal lines, top to bottom. The default.
    #[default]
    HorizontalTb,
    /// Vertical lines, right to left (CJK vertical writing, 縦書き).
    VerticalRl,
}

impl WritingMode {
    /// Returns the CSS `writing-mode` value.
    pub const fn as_css(self) -> &'static str {
        match self {
            Self::HorizontalTb => "horizontal-tb",
            Self::VerticalRl => "vertical-rl",
        }
    }
}

/// How pages are shown side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SpreadMode {
    /// One page at a time.
    Single,
    /// Two facing pages (見開き).
    Double,
    /// Two pages when the viewport is wide enough.
    #[default]
    Auto,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epub_direction() {
        assert_eq!(
            PageProgression::from_epub_attr("rtl"),
            Some(PageProgression::Rtl)
        );
        assert_eq!(
            PageProgression::from_epub_attr(" ltr "),
            Some(PageProgression::Ltr)
        );
        assert_eq!(PageProgression::from_epub_attr("default"), None);
    }

    #[test]
    fn css_writing_mode() {
        assert_eq!(WritingMode::VerticalRl.as_css(), "vertical-rl");
    }
}
