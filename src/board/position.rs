//! Full chess position with incremental make/unmake.

use std::fmt;

use super::attacks::{bishop_attacks, rook_attacks, tables};
use super::zobrist::zobrist;
use super::{
    code_kind, file_of, rank_of, Bitboard, Color, Move, PieceType, FLAG_CASTLE, FLAG_DOUBLE,
    FLAG_EP,
};

pub const WHITE_KING_SIDE: u8 = 1;
pub const WHITE_QUEEN_SIDE: u8 = 2;
pub const BLACK_KING_SIDE: u8 = 4;
pub const BLACK_QUEEN_SIDE: u8 = 8;

/// Everything `unmake_move` needs to reverse a `make_move`.
#[derive(Clone, Copy, Debug)]
pub struct Undo {
    pub captured: u8,
    pub castling: u8,
    pub ep: Option<u8>,
    pub halfmove: u32,
    pub fullmove: u32,
    pub hash: u64,
}

/// State needed to undo a null move. Null moves do not touch the board or the
/// repetition history; they only flip the side to move and clear en passant.
#[derive(Clone, Copy, Debug)]
pub struct NullUndo {
    pub ep: Option<u8>,
    pub halfmove: u32,
    pub fullmove: u32,
    pub hash: u64,
}

#[derive(Clone)]
pub struct Position {
    /// Mailbox mirror of the bitboards: 0 = empty, 1..=12 = piece code.
    pub board: [u8; 64],
    pub pieces: [[Bitboard; 6]; 2],
    pub occ: [Bitboard; 2],
    pub side: Color,
    pub castling: u8,
    pub ep: Option<u8>,
    pub halfmove: u32,
    pub fullmove: u32,
    pub hash: u64,
    /// Hashes of positions before each move. Used for repetition detection.
    pub history: Vec<u64>,
}

impl Position {
    pub fn empty() -> Position {
        Position {
            board: [0; 64],
            pieces: [[0; 6]; 2],
            occ: [0; 2],
            side: Color::White,
            castling: 0,
            ep: None,
            halfmove: 0,
            fullmove: 1,
            hash: 0,
            history: Vec::with_capacity(256),
        }
    }

    pub fn startpos() -> Position {
        crate::board::fen::parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
            .expect("valid start position")
    }

    #[inline]
    pub fn occ_all(&self) -> Bitboard {
        self.occ[0] | self.occ[1]
    }

    #[inline]
    pub fn piece_at(&self, sq: u8) -> u8 {
        self.board[sq as usize]
    }

    #[inline]
    pub fn king_square(&self, c: Color) -> u8 {
        let bb = self.pieces[c.index()][PieceType::King.index()];
        debug_assert!(bb != 0, "position has no king");
        bb.trailing_zeros() as u8
    }

    #[inline]
    pub fn in_check(&self, c: Color) -> bool {
        self.is_square_attacked(self.king_square(c), c.opposite())
    }

    pub fn is_square_attacked(&self, sq: u8, by: Color) -> bool {
        let byi = by.index();
        let them = by.opposite();

        // Pawns: a pawn of `by` attacks `sq` iff `sq` lies in the attack set of
        // an opposite-colour pawn standing on `sq` (reflection trick).
        if tables().pawn[them.index()][sq as usize] & self.pieces[byi][PieceType::Pawn.index()] != 0
        {
            return true;
        }

        if tables().knight[sq as usize] & self.pieces[byi][PieceType::Knight.index()] != 0 {
            return true;
        }

        if tables().king[sq as usize] & self.pieces[byi][PieceType::King.index()] != 0 {
            return true;
        }

        let occ = self.occ_all();

        let diagonal = self.pieces[byi][PieceType::Bishop.index()]
            | self.pieces[byi][PieceType::Queen.index()];
        if bishop_attacks(sq, occ) & diagonal != 0 {
            return true;
        }

        let straight =
            self.pieces[byi][PieceType::Rook.index()] | self.pieces[byi][PieceType::Queen.index()];
        rook_attacks(sq, occ) & straight != 0
    }

    /// Place a piece directly. Used by FEN parsing; hash is recomputed later.
    pub fn put_piece(&mut self, color: Color, kind: PieceType, sq: u8) {
        self.add_piece(color, kind, sq);
    }

    fn add_piece(&mut self, color: Color, kind: PieceType, sq: u8) {
        let bit = 1u64 << sq;
        let ci = color.index();
        let ki = kind.index();
        self.pieces[ci][ki] |= bit;
        self.occ[ci] |= bit;
        self.board[sq as usize] = (ci * 6 + ki + 1) as u8;
        self.hash ^= zobrist().piece[ci][ki][sq as usize];
    }

