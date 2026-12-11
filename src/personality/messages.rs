//! Cold, brief, chess-oriented one-liners.

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Startup,
    NewGame,
    BestMove,
    Stopped,
    Error,
}

pub fn line(event: Event) -> &'static str {
    match event {
        Event::Startup => "Nothing has just dropped.",
        Event::NewGame => "Fresh board. Same outcome.",
        Event::BestMove => "Your move. Your mistake.",
        Event::Stopped => "Mercy is not implemented.",
        Event::Error => "That was your plan?",
    }
}

/// Assorted quips available for callers that want more variety. All are
/// intentionally short and legal-move-safe.
pub const QUIPS: &[&str] = &[
    "Nothing has just dropped.",
    "I don't need a queen for my kingdom.",
    "Your move. Your mistake.",
    "Mercy is not implemented.",
    "That was your plan?",
    "Your king looks homeless.",
    "Interesting. Wrong, but interesting.",
    "You had one job.",
    "I can afford to lose material. Can you?",
];
