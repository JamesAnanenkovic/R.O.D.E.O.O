//! Play a single game against RODEO in the terminal.
//!
//! Run with:
//!     cargo run --release --example play
//!     cargo run --release --example play -- 6
//!
//! You play White. Moves use UCI notation: e2e4, g1f3, e7e8q.

use std::io::{self, Write};

use rodeo::board::move_to_uci;
use rodeo::board::movegen::generate_legal;
use rodeo::board::position::Position;
use rodeo::board::Color;
use rodeo::engine::search::Searcher;
use rodeo::engine::time::SearchLimits;
use rodeo::uci::commands::parse_uci_move;

fn game_status(pos: &mut Position) -> Option<String> {
    let legal = generate_legal(pos);

    if legal.is_empty() {
        return Some(if pos.in_check(pos.side) {
            let winner = if pos.side == Color::White {
                "Black"
            } else {
                "White"
            };
            format!("Checkmate. {} wins.", winner)
        } else {
            "Stalemate. Draw.".to_string()
        });
    }

    if pos.halfmove >= 100 {
        return Some("Draw by the 50-move rule.".to_string());
    }
    if pos.insufficient_material() {
        return Some("Draw by insufficient material.".to_string());
    }
    if pos.is_repetition() {
        return Some("Draw by repetition.".to_string());
    }

    None
}

fn print_legal(pos: &mut Position) {
    let mut legal = generate_legal(pos);
    legal.sort_by_key(move_to_uci);
    let text: Vec<String> = legal.iter().map(move_to_uci).collect();
    println!("Legal moves: {}", text.join(" "));
}

fn main() {
    let depth = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(6)
        .clamp(1, 12);

    let mut pos = Position::startpos();
    let mut searcher = Searcher::new();
    let limits = SearchLimits {
        depth: Some(depth),
        ..Default::default()
    };

    println!("RODEO v0.1.0 - terminal game");
    println!("You are White. Use UCI moves like e2e4, g1f3, e7e8q.");
    println!("Commands: moves (list legal moves), quit.");
    println!("Search depth: {}", depth);

    let stdin = io::stdin();

    'game: loop {
        println!("\n{}", pos.pretty());
        if pos.in_check(pos.side) {
            println!("Check.");
        }

        if let Some(msg) = game_status(&mut pos) {
            println!("{}", msg);
            break;
        }

        // Human move.
        let mv = loop {
            print!("Your move: ");
            io::stdout().flush().ok();

            let mut line = String::new();
            let read = stdin.read_line(&mut line).unwrap_or(0);
            if read == 0 {
                break 'game;
            }
            let text = line.trim();

            if text.eq_ignore_ascii_case("quit") || text.eq_ignore_ascii_case("exit") {
                break 'game;
            }
            if text.eq_ignore_ascii_case("moves") || text.eq_ignore_ascii_case("legal") {
                print_legal(&mut pos);
                continue;
            }

            match parse_uci_move(&mut pos, text) {
                Some(mv) => break mv,
                None => println!("Illegal or unrecognized move: {}", text),
            }
        };

        pos.make_move(mv);

        if let Some(msg) = game_status(&mut pos) {
            println!("\n{}", pos.pretty());
            println!("{}", msg);
            break;
        }

        // Engine move.
        let result = searcher.search(&mut pos, &limits, |_| {});
        let reply = match result.best_move {
            Some(mv) => mv,
            None => {
                println!("RODEO has no legal move.");
                break;
            }
        };

        println!(
            "RODEO plays: {} (depth {}, score {})",
            move_to_uci(&reply),
            result.depth,
            result.score
        );
        pos.make_move(reply);
    }

    println!("\nThanks for playing. Nothing has just dropped.");
}
