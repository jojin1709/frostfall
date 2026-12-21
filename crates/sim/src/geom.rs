//! Integer rectangles and 1D interval math used for occlusion clipping.
//!
//! All segment math is done on half-open `[start, end)` x-intervals. The
//! functions take caller-owned buffers so the per-frame path never allocates.

/// Integer screen-space rectangle (physical pixels, y grows downwards).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl RectI {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn left(&self) -> i32 {
        self.x
    }

    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width as i32)
    }

    pub fn top(&self) -> i32 {
        self.y
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height as i32)
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Horizontal overlap with another rect, as a half-open interval.
    pub fn horizontal_overlap(&self, other: &RectI) -> Option<(i32, i32)> {
        let start = self.left().max(other.left());
        let end = self.right().min(other.right());
        (start < end).then_some((start, end))
    }

    /// Whether `other` covers the horizontal top edge line of `self`
    /// (the edge is at y = self.top()).
    pub fn covers_top_edge(&self, other: &RectI) -> bool {
        other.top() <= self.top() && self.top() < other.bottom()
    }
}

/// Subtract `cuts` from `base`, writing the sorted disjoint remainder into
/// `out` (which is cleared first). Segments are half-open `[start, end)`.
pub fn subtract_intervals(base: (i32, i32), cuts: &[(i32, i32)], out: &mut Vec<(i32, i32)>) {
    out.clear();
    if base.0 >= base.1 {
        return;
    }
    out.push(base);
    for &cut in cuts {
        if cut.0 >= cut.1 {
            continue;
        }
        let mut i = 0;
        while i < out.len() {
            let (a, b) = out[i];
            if cut.1 <= a || cut.0 >= b {
                i += 1;
                continue;
            }
            out.swap_remove(i);
            if cut.0 > a {
                out.push((a, cut.0));
            }
            if cut.1 < b {
                out.push((cut.1, b));
            }
        }
    }
    out.sort_unstable();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(base: (i32, i32), cuts: &[(i32, i32)]) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        subtract_intervals(base, cuts, &mut out);
        out
    }

    #[test]
    fn no_cuts_keeps_base() {
        assert_eq!(sub((0, 100), &[]), vec![(0, 100)]);
    }

    #[test]
    fn single_overlapping_cut_splits() {
        assert_eq!(sub((0, 100), &[(30, 60)]), vec![(0, 30), (60, 100)]);
    }

    #[test]
    fn cut_covering_start_or_end() {
        assert_eq!(sub((0, 100), &[(-10, 40)]), vec![(40, 100)]);
        assert_eq!(sub((0, 100), &[(60, 200)]), vec![(0, 60)]);
    }

    #[test]
    fn full_cover_leaves_nothing() {
        assert_eq!(sub((0, 100), &[(-5, 105)]), Vec::<(i32, i32)>::new());
    }

    #[test]
    fn multiple_overlapping_cuts_are_merged_by_effect() {
        // Three windows above, partially overlapping.
        let cuts = [(10, 50), (30, 70), (65, 90)];
        assert_eq!(sub((0, 100), &cuts), vec![(0, 10), (90, 100)]);
    }

    #[test]
    fn touching_edges_do_not_cut() {
        assert_eq!(sub((0, 100), &[(100, 200)]), vec![(0, 100)]);
        assert_eq!(sub((0, 100), &[(-50, 0)]), vec![(0, 100)]);
    }

    #[test]
    fn negative_coordinates_work() {
        assert_eq!(
            sub((-1920, 0), &[(-1500, -1000)]),
            vec![(-1920, -1500), (-1000, 0)]
        );
    }

    #[test]
    fn empty_base_is_empty() {
        assert_eq!(sub((10, 10), &[]), Vec::<(i32, i32)>::new());
        assert_eq!(sub((20, 10), &[]), Vec::<(i32, i32)>::new());
    }

    #[test]
    fn rect_basics() {
        let r = RectI::new(-100, -50, 200, 100);
        assert_eq!(
            (r.left(), r.top(), r.right(), r.bottom()),
            (-100, -50, 100, 50)
        );
        assert_eq!(
            r.horizontal_overlap(&RectI::new(0, 0, 50, 50)),
            Some((0, 50))
        );
        assert_eq!(r.horizontal_overlap(&RectI::new(500, 0, 50, 50)), None);
        assert!(!r.is_empty());
        assert!(RectI::new(0, 0, 0, 10).is_empty());
    }

    #[test]
    fn covers_top_edge_checks_the_line() {
        let target = RectI::new(0, 100, 200, 300); // top edge y = 100
        assert!(target.covers_top_edge(&RectI::new(50, 0, 100, 200))); // spans y 0..200
        assert!(!target.covers_top_edge(&RectI::new(50, 200, 100, 200))); // starts below
        assert!(!target.covers_top_edge(&RectI::new(50, 0, 100, 100))); // ends exactly at 100
    }
}
