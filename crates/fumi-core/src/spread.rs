//! Pairing pages into two-page spreads (見開き).

use crate::PageProgression;

/// Where a page wants to be placed in a spread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Slot {
    /// No preference: pair with a neighbour.
    #[default]
    Auto,
    /// On the left side (EPUB `page-spread-left`).
    Left,
    /// On the right side (EPUB `page-spread-right`).
    Right,
    /// Alone, centered: a page that is already a two-page spread (a
    /// landscape scan) or EPUB `page-spread-center`.
    Alone,
}

/// One or two pages shown together, as indices in reading order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Spread {
    /// The page read first: on the left in LTR books, on the right in RTL.
    pub first: usize,
    /// The facing page, if any.
    pub second: Option<usize>,
}

/// Groups pages into spreads.
///
/// Pages are paired in reading order. A page with an explicit side starts
/// or ends a pair accordingly (in an RTL book the first page of a pair is on
/// the right). With `cover_alone`, a first page without an explicit side is
/// shown alone, as covers usually are.
pub fn pair_spreads(
    slots: &[Slot],
    progression: PageProgression,
    cover_alone: bool,
) -> Vec<Spread> {
    let lead = match progression {
        PageProgression::Ltr => Slot::Left,
        PageProgression::Rtl => Slot::Right,
    };
    let mut out = Vec::with_capacity(slots.len() / 2 + 1);
    let mut pending: Option<usize> = None;
    let alone = |out: &mut Vec<Spread>, i| {
        out.push(Spread {
            first: i,
            second: None,
        })
    };

    for (i, &slot) in slots.iter().enumerate() {
        let slot = if i == 0 && cover_alone && slot == Slot::Auto {
            Slot::Alone
        } else {
            slot
        };
        match slot {
            Slot::Alone => {
                if let Some(p) = pending.take() {
                    alone(&mut out, p);
                }
                alone(&mut out, i);
            }
            s if s == lead => {
                if let Some(p) = pending.replace(i) {
                    alone(&mut out, p);
                }
            }
            Slot::Auto => match pending.take() {
                Some(p) => out.push(Spread {
                    first: p,
                    second: Some(i),
                }),
                None => pending = Some(i),
            },
            // The trailing side: complete the pending pair, or stand alone.
            _ => match pending.take() {
                Some(p) => out.push(Spread {
                    first: p,
                    second: Some(i),
                }),
                None => alone(&mut out, i),
            },
        }
    }
    if let Some(p) = pending {
        alone(&mut out, p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use PageProgression::*;
    use Slot::*;

    fn pairs(slots: &[Slot], p: PageProgression, cover: bool) -> Vec<(usize, Option<usize>)> {
        pair_spreads(slots, p, cover)
            .iter()
            .map(|s| (s.first, s.second))
            .collect()
    }

    #[test]
    fn auto_with_cover() {
        assert_eq!(
            pairs(&[Auto; 6], Rtl, true),
            [(0, None), (1, Some(2)), (3, Some(4)), (5, None)]
        );
        assert_eq!(pairs(&[Auto; 4], Ltr, false), [(0, Some(1)), (2, Some(3))]);
        assert!(pairs(&[], Ltr, true).is_empty());
    }

    #[test]
    fn wide_pages_stand_alone() {
        assert_eq!(
            pairs(&[Auto, Auto, Auto, Alone, Auto, Auto], Rtl, true),
            [(0, None), (1, Some(2)), (3, None), (4, Some(5))]
        );
        // A wide page breaks a pending pair.
        assert_eq!(
            pairs(&[Auto, Alone, Auto, Auto], Ltr, false),
            [(0, None), (1, None), (2, Some(3))]
        );
    }

    #[test]
    fn explicit_sides_rtl() {
        // Typical fixed-layout manga: cover on the left (trailing side in RTL),
        // then right/left pairs.
        assert_eq!(
            pairs(&[Left, Right, Left, Right, Left], Rtl, true),
            [(0, None), (1, Some(2)), (3, Some(4))]
        );
        // A right page after a right page starts a new spread.
        assert_eq!(
            pairs(&[Right, Right, Left], Rtl, true),
            [(0, None), (1, Some(2))]
        );
        assert_eq!(pairs(&[Alone, Left], Rtl, false), [(0, None), (1, None)]);
    }
}
