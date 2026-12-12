//! Handcrafted evaluation: material, piece-square tables, mobility, pawn
//! structure, bishop pair and rook files. Kept deliberately simple and
//! dependency-free.

use crate::board::attacks::{bishop_attacks, queen_attacks, rook_attacks, tables};
use crate::board::position::Position;
use crate::board::{Color, PieceType};

/// Centipawn values. The king has no material value; king safety is handled by
/// its piece-square table.
pub const PIECE_VALUE: [i32; 6] = [100, 320, 330, 500, 900, 0];

const PAWN_PST: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, //
    5, 10, 10, -20, -20, 10, 10, 5, //
    5, -5, -10, 0, 0, -10, -5, 5, //
    0, 0, 0, 20, 20, 0, 0, 0, //
    5, 5, 10, 25, 25, 10, 5, 5, //
    10, 10, 20, 30, 30, 20, 10, 10, //
    50, 50, 50, 50, 50, 50, 50, 50, //
    0, 0, 0, 0, 0, 0, 0, 0, //
];

const KNIGHT_PST: [i32; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50, //
    -40, -20, 0, 5, 5, 0, -20, -40, //
    -30, 5, 10, 15, 15, 10, 5, -30, //
    -30, 0, 15, 20, 20, 15, 0, -30, //
    -30, 5, 15, 20, 20, 15, 5, -30, //
    -30, 0, 10, 15, 15, 10, 0, -30, //
    -40, -20, 0, 0, 0, 0, -20, -40, //
    -50, -40, -30, -30, -30, -30, -40, -50, //
];

const BISHOP_PST: [i32; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20, //
    -10, 5, 0, 0, 0, 0, 5, -10, //
    -10, 10, 10, 10, 10, 10, 10, -10, //
    -10, 0, 10, 10, 10, 10, 0, -10, //
    -10, 5, 5, 10, 10, 5, 5, -10, //
    -10, 0, 5, 10, 10, 5, 0, -10, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -20, -10, -10, -10, -10, -10, -10, -20, //
];

const ROOK_PST: [i32; 64] = [
    0, 0, 0, 5, 5, 0, 0, 0, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    5, 10, 10, 10, 10, 10, 10, 5, //
    0, 0, 0, 0, 0, 0, 0, 0, //
];

const QUEEN_PST: [i32; 64] = [
    -20, -10, -10, -5, -5, -10, -10, -20, //
    -10, 0, 5, 0, 0, 0, 0, -10, //
    -10, 5, 5, 5, 5, 5, 0, -10, //
    0, 0, 5, 5, 5, 5, 0, -5, //
    -5, 0, 5, 5, 5, 5, 0, -5, //
    -10, 0, 5, 5, 5, 5, 0, -10, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -20, -10, -10, -5, -5, -10, -10, -20, //
];

const KING_PST: [i32; 64] = [
    20, 30, 10, 0, 0, 10, 30, 20, //
    20, 20, 0, 0, 0, 0, 20, 20, //
    -10, -20, -20, -20, -20, -20, -20, -10, //
    -20, -30, -30, -40, -40, -30, -30, -20, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
];

const KING_EG: [i32; 64] = [
    -50, -30, -30, -30, -30, -30, -30, -50, //
    -30, -30, 0, 0, 0, 0, -30, -30, //
    -30, -10, 20, 30, 30, 20, -10, -30, //
    -30, -10, 30, 40, 40, 30, -10, -30, //
    -30, -10, 30, 40, 40, 30, -10, -30, //
    -30, -10, 20, 30, 30, 20, -10, -30, //
    -30, -20, -10, 0, 0, -10, -20, -30, //
    -50, -40, -30, -20, -20, -30, -40, -50, //
];

#[inline]
fn pst(kind: PieceType, color: Color, sq: u8, phase: i32) -> i32 {
    let idx = if color == Color::White {
        sq as usize
    } else {
        (sq as usize) ^ 56
    };
    match kind {
        PieceType::Pawn => PAWN_PST[idx],
        PieceType::Knight => KNIGHT_PST[idx],
        PieceType::Bishop => BISHOP_PST[idx],
        PieceType::Rook => ROOK_PST[idx],
        PieceType::Queen => QUEEN_PST[idx],
        PieceType::King => {
            let mg = KING_PST[idx];
            let eg = KING_EG[idx];
            (mg * phase + eg * (24 - phase)) / 24
        }
    }
}

/// Static evaluation in centipawns from the side-to-move's perspective.
pub fn evaluate(pos: &Position) -> i32 {
    let mut white = 0i32;
    let mut black = 0i32;

    let mut phase = 0i32;
    for pieces in &pos.pieces {
        phase += 4 * crate::bitops::popcount(pieces[PieceType::Queen.index()]) as i32;
        phase += 2 * crate::bitops::popcount(pieces[PieceType::Rook.index()]) as i32;
        phase += crate::bitops::popcount(pieces[PieceType::Bishop.index()]) as i32;
        phase += crate::bitops::popcount(pieces[PieceType::Knight.index()]) as i32;
    }
    let phase = phase.min(24);

    for color in [Color::White, Color::Black] {
        let ci = color.index();
        let mut side_score = 0i32;

        for k in 0..6 {
            let kind = PieceType::from_index(k);
            let mut bb = pos.pieces[ci][k];
            while bb != 0 {
                let sq = bb.trailing_zeros() as u8;
                bb &= bb - 1;

                let material = if kind == PieceType::King {
                    0
                } else {
                    PIECE_VALUE[k]
                };
                side_score += material + pst(kind, color, sq, phase);
            }
        }

        if crate::bitops::popcount(pos.pieces[ci][PieceType::Bishop.index()]) >= 2 {
            side_score += 30;
        }

        side_score += mobility(pos, color);
        side_score += pawn_structure(pos, color);
        side_score += rook_files(pos, color);
        side_score += king_safety(pos, color, phase);

        if color == Color::White {
            white += side_score;
        } else {
            black += side_score;
        }
    }

    let mut score = white - black;
    if pos.side == Color::Black {
        score = -score;
    }
    score
}

