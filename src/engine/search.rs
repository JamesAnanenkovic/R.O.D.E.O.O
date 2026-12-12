//! Iterative-deepening negamax search with alpha-beta, quiescence, PVS,
//! transposition table, killers and history ordering.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::board::movegen::{generate_legal, generate_pseudo};
use crate::board::position::Position;
use crate::board::{code_kind, Color, Move, PieceType, FLAG_EP};
use crate::engine::evaluation::{evaluate, PIECE_VALUE};
use crate::engine::ordering::{order_moves, History};
use crate::engine::time::SearchLimits;
use crate::engine::transposition::{Bound, TranspositionTable};

pub const INF: i32 = 1_000_000;
/// Mate scores are `MATE - ply_to_mate`.
pub const MATE: i32 = 300_000;
pub const MAX_PLY: usize = 128;
pub const MAX_MATE_PLY: i32 = MAX_PLY as i32;

#[inline]
fn is_mate_score(score: i32) -> bool {
    score.abs() >= MATE - MAX_MATE_PLY
}

/// Convert a node-relative mate score into the ply-independent form stored in
/// the transposition table, and back again.
#[inline]
fn score_to_tt(score: i32, ply: usize) -> i32 {
    if score >= MATE - MAX_MATE_PLY {
        score + ply as i32
    } else if score <= -MATE + MAX_MATE_PLY {
        score - ply as i32
    } else {
        score
    }
}

#[inline]
fn score_from_tt(score: i32, ply: usize) -> i32 {
    if score >= MATE - MAX_MATE_PLY {
        score - ply as i32
    } else if score <= -MATE + MAX_MATE_PLY {
        score + ply as i32
    } else {
        score
    }
}

#[inline]
fn mover_king_is_safe(pos: &Position, us: Color) -> bool {
    !pos.is_square_attacked(pos.king_square(us), pos.side)
}

#[inline]
fn has_non_pawn_material(pos: &Position, color: crate::board::Color) -> bool {
    let c = color.index();
    pos.pieces[c][PieceType::Knight.index()]
        | pos.pieces[c][PieceType::Bishop.index()]
        | pos.pieces[c][PieceType::Rook.index()]
        | pos.pieces[c][PieceType::Queen.index()]
        != 0
}

#[derive(Clone, Debug)]
pub struct SearchInfo {
    pub depth: i32,
    pub score: i32,
    pub nodes: u64,
    pub elapsed: Duration,
    pub best: Option<Move>,
    pub pv: Vec<Move>,
}

#[derive(Clone, Copy, Debug)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub depth: i32,
    pub nodes: u64,
    pub time_ms: u128,
}

pub struct Searcher {
    pub tt: TranspositionTable,
    pub killers: [[Move; 2]; MAX_PLY],
    pub history: History,
    pub nodes: u64,
    pub stop: Arc<AtomicBool>,
    pub deadline: Option<Instant>,
    pub stopped: bool,
    pub bum_mode: bool,
    /// True while a null-move search is active, to forbid consecutive nulls.
    null_move: bool,
    rng: u64,
}

impl Searcher {
    pub fn new() -> Searcher {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678_9ABC_DEF0)
            | 1;

