use rodeo::board::position::Position;
use rodeo::board::{Color, PieceType};

pub const PAWN_VALUE: i32 = 1;
pub const KNIGHT_VALUE: i32 = 3;
pub const BISHOP_VALUE: i32 = 3;
pub const ROOK_VALUE: i32 = 5;
pub const QUEEN_VALUE: i32 = 9;

pub fn piece_value(kind: PieceType) -> i32 {
    match kind {
        PieceType::Pawn => PAWN_VALUE,
        PieceType::Knight => KNIGHT_VALUE,
        PieceType::Bishop => BISHOP_VALUE,
        PieceType::Rook => ROOK_VALUE,
        PieceType::Queen => QUEEN_VALUE,
        PieceType::King => 0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Material {
    pub white: i32,
    pub black: i32,
}

impl Material {
    pub fn from_position(position: &Position) -> Self {
        let mut material = Self::default();
        for (color, side) in [
            (Color::White, &mut material.white),
            (Color::Black, &mut material.black),
        ] {
            for (kind, count) in position.pieces[color.index()].iter().enumerate() {
                *side += piece_value(PieceType::from_index(kind)) * count.count_ones() as i32;
            }
        }
        material
    }

    pub fn for_color(self, color: Color) -> i32 {
        match color {
            Color::White => self.white,
            Color::Black => self.black,
        }
    }

    pub fn advantage(self, perspective: Color) -> i32 {
        match perspective {
            Color::White => self.white - self.black,
            Color::Black => self.black - self.white,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodeo::board::fen::parse_fen;

    #[test]
    fn start_position_is_balanced() {
        let material = Material::from_position(&Position::startpos());
        assert_eq!(material.white, 39);
        assert_eq!(material.black, 39);
        assert_eq!(material.advantage(Color::White), 0);
        assert_eq!(material.advantage(Color::Black), 0);
    }

    #[test]
    fn material_is_from_requested_perspective() {
        let position = parse_fen("4k3/8/8/8/8/8/8/4KQ2 w - - 0 1").unwrap();
        let material = Material::from_position(&position);
        assert_eq!(material.advantage(Color::White), QUEEN_VALUE);
        assert_eq!(material.advantage(Color::Black), -QUEEN_VALUE);
    }
}
