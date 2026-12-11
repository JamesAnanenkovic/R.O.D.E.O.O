//! RODEO — Relevant One Damn Eye Open Opponent.
//!
//! A small, self-contained bitboard chess engine. The public modules are
//! organised so that the board rules, engine, protocol and personality layers
//! stay independent.

pub mod bitops;
pub mod board;
pub mod engine;
pub mod personality;
pub mod uci;
