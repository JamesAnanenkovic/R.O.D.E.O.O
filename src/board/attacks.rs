//! Pre-computed leaper attacks and on-the-fly sliding attacks.

use super::{Bitboard, Color};
use std::sync::OnceLock;

pub struct AttackTables {
    pub knight: [Bitboard; 64],
    pub king: [Bitboard; 64],
    /// `pawn[color][sq]` = squares attacked by a pawn of `color` standing on `sq`.
    pub pawn: [[Bitboard; 64]; 2],
}

static TABLES: OnceLock<AttackTables> = OnceLock::new();

pub fn tables() -> &'static AttackTables {
    TABLES.get_or_init(|| {
        let mut t = AttackTables {
            knight: [0; 64],
            king: [0; 64],
            pawn: [[0; 64]; 2],
        };

        const KNIGHT_OFFSETS: [(i32, i32); 8] = [
            (1, 2),
            (2, 1),
            (2, -1),
            (1, -2),
            (-1, -2),
            (-2, -1),
            (-2, 1),
            (-1, 2),
        ];

        for sq in 0..64u8 {
            let f = (sq & 7) as i32;
            let r = (sq >> 3) as i32;

            for (df, dr) in KNIGHT_OFFSETS {
                let nf = f + df;
                let nr = r + dr;
                if (0..8).contains(&nf) && (0..8).contains(&nr) {
                    t.knight[sq as usize] |= 1u64 << (nr * 8 + nf);
                }
            }

            for df in -1..=1 {
                for dr in -1..=1 {
                    if df == 0 && dr == 0 {
                        continue;
                    }
                    let nf = f + df;
                    let nr = r + dr;
                    if (0..8).contains(&nf) && (0..8).contains(&nr) {
                        t.king[sq as usize] |= 1u64 << (nr * 8 + nf);
                    }
                }
            }

            for (df, dr) in [(-1, 1), (1, 1)] {
                let nf = f + df;
                let nr = r + dr;
                if (0..8).contains(&nf) && (0..8).contains(&nr) {
                    t.pawn[Color::White.index()][sq as usize] |= 1u64 << (nr * 8 + nf);
                }
            }
            for (df, dr) in [(-1, -1), (1, -1)] {
                let nf = f + df;
                let nr = r + dr;
                if (0..8).contains(&nf) && (0..8).contains(&nr) {
                    t.pawn[Color::Black.index()][sq as usize] |= 1u64 << (nr * 8 + nf);
                }
            }
        }

        t
    })
}

const BISHOP_DIRS: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const ROOK_DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[inline]
fn sliding_attacks(sq: u8, occ: Bitboard, dirs: &[(i32, i32); 4]) -> Bitboard {
    let mut attacks = 0u64;
    let f = (sq & 7) as i32;
    let r = (sq >> 3) as i32;

    for &(df, dr) in dirs {
        let mut nf = f + df;
        let mut nr = r + dr;
        while (0..8).contains(&nf) && (0..8).contains(&nr) {
            let s = (nr * 8 + nf) as u8;
            let bit = 1u64 << s;
            attacks |= bit;
            if occ & bit != 0 {
                break;
            }
            nf += df;
            nr += dr;
        }
    }

    attacks
}

#[inline]
pub fn bishop_attacks(sq: u8, occ: Bitboard) -> Bitboard {
    sliding_attacks(sq, occ, &BISHOP_DIRS)
}

#[inline]
pub fn rook_attacks(sq: u8, occ: Bitboard) -> Bitboard {
    sliding_attacks(sq, occ, &ROOK_DIRS)
}

#[inline]
pub fn queen_attacks(sq: u8, occ: Bitboard) -> Bitboard {
    bishop_attacks(sq, occ) | rook_attacks(sq, occ)
}
