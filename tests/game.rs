use rodeo::board::movegen::generate_legal;
use rodeo::board::position::Position;
use rodeo::engine::search::Searcher;
use rodeo::engine::time::SearchLimits;

#[test]
fn self_play_stays_legal() {
    let mut pos = Position::startpos();
    let mut played = 0;

    for _ in 0..80 {
        let mut searcher = Searcher::new();
        let limits = SearchLimits {
            depth: Some(2),
            ..Default::default()
        };
        let result = searcher.search(&mut pos, &limits, |_| {});

        let mv = match result.best_move {
            Some(mv) => mv,
            None => break,
        };

        let legal = generate_legal(&mut pos);
        assert!(
            legal.contains(&mv),
            "search returned illegal move at ply {}",
            played
        );
        assert!(pos.consistency_ok(), "board corruption at ply {}", played);

        pos.make_move(mv);
        played += 1;

        if pos.halfmove >= 100 {
            break;
        }
    }

    assert!(played > 10, "self-play ended unexpectedly early");
    assert!(pos.consistency_ok());
}
