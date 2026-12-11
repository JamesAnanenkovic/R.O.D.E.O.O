use rodeo::board::fen::parse_fen;
use rodeo::engine::evaluation::evaluate;

#[test]
fn startpos_is_balanced() {
    let pos = parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap();
    assert_eq!(evaluate(&pos), 0);
}

#[test]
fn extra_queen_is_positive_for_white() {
    let pos = parse_fen("4k3/8/8/8/8/8/8/3QK3 w - - 0 1").unwrap();
    assert!(evaluate(&pos) > 500, "eval was {}", evaluate(&pos));
}

#[test]
fn evaluation_is_side_to_move_relative() {
    let white = parse_fen("4k3/8/8/8/8/8/8/3QK3 w - - 0 1").unwrap();
    let black = parse_fen("4k3/8/8/8/8/8/8/3QK3 b - - 0 1").unwrap();
    assert!(evaluate(&white) > 0);
    assert!(evaluate(&black) < 0);
}
