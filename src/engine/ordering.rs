//! Move ordering: TT move, promotions, MVV-LVA captures, killers, history.

use crate::board::position::Position;
use crate::board::{code_kind, Move, PieceType, FLAG_EP};
use crate::engine::evaluation::PIECE_VALUE;

pub type History = [[[i32; 64]; 64]; 2];

pub fn score_move(
    pos: &Position,
    mv: &Move,
    tt_move: Option<Move>,
    killer1: Move,
    killer2: Move,
    history: &History,
    side: usize,
) -> i32 {
    if let Some(t) = tt_move {
        if t == *mv && !t.is_null() {
            return 1_000_000;
        }
    }

    let is_capture = pos.board[mv.to as usize] != 0 || mv.flag == FLAG_EP;

    if mv.promo != 0 {
        let promo_value = PIECE_VALUE[mv.promo as usize];
        return 900_000 + promo_value + if is_capture { 10_000 } else { 0 };
    }

    if is_capture {
        let victim = if mv.flag == FLAG_EP {
            PieceType::Pawn.index()
        } else {
            code_kind(pos.board[mv.to as usize]).index()
        };
        let attacker = code_kind(pos.board[mv.from as usize]).index();
        return 800_000 + PIECE_VALUE[victim] * 10 - PIECE_VALUE[attacker];
    }

    if !killer1.is_null() && killer1 == *mv {
        return 700_000;
    }
    if !killer2.is_null() && killer2 == *mv {
        return 690_000;
    }

    history[side][mv.from as usize][mv.to as usize]
}

pub fn order_moves(
    pos: &Position,
    moves: &mut [Move],
    tt_move: Option<Move>,
    killer1: Move,
    killer2: Move,
    history: &History,
    side: usize,
) {
    moves.sort_by_cached_key(|mv| -score_move(pos, mv, tt_move, killer1, killer2, history, side));
}
