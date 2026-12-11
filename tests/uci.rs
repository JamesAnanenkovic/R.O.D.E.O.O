use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

struct Engine {
    child: Child,
    stdin: std::process::ChildStdin,
    lines: Receiver<String>,
}

impl Engine {
    fn start() -> Engine {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rodeo"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn rodeo");

        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();

        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(l) => {
                        if tx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        Engine {
            child,
            stdin,
            lines: rx,
        }
    }

    fn send(&mut self, text: &str) {
        writeln!(self.stdin, "{}", text).expect("write to engine");
        self.stdin.flush().expect("flush");
    }

    fn expect_line(&self) -> String {
        self.lines
            .recv_timeout(Duration::from_secs(10))
            .expect("timed out waiting for engine output")
    }

    fn expect_until(&self, predicate: impl Fn(&str) -> bool) -> String {
        loop {
            let line = self.expect_line();
            if predicate(&line) {
                return line;
            }
        }
    }

    fn quit(mut self) {
        self.send("quit");
        let _ = self.child.wait();
    }
}

#[test]
fn uci_handshake_and_bestmove() {
    let mut engine = Engine::start();

    engine.send("uci");
    let id = engine.expect_until(|l| l.starts_with("id name "));
    assert!(id.contains("RODEO"));
    engine.expect_until(|l| l == "uciok");

    engine.send("isready");
    assert_eq!(engine.expect_until(|l| l == "readyok"), "readyok");

    engine.send("ucinewgame");
    engine.send("position startpos moves e2e4 e7e5");
    engine.send("go depth 2");
    let best = engine.expect_until(|l| l.starts_with("bestmove "));
    let mv = best.split_whitespace().nth(1).unwrap();
    assert_eq!(mv.len(), 4);

    engine.quit();
}

#[test]
fn rejects_illegal_position_moves_but_stays_alive() {
    let mut engine = Engine::start();
    engine.send("uci");
    engine.expect_until(|l| l == "uciok");
    engine.send("position startpos moves e2e5");
    engine.send("isready");
    assert_eq!(engine.expect_until(|l| l == "readyok"), "readyok");
    engine.send("go depth 1");
    let best = engine.expect_until(|l| l.starts_with("bestmove "));
    assert!(best.split_whitespace().nth(1).is_some());
    engine.quit();
}

#[test]
fn sequential_searches_in_one_game() {
    let mut engine = Engine::start();
    engine.send("uci");
    engine.expect_until(|l| l == "uciok");
    engine.send("ucinewgame");

    for (position, depth) in [
        ("position startpos", 3),
        ("position startpos moves e2e4", 3),
        ("position startpos moves e2e4 e7e5", 4),
    ] {
        engine.send(position);
        engine.send(&format!("go depth {}", depth));
        let best = engine.expect_until(|l| l.starts_with("bestmove "));
        let mv = best.split_whitespace().nth(1).unwrap();
        assert_eq!(mv.len(), 4, "unexpected bestmove line: {}", best);
    }

    engine.quit();
}

#[test]
fn stop_terminates_search() {
    let mut engine = Engine::start();
    engine.send("uci");
    engine.expect_until(|l| l == "uciok");
    engine.send("position startpos");
    engine.send("go infinite");
    std::thread::sleep(Duration::from_millis(100));
    engine.send("stop");
    let best = engine.expect_until(|l| l.starts_with("bestmove "));
    assert!(best.split_whitespace().nth(1).is_some());
    engine.quit();
}
