//! 1D snow height map along a window top edge.
//!
//! Bins are fixed-width slices of the window's top edge; each bin stores how
//! many particles have settled there. Only bins inside visible segments ever
//! receive deposits (the caller checks the segments first).

/// Width of one bin in pixels.
pub const BIN_WIDTH: f32 = 4.0;
/// Maximum settled particles per bin (visual pile height cap).
pub const MAX_BIN: f32 = 24.0;
/// Vertical pixels one settled particle adds to a pile.
pub const PARTICLE_HEIGHT: f32 = 2.0;

#[derive(Clone, Debug)]
pub struct HeightMap {
    origin_x: f32,
    bins: Vec<f32>,
}

impl HeightMap {
    pub fn new(origin_x: f32, width: f32) -> Self {
        let count = (width.max(0.0) / BIN_WIDTH).ceil() as usize;
        Self {
            origin_x,
            bins: vec![0.0; count],
        }
    }

    pub fn bin_at(&self, x: f32) -> Option<usize> {
        if x < self.origin_x {
            return None;
        }
        let idx = ((x - self.origin_x) / BIN_WIDTH) as usize;
        (idx < self.bins.len()).then_some(idx)
    }

    pub fn bin_left(&self, bin: usize) -> f32 {
        self.origin_x + bin as f32 * BIN_WIDTH
    }

    pub fn bin_center(&self, bin: usize) -> f32 {
        self.bin_left(bin) + BIN_WIDTH / 2.0
    }

    /// Add one particle to a bin. Returns false when the bin is full.
    pub fn deposit(&mut self, bin: usize, amount: f32) -> bool {
        if bin >= self.bins.len() || self.bins[bin] + amount > MAX_BIN {
            return false;
        }
        self.bins[bin] += amount;
        true
    }

    pub fn height(&self, bin: usize) -> f32 {
        self.bins.get(bin).copied().unwrap_or(0.0) * PARTICLE_HEIGHT
    }

    pub fn iter_nonzero(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.bins
            .iter()
            .enumerate()
            .filter(|(_, c)| **c > 0.0)
            .map(|(i, c)| (i, *c))
    }
}

/// Helpers used by the tests only.
#[cfg(test)]
impl HeightMap {
    pub fn len(&self) -> usize {
        self.bins.len()
    }

    pub fn count(&self, bin: usize) -> f32 {
        self.bins.get(bin).copied().unwrap_or(0.0)
    }

    pub fn clear(&mut self) {
        self.bins.fill(0.0);
    }

    pub fn total(&self) -> f32 {
        self.bins.iter().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bins_cover_the_width() {
        let map = HeightMap::new(0.0, 100.0);
        assert_eq!(map.len(), 25);
        assert_eq!(HeightMap::new(10.0, 0.0).len(), 0);
        assert_eq!(HeightMap::new(0.0, 1.0).len(), 1);
    }

    #[test]
    fn bin_lookup_maps_x() {
        let map = HeightMap::new(100.0, 40.0);
        assert_eq!(map.bin_at(100.0), Some(0));
        assert_eq!(map.bin_at(103.9), Some(0));
        assert_eq!(map.bin_at(104.0), Some(1));
        assert_eq!(map.bin_at(139.0), Some(9));
        assert_eq!(map.bin_at(140.0), None);
        assert_eq!(map.bin_at(99.0), None);
    }

    #[test]
    fn deposit_caps_at_max() {
        let mut map = HeightMap::new(0.0, 8.0);
        let mut deposited = 0;
        while map.deposit(0, 1.0) {
            deposited += 1;
            assert!(deposited <= MAX_BIN as i32 * 2, "deposit never capped");
        }
        assert_eq!(map.count(0), MAX_BIN);
        assert_eq!(map.height(0), MAX_BIN * PARTICLE_HEIGHT);
        assert!(!map.deposit(99, 1.0), "out-of-range bin must fail");
    }

    #[test]
    fn clear_and_totals() {
        let mut map = HeightMap::new(0.0, 16.0);
        assert!(map.deposit(1, 3.0));
        assert!(map.deposit(3, 2.0));
        assert_eq!(map.total(), 5.0);
        assert_eq!(map.iter_nonzero().count(), 2);
        map.clear();
        assert_eq!(map.total(), 0.0);
        assert_eq!(map.iter_nonzero().count(), 0);
    }

    #[test]
    fn bin_centers_are_within_the_map() {
        let map = HeightMap::new(50.0, 20.0);
        for bin in 0..map.len() {
            assert!(map.bin_center(bin) >= 50.0);
            assert!(map.bin_center(bin) < 70.0);
        }
    }
}
