//! Board representation primitives and submodules.
//!
//! Squares are 0..64 in little-endian rank-file order:
//!   a1 = 0, b1 = 1, ..., h1 = 7, a2 = 8, ..., h8 = 63.

pub mod attacks;
pub mod fen;
pub mod movegen;
pub mod position;
pub mod zobrist;

/// A set of squares, one bit per square.
pub type Bitboard = u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    #[inline]
    pub fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }

    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn from_index(i: usize) -> Color {
        if i == 0 {
            Color::White
        } else {
            Color::Black
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum PieceType {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl PieceType {
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn from_index(i: usize) -> PieceType {
        match i {
            0 => PieceType::Pawn,
            1 => PieceType::Knight,
            2 => PieceType::Bishop,
            3 => PieceType::Rook,
            4 => PieceType::Queen,
            _ => PieceType::King,
        }
    }
}

/// Special-move flags carried by a `Move`.
pub const FLAG_NORMAL: u8 = 0;
pub const FLAG_DOUBLE: u8 = 1;
pub const FLAG_CASTLE: u8 = 2;
pub const FLAG_EP: u8 = 3;

/// A packed chess move.
///
/// `promo` is 0 for non-promotions, otherwise the `PieceType` index of the
/// promotion piece (Knight=1, Bishop=2, Rook=3, Queen=4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub promo: u8,
    pub flag: u8,
}

impl Move {
    pub const NULL: Move = Move {
        from: 0,
        to: 0,
        promo: 0,
        flag: FLAG_NORMAL,
    };

    #[inline]
    pub fn new(from: u8, to: u8) -> Move {
        Move {
            from,
            to,
            promo: 0,
            flag: FLAG_NORMAL,
        }
    }

    #[inline]
    pub fn with_flag(from: u8, to: u8, flag: u8) -> Move {
        Move {
            from,
            to,
            promo: 0,
            flag,
        }
    }

    #[inline]
    pub fn is_null(&self) -> bool {
        self.from == self.to && self.promo == 0 && self.flag == FLAG_NORMAL
    }

    #[inline]
    pub fn promotion_piece(&self) -> Option<PieceType> {
        if self.promo == 0 {
            None
        } else {
            Some(PieceType::from_index(self.promo as usize))
        }
    }
}

#[inline]
pub fn file_of(sq: u8) -> u8 {
    sq & 7
}

#[inline]
pub fn rank_of(sq: u8) -> u8 {
    sq >> 3
}

pub const FILE_A: Bitboard = 0x0101_0101_0101_0101;
pub const FILE_H: Bitboard = 0x8080_8080_8080_8080;

pub fn square_name(sq: u8) -> String {
    let file = (b'a' + file_of(sq)) as char;
    let rank = (b'1' + rank_of(sq)) as char;
    format!("{}{}", file, rank)
}

pub fn parse_square(s: &str) -> Option<u8> {
    let bytes = s.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let file = bytes[0];
    let rank = bytes[1];
    if !(b'a'..=b'h').contains(&file) || !(b'1'..=b'8').contains(&rank) {
        return None;
    }
    Some((rank - b'1') * 8 + (file - b'a'))
}

pub fn move_to_uci(m: &Move) -> String {
    let mut s = square_name(m.from);
    s.push_str(&square_name(m.to));
    if m.promo != 0 {
        s.push(match m.promo {
            1 => 'n',
            2 => 'b',
            3 => 'r',
            _ => 'q',
        });
    }
    s
}

/// Decode the `PieceType` from a board code (0 = empty, 1..=12 = pieces).
#[inline]
pub fn code_kind(code: u8) -> PieceType {
    PieceType::from_index(((code - 1) % 6) as usize)
}

/// Decode the `Color` from a board code.
#[inline]
pub fn code_color(code: u8) -> Color {
    if code <= 6 {
        Color::White
    } else {
        Color::Black
    }
}
