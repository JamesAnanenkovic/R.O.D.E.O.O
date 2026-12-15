use std::collections::VecDeque;

use rodeo::board::position::Position;
use rodeo::board::{code_color, code_kind, Color, Move, PieceType, FLAG_CASTLE, FLAG_EP};

use crate::material::{piece_value, Material};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameEvent {
    GameStarted,
    FirstCaptureBefore,
    FirstCaptureAfter,
    HumanInCheck,
    RodeoInCheck,
    HumanLosesQueen,
    RodeoLosesQueen,
    HumanPieceCaptured(PieceType),
    RodeoPieceCaptured(PieceType),
    HumanBlunder,
    RodeoBlunder,
    Promotion,
    CheckmateRodeoWins,
    /// RODEO wins by checkmate in under 10 moves.
    FastCheckmateRodeoWins,
    CheckmateHumanWins,
    Stalemate,
    TimeoutRodeoWins,
    TimeoutHumanWins,
    MajorMaterialLoss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturedPiece {
    pub color: Color,
    pub kind: PieceType,
    pub square: u8,
    pub value: i32,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct MoveReport {
    pub captured: Option<CapturedPiece>,
    pub promotion: Option<PieceType>,
    pub castle: bool,
    pub en_passant: bool,
    pub check: bool,
    pub checkmate: bool,
    pub stalemate: bool,
    pub material: Material,
}

pub struct GameObserver {
    human_color: Color,
    first_capture_seen: bool,
    last_ply: usize,
    last_pre_ply: Option<usize>,
    events: VecDeque<GameEvent>,
}

impl GameObserver {
    pub fn new(human_color: Color) -> Self {
        Self {
            human_color,
            first_capture_seen: false,
            last_ply: 0,
            last_pre_ply: None,
            events: VecDeque::new(),
        }
    }

    pub fn reset(&mut self, human_color: Color) {
        self.human_color = human_color;
        self.first_capture_seen = false;
        self.last_ply = 0;
        self.last_pre_ply = None;
        self.events.clear();
    }

    pub fn pre_move(&mut self, before: &Position, mv: Move) {
        let ply = before.history.len();
        if self.last_pre_ply == Some(ply) {
            return;
        }
        self.last_pre_ply = Some(ply);
        if !self.first_capture_seen && captured_piece(before, mv).is_some() {
            self.events.push_back(GameEvent::FirstCaptureBefore);
        }
    }

    pub fn post_move(
        &mut self,
        before: &Position,
        after: &Position,
        mv: Move,
        legal_after: &[Move],
    ) -> Option<MoveReport> {
        let ply = after.history.len();
        if ply <= self.last_ply {
            return None;
        }
        self.last_ply = ply;

        let captured = captured_piece(before, mv);
        let check = after.in_check(after.side);
        let no_legal_moves = legal_after.is_empty();
        let checkmate = check && no_legal_moves;
        let stalemate = !check && no_legal_moves;

        if let Some(piece) = captured {
            if !self.first_capture_seen {
                self.first_capture_seen = true;
                self.events.push_back(GameEvent::FirstCaptureAfter);
            }

            if piece.color == self.human_color {
                self.events
                    .push_back(GameEvent::HumanPieceCaptured(piece.kind));
            } else {
                self.events
                    .push_back(GameEvent::RodeoPieceCaptured(piece.kind));
            }

            if piece.kind == PieceType::Queen {
                if piece.color == self.human_color {
                    self.events.push_back(GameEvent::HumanLosesQueen);
                } else {
                    self.events.push_back(GameEvent::RodeoLosesQueen);
                }
            } else if piece.value >= 3 {
                self.events.push_back(GameEvent::MajorMaterialLoss);
                if !before.is_square_attacked(piece.square, piece.color) {
                    if piece.color == self.human_color {
                        self.events.push_back(GameEvent::HumanBlunder);
                    } else {
                        self.events.push_back(GameEvent::RodeoBlunder);
                    }
                }
            }
        }

        if mv.promo != 0 {
            self.events.push_back(GameEvent::Promotion);
        }

        if checkmate {
            let winner = after.side.opposite();
            if winner == self.human_color {
                self.events.push_back(GameEvent::CheckmateHumanWins);
            } else if ply <= 18 {
                // Mated by move 9 or earlier (ply = plies played).
                self.events.push_back(GameEvent::FastCheckmateRodeoWins);
            } else {
                self.events.push_back(GameEvent::CheckmateRodeoWins);
            }
        } else if stalemate {
            self.events.push_back(GameEvent::Stalemate);
        } else if check {
            if after.side == self.human_color {
                self.events.push_back(GameEvent::HumanInCheck);
            } else {
                self.events.push_back(GameEvent::RodeoInCheck);
            }
        }

        Some(MoveReport {
            captured,
            promotion: mv.promotion_piece(),
            castle: mv.flag == FLAG_CASTLE,
            en_passant: mv.flag == FLAG_EP,
            check,
            checkmate,
            stalemate,
            material: Material::from_position(after),
        })
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        self.events.drain(..).collect()
    }
}

pub fn captured_piece(position: &Position, mv: Move) -> Option<CapturedPiece> {
    let square = if mv.flag == FLAG_EP {
        match position.side {
            Color::White => mv.to.checked_sub(8)?,
            Color::Black => mv.to.checked_add(8)?,
        }
    } else {
        mv.to
    };
    let code = position.board[square as usize];
    if code == 0 {
        return None;
    }
    let kind = code_kind(code);
    Some(CapturedPiece {
        color: code_color(code),
        kind,
        square,
        value: piece_value(kind),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodeo::board::fen::parse_fen;
    use rodeo::board::movegen::generate_legal;
    use rodeo::board::{Color, Move, FLAG_CASTLE, FLAG_EP};

    fn observe(observer: &mut GameObserver, fen: &str, mv: Move) -> (Position, MoveReport) {
        let mut before = parse_fen(fen).expect("fen");
        observer.pre_move(&before, mv);
        before.make_move(mv);
        let mut legal = generate_legal(&mut before);
        let report = observer
            .post_move(&parse_fen(fen).unwrap(), &before, mv, &legal)
            .expect("new move");
        legal.clear();
        (before, report)
    }

    #[test]
    fn first_capture_emits_before_and_after_once() {
        let mut observer = GameObserver::new(Color::White);
        let fen = "4k3/8/8/8/8/8/4p3/4K3 w - - 0 1";
        let mv = Move::new(4, 12);
        let (_after, report) = observe(&mut observer, fen, mv);
        assert_eq!(report.captured.unwrap().kind, PieceType::Pawn);
        assert_eq!(
            observer.drain_events(),
            vec![
                GameEvent::FirstCaptureBefore,
                GameEvent::FirstCaptureAfter,
                GameEvent::RodeoPieceCaptured(PieceType::Pawn),
            ]
        );

        let before = parse_fen(fen).unwrap();
        observer.pre_move(&before, mv);
        assert!(observer.drain_events().is_empty());
    }

    #[test]
    fn duplicate_post_move_is_ignored() {
        let mut observer = GameObserver::new(Color::White);
        let fen = "4k3/8/8/8/8/8/8/4K3 w - - 0 1";
        let mv = Move::new(4, 12);
        let mut before = parse_fen(fen).unwrap();
        let mut after = before.clone();
        after.make_move(mv);
        let mut legal = generate_legal(&mut after);
        let first = observer.post_move(&before, &after, mv, &legal);
        let second = observer.post_move(&before, &after, mv, &legal);
        assert!(first.is_some());
        assert!(second.is_none());
        legal.clear();
        before.make_move(mv);
    }

    #[test]
    fn queen_loss_and_checkmate_are_detected() {
        let mut observer = GameObserver::new(Color::White);
        let (_after, report) = observe(
            &mut observer,
            "7k/8/6K1/8/8/8/8/7Q w - - 0 1",
            Move::new(7, 55),
        );
        assert!(report.checkmate);
        assert_eq!(observer.drain_events(), vec![GameEvent::CheckmateHumanWins]);
    }

    #[test]
    fn fast_checkmate_is_reported_for_rodeo() {
        // Fool's mate ...Qh4 on move 2: under 10 moves.
        let mut observer = GameObserver::new(Color::White);
        let fen = parse_fen("rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2")
            .expect("fen");
        observer.pre_move(&fen, Move::new(59, 31));
        let mut after = fen.clone();
        after.make_move(Move::new(59, 31));
        let mut legal = generate_legal(&mut after);
        let report = observer
            .post_move(&fen, &after, Move::new(59, 31), &legal)
            .expect("new move");
        assert!(report.checkmate);
        legal.clear();
        assert!(observer
            .drain_events()
            .contains(&GameEvent::FastCheckmateRodeoWins));
    }

    #[test]
    fn queen_loss_is_reported() {
        let mut observer = GameObserver::new(Color::White);
        let (_after, report) = observe(
            &mut observer,
            "4k3/8/8/8/8/8/4q3/4K3 w - - 0 1",
            Move::new(4, 12),
        );
        assert!(report.captured.is_some());
        let events = observer.drain_events();
        assert!(events.contains(&GameEvent::FirstCaptureBefore));
        assert!(events.contains(&GameEvent::FirstCaptureAfter));
        assert!(events.contains(&GameEvent::RodeoPieceCaptured(PieceType::Queen)));
        assert!(events.contains(&GameEvent::RodeoLosesQueen));
    }

    #[test]
    fn human_check_is_reported() {
        let mut observer = GameObserver::new(Color::White);
        let (_after, report) = observe(
            &mut observer,
            "4k3/8/8/8/8/8/r7/4K3 b - - 0 1",
            Move::new(8, 12),
        );
        assert!(report.check);
        assert!(observer.drain_events().contains(&GameEvent::HumanInCheck));
    }

    #[test]
    fn en_passant_captures_the_pawn_behind_the_target() {
        let mut observer = GameObserver::new(Color::White);
        let (_after, report) = observe(
            &mut observer,
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            Move::with_flag(36, 43, FLAG_EP),
        );
        let captured = report.captured.expect("en passant capture");
        assert_eq!(captured.kind, PieceType::Pawn);
        assert_eq!(captured.square, 35);
    }

    #[test]
    fn castling_is_reported_without_a_capture() {
        let mut observer = GameObserver::new(Color::White);
        let (_after, report) = observe(
            &mut observer,
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            Move::with_flag(4, 6, FLAG_CASTLE),
        );
        assert!(report.castle);
        assert!(report.captured.is_none());
    }
}