        Searcher {
            tt: TranspositionTable::new(),
            killers: [[Move::NULL; 2]; MAX_PLY],
            history: [[[0; 64]; 64]; 2],
            nodes: 0,
            stop: Arc::new(AtomicBool::new(false)),
            deadline: None,
            stopped: false,
            bum_mode: false,
            null_move: false,
            rng: seed,
        }
    }

    pub fn search<F>(
        &mut self,
        pos: &mut Position,
        limits: &SearchLimits,
        mut on_info: F,
    ) -> SearchResult
    where
        F: FnMut(&SearchInfo),
    {
        self.nodes = 0;
        self.stopped = false;
        self.null_move = false;
        let start = Instant::now();
        self.deadline = limits.compute_deadline(pos.side, start);

        self.killers.fill([Move::NULL; 2]);
        self.history = [[[0; 64]; 64]; 2];

        let max_depth = limits.max_depth();
        let mut best_move: Option<Move> = None;
        let mut best_score = 0i32;
        let mut completed_depth = 0i32;
        let mut previous_score = 0i32;

        for depth in 1..=max_depth as i32 {
            let mut window = 25i32;
            let mut alpha = -INF;
            let mut beta = INF;
            if depth >= 4 && completed_depth > 0 {
                alpha = (previous_score - window).max(-INF);
                beta = (previous_score + window).min(INF);
            }

            let (score, mv, pv) = loop {
                let (mut score, mv, pv) = self.search_root(pos, depth, alpha, beta);
                if self.stopped {
                    break (score, mv, pv);
                }

                if score <= alpha && alpha > -INF {
                    beta = (alpha + beta) / 2;
                    alpha = (score - window).max(-INF);
                    window = (window * 2).min(INF);
                    continue;
                }
                if score >= beta && beta < INF {
                    beta = (score + window).min(INF);
                    window = (window * 2).min(INF);
                    continue;
                }

                score = score.clamp(-INF, INF);
                break (score, mv, pv);
            };

            if self.stopped {
                break;
            }

            if let Some(m) = mv {
                best_move = Some(m);
            }
            best_score = score;
            previous_score = score;
            completed_depth = depth;

            on_info(&SearchInfo {
                depth,
                score,
                nodes: self.nodes,
                elapsed: start.elapsed(),
                best: best_move,
                pv,
            });

            // Stop early on a forced mate.
            if is_mate_score(score) {
                break;
            }

            if self.time_up() {
                break;
            }
        }

        if best_move.is_none() {
            let legal = generate_legal(pos);
            best_move = legal.first().copied();
        }

        if self.bum_mode {
            if let Some(m) = self.maybe_bum(pos) {
                best_move = Some(m);
            }
        }

        SearchResult {
            best_move,
            score: best_score,
            depth: completed_depth,
            nodes: self.nodes,
            time_ms: start.elapsed().as_millis(),
        }
    }

    fn time_up(&self) -> bool {
        if self.stop.load(Ordering::Relaxed) {
            return true;
        }
        if let Some(dl) = self.deadline {
            if Instant::now() >= dl {
                return true;
            }
        }
        false
    }

    fn should_stop(&mut self) -> bool {
        if self.stopped {
            return true;
        }
        if self.time_up() {
            self.stopped = true;
            return true;
        }
        false
    }

    fn search_root(
        &mut self,
        pos: &mut Position,
        depth: i32,
        mut alpha: i32,
        beta: i32,
    ) -> (i32, Option<Move>, Vec<Move>) {
        let us = pos.side;
        let mut moves = Vec::with_capacity(64);
        generate_pseudo(pos, &mut moves);
        if moves.is_empty() {
            let score = if pos.in_check(us) { -MATE } else { 0 };
            return (score, None, Vec::new());
        }

        let tt_move = self.tt.probe(pos.hash).map(|e| e.best);
        let k1 = self.killers[0][0];
        let k2 = self.killers[0][1];
        order_moves(pos, &mut moves, tt_move, k1, k2, &self.history, us.index());

        let original_alpha = alpha;
        let in_check = pos.in_check(us);
        let child_depth = if in_check && (2..12).contains(&depth) {
            depth
        } else {
            depth - 1
        };

        let mut best_move = Move::NULL;
        let mut best_score = -INF;
        let mut best_line: Vec<Move> = Vec::new();
        let mut child: Vec<Move> = Vec::new();
        let mut searched = 0usize;

        for mv in moves.iter() {
            let undo = pos.make_move(*mv);
            if !mover_king_is_safe(pos, us) {
                pos.unmake_move(*mv, undo);
                continue;
            }

            let score = if searched == 0 {
                -self.negamax(pos, child_depth, -beta, -alpha, 1, &mut child)
            } else {
                let s = -self.negamax(pos, child_depth, -alpha - 1, -alpha, 1, &mut child);
                if s > alpha && s < beta && !self.stopped {
                    child.clear();
                    -self.negamax(pos, child_depth, -beta, -alpha, 1, &mut child)
                } else {
                    s
                }
            };
            pos.unmake_move(*mv, undo);

            if self.stopped {
                break;
            }
            searched += 1;

            if score > best_score {
                best_score = score;
                best_move = *mv;
                best_line.clear();
                best_line.push(*mv);
                best_line.extend(child.iter().copied());
                if score > alpha {
                    alpha = score;
                }
                if alpha >= beta {
                    break;
                }
            }
        }

        if searched == 0 {
            let score = if pos.in_check(us) { -MATE } else { 0 };
            return (score, None, Vec::new());
        }

        if !self.stopped && best_score.abs() < MATE - MAX_PLY as i32 {
            let bound = if best_score <= original_alpha {
                Bound::Upper
            } else if best_score >= beta {
                Bound::Lower
            } else {
                Bound::Exact
            };
            self.tt.store(
                pos.hash,
                best_move,
                score_to_tt(best_score, 0),
                depth as i16,
                bound as u8,
            );
        }

        (best_score, Some(best_move), best_line)
    }

    fn negamax(
        &mut self,
        pos: &mut Position,
        depth: i32,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        pv: &mut Vec<Move>,
    ) -> i32 {
        pv.clear();

        if self.should_stop() {
            return 0;
        }
        self.nodes += 1;

        if ply > 0
            && (pos.halfmove >= 100
                || (!self.null_move && pos.is_repetition())
                || pos.insufficient_material())
        {
            return 0;
        }

        let mut tt_move = None;
        if let Some(e) = self.tt.probe(pos.hash) {
            tt_move = Some(e.best);
            if e.depth as i32 >= depth {
                let b = e.bound;
                let tt_score = score_from_tt(e.score, ply);
                let cutoff = b == Bound::Exact as u8
                    || (b == Bound::Lower as u8 && tt_score >= beta)
                    || (b == Bound::Upper as u8 && tt_score <= alpha);
                if cutoff {
                    return tt_score;
                }
            }
        }

        if depth <= 0 {
            return self.quiescence(pos, alpha, beta, ply, pv);
        }

        let in_check = pos.in_check(pos.side);
        let mut child: Vec<Move> = Vec::new();

        // Null-move pruning: if we are doing well and have non-pawn material,
        // give the opponent a free move. If they still cannot reach beta, the
        // position is almost certainly a fail-high.
        if !in_check
            && depth >= 3
            && !self.null_move
            && !is_mate_score(beta)
            && has_non_pawn_material(pos, pos.side)
        {
            let static_eval = evaluate(pos);
            if static_eval >= beta {
                let reduction = 2 + depth / 4;
                let undo = pos.make_null();
                self.null_move = true;
                let score = -self.negamax(
                    pos,
                    (depth - 1 - reduction).max(0),
                    -beta,
                    -beta + 1,
                    ply + 1,
                    &mut child,
                );
                self.null_move = false;
                pos.unmake_null(undo);
                if self.stopped {
                    return 0;
                }
                if score >= beta {
                    return beta;
                }
            }
        }

        let us = pos.side;
        let mut moves = Vec::with_capacity(64);
        generate_pseudo(pos, &mut moves);
        if moves.is_empty() {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }

        let k1 = self.killers[ply][0];
        let k2 = self.killers[ply][1];
        order_moves(pos, &mut moves, tt_move, k1, k2, &self.history, us.index());

        let extension = if in_check && depth >= 2 && ply < 32 {
            1
        } else {
            0
        };
        let mut best_score = -INF;
        let mut best_move = Move::NULL;
        let mut bound = Bound::Upper as u8;
        let mut searched = 0usize;

        for mv in moves.iter() {
            let quiet = pos.board[mv.to as usize] == 0 && mv.flag != FLAG_EP && mv.promo == 0;

            let undo = pos.make_move(*mv);
            if !mover_king_is_safe(pos, us) {
                pos.unmake_move(*mv, undo);
                continue;
            }

            let gives_check = pos.in_check(pos.side);
            let mut child_depth = depth - 1 + extension;
            if child_depth < 0 {
                child_depth = 0;
            }

            let score = if searched == 0 {
                -self.negamax(pos, child_depth, -beta, -alpha, ply + 1, &mut child)
            } else {
                let mut reduction = 0;
                if quiet && depth >= 3 && searched >= 3 && !in_check && !gives_check {
                    reduction = 1 + if depth >= 6 && searched >= 8 { 1 } else { 0 };
                    reduction = reduction.min(depth - 2).max(0);
                }

                let reduced_depth = (child_depth - reduction).max(0);
                let mut s =
                    -self.negamax(pos, reduced_depth, -alpha - 1, -alpha, ply + 1, &mut child);
                if s > alpha && reduction > 0 && !self.stopped {
                    child.clear();
                    s = -self.negamax(pos, child_depth, -alpha - 1, -alpha, ply + 1, &mut child);
                }
                if s > alpha && s < beta && !self.stopped {
                    child.clear();
                    s = -self.negamax(pos, child_depth, -beta, -alpha, ply + 1, &mut child);
                }
                s
            };
            pos.unmake_move(*mv, undo);

            if self.stopped {
                return best_score;
            }
            searched += 1;

            if score > best_score {
                best_score = score;
                best_move = *mv;

                if score > alpha {
                    alpha = score;
                    bound = Bound::Exact as u8;
                    pv.clear();
                    pv.push(*mv);
                    pv.extend(child.iter().copied());
                }

                if alpha >= beta {
                    bound = Bound::Lower as u8;
                    if quiet {
                        self.killers[ply][1] = self.killers[ply][0];
                        self.killers[ply][0] = *mv;
                        let side = pos.side.index();
                        self.bump_history(side, mv, depth);
                    }
                    break;
                }
            }
        }

        if searched == 0 {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }

        if !self.stopped && best_score.abs() < MATE - MAX_PLY as i32 {
            self.tt.store(
                pos.hash,
                best_move,
                score_to_tt(best_score, ply),
                depth as i16,
                bound,
            );
        }

        best_score
    }

    fn quiescence(
        &mut self,
        pos: &mut Position,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        pv: &mut Vec<Move>,
    ) -> i32 {
        pv.clear();

        if self.should_stop() {
            return 0;
        }
        self.nodes += 1;

        if ply >= MAX_PLY {
            return if pos.in_check(pos.side) {
                -MATE + ply as i32
            } else {
                evaluate(pos)
            };
        }

        let in_check = pos.in_check(pos.side);
        let stand_pat = if in_check { -INF } else { evaluate(pos) };

        if !in_check {
            if stand_pat >= beta {
                return stand_pat;
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        let us = pos.side;
        let mut moves = Vec::with_capacity(64);
        generate_pseudo(pos, &mut moves);
        if moves.is_empty() {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }

        if !in_check {
            moves.retain(|m| pos.board[m.to as usize] != 0 || m.flag == FLAG_EP || m.promo != 0);
            if moves.is_empty() {
                return stand_pat;
            }
        }

        order_moves(
            pos,
            &mut moves,
            None,
            Move::NULL,
            Move::NULL,
            &self.history,
            us.index(),
        );

        let mut best = stand_pat;
        let mut child: Vec<Move> = Vec::new();
        let mut searched = 0usize;

        for mv in moves {
            if !in_check {
                let gain = if mv.flag == FLAG_EP {
                    PIECE_VALUE[PieceType::Pawn.index()]
                } else if mv.promo != 0 {
                    PIECE_VALUE[mv.promo as usize]
                } else {
                    PIECE_VALUE[code_kind(pos.board[mv.to as usize]).index()]
                };
                if stand_pat + gain + 200 < alpha {
                    continue;
                }
            }

            let undo = pos.make_move(mv);
            if !mover_king_is_safe(pos, us) {
                pos.unmake_move(mv, undo);
                continue;
            }

            let score = -self.quiescence(pos, -beta, -alpha, ply + 1, &mut child);
            pos.unmake_move(mv, undo);

            if self.stopped {
                return best;
            }
            searched += 1;

            if score > best {
                best = score;
            }
            if score > alpha {
                alpha = score;
                pv.clear();
                pv.push(mv);
                pv.extend(child.iter().copied());
            }
            if alpha >= beta {
                break;
            }
        }

        if in_check && searched == 0 {
            return -MATE + ply as i32;
        }

        best
    }

    fn bump_history(&mut self, side: usize, mv: &Move, depth: i32) {
        let bonus = (depth * depth).clamp(0, 400);
        let h = &mut self.history[side][mv.from as usize][mv.to as usize];
        *h = (*h + bonus).clamp(-100_000, 100_000);
    }

    fn next_random(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    fn maybe_bum(&mut self, pos: &mut Position) -> Option<Move> {
        let r = self.next_random();
        if r % 100 < 30 {
            let moves = generate_legal(pos);
            if !moves.is_empty() {
                let idx = (self.next_random() as usize) % moves.len();
                return Some(moves[idx]);
            }
        }
        None
    }
}

impl Default for Searcher {
    fn default() -> Self {
        Self::new()
    }
}

/// Material-only helper kept for callers that want a quick static score.
pub fn static_score(pos: &Position) -> i32 {
    let mut score = 0;
    for (c, pieces) in pos.pieces.iter().enumerate() {
        for (k, &bb) in pieces.iter().enumerate() {
            if k == PieceType::King.index() {
                continue;
            }
            let sign = if c == 0 { 1 } else { -1 };
            score += bb.count_ones() as i32 * crate::engine::evaluation::PIECE_VALUE[k] * sign;
        }
    }
    if pos.side == crate::board::Color::Black {
        -score
    } else {
        score
    }
}
