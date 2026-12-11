//! Fixed-size transposition table.

use crate::board::Move;

pub const TT_BITS: usize = 16;
pub const TT_SIZE: usize = 1 << TT_BITS;
pub const TT_MASK: usize = TT_SIZE - 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Bound {
    Exact = 0,
    Lower = 1,
    Upper = 2,
}

#[derive(Clone, Copy)]
pub struct TTEntry {
    pub key: u64,
    pub best: Move,
    pub score: i32,
    pub depth: i16,
    pub bound: u8,
}

impl TTEntry {
    fn empty() -> TTEntry {
        TTEntry {
            key: 0,
            best: Move::NULL,
            score: 0,
            depth: -1,
            bound: Bound::Exact as u8,
        }
    }
}

pub struct TranspositionTable {
    entries: Vec<TTEntry>,
}

impl TranspositionTable {
    pub fn new() -> TranspositionTable {
        TranspositionTable {
            entries: vec![TTEntry::empty(); TT_SIZE],
        }
    }

    pub fn clear(&mut self) {
        for e in &mut self.entries {
            *e = TTEntry::empty();
        }
    }

    pub fn probe(&self, hash: u64) -> Option<TTEntry> {
        let e = self.entries[(hash as usize) & TT_MASK];
        if e.depth >= 0 && e.key == hash {
            Some(e)
        } else {
            None
        }
    }

    pub fn store(&mut self, hash: u64, best: Move, score: i32, depth: i16, bound: u8) {
        let idx = (hash as usize) & TT_MASK;
        let e = &mut self.entries[idx];
        if e.depth < 0 || e.key != hash || depth >= e.depth {
            *e = TTEntry {
                key: hash,
                best,
                score,
                depth,
                bound,
            };
        }
    }

    pub fn hash_full(&self) -> usize {
        self.entries.iter().filter(|e| e.depth >= 0).count()
    }
}

impl Default for TranspositionTable {
    fn default() -> Self {
        Self::new()
    }
}
