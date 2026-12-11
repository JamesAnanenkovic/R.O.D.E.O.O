//! Legal move generation.
//!
//! Pseudo-legal moves are generated first, then filtered by making each move
//! and testing whether the mover's king is attacked. Correctness is preferred
//! over raw speed for v0.1.0.

use super::attacks::{bishop_attacks, rook_attacks, tables};
use super::position::{
    Position, BLACK_KING_SIDE, BLACK_QUEEN_SIDE, WHITE_KING_SIDE, WHITE_QUEEN_SIDE,
};
use super::{Color, Move, PieceType, FLAG_CASTLE, FLAG_DOUBLE, FLAG_EP, FLAG_NORMAL};

/// Recursive node count used to validate move generation.
pub fn perft(pos: &mut Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }

    let moves = generate_legal(pos);
    if depth == 1 {
        return moves.len() as u64;
    }

    let mut nodes = 0u64;
    for mv in moves {
        let undo = pos.make_move(mv);
        nodes += perft(pos, depth - 1);
        pos.unmake_move(mv, undo);
    }
    nodes
}

pub fn generate_legal(pos: &mut Position) -> Vec<Move> {
    let mut pseudo = Vec::with_capacity(64);
    generate_pseudo(pos, &mut pseudo);

    let us = pos.side;
    let mut legal = Vec::with_capacity(pseudo.len());

    for mv in pseudo {
        let undo = pos.make_move(mv);
        let king_sq = pos.king_square(us);
        let ok = !pos.is_square_attacked(king_sq, pos.side);
        pos.unmake_move(mv, undo);
        if ok {
            legal.push(mv);
        }
    }

    legal
}

pub fn generate_pseudo(pos: &Position, moves: &mut Vec<Move>) {
    generate_pawns(pos, moves);
    generate_knights(pos, moves);
    generate_sliders(pos, moves);
    generate_kings(pos, moves);
    generate_castles(pos, moves);
}

fn push_promotions(moves: &mut Vec<Move>, from: u8, to: u8, flag: u8) {
    for promo in 1..=4u8 {
        moves.push(Move {
            from,
            to,
            promo,
            flag,
        });
    }
}

fn generate_pawns(pos: &Position, moves: &mut Vec<Move>) {
    let us = pos.side;
    let usi = us.index();
    let them = us.opposite();
    let themi = them.index();

    let pawns = pos.pieces[usi][PieceType::Pawn.index()];
    let enemy = pos.occ[themi];

    let (dir, start_rank, promo_rank): (i32, u8, u8) = if us == Color::White {
        (8, 1, 7)
    } else {
        (-8, 6, 0)
    };

    let mut bb = pawns;
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;

        let one = sq as i32 + dir;
        if (0..64).contains(&one) {
            let one_sq = one as u8;
            if pos.board[one_sq as usize] == 0 {
                if (one_sq >> 3) == promo_rank {
                    push_promotions(moves, sq, one_sq, FLAG_NORMAL);
                } else {
                    moves.push(Move {
                        from: sq,
                        to: one_sq,
                        promo: 0,
                        flag: FLAG_NORMAL,
                    });
                    if (sq >> 3) == start_rank {
                        let two = sq as i32 + dir * 2;
                        if (0..64).contains(&two) {
                            let two_sq = two as u8;
                            if pos.board[two_sq as usize] == 0 {
                                moves.push(Move {
                                    from: sq,
                                    to: two_sq,
                                    promo: 0,
                                    flag: FLAG_DOUBLE,
                                });
                            }
                        }
                    }
                }
            }
        }

        for df in [-1i32, 1] {
            let f = (sq & 7) as i32 + df;
            if !(0..8).contains(&f) {
                continue;
            }
            let cap = sq as i32 + dir + df;
            if !(0..64).contains(&cap) {
                continue;
            }
            let cap_sq = cap as u8;
            if (cap_sq & 7) as i32 != f {
                continue;
            }

            if enemy & (1u64 << cap_sq) != 0 {
                if (cap_sq >> 3) == promo_rank {
                    push_promotions(moves, sq, cap_sq, FLAG_NORMAL);
                } else {
                    moves.push(Move {
                        from: sq,
                        to: cap_sq,
                        promo: 0,
                        flag: FLAG_NORMAL,
                    });
                }
            } else if pos.ep == Some(cap_sq) {
                moves.push(Move {
                    from: sq,
                    to: cap_sq,
                    promo: 0,
                    flag: FLAG_EP,
                });
            }
        }
    }
}

