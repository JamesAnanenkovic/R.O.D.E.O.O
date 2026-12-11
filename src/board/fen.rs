//! FEN parsing and serialisation.

use super::position::{
    piece_char, Position, BLACK_KING_SIDE, BLACK_QUEEN_SIDE, WHITE_KING_SIDE, WHITE_QUEEN_SIDE,
};
use super::{parse_square, square_name, Color, PieceType};

pub fn parse_fen(fen: &str) -> Result<Position, String> {
    let mut parts = fen.split_whitespace();
    let board = parts.next().ok_or("FEN: missing board field")?;
    let side = parts.next().unwrap_or("w");
    let castling = parts.next().unwrap_or("-");
    let ep = parts.next().unwrap_or("-");
    let halfmove = parts.next().unwrap_or("0");
    let fullmove = parts.next().unwrap_or("1");

    let mut pos = Position::empty();

    let mut rank: i32 = 7;
    let mut file: i32 = 0;
    for ch in board.chars() {
        match ch {
            '/' => {
                if file != 8 {
                    return Err(format!("FEN: rank {} has {} files", rank + 1, file));
                }
                rank -= 1;
                file = 0;
                if rank < 0 {
                    return Err("FEN: too many ranks".to_string());
                }
            }
            '1'..='8' => {
                file += ch.to_digit(10).unwrap() as i32;
                if file > 8 {
                    return Err("FEN: rank overflows".to_string());
                }
            }
            _ => {
                let color = if ch.is_ascii_uppercase() {
                    Color::White
                } else {
                    Color::Black
                };
                let kind = match ch.to_ascii_lowercase() {
                    'p' => PieceType::Pawn,
                    'n' => PieceType::Knight,
                    'b' => PieceType::Bishop,
                    'r' => PieceType::Rook,
                    'q' => PieceType::Queen,
                    'k' => PieceType::King,
                    _ => return Err(format!("FEN: invalid piece '{}'", ch)),
                };
                if rank < 0 || file > 7 {
                    return Err("FEN: piece outside board".to_string());
                }
                pos.put_piece(color, kind, (rank * 8 + file) as u8);
                file += 1;
            }
        }
    }

    if rank != 0 || file != 8 {
        return Err("FEN: wrong number of ranks or files".to_string());
    }

    pos.side = match side {
        "w" => Color::White,
        "b" => Color::Black,
        _ => return Err(format!("FEN: invalid side '{}'", side)),
    };

    pos.castling = parse_castling(castling)?;

    pos.ep = if ep == "-" {
        None
    } else {
        Some(parse_square(ep).ok_or_else(|| format!("FEN: invalid ep square '{}'", ep))?)
    };

    pos.halfmove = halfmove
        .parse()
        .map_err(|_| "FEN: invalid halfmove clock".to_string())?;
    pos.fullmove = fullmove
        .parse()
        .map_err(|_| "FEN: invalid fullmove number".to_string())?;

    let white_kings = pos.pieces[Color::White.index()][PieceType::King.index()].count_ones();
    let black_kings = pos.pieces[Color::Black.index()][PieceType::King.index()].count_ones();
    if white_kings != 1 || black_kings != 1 {
        return Err("FEN: position must contain exactly one king per side".to_string());
    }

    pos.recompute_hash();
    Ok(pos)
}

fn parse_castling(s: &str) -> Result<u8, String> {
    if s == "-" {
        return Ok(0);
    }
    let mut rights = 0u8;
    for ch in s.chars() {
        rights |= match ch {
            'K' => WHITE_KING_SIDE,
            'Q' => WHITE_QUEEN_SIDE,
            'k' => BLACK_KING_SIDE,
            'q' => BLACK_QUEEN_SIDE,
            _ => return Err(format!("FEN: invalid castling field '{}'", s)),
        };
    }
    Ok(rights)
}

pub fn to_fen(pos: &Position) -> String {
    let mut out = String::new();

    for rank in (0..8).rev() {
        let mut empty = 0;
        for file in 0..8 {
            let code = pos.board[(rank * 8 + file) as usize];
            if code == 0 {
                empty += 1;
            } else {
                if empty > 0 {
                    out.push_str(&empty.to_string());
                    empty = 0;
                }
                out.push(piece_char(code));
            }
        }
        if empty > 0 {
            out.push_str(&empty.to_string());
        }
        if rank > 0 {
            out.push('/');
        }
    }

    out.push(' ');
    out.push(if pos.side == Color::White { 'w' } else { 'b' });
    out.push(' ');

    if pos.castling == 0 {
        out.push('-');
    } else {
        if pos.castling & WHITE_KING_SIDE != 0 {
            out.push('K');
        }
        if pos.castling & WHITE_QUEEN_SIDE != 0 {
            out.push('Q');
        }
        if pos.castling & BLACK_KING_SIDE != 0 {
            out.push('k');
        }
        if pos.castling & BLACK_QUEEN_SIDE != 0 {
            out.push('q');
        }
    }

    out.push(' ');
    match pos.ep {
        Some(sq) => out.push_str(&square_name(sq)),
        None => out.push('-'),
    }
    out.push(' ');
    out.push_str(&pos.halfmove.to_string());
    out.push(' ');
    out.push_str(&pos.fullmove.to_string());

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startpos_roundtrip() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let pos = parse_fen(fen).unwrap();
        assert_eq!(to_fen(&pos), fen);
    }

    #[test]
    fn kiwipete_roundtrip() {
        let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let pos = parse_fen(fen).unwrap();
        assert_eq!(to_fen(&pos), fen);
    }
}
