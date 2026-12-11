//! RODEO's voice. Never written to stdout: UCI owns stdout, personality owns
//! stderr. Callers can disable it through the `Personality` UCI option.

pub mod messages;

pub use messages::{line, Event};

/// Emit a personality line on stderr. This function is incapable of touching
/// the UCI output stream.
pub fn say(event: Event) {
    eprintln!("[RODEO] {}", line(event));
}