    fn remove_piece(&mut self, color: Color, kind: PieceType, sq: u8) {
        let bit = 1u64 << sq;
        let ci = color.index();
        let ki = kind.index();
        self.pieces[ci][ki] &= !bit;
        self.occ[ci] &= !bit;
        self.board[sq as usize] = 0;
        self.hash ^= zobrist().piece[ci][ki][sq as usize];
    }

    pub fn recompute_hash(&mut self) {
        let z = zobrist();
        let mut h = 0u64;
        for c in 0..2 {
            for k in 0..6 {
                let mut bb = self.pieces[c][k];
                while bb != 0 {
                    let sq = bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    h ^= z.piece[c][k][sq];
                }
            }
        }
        if self.side == Color::Black {
            h ^= z.side;
        }
        h ^= z.castling[self.castling as usize];
        if let Some(ep) = self.ep {
            h ^= z.ep_file[file_of(ep) as usize];
        }
        self.hash = h;
    }

    /// True if the current position has already occurred (twofold within the
    /// current reversible segment). Treated as a draw inside search.
    pub fn is_repetition(&self) -> bool {
        let limit = (self.halfmove as usize).min(self.history.len());
        let start = self.history.len() - limit;
        self.history[start..].contains(&self.hash)
    }

    /// Number of times `hash` already appears in `history`. Used by the UCI
    /// layer for threefold bookkeeping if needed.
    pub fn repetition_count(&self) -> usize {
        self.history.iter().filter(|&&h| h == self.hash).count()
    }

    /// Bare king, king + single minor. Deliberately conservative: positions
    /// that are *probably* drawn are still searched.
    pub fn insufficient_material(&self) -> bool {
        for pieces in &self.pieces {
            if pieces[PieceType::Pawn.index()] != 0
                || pieces[PieceType::Rook.index()] != 0
                || pieces[PieceType::Queen.index()] != 0
            {
                return false;
            }
        }

        let knights: u32 = (0..2)
            .map(|c| self.pieces[c][PieceType::Knight.index()].count_ones())
            .sum();
        let bishops: u32 = (0..2)
            .map(|c| self.pieces[c][PieceType::Bishop.index()].count_ones())
            .sum();

        matches!((knights, bishops), (0, 0) | (0, 1) | (1, 0))
    }

    pub fn make_move(&mut self, mv: Move) -> Undo {
        let us = self.side;
        let them = us.opposite();
        let from = mv.from;
        let to = mv.to;

        let moving_code = self.board[from as usize];
        debug_assert!(moving_code != 0, "make_move from empty square");
        let moving_kind = code_kind(moving_code);

        let mut cap_sq = to;
        if mv.flag == FLAG_EP {
            cap_sq = if us == Color::White { to - 8 } else { to + 8 };
        }
        let captured = self.board[cap_sq as usize];

        let undo = Undo {
            captured,
            castling: self.castling,
            ep: self.ep,
            halfmove: self.halfmove,
            fullmove: self.fullmove,
            hash: self.hash,
        };
        self.history.push(self.hash);

        if captured != 0 {
            self.remove_piece(them, code_kind(captured), cap_sq);
        }

        self.remove_piece(us, moving_kind, from);
        let placed_kind = if mv.promo != 0 {
            PieceType::from_index(mv.promo as usize)
        } else {
            moving_kind
        };
        self.add_piece(us, placed_kind, to);

        if mv.flag == FLAG_CASTLE {
            let (rf, rt) = castle_rook_squares(us, to);
            if rf != rt {
                self.remove_piece(us, PieceType::Rook, rf);
                self.add_piece(us, PieceType::Rook, rt);
            }
        }

        // Castling rights.
        let mut new_castling = undo.castling;
        if moving_kind == PieceType::King {
            new_castling &= if us == Color::White {
                !(WHITE_KING_SIDE | WHITE_QUEEN_SIDE)
            } else {
                !(BLACK_KING_SIDE | BLACK_QUEEN_SIDE)
            };
        }
        new_castling &= !castle_mask(from);
        new_castling &= !castle_mask(cap_sq);

        let new_ep = if mv.flag == FLAG_DOUBLE {
            Some((from + to) / 2)
        } else {
            None
        };

        let z = zobrist();
        self.hash ^= z.castling[undo.castling as usize] ^ z.castling[new_castling as usize];
        if let Some(ep) = undo.ep {
            self.hash ^= z.ep_file[file_of(ep) as usize];
        }
        if let Some(ep) = new_ep {
            self.hash ^= z.ep_file[file_of(ep) as usize];
        }
        self.hash ^= z.side;

        self.castling = new_castling;
        self.ep = new_ep;
        self.side = them;

        if moving_kind == PieceType::Pawn || captured != 0 {
            self.halfmove = 0;
        } else {
            self.halfmove += 1;
        }
        if us == Color::Black {
            self.fullmove += 1;
        }

        undo
    }

