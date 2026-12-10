//! Segment planning and IDM-style dynamic segmentation.
//!
//! The table is shared by all connection workers of one download. A worker `claim`s a
//! segment; when none is free it splits the largest remaining *active* segment in half
//! (if both halves are at least `min_seg` bytes) and takes the second half. The worker
//! that owned the original segment notices its `end` moved and stops early.

use crate::model::Segment;

#[derive(Debug, Clone)]
pub struct SegState {
    pub seg: Segment,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct SegTable {
    pub segs: Vec<SegState>,
    pub min_seg: u64,
}

impl SegTable {
    /// Split `[0, size)` into `n` roughly equal segments, none smaller than `min_seg`
    /// (except when the whole file is smaller).
    pub fn plan(size: u64, n: u32, min_seg: u64) -> Self {
        let min_seg = min_seg.max(1);
        let mut segs = Vec::new();
        if size > 0 {
            let max_by_size = (size / min_seg).max(1);
            let n = (n.max(1) as u64).min(max_by_size);
            let base = size / n;
            let mut start = 0;
            for k in 0..n {
                let end = if k == n - 1 { size - 1 } else { start + base - 1 };
                segs.push(SegState { seg: Segment { start, end, done: 0 }, active: false });
                start = end + 1;
            }
        }
        Self { segs, min_seg }
    }

    pub fn from_saved(saved: Vec<Segment>, min_seg: u64) -> Self {
        Self { segs: saved.into_iter().map(|seg| SegState { seg, active: false }).collect(), min_seg: min_seg.max(1) }
    }

    /// Pick work for a free connection. Returns the index of the claimed segment.
    pub fn claim(&mut self) -> Option<usize> {
        if let Some(i) = self.segs.iter().position(|s| !s.active && !s.seg.is_complete()) {
            self.segs[i].active = true;
            return Some(i);
        }
        // Dynamic segmentation: split the largest remaining active segment.
        let (i, rem) = self
            .segs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.active)
            .map(|(i, s)| (i, s.seg.remaining()))
            .max_by_key(|(_, r)| *r)?;
        if rem < self.min_seg * 2 {
            return None;
        }
        let s = &mut self.segs[i].seg;
        let new_start = s.start + s.done + rem / 2;
        let new = Segment { start: new_start, end: s.end, done: 0 };
        s.end = new_start - 1;
        self.segs.push(SegState { seg: new, active: true });
        Some(self.segs.len() - 1)
    }

    pub fn release(&mut self, i: usize) {
        if let Some(s) = self.segs.get_mut(i) {
            s.active = false;
        }
    }

    /// How many bytes of `want` may be written at the segment's current position.
    pub fn writable(&self, i: usize, want: u64) -> (u64, u64) {
        let s = &self.segs[i].seg;
        let pos = s.start + s.done;
        (pos, want.min(s.remaining()))
    }

    pub fn advance(&mut self, i: usize, n: u64) {
        let s = &mut self.segs[i].seg;
        s.done = (s.done + n).min(s.len());
    }

    pub fn bytes_done(&self) -> u64 {
        self.segs.iter().map(|s| s.seg.done.min(s.seg.len())).sum()
    }

    pub fn all_complete(&self) -> bool {
        self.segs.iter().all(|s| s.seg.is_complete())
    }

    pub fn snapshot(&self) -> Vec<Segment> {
        let mut v: Vec<Segment> = self.segs.iter().map(|s| s.seg).collect();
        v.sort_by_key(|s| s.start);
        v
    }

    /// Sanity check: segments exactly tile `[0, size)`.
    pub fn covers(&self, size: u64) -> bool {
        let snap = self.snapshot();
        let mut next = 0;
        for s in &snap {
            if s.start != next {
                return false;
            }
            next = s.end + 1;
        }
        next == size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_even_segments() {
        let t = SegTable::plan(100, 4, 1);
        assert_eq!(t.segs.len(), 4);
        assert!(t.covers(100));
        assert_eq!(t.segs[0].seg, Segment { start: 0, end: 24, done: 0 });
        assert_eq!(t.segs[3].seg.end, 99);
    }

    #[test]
    fn respects_min_segment() {
        let t = SegTable::plan(10 * 1024, 8, 4 * 1024);
        assert_eq!(t.segs.len(), 2);
        assert!(t.covers(10 * 1024));
        let t = SegTable::plan(10, 8, 1024);
        assert_eq!(t.segs.len(), 1);
        assert!(t.covers(10));
    }

    #[test]
    fn dynamic_split_takes_largest_remaining() {
        let mut t = SegTable::plan(1000, 2, 100);
        assert_eq!(t.claim(), Some(0));
        assert_eq!(t.claim(), Some(1));
        // segment 0 finishes
        t.advance(0, 500);
        t.release(0);
        // segment 1 has made 100 bytes of progress: remaining 400 → split at 500+100+200
        t.advance(1, 100);
        let n = t.claim().unwrap();
        assert_eq!(n, 2);
        assert_eq!(t.segs[1].seg.end, 799);
        assert_eq!(t.segs[2].seg, Segment { start: 800, end: 999, done: 0 });
        assert!(t.covers(1000));
        // seg2 finishes; seg1 has 150 left (< 2*min) → no more splits
        t.release(2);
        t.advance(2, 200);
        t.advance(1, 50);
        assert_eq!(t.claim(), None);
    }

    #[test]
    fn writable_clamps_to_moved_end() {
        let mut t = SegTable::plan(1000, 1, 100);
        t.claim();
        t.advance(0, 100);
        t.claim(); // splits: seg0 end becomes 549
        let (pos, n) = t.writable(0, 10_000);
        assert_eq!(pos, 100);
        assert_eq!(n, 450);
    }
}
