//! Parsing of UCI command arguments.

use crate::board::movegen::generate_legal;
use crate::board::position::Position;
use crate::board::{
    code_kind, parse_square, PieceType, FLAG_CASTLE, FLAG_DOUBLE, FLAG_EP, FLAG_NORMAL,
};
use crate::engine::time::SearchLimits;

pub fn parse_go(args: &[&str]) -> SearchLimits {
    let mut limits = SearchLimits::default();
    let mut i = 0;

    while i < args.len() {
        let token = args[i];
        let value = args.get(i + 1).and_then(|s| s.parse::<u64>().ok());

        match token {
            "depth" => {
                limits.depth = value.map(|v| v as u32);
                i += 2;
            }
            "movetime" => {
                limits.movetime = value;
                i += 2;
            }
            "wtime" => {
                limits.wtime = value;
                i += 2;
            }
            "btime" => {
                limits.btime = value;
                i += 2;
            }
            "winc" => {
                limits.winc = value;
                i += 2;
            }
            "binc" => {
                limits.binc = value;
                i += 2;
            }
            "movestogo" => {
                limits.movestogo = value;
                i += 2;
            }
            "infinite" => {
                limits.infinite = true;
                i += 1;
            }
            "ponder" => {
                i += 1;
            }
            "searchmoves" => {
                // Not implemented; consume the rest of the line.
                break;
            }
            _ => {
                i += 1;
            }
        }
    }

    limits
}

/// Parse a UCI move string and validate it against the legal move list.
pub fn parse_uci_move(pos: &mut Position, text: &str) -> Option<crate::board::Move> {
    if text.len() < 4 {
        return None;
    }
    let from = parse_square(&text[0..2])?;
    let to = parse_square(&text[2..4])?;

    let promo = if text.len() >= 5 {
        match text.as_bytes()[4] {
            b'n' => 1,
            b'b' => 2,
            b'r' => 3,
            b'q' => 4,
            _ => 0,
        }
    } else {
        0
    };

    let code = pos.board[from as usize];
    if code == 0 {
        return None;
    }
    let kind = code_kind(code);

    let mut flag = FLAG_NORMAL;
    if kind == PieceType::Pawn {
        if pos.ep == Some(to) {
            flag = FLAG_EP;
        } else if (from as i32 - to as i32).abs() == 16 {
            flag = FLAG_DOUBLE;
        }
    } else if kind == PieceType::King {
        let file_diff = (from as i32 & 7) - (to as i32 & 7);
        if file_diff.abs() == 2 {
            flag = FLAG_CASTLE;
        }
    }

    let legal = generate_legal(pos);
    legal
        .into_iter()
        .find(|m| m.from == from && m.to == to && m.promo == promo && m.flag == flag)
}
