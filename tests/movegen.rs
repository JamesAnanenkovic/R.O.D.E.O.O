use rodeo::board::fen::parse_fen;
use rodeo::board::move_to_uci;
use rodeo::board::movegen::generate_legal;
use rodeo::board::Color;
use rodeo::uci::commands::parse_uci_move;

fn moves(fen: &str) -> Vec<String> {
    let mut pos = parse_fen(fen).expect("valid fen");
    let mut list: Vec<String> = generate_legal(&mut pos).iter().map(move_to_uci).collect();
    list.sort();
    list
}

#[test]
fn startpos_has_twenty_moves() {
    let list = moves("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    assert_eq!(list.len(), 20);
    assert!(list.contains(&"e2e4".to_string()));
    assert!(list.contains(&"g1f3".to_string()));
}

#[test]
fn cannot_castle_through_attacked_square() {
    // Black rook on f8 controls f1, so white may not castle kingside.
    let list = moves("k4r2/8/8/8/8/8/8/4K2R w K - 0 1");
    assert!(!list.contains(&"e1g1".to_string()));
    // But the king may still step to f1? No: f1 is attacked by the rook.
    assert!(!list.contains(&"e1f1".to_string()));
}

#[test]
fn castling_available_when_safe() {
    let list = moves("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1");
    assert!(list.contains(&"e1g1".to_string()));
    assert!(list.contains(&"e1c1".to_string()));
}

#[test]
fn en_passant_is_generated() {
    let list = moves("rnbqkbnr/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3");
    assert!(list.contains(&"e5d6".to_string()));
}

#[test]
fn en_passant_cannot_expose_own_king() {
    // exd3 e.p. would clear the fourth rank and expose the black king on a4
    // to the white queen on h4, so it is illegal.
    let list = moves("8/8/8/8/k2Pp2Q/8/8/4K3 b - d3 0 1");
    assert!(!list.contains(&"e4d3".to_string()));
}

#[test]
fn promotions_produce_four_choices() {
    let mut pos = parse_fen("7k/P7/8/8/8/8/8/K7 w - - 0 1").unwrap();
    let legal = generate_legal(&mut pos);
    let promos: Vec<_> = legal
        .iter()
        .filter(|m| m.from == 48 && m.to == 56 && m.promo != 0)
        .collect();
    assert_eq!(promos.len(), 4);
}

#[test]
fn illegal_uci_moves_are_rejected() {
    let mut pos = parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap();
    assert!(parse_uci_move(&mut pos, "e2e4").is_some());
    assert!(parse_uci_move(&mut pos, "e2e5").is_none());
    assert!(parse_uci_move(&mut pos, "e7e5").is_none());
    assert!(parse_uci_move(&mut pos, "a1a8").is_none());
}

#[test]
fn null_move_restores_position() {
    let mut pos = parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap();
    let original_hash = pos.hash;
    let original_board = pos.board;
    let original_fen = rodeo::board::fen::to_fen(&pos);
    let history_len = pos.history.len();

    let undo = pos.make_null();
    assert_eq!(pos.side, Color::Black);
    assert!(pos.ep.is_none());
    assert_eq!(pos.history.len(), history_len);

    pos.unmake_null(undo);
    assert_eq!(pos.side, Color::White);
    assert_eq!(pos.hash, original_hash);
    assert_eq!(pos.board, original_board);
    assert_eq!(rodeo::board::fen::to_fen(&pos), original_fen);
    assert_eq!(pos.history.len(), history_len);
}

#[test]
fn make_unmake_restores_hash_and_board() {
    let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
    let mut pos = parse_fen(fen).unwrap();
    let original_hash = pos.hash;
    let original_board = pos.board;
    let original_fen = rodeo::board::fen::to_fen(&pos);

    let legal = generate_legal(&mut pos);
    for mv in legal {
        let undo = pos.make_move(mv);
        assert!(pos.consistency_ok());
        pos.unmake_move(mv, undo);
        assert_eq!(pos.hash, original_hash);
        assert_eq!(pos.board, original_board);
        assert_eq!(rodeo::board::fen::to_fen(&pos), original_fen);
    }
}