fn generate_knights(pos: &Position, moves: &mut Vec<Move>) {
    let usi = pos.side.index();
    let own = pos.occ[usi];
    let mut bb = pos.pieces[usi][PieceType::Knight.index()];
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        let mut att = tables().knight[sq as usize] & !own;
        while att != 0 {
            let to = att.trailing_zeros() as u8;
            att &= att - 1;
            moves.push(Move::new(sq, to));
        }
    }
}

fn generate_sliders(pos: &Position, moves: &mut Vec<Move>) {
    let usi = pos.side.index();
    let own = pos.occ[usi];
    let occ = pos.occ_all();
    let _ = usi;

    let mut bishops = pos.pieces[pos.side.index()][PieceType::Bishop.index()];
    while bishops != 0 {
        let sq = bishops.trailing_zeros() as u8;
        bishops &= bishops - 1;
        let mut att = bishop_attacks(sq, occ) & !own;
        while att != 0 {
            let to = att.trailing_zeros() as u8;
            att &= att - 1;
            moves.push(Move::new(sq, to));
        }
    }

    let mut rooks = pos.pieces[pos.side.index()][PieceType::Rook.index()];
    while rooks != 0 {
        let sq = rooks.trailing_zeros() as u8;
        rooks &= rooks - 1;
        let mut att = rook_attacks(sq, occ) & !own;
        while att != 0 {
            let to = att.trailing_zeros() as u8;
            att &= att - 1;
            moves.push(Move::new(sq, to));
        }
    }

    let mut queens = pos.pieces[pos.side.index()][PieceType::Queen.index()];
    while queens != 0 {
        let sq = queens.trailing_zeros() as u8;
        queens &= queens - 1;
        let mut att = (bishop_attacks(sq, occ) | rook_attacks(sq, occ)) & !own;
        while att != 0 {
            let to = att.trailing_zeros() as u8;
            att &= att - 1;
            moves.push(Move::new(sq, to));
        }
    }
}

fn generate_kings(pos: &Position, moves: &mut Vec<Move>) {
    let usi = pos.side.index();
    let own = pos.occ[usi];
    let mut bb = pos.pieces[usi][PieceType::King.index()];
    while bb != 0 {
        let sq = bb.trailing_zeros() as u8;
        bb &= bb - 1;
        let mut att = tables().king[sq as usize] & !own;
        while att != 0 {
            let to = att.trailing_zeros() as u8;
            att &= att - 1;
            moves.push(Move::new(sq, to));
        }
    }
}

fn generate_castles(pos: &Position, moves: &mut Vec<Move>) {
    let us = pos.side;
    let them = us.opposite();
    let occ = pos.occ_all();

    match us {
        Color::White => {
            let king_ok = pos.board[4] == 6; // white king code
            if king_ok && pos.castling & WHITE_KING_SIDE != 0 && pos.board[7] == 4 {
                let empty = occ & ((1u64 << 5) | (1u64 << 6)) == 0;
                if empty
                    && !pos.is_square_attacked(4, them)
                    && !pos.is_square_attacked(5, them)
                    && !pos.is_square_attacked(6, them)
                {
                    moves.push(Move::with_flag(4, 6, FLAG_CASTLE));
                }
            }
            if king_ok && pos.castling & WHITE_QUEEN_SIDE != 0 && pos.board[0] == 4 {
                let empty = occ & ((1u64 << 1) | (1u64 << 2) | (1u64 << 3)) == 0;
                if empty
                    && !pos.is_square_attacked(4, them)
                    && !pos.is_square_attacked(3, them)
                    && !pos.is_square_attacked(2, them)
                {
                    moves.push(Move::with_flag(4, 2, FLAG_CASTLE));
                }
            }
        }
        Color::Black => {
            let king_ok = pos.board[60] == 12; // black king code
            if king_ok && pos.castling & BLACK_KING_SIDE != 0 && pos.board[63] == 10 {
                let empty = occ & ((1u64 << 61) | (1u64 << 62)) == 0;
                if empty
                    && !pos.is_square_attacked(60, them)
                    && !pos.is_square_attacked(61, them)
                    && !pos.is_square_attacked(62, them)
                {
                    moves.push(Move::with_flag(60, 62, FLAG_CASTLE));
                }
            }
            if king_ok && pos.castling & BLACK_QUEEN_SIDE != 0 && pos.board[56] == 10 {
                let empty = occ & ((1u64 << 57) | (1u64 << 58) | (1u64 << 59)) == 0;
                if empty
                    && !pos.is_square_attacked(60, them)
                    && !pos.is_square_attacked(59, them)
                    && !pos.is_square_attacked(58, them)
                {
                    moves.push(Move::with_flag(60, 58, FLAG_CASTLE));
                }
            }
        }
    }
}