    /// Pass the turn without moving a piece. Used for null-move pruning.
    pub fn make_null(&mut self) -> NullUndo {
        let undo = NullUndo {
            ep: self.ep,
            halfmove: self.halfmove,
            fullmove: self.fullmove,
            hash: self.hash,
        };

        let z = zobrist();
        if let Some(ep) = self.ep {
            self.hash ^= z.ep_file[file_of(ep) as usize];
        }
        self.hash ^= z.side;

        let old_side = self.side;
        self.ep = None;
        self.side = old_side.opposite();
        self.halfmove += 1;
        if old_side == Color::Black {
            self.fullmove += 1;
        }

        undo
    }

    pub fn unmake_null(&mut self, undo: NullUndo) {
        self.side = self.side.opposite();
        self.ep = undo.ep;
        self.halfmove = undo.halfmove;
        self.fullmove = undo.fullmove;
        self.hash = undo.hash;
    }

    pub fn unmake_move(&mut self, mv: Move, undo: Undo) {
        let us = self.side.opposite();
        self.side = us;
        let them = us.opposite();
        let from = mv.from;
        let to = mv.to;

        let placed_kind = if mv.promo != 0 {
            PieceType::from_index(mv.promo as usize)
        } else {
            code_kind(self.board[to as usize])
        };
        self.remove_piece(us, placed_kind, to);

        let original_kind = if mv.promo != 0 {
            PieceType::Pawn
        } else {
            placed_kind
        };
        self.add_piece(us, original_kind, from);

        if mv.flag == FLAG_CASTLE {
            let (rf, rt) = castle_rook_squares(us, to);
            if rf != rt {
                self.remove_piece(us, PieceType::Rook, rt);
                self.add_piece(us, PieceType::Rook, rf);
            }
        }

        if undo.captured != 0 {
            let cap_sq = if mv.flag == FLAG_EP {
                if us == Color::White {
                    to - 8
                } else {
                    to + 8
                }
            } else {
                to
            };
            self.add_piece(them, code_kind(undo.captured), cap_sq);
        }

        self.castling = undo.castling;
        self.ep = undo.ep;
        self.halfmove = undo.halfmove;
        self.fullmove = undo.fullmove;
        self.history.pop();
        self.hash = undo.hash;
    }

    /// Debug helper: verify the mailbox and bitboards agree.
    pub fn consistency_ok(&self) -> bool {
        let mut occ = [0u64; 2];
        for sq in 0..64u8 {
            let code = self.board[sq as usize];
            if code == 0 {
                continue;
            }
            let c = if code <= 6 { 0 } else { 1 };
            let k = ((code - 1) % 6) as usize;
            occ[c] |= 1u64 << sq;
            if self.pieces[c][k] & (1u64 << sq) == 0 {
                return false;
            }
        }
        occ == self.occ
    }

    pub fn pretty(&self) -> String {
        let mut out = String::new();
        for rank in (0..8).rev() {
            out.push_str(&format!("{} ", rank + 1));
            for file in 0..8 {
                let code = self.board[(rank * 8 + file) as usize];
                let ch = if code == 0 { '.' } else { piece_char(code) };
                out.push(ch);
                out.push(' ');
            }
            out.push('\n');
        }
        out.push_str("  a b c d e f g h\n");
        out.push_str(&format!(
            "side: {}, castling: {}, ep: {}, halfmove: {}, fullmove: {}\n",
            if self.side == Color::White {
                "white"
            } else {
                "black"
            },
            self.castling,
            self.ep
                .map(super::square_name)
                .unwrap_or_else(|| "-".to_string()),
            self.halfmove,
            self.fullmove
        ));
        out
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.pretty())
    }
}

#[inline]
fn castle_mask(sq: u8) -> u8 {
    match sq {
        0 => WHITE_QUEEN_SIDE,
        7 => WHITE_KING_SIDE,
        56 => BLACK_QUEEN_SIDE,
        63 => BLACK_KING_SIDE,
        _ => 0,
    }
}

#[inline]
fn castle_rook_squares(us: Color, king_to: u8) -> (u8, u8) {
    match (us, king_to) {
        (Color::White, 6) => (7, 5),
        (Color::White, 2) => (0, 3),
        (Color::Black, 62) => (63, 61),
        (Color::Black, 58) => (56, 59),
        _ => (0, 0),
    }
}

pub fn piece_char(code: u8) -> char {
    let kind = ((code - 1) % 6) as usize;
    let ch = match kind {
        0 => 'p',
        1 => 'n',
        2 => 'b',
        3 => 'r',
        4 => 'q',
        _ => 'k',
    };
    if code <= 6 {
        ch.to_ascii_uppercase()
    } else {
        ch
    }
}

#[inline]
pub fn square_on_board(f: i32, r: i32) -> bool {
    (0..8).contains(&f) && (0..8).contains(&r)
}

#[inline]
pub fn rank_file(sq: u8) -> (u8, u8) {
    (rank_of(sq), file_of(sq))
}
