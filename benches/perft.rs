//! Simple dependency-free benchmark harness.
//!
//! Run with: cargo bench

use std::time::Instant;

use rodeo::board::fen::parse_fen;
use rodeo::board::movegen::perft;
use rodeo::engine::search::Searcher;
use rodeo::engine::time::SearchLimits;

fn bench_perft(fen: &str, depth: u32) {
    let mut pos = parse_fen(fen).expect("valid fen");
    let start = Instant::now();
    let nodes = perft(&mut pos, depth);
    let elapsed = start.elapsed();
    let nps = nodes as f64 / elapsed.as_secs_f64().max(1e-9);
    println!(
        "perft depth {}: {} nodes in {:.3}s ({:.0} nps)",
        depth,
        nodes,
        elapsed.as_secs_f64(),
        nps
    );
}

fn bench_search(fen: &str, depth: u32) {
    let mut pos = parse_fen(fen).expect("valid fen");
    let mut searcher = Searcher::new();
    let limits = SearchLimits {
        depth: Some(depth),
        ..Default::default()
    };
    let start = Instant::now();
    let result = searcher.search(&mut pos, &limits, |_| {});
    let elapsed = start.elapsed();
    let nps = result.nodes as f64 / elapsed.as_secs_f64().max(1e-9);
    println!(
        "search depth {}: {} nodes in {:.3}s ({:.0} nps), best {:?}, score {}",
        result.depth,
        result.nodes,
        elapsed.as_secs_f64(),
        nps,
        result.best_move.map(|m| rodeo::board::move_to_uci(&m)),
        result.score
    );
}

fn main() {
    println!("RODEO v{} benchmark", env!("CARGO_PKG_VERSION"));

    bench_perft(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        5,
    );
    bench_perft(
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        4,
    );
    bench_perft("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5);

    bench_search(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        6,
    );
    bench_search(
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        5,
    );
}