fn mobility(pos: &Position, color: Color) -> i32 {
    let ci = color.index();
    let occ = pos.occ_all();
    let targets = !pos.occ[ci];
    let mut score = 0i32;

    let mut bb = pos.pieces[ci][PieceType::Knight.index()];
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        score += crate::bitops::popcount(tables().knight[sq as usize] & targets) as i32 * 4;
    }

    bb = pos.pieces[ci][PieceType::Bishop.index()];
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        score += crate::bitops::popcount(bishop_attacks(sq, occ) & targets) as i32 * 3;
    }

    bb = pos.pieces[ci][PieceType::Rook.index()];
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        score += crate::bitops::popcount(rook_attacks(sq, occ) & targets) as i32 * 2;
    }

    bb = pos.pieces[ci][PieceType::Queen.index()];
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        score += crate::bitops::popcount(queen_attacks(sq, occ) & targets) as i32;
    }

    score
}

fn pawn_structure(pos: &Position, color: Color) -> i32 {
    let ci = color.index();
    let ei = color.opposite().index();
    let pawns = pos.pieces[ci][PieceType::Pawn.index()];
    let enemy_pawns = pos.pieces[ei][PieceType::Pawn.index()];
    let mut score = 0i32;

    const FILE_MASK: u64 = 0x0101_0101_0101_0101;

    for file in 0..8u32 {
        let file_mask = FILE_MASK << file;
        let our = pawns & file_mask;
        let count = crate::bitops::popcount(our) as i32;
        if count > 1 {
            score -= 10 * (count - 1);
        }
        if our != 0 {
            let mut adjacent = 0u64;
            if file > 0 {
                adjacent |= FILE_MASK << (file - 1);
            }
            if file < 7 {
                adjacent |= FILE_MASK << (file + 1);
            }
            if pawns & adjacent == 0 {
                score -= 12 * count;
            }
        }
    }

    let mut bb = pawns;
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        let f = (sq & 7) as i32;
        let r = (sq >> 3) as i32;

        let mut ahead = 0u64;
        for df in -1..=1 {
            let nf = f + df;
            if !(0..8).contains(&nf) {
                continue;
            }
            for rr in 0..8i32 {
                let is_ahead = if color == Color::White {
                    rr > r
                } else {
                    rr < r
                };
                if is_ahead {
                    ahead |= 1u64 << (rr * 8 + nf);
                }
            }
        }

        if enemy_pawns & ahead == 0 {
            let rel = if color == Color::White { r } else { 7 - r };
            score += match rel {
                0 => 0,
                1 => 5,
                2 => 10,
                3 => 20,
                4 => 35,
                5 => 60,
                6 => 100,
                _ => 0,
            };
        }
    }

    score
}

fn rook_files(pos: &Position, color: Color) -> i32 {
    let ci = color.index();
    let ei = color.opposite().index();
    let own_pawns = pos.pieces[ci][PieceType::Pawn.index()];
    let enemy_pawns = pos.pieces[ei][PieceType::Pawn.index()];
    const FILE_MASK: u64 = 0x0101_0101_0101_0101;

    let mut score = 0i32;
    let mut rooks = pos.pieces[ci][PieceType::Rook.index()];
    while rooks != 0 {
        let sq = rooks.trailing_zeros() as u8;
        rooks &= rooks - 1;
        let file_mask = FILE_MASK << (sq & 7);
        if own_pawns & file_mask == 0 {
            if enemy_pawns & file_mask == 0 {
                score += 15;
            } else {
                score += 8;
            }
        }

        let seventh = if color == Color::White { 6 } else { 1 };
        if (sq >> 3) == seventh {
            score += 20;
        }
    }
    score
}

fn king_safety(pos: &Position, color: Color, phase: i32) -> i32 {
    if phase == 0 {
        return 0;
    }

    let ci = color.index();
    let ksq = pos.king_square(color);
    let kf = (ksq & 7) as i32;
    let kr = (ksq >> 3) as i32;
    let dir = if color == Color::White { 1 } else { -1 };
    let own_pawns = pos.pieces[ci][PieceType::Pawn.index()];
    let mut score = 0i32;

    // Pawn shield: pawns in front of the king are good; missing ones are bad.
    for df in -1..=1 {
        let f = kf + df;
        if !(0..8).contains(&f) {
            continue;
        }
        for rr in 1..=2 {
            let r = kr + dir * rr;
            if !(0..8).contains(&r) {
                continue;
            }
            let sq = (r * 8 + f) as u8;
            if own_pawns & (1u64 << sq) != 0 {
                score += if rr == 1 { 10 } else { 5 };
            } else {
                score -= if rr == 1 { 8 } else { 4 };
            }
        }
    }

    // Open files next to the king are a liability in the middlegame.
    for df in -1..=1 {
        let f = kf + df;
        if !(0..8).contains(&f) {
            continue;
        }
        let file_mask = 0x0101_0101_0101_0101u64 << f;
        if own_pawns & file_mask == 0 {
            score -= 6;
        }
    }

    // Enemy attacks on the king's ring. Cheap enough for every eval and
    // catches loose pieces and overloaded defenders.
    let ring = tables().king[ksq as usize] | (1u64 << ksq);
    let mut enemy_attackers = 0;
    let mut bb = ring;
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        if pos.is_square_attacked(sq, color.opposite()) {
            enemy_attackers += 1;
        }
    }
    score -= enemy_attackers * 4;

    score * phase / 24
}
