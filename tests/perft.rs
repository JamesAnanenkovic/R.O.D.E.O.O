use rodeo::board::fen::parse_fen;
use rodeo::board::movegen::perft;
use rodeo::board::position::Position;

fn run(fen: &str, depth: u32) -> u64 {
    let mut pos = parse_fen(fen).expect("valid fen");
    perft(&mut pos, depth)
}

const STARTPOS: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const POS3: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
const POS4: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
const POS5: &str = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
const POS6: &str = "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10";

#[test]
fn perft_startpos_shallow() {
    assert_eq!(run(STARTPOS, 1), 20);
    assert_eq!(run(STARTPOS, 2), 400);
    assert_eq!(run(STARTPOS, 3), 8_902);
    assert_eq!(run(STARTPOS, 4), 197_281);
}

#[test]
fn perft_kiwipete_shallow() {
    assert_eq!(run(KIWIPETE, 1), 48);
    assert_eq!(run(KIWIPETE, 2), 2_039);
    assert_eq!(run(KIWIPETE, 3), 97_862);
}

#[test]
fn perft_position_3() {
    assert_eq!(run(POS3, 1), 14);
    assert_eq!(run(POS3, 2), 191);
    assert_eq!(run(POS3, 3), 2_812);
    assert_eq!(run(POS3, 4), 43_238);
}

#[test]
fn perft_position_4() {
    assert_eq!(run(POS4, 1), 6);
    assert_eq!(run(POS4, 2), 264);
    assert_eq!(run(POS4, 3), 9_467);
}

#[test]
fn perft_position_5() {
    assert_eq!(run(POS5, 1), 44);
    assert_eq!(run(POS5, 2), 1_486);
    assert_eq!(run(POS5, 3), 62_379);
}

#[test]
fn perft_position_6() {
    assert_eq!(run(POS6, 1), 46);
    assert_eq!(run(POS6, 2), 2_079);
    assert_eq!(run(POS6, 3), 89_890);
}

#[test]
#[ignore = "slow; run with --release -- --ignored for the full reference depths"]
fn perft_deep_reference() {
    assert_eq!(run(STARTPOS, 5), 4_865_609);
    assert_eq!(run(KIWIPETE, 4), 4_085_603);
    assert_eq!(run(POS3, 5), 674_624);
    assert_eq!(run(POS4, 4), 422_333);
    assert_eq!(run(POS5, 4), 2_103_487);
    assert_eq!(run(POS6, 4), 3_894_594);
}

#[test]
fn startpos_is_consistent() {
    let pos = Position::startpos();
    assert!(pos.consistency_ok());
}
