#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod character;
mod clock;
mod config;
mod dialogue;
mod dialogue_data;
mod effects;
mod finale;
mod material;
mod observer;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use rodeo::board::movegen::generate_legal;
use rodeo::board::position::Position;
use rodeo::board::{code_color, code_kind, move_to_uci, Color, Move, PieceType};
use rodeo::engine::search::{SearchResult, Searcher};
use rodeo::engine::time::SearchLimits;

use crate::character::RodeoCharacter;
use crate::clock::{format_time, ChessClock};
use crate::config::{GameMode, GuiConfig};
use crate::dialogue::DialogueManager;
use crate::effects::Effects;
use crate::finale::Finale;
use crate::material::Material;
use crate::observer::{GameEvent, GameObserver};

const BACKGROUND: Color32 = Color32::from_rgb(18, 18, 22);
const PANEL_BG: Color32 = Color32::from_rgb(26, 26, 32);
const LIGHT_SQUARE: Color32 = Color32::from_rgb(240, 217, 181);
const DARK_SQUARE: Color32 = Color32::from_rgb(181, 136, 99);
const ACCENT: Color32 = Color32::from_rgb(255, 183, 77);
const MUTED: Color32 = Color32::from_rgb(150, 150, 160);
const SELECTED: Color32 = Color32::from_rgba_unmultiplied_const(120, 200, 255, 110);
const HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 28);
const LEGAL_DOT: Color32 = Color32::from_rgba_unmultiplied_const(20, 20, 20, 90);
const LEGAL_CAPTURE: Color32 = Color32::from_rgba_unmultiplied_const(20, 20, 20, 120);
const CHECK: Color32 = Color32::from_rgba_unmultiplied_const(255, 70, 70, 150);
const CHECK_TEXT: Color32 = Color32::from_rgb(255, 92, 82);
const FIRE_RED: Color32 = Color32::from_rgb(196, 18, 32);
const FIRE_ORANGE: Color32 = Color32::from_rgb(255, 92, 22);
const FIRE_YELLOW: Color32 = Color32::from_rgb(255, 205, 92);
const FIRE_CORE: Color32 = Color32::from_rgb(255, 244, 196);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rodeoo")
            .with_inner_size([880.0, 700.0])
            .with_min_inner_size([640.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Rodeoo",
        options,
        Box::new(|cc| Ok(Box::new(RodeoApp::new(cc)))),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Welcome,
    Game,
}

struct RodeoApp {
    screen: Screen,
    finale: Finale,
    /// Square of RODEO's original (starting) queen — the only queen that
    /// wears the yellow crown. Promoted queens are never tracked here.
    rodeo_queen: Option<u8>,
    position: Position,
    legal: Vec<Move>,
    selected: Option<u8>,
    last_move: Option<Move>,
    last_move_at: f64,
    human_color: Color,
    depth: u32,
    searcher: Option<Searcher>,
    rx: Option<Receiver<(u64, Searcher, SearchResult)>>,
    current_stop: Option<Arc<AtomicBool>>,
    generation: u64,
    message: String,
    engine_info: String,
    status: String,
    game_over: bool,
    config: GuiConfig,
    observer: GameObserver,
    dialogue: DialogueManager,
    character: RodeoCharacter,
    clock: ChessClock,
    effects: Effects,
    material: Material,
    move_history: Vec<Move>,
    material_flash: Option<(i32, f32)>,
}

impl RodeoApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let now = cc.egui_ctx.input(|input| input.time) as f32;
        RodeoApp::with_config(GuiConfig::load(), now)
    }

    #[cfg(test)]
    fn fresh() -> Self {
        let mut app = RodeoApp::with_config(
            GuiConfig {
                mode: GameMode::FreePlay,
                rodeo_dialogue: false,
                backteller: false,
                ..Default::default()
            },
            0.0,
        );
        app.screen = Screen::Game;
        app
    }

    #[cfg(test)]
    fn fresh_with_dialogue() -> Self {
        let mut app = RodeoApp::with_config(GuiConfig::default(), 0.0);
        app.screen = Screen::Game;
        app
    }

    fn with_config(config: GuiConfig, now: f32) -> Self {
        let (initial, increment) = clock_times(&config);
        let mut app = RodeoApp {
            screen: Screen::Welcome,
            finale: Finale::new(),
            rodeo_queen: Some(59), // human is White here; RODEO's queen is on d8
            position: Position::startpos(),
            legal: Vec::new(),
            selected: None,
            last_move: None,
            last_move_at: 0.0,
            human_color: Color::White,
            depth: 6,
            searcher: None,
            rx: None,
            current_stop: None,
            generation: 0,
            message: String::new(),
            engine_info: String::new(),
            status: String::new(),
            game_over: false,
            config,
            observer: GameObserver::new(Color::White),
            dialogue: DialogueManager::new(),
            character: RodeoCharacter::new(),
            clock: ChessClock::new(initial, increment),
            effects: Effects::default(),
            material: Material::from_position(&Position::startpos()),
            move_history: Vec::new(),
            material_flash: None,
        };
        app.reset_game_at(now);
        app
    }

    #[cfg(test)]
    fn reset_game(&mut self) {
        self.reset_game_at(0.0);
    }

    fn reset_game_at(&mut self, now: f32) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(stop) = self.current_stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        self.rx = None;
        self.searcher = None;
        self.position = Position::startpos();
        self.selected = None;
        self.last_move = None;
        self.last_move_at = 0.0;
        self.engine_info.clear();
        self.message = "New game.".to_owned();
        self.move_history.clear();
        // RODEO's crowned queen starts on d1 (White) or d8 (Black).
        self.rodeo_queen = Some(match self.human_color.opposite() {
            Color::White => 3,
            Color::Black => 59,
        });
        self.material = Material::from_position(&self.position);
        self.material_flash = None;
        self.effects.clear();
        self.finale.clear();
        let (initial, increment) = clock_times(&self.config);
        self.clock.reset(initial, increment);
        self.observer.reset(self.human_color);
        let (rodeo_voice, backteller_voice) = self.effective_voices();
        self.dialogue.set_enabled(rodeo_voice, backteller_voice);
        self.dialogue.reset_game(now, rodeo_voice);
        self.character.reset(now);
        self.refresh();
    }

    fn story_enabled(&self) -> bool {
        self.config.mode == GameMode::Story
    }

    /// Voices only exist in Story mode; Free Play is silent however the
    /// toggles are set.
    fn effective_voices(&self) -> (bool, bool) {
        if self.story_enabled() {
            (self.config.rodeo_dialogue, self.config.backteller)
        } else {
            (false, false)
        }
    }

    fn choose_mode(&mut self, mode: GameMode, now: f32) {
        self.config.mode = mode;
        self.config.save();
        self.screen = Screen::Game;
        self.reset_game_at(now);
    }

    fn to_welcome(&mut self) {
        if let Some(stop) = self.current_stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        self.rx = None;
        self.searcher = None;
        self.finale.clear();
        self.screen = Screen::Welcome;
    }

    fn refresh(&mut self) {
        self.legal = generate_legal(&mut self.position);

        if self.legal.is_empty() {
            self.game_over = true;
            self.clock.stop();
            if self.position.in_check(self.position.side) {
                self.status = if self.position.side == self.human_color {
                    "Checkmate. Rodeoo wins.".to_owned()
                } else {
                    "Checkmate. You win!".to_owned()
                };
            } else {
                self.status = "Stalemate. Draw.".to_owned();
            }
            return;
        }

        if self.position.halfmove >= 100 {
            self.game_over = true;
            self.clock.stop();
            self.status = "Draw by fifty-move rule.".to_owned();
            return;
        }
        if self.position.insufficient_material() {
            self.game_over = true;
            self.clock.stop();
            self.status = "Draw by insufficient material.".to_owned();
            return;
        }
        if self.position.repetition_count() >= 2 {
            self.game_over = true;
            self.clock.stop();
            self.status = "Draw by threefold repetition.".to_owned();
            return;
        }

        self.game_over = false;
        self.status = if self.position.in_check(self.position.side) {
            if self.position.side == self.human_color {
                "You are in check.".to_owned()
            } else {
                "Rodeoo is in check.".to_owned()
            }
        } else if self.position.side == self.human_color {
            "Your move.".to_owned()
        } else {
            "Rodeoo to move.".to_owned()
        };
    }

    fn is_human_turn(&self, now: f32) -> bool {
        self.screen == Screen::Game
            && !self.game_over
            && self.rx.is_none()
            && self.position.side == self.human_color
            && !self.dialogue.opening_gate_active(now)
    }

    fn maybe_start_engine(&mut self, now: f32) {
        if self.screen != Screen::Game
            || self.game_over
            || self.rx.is_some()
            || self.position.side == self.human_color
            || self.dialogue.opening_gate_active(now)
        {
            return;
        }

        let mut pos = self.position.clone();
        let depth = self.depth;
        let generation = self.generation;
        let mut searcher = self.searcher.take().unwrap_or_default();
        let stop = Arc::new(AtomicBool::new(false));
        searcher.stop = stop.clone();
        self.current_stop = Some(stop);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.selected = None;
        self.message = "Rodeoo is thinking...".to_owned();

        std::thread::spawn(move || {
            let limits = SearchLimits {
                depth: Some(depth),
                ..Default::default()
            };
            let result = searcher.search(&mut pos, &limits, |_| {});
            let _ = tx.send((generation, searcher, result));
        });
    }

    fn poll_engine(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.rx.take() else {
            return;
        };
        let now = ctx.input(|input| input.time) as f32;

        match rx.try_recv() {
            Ok((generation, searcher, result)) => {
                if generation == self.generation {
                    self.current_stop = None;
                    self.searcher = Some(searcher);
                    if !self.game_over {
                        if let Some(mv) = result.best_move {
                            self.apply_engine_move(mv, &result, now);
                        } else {
                            self.refresh();
                            self.message = "No legal moves.".to_owned();
                        }
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.rx = Some(rx);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.current_stop = None;
                self.message = "Engine stopped unexpectedly.".to_owned();
            }
        }
    }

    fn apply_engine_move(&mut self, mv: Move, result: &SearchResult, now: f32) {
        self.apply_move_common(mv, now);
        self.engine_info = format!(
            "depth {}  ·  eval {}  ·  {} nodes  ·  {} ms",
            result.depth,
            format_score(result.score),
            result.nodes,
            result.time_ms
        );
        self.message = format!("Rodeoo: {}", move_to_uci(&mv));
    }

    fn apply_human_move(&mut self, mv: Move, now: f32) {
        self.apply_move_common(mv, now);
        self.message = format!("You: {}", move_to_uci(&mv));
    }

    fn apply_move_common(&mut self, mv: Move, now: f32) {
        let before = self.position.clone();
        let material_before = Material::from_position(&before);
        self.observer.pre_move(&before, mv);
        // Follow RODEO's starting queen: it keeps its crown as it moves,
        // and loses it for good when captured. Promotions never enter here.
        if let Some(queen_sq) = self.rodeo_queen {
            let rodeo_color = self.human_color.opposite();
            let moving = self.position.board[mv.from as usize];
            if queen_sq == mv.from
                && moving != 0
                && code_color(moving) == rodeo_color
                && code_kind(moving) == PieceType::Queen
            {
                self.rodeo_queen = Some(mv.to);
            } else if queen_sq == mv.to {
                self.rodeo_queen = None;
            }
        }
        self.position.make_move(mv);
        self.move_history.push(mv);
        self.last_move = Some(mv);
        self.last_move_at = now as f64;
        self.selected = None;

        let mut legal_position = self.position.clone();
        let legal_after = generate_legal(&mut legal_position);
        let report = self
            .observer
            .post_move(&before, &self.position, mv, &legal_after);
        let quiet_move = report.as_ref().is_some_and(|report| {
            report.captured.is_none()
                && report.promotion.is_none()
                && !report.check
                && !report.checkmate
                && !report.stalemate
        });

        self.clock
            .press(self.position.side.opposite(), Instant::now());

        if let Some(report) = report {
            self.material = report.material;
            if let Some(captured) = report.captured {
                self.effects.push_capture(
                    now,
                    self.config.effects,
                    captured.square,
                    captured.color,
                    captured.value,
                );
            }
            if report.promotion.is_some() {
                self.effects.push_promotion(
                    now,
                    self.config.effects,
                    mv.to,
                    self.position.side.opposite(),
                );
            }
            if report.checkmate {
                self.effects.push_checkmate(
                    now,
                    self.config.effects,
                    self.position.side.opposite(),
                );
                // Story-mode losing cinematic: RODEO gets his sword, the
                // world goes white, and the blade falls on our king.
                if self.position.side.opposite() != self.human_color
                    && self.story_enabled()
                    && self.config.effects
                {
                    self.finale.start(now);
                }
            }
            let advantage = self.material.advantage(self.human_color);
            let before_advantage = material_before.advantage(self.human_color);
            if advantage != before_advantage {
                self.material_flash = Some((advantage, now));
            }
        } else {
            self.material = Material::from_position(&self.position);
        }

        let events = self.observer.drain_events();
        if self.story_enabled() {
            self.dialogue.handle_events(&events, now);
            for event in events {
                self.character.react(event, now);
            }
        }
        self.refresh();
        if quiet_move && !self.game_over && self.story_enabled() {
            self.dialogue.maybe_filler(now, self.position.fullmove);
        }
    }

    fn on_square_click(&mut self, sq: u8, now: f32) {
        if !self.is_human_turn(now) {
            return;
        }

        if let Some(from) = self.selected {
            if from == sq {
                self.selected = None;
                return;
            }
            if let Some(mv) = self
                .legal
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == sq)
                .max_by_key(|m| m.promo)
            {
                self.apply_human_move(mv, now);
                return;
            }
        }

        if self.own_piece_at(sq) {
            self.selected = Some(sq);
        } else {
            self.selected = None;
        }
    }

    fn check_clock(&mut self, now: f32) {
        if self.game_over {
            return;
        }
        let flagged = self
            .clock
            .tick(Instant::now())
            .or_else(|| self.clock.flagged_side());
        if let Some(flagged) = flagged {
            self.game_over = true;
            self.clock.stop();
            if flagged == self.human_color {
                self.status = "You ran out of time. Rodeoo wins.".to_owned();
                if self.story_enabled() {
                    self.dialogue.handle_event(GameEvent::TimeoutRodeoWins, now);
                    self.character.react(GameEvent::TimeoutRodeoWins, now);
                }
            } else {
                self.status = "Rodeoo ran out of time. You win.".to_owned();
                if self.story_enabled() {
                    self.dialogue.handle_event(GameEvent::TimeoutHumanWins, now);
                    self.character.react(GameEvent::TimeoutHumanWins, now);
                }
            }
            if let Some(stop) = self.current_stop.take() {
                stop.store(true, Ordering::SeqCst);
            }
            self.rx = None;
        }
    }

    fn own_piece_at(&self, sq: u8) -> bool {
        let code = self.position.board[sq as usize];
        code != 0 && code_color(code) == self.position.side
    }

    fn draw_board(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_rect_before_wrap();
        let board_px = (avail.width().min(avail.height()) - 28.0).max(220.0);
        let board_rect = Rect::from_center_size(avail.center(), Vec2::splat(board_px));
        let cell = board_px / 8.0;
        let response = ui.interact(
            board_rect,
            ui.scope_id().with("rodeo_board"),
            Sense::click(),
        );

        let now = ui.input(|i| i.time);
        let now_f32 = now as f32;
        // Falling background stars animate even when nothing else moves.
        ui.ctx().request_repaint_after(Duration::from_millis(50));
        if (self.last_move.is_some() && now - self.last_move_at < 2.0)
            || self.position.in_check(self.position.side)
            || self.effects.is_active()
            || self.material_flash.is_some()
        {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }

        let checked = self
            .position
            .in_check(self.position.side)
            .then_some(self.position.side);
        let hover_sq = response
            .hover_pos()
            .and_then(|p| screen_to_square(p, board_rect, cell, self.human_color));
        let check_sq = checked.map(|side| self.position.king_square(side));

        // Faint falling stars over the whole panel background. Drawn first,
        // so they sit behind the check glow and flames.
        draw_falling_stars(ui.painter(), avail, now);

        // Red light spilling from our whole side into the empty margins
        // around the board (drawn first so the board occludes its centre).
        if let Some(checked_side) = checked {
            draw_check_glow(
                ui.painter(),
                avail,
                board_rect,
                cell,
                checked_side == self.human_color,
                now,
            );
        }

        draw_board_frame(ui.painter(), board_rect);
        let painter = ui.painter_at(board_rect);

        for sq in 0..64u8 {
            let rect = square_rect(sq, board_rect, cell, self.human_color);
            let light = (sq + (sq >> 3)) % 2 == 1;
            let base = if light { LIGHT_SQUARE } else { DARK_SQUARE };
            painter.rect_filled(rect, 0.0, base);

            if self.last_move.is_some_and(|m| m.from == sq || m.to == sq) {
                let age = (now - self.last_move_at) as f32;
                let alpha = if age < 2.0 {
                    0.18 + 0.12 * ((age * 8.0).sin() * 0.5 + 0.5)
                } else {
                    0.22
                };
                let tint = Color32::from_rgba_unmultiplied(255, 205, 60, (alpha * 255.0) as u8);
                painter.rect_filled(rect, 0.0, tint);
            }

            if self.selected == Some(sq) {
                painter.rect_filled(rect, 0.0, SELECTED);
                painter.rect_stroke(
                    rect.shrink(1.0),
                    0.0,
                    Stroke::new(2.0, Color32::from_rgb(140, 220, 255)),
                    StrokeKind::Inside,
                );
            } else if hover_sq == Some(sq) && self.is_human_turn(now_f32) {
                painter.rect_filled(rect, 0.0, HOVER);
            }

            if check_sq == Some(sq) {
                let pulse = ((now * 6.0).sin() * 0.5 + 0.5) as f32;
                let tint = Color32::from_rgba_unmultiplied(
                    255,
                    58,
                    52,
                    (CHECK.a() as f32 * (0.65 + 0.35 * pulse)) as u8,
                );
                painter.rect_filled(rect, 0.0, tint);
            }

            if let Some(from) = self.selected {
                if self.legal.iter().any(|m| m.from == from && m.to == sq) {
                    if self.position.board[sq as usize] != 0 {
                        painter.circle_stroke(
                            rect.center(),
                            cell * 0.45,
                            Stroke::new(cell * 0.05, LEGAL_CAPTURE),
                        );
                    } else {
                        painter.circle_filled(rect.center(), cell * 0.12, LEGAL_DOT);
                    }
                }
            }
        }

        if let Some(mv) = self.last_move {
            let from = square_rect(mv.from, board_rect, cell, self.human_color).center();
            let to = square_rect(mv.to, board_rect, cell, self.human_color).center();
            painter.line_segment(
                [from, to],
                Stroke::new(
                    cell * 0.08,
                    Color32::from_rgba_unmultiplied_const(255, 205, 60, 70),
                ),
            );
        }

        if let Some(checked_side) = checked {
            draw_check_fire(
                ui.painter(),
                avail,
                board_rect,
                cell,
                checked_side == self.human_color,
                now,
            );
        }

        draw_coordinates(&painter, board_rect, cell, self.human_color);

        let rodeo_color = self.human_color.opposite();
        for sq in 0..64u8 {
            let code = self.position.board[sq as usize];
            if code == 0 {
                continue;
            }
            let rect = square_rect(sq, board_rect, cell, self.human_color);
            // RODEO wears crowns: green on his king (either color), yellow
            // on his one starting queen. Promoted queens stay crownless.
            let crown: Option<(Color32, Color32)> = if code_color(code) == rodeo_color {
                match code_kind(code) {
                    PieceType::King => Some((
                        Color32::from_rgb(34, 160, 60),
                        Color32::from_rgb(10, 60, 25),
                    )),
                    PieceType::Queen if self.rodeo_queen == Some(sq) => Some((
                        Color32::from_rgb(250, 205, 64),
                        Color32::from_rgb(110, 76, 18),
                    )),
                    _ => None,
                }
            } else {
                None
            };
            if let Some((fill, _)) = crown {
                // Soft pulsing glow in the crown's color, behind the piece.
                let pulse = 0.82 + 0.18 * (now * 3.0).sin() as f32;
                let glow_center = rect.center() + Vec2::new(0.0, -cell * 0.10);
                for (radius, alpha) in [(0.66_f32, 26.0_f32), (0.52, 40.0), (0.40, 58.0)] {
                    painter.circle_filled(
                        glow_center,
                        cell * radius * pulse,
                        Color32::from_rgba_unmultiplied(
                            fill.r(),
                            fill.g(),
                            fill.b(),
                            (alpha * pulse) as u8,
                        ),
                    );
                }
            }
            draw_piece(&painter, rect.center(), cell, code);
            if let Some((fill, outline)) = crown {
                draw_crown(&painter, rect.center(), cell, fill, outline);
            }
        }

        if let Some(king_sq) = check_sq {
            let king_rect = square_rect(king_sq, board_rect, cell, self.human_color);
            draw_check_pulse(&painter, king_rect.center(), cell, now);
        }

        self.effects.draw(
            ui.painter(),
            board_rect,
            self.human_color == Color::White,
            now_f32,
        );

        if let Some((value, started_at)) = self.material_flash {
            let age = now_f32 - started_at;
            if age < 1.6 {
                let alpha = (1.0 - age / 1.6).clamp(0.0, 1.0);
                let color = if value > 0 {
                    Color32::from_rgb(250, 218, 132)
                } else if value < 0 {
                    Color32::from_rgb(255, 120, 100)
                } else {
                    Color32::WHITE
                };
                painter.text(
                    board_rect.center_top() + Vec2::new(0.0, cell * 0.58),
                    Align2::CENTER_CENTER,
                    format!("{value:+}"),
                    FontId::proportional(cell * 0.42),
                    color.gamma_multiply(alpha),
                );
            } else {
                self.material_flash = None;
            }
        }

        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                if let Some(sq) = screen_to_square(pos, board_rect, cell, self.human_color) {
                    self.on_square_click(sq, now_f32);
                }
            }
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        let now = Instant::now();
        let human_remaining = self.clock.remaining(self.human_color, now);
        let rodeo_remaining = self.clock.remaining(self.human_color.opposite(), now);
        let human_material = self.material.for_color(self.human_color);
        let rodeo_material = self.material.for_color(self.human_color.opposite());
        let advantage = self.material.advantage(self.human_color);
        let human_color = if self.clock.flagged_side() == Some(self.human_color) {
            CHECK_TEXT
        } else {
            Color32::WHITE
        };
        let rodeo_color = if self.clock.flagged_side() == Some(self.human_color.opposite()) {
            CHECK_TEXT
        } else {
            Color32::WHITE
        };
        let game_clock_now = ui.input(|input| input.time) as f32;

        egui::Panel::right("controls")
            .resizable(false)
            .exact_size(286.0)
            .frame(
                egui::Frame::default()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.heading(
                            egui::RichText::new("RODEOO")
                                .size(36.0)
                                .strong()
                                .color(ACCENT),
                        );
                        ui.label(
                            egui::RichText::new("Relevant One Damn Eye Open Opponent")
                                .small()
                                .color(MUTED),
                        );

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("You").small().color(human_color));
                            ui.add_space(4.0);
                            ui.monospace(
                                egui::RichText::new(format_time(human_remaining))
                                    .size(18.0)
                                    .color(human_color),
                            );
                            if self.clock.is_active(self.human_color) {
                                ui.label(egui::RichText::new("active").small().color(ACCENT));
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("RODEOO").small().color(rodeo_color));
                            ui.add_space(4.0);
                            ui.monospace(
                                egui::RichText::new(format_time(rodeo_remaining))
                                    .size(18.0)
                                    .color(rodeo_color),
                            );
                            if self.clock.is_active(self.human_color.opposite()) {
                                ui.label(egui::RichText::new("active").small().color(ACCENT));
                            }
                        });

                        if !self.clock.is_started() {
                            ui.label(
                                egui::RichText::new("Clock starts after the first move.")
                                    .small()
                                    .color(MUTED),
                            );
                        }

                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "Material  You {human_material}  ·  Rodeoo {rodeo_material}"
                            ))
                            .small()
                            .color(MUTED),
                        );
                        if advantage != 0 {
                            ui.label(
                                egui::RichText::new(format!("Advantage {advantage:+}"))
                                    .strong()
                                    .color(if advantage > 0 {
                                        Color32::from_rgb(250, 218, 132)
                                    } else {
                                        CHECK_TEXT
                                    }),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Material is even.")
                                    .small()
                                    .color(MUTED),
                            );
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);
                        let in_check = self.position.in_check(self.position.side);
                        let status_color = if self.game_over {
                            ACCENT
                        } else if in_check {
                            CHECK_TEXT
                        } else {
                            Color32::WHITE
                        };
                        if in_check {
                            ui.label(
                                egui::RichText::new("CHECK")
                                    .size(12.0)
                                    .strong()
                                    .color(CHECK_TEXT),
                            );
                        }
                        ui.label(
                            egui::RichText::new(&self.status)
                                .size(20.0)
                                .strong()
                                .color(status_color),
                        );
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(&self.message).italics().color(MUTED));
                        if self.rx.is_some() {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(egui::RichText::new("thinking...").small().color(MUTED));
                                if ui.small_button("Stop").clicked() {
                                    if let Some(stop) = self.current_stop.clone() {
                                        stop.store(true, Ordering::SeqCst);
                                    }
                                    self.message = "Stopping...".to_owned();
                                }
                            });
                        }

                        if !self.engine_info.is_empty() {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(&self.engine_info).small().color(MUTED));
                        }

                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label("Mode");
                            if ui
                                .selectable_label(self.config.mode == GameMode::Story, "Story")
                                .clicked()
                                && self.config.mode != GameMode::Story
                            {
                                self.choose_mode(GameMode::Story, game_clock_now);
                            }
                            if ui
                                .selectable_label(
                                    self.config.mode == GameMode::FreePlay,
                                    "Free play",
                                )
                                .clicked()
                                && self.config.mode != GameMode::FreePlay
                            {
                                self.choose_mode(GameMode::FreePlay, game_clock_now);
                            }
                        });
                        if self.config.mode == GameMode::FreePlay {
                            ui.label(
                                egui::RichText::new("No voices, no opening gate. Just chess.")
                                    .small()
                                    .color(MUTED),
                            );
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("Play as");
                            if ui
                                .selectable_label(self.human_color == Color::White, "White")
                                .clicked()
                                && self.human_color != Color::White
                            {
                                self.human_color = Color::White;
                                self.reset_game_at(game_clock_now);
                            }
                            if ui
                                .selectable_label(self.human_color == Color::Black, "Black")
                                .clicked()
                                && self.human_color != Color::Black
                            {
                                self.human_color = Color::Black;
                                self.reset_game_at(game_clock_now);
                            }
                        });

                        ui.add_space(8.0);
                        ui.add(egui::Slider::new(&mut self.depth, 1..=12).text("engine depth"));

                        ui.add_space(8.0);
                        ui.collapsing("Voice & effects", |ui| {
                            ui.checkbox(&mut self.config.rodeo_dialogue, "Rodeoo dialogue");
                            ui.checkbox(&mut self.config.backteller, "Backteller");
                            ui.checkbox(&mut self.config.animations, "Animations");
                            ui.checkbox(&mut self.config.effects, "Effects");
                            ui.add(
                                egui::Slider::new(&mut self.config.dialogue_speed, 8.0..=120.0)
                                    .text("text speed"),
                            );
                            ui.add(
                                egui::Slider::new(&mut self.config.dialogue_cooldown, 0.0..=30.0)
                                    .text("event cooldown"),
                            );
                        });

                        ui.collapsing("Time control", |ui| {
                            ui.add(
                                egui::Slider::new(&mut self.config.time_minutes, 1..=120)
                                    .text("minutes"),
                            );
                            ui.add(
                                egui::Slider::new(&mut self.config.increment_seconds, 0..=60)
                                    .text("increment"),
                            );
                            ui.label(
                                egui::RichText::new("Applies on the next game.")
                                    .small()
                                    .color(MUTED),
                            );
                        });

                        ui.add_space(10.0);
                        if ui
                            .add_sized(
                                [ui.available_width(), 36.0],
                                egui::Button::new(egui::RichText::new("New game").strong()),
                            )
                            .clicked()
                        {
                            self.reset_game_at(game_clock_now);
                        }
                        if ui
                            .add_sized(
                                [ui.available_width(), 30.0],
                                egui::Button::new(egui::RichText::new("Main menu")),
                            )
                            .clicked()
                        {
                            self.to_welcome();
                        }

                        ui.add_space(12.0);
                        ui.collapsing("Move history", |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(150.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if self.move_history.is_empty() {
                                        ui.label(
                                            egui::RichText::new("No moves yet.")
                                                .small()
                                                .color(MUTED),
                                        );
                                    }
                                    for (index, pair) in self.move_history.chunks(2).enumerate() {
                                        let white = move_to_uci(&pair[0]);
                                        let black =
                                            pair.get(1).map(move_to_uci).unwrap_or_default();
                                        ui.monospace(format!(
                                            "{:>2}. {:<5} {}",
                                            index + 1,
                                            white,
                                            black
                                        ));
                                    }
                                });
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Click a piece, then a highlighted square. Promotion auto-queens.",
                            )
                            .small()
                            .color(MUTED),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Rodeoo v0.3.0  ·  zero-dependency engine")
                                .small()
                                .color(MUTED),
                        );
                    });
            });
    }

    fn welcome_screen(&mut self, ui: &mut egui::Ui, now: f32) {
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BACKGROUND))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(36.0);
                    self.character.draw(
                        ui,
                        150.0,
                        now,
                        crate::character::CharacterView::FullBody,
                    );
                    ui.add_space(14.0);
                    ui.label(
                        egui::RichText::new("RODEOO")
                            .size(52.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.label(
                        egui::RichText::new("Relevant One Damn Eye Open Opponent")
                            .size(16.0)
                            .color(MUTED),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(
                            "Nothing has just dropped. Choose how you meet him.",
                        )
                        .italics()
                        .color(MUTED),
                    );
                    ui.add_space(26.0);

                    // Center the two mode columns explicitly: a leading
                    // space of half the leftover width. (egui's
                    // `horizontal_centered` only centers vertically.)
                    let columns_width = 240.0 * 2.0 + 18.0;
                    let lead = ((ui.available_width() - columns_width) / 2.0).max(0.0);
                    ui.horizontal(|ui| {
                        ui.add_space(lead);
                        ui.spacing_mut().item_spacing = egui::vec2(18.0, 0.0);
                        ui.vertical(|ui| {
                            if ui
                                .add_sized(
                                    [240.0, 92.0],
                                    egui::Button::new(
                                        egui::RichText::new("STORY MODE")
                                            .size(22.0)
                                            .strong(),
                                    ),
                                )
                                .clicked()
                            {
                                self.choose_mode(GameMode::Story, now);
                            }
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(
                                    "He talks. He taunts. Check burns.\nLose by mate and meet the sword.",
                                )
                                .small()
                                .color(MUTED),
                            );
                        });
                        ui.vertical(|ui| {
                            if ui
                                .add_sized(
                                    [240.0, 92.0],
                                    egui::Button::new(
                                        egui::RichText::new("FREE PLAY")
                                            .size(22.0)
                                            .strong(),
                                    ),
                                )
                                .clicked()
                            {
                                self.choose_mode(GameMode::FreePlay, now);
                            }
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(
                                    "No voices, no opening gate.\nThe quiet board, nothing else.",
                                )
                                .small()
                                .color(MUTED),
                            );
                        });
                    });

                    ui.add_space(24.0);
                    // Center by measured widths plus a computed lead space
                    // (layout-based centering kept hugging the left edge).
                    let lead = {
                        let font = egui::FontId::proportional(14.0);
                        let measure = |text: &str| {
                            ui.painter()
                                .layout_no_wrap(
                                    text.to_owned(),
                                    font.clone(),
                                    Color32::WHITE,
                                )
                                .size()
                                .x
                        };
                        let total = measure("Play as")
                            + 8.0
                            + (measure("White") + 16.0)
                            + 8.0
                            + (measure("Black") + 16.0);
                        ((ui.available_width() - total) / 2.0).max(0.0)
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(lead);
                        ui.label("Play as");
                        if ui
                            .selectable_label(self.human_color == Color::White, "White")
                            .clicked()
                        {
                            self.human_color = Color::White;
                        }
                        if ui
                            .selectable_label(self.human_color == Color::Black, "Black")
                            .clicked()
                        {
                            self.human_color = Color::Black;
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Last used: {}  ·  engine depth {}",
                            match self.config.mode {
                                GameMode::Story => "Story",
                                GameMode::FreePlay => "Free play",
                            },
                            self.depth
                        ))
                        .small()
                        .color(MUTED),
                    );
                });
            });
    }

    fn rodeo_panel(&self, ui: &mut egui::Ui, now: f32) {
        egui::Panel::top("rodeo_voice")
            .resizable(false)
            .exact_size(74.0)
            .frame(
                egui::Frame::default()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    self.character
                        .draw(ui, 54.0, now, crate::character::CharacterView::Portrait);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        self.dialogue.draw_rodeo(ui, &self.config, now);
                    });
                });
            });
    }

    fn backteller_panel(&self, ui: &mut egui::Ui, now: f32) {
        egui::Panel::bottom("backteller_voice")
            .resizable(false)
            .exact_size(76.0)
            .frame(
                egui::Frame::default()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show(ui, |ui| {
                self.dialogue.draw_backteller(ui, &self.config, now);
            });
    }
}

impl eframe::App for RodeoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let now_f32 = now as f32;
        if self.last_move_at == 0.0 && self.last_move.is_some() {
            self.last_move_at = now;
        }

        self.poll_engine(&ctx);
        self.check_clock(now_f32);
        self.maybe_start_engine(now_f32);
        self.character
            .update(now_f32, self.position.fullmove, self.game_over);
        if self.clock.active_side().is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        let (rodeo_voice, backteller_voice) = self.effective_voices();
        self.dialogue.set_enabled(rodeo_voice, backteller_voice);
        self.dialogue.set_cooldown(self.config.dialogue_cooldown);
        self.dialogue.update(
            now_f32,
            self.config.animations,
            rodeo_voice,
            backteller_voice,
            self.config.dialogue_speed,
        );
        if self.dialogue.is_animating() || self.dialogue.has_pending() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        self.effects.update(now_f32);

        if self.screen == Screen::Welcome {
            self.welcome_screen(ui, now_f32);
            return;
        }

        if self.story_enabled() {
            self.rodeo_panel(ui, now_f32);
        }

        let config_before = self.config.clone();
        self.side_panel(ui);
        if self.config != config_before {
            self.config.save();
        }
        if self.story_enabled() {
            self.backteller_panel(ui, now_f32);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BACKGROUND))
            .show(ui, |ui| {
                self.draw_board(ui);
            });

        // Checkmate cinematic, over everything, until it ends.
        if self.finale.is_active() {
            ctx.request_repaint_after(Duration::from_millis(16));
            let painter = ctx.layer_painter(egui::LayerId {
                order: egui::Order::Foreground,
                id: egui::Id::unique("rodeo_finale"),
            });
            let screen_rect = ctx.viewport_rect();
            if !self.finale.draw(&painter, screen_rect, now_f32) {
                self.finale.clear();
            }
        }
    }
}

fn clock_times(config: &GuiConfig) -> (Duration, Duration) {
    (
        Duration::from_secs(config.time_minutes as u64 * 60),
        Duration::from_secs(config.increment_seconds as u64),
    )
}

fn format_score(score: i32) -> String {
    const MATE_THRESHOLD: i32 = 290_000;
    if score.abs() >= MATE_THRESHOLD {
        let plies = 300_000 - score.abs();
        let moves = ((plies + 1) / 2).max(1);
        if score > 0 {
            format!("mate in {moves}")
        } else {
            format!("mated in {moves}")
        }
    } else {
        format!("{:+.2}", score as f32 / 100.0)
    }
}

fn draw_board_frame(painter: &egui::Painter, board: Rect) {
    let outer = board.expand(9.0);
    painter.rect_filled(
        outer.translate(Vec2::new(0.0, 5.0)),
        14.0,
        Color32::from_black_alpha(85),
    );
    painter.rect_filled(outer, 12.0, Color32::from_rgb(35, 28, 23));
    painter.rect_stroke(
        outer,
        12.0,
        Stroke::new(1.5, Color32::from_rgb(105, 76, 48)),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        board.expand(1.0),
        2.0,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 221, 168, 48)),
        StrokeKind::Inside,
    );
}

fn fire_color(color: Color32, alpha: f32, pulse: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha * pulse).clamp(0.0, 255.0) as u8,
    )
}

fn paint_vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    let first = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(first, first + 1, first + 2);
    mesh.add_triangle(first + 1, first + 2, first + 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Subtle stars drifting down the panel background: low alpha, small
/// four-point sparkles, fading in/out at the top and bottom edges. Drawn
/// behind the check glow and flames.
fn draw_falling_stars(painter: &egui::Painter, panel: Rect, time: f64) {
    for i in 0..26u32 {
        let x_frac = ((i as f32) * 0.618_034).fract();
        let speed = 0.55 + ((i * 37) % 10) as f32 * 0.07;
        let phase = ((i * 53) % 97) as f64 / 97.0;
        let cycle = (time * 0.018 * speed as f64 + phase).fract() as f32;
        let x = panel.left() + (0.02 + 0.96 * x_frac) * panel.width();
        let y = panel.top() + cycle * panel.height();
        let fade = (cycle * std::f32::consts::PI).sin();
        let twinkle = 0.7 + 0.3 * (time * 2.0 + i as f64 * 1.7).sin() as f32;
        let alpha = (52.0 * fade * twinkle).clamp(0.0, 70.0) as u8;
        if alpha < 6 {
            continue;
        }
        let r = 2.0 + ((i * 29) % 5) as f32 * 0.5;
        let color = Color32::from_rgba_unmultiplied(255, 242, 205, alpha);
        painter.line_segment(
            [Pos2::new(x, y - r * 2.4), Pos2::new(x, y + r * 2.4)],
            Stroke::new(r * 0.45, color),
        );
        painter.line_segment(
            [Pos2::new(x - r * 1.5, y), Pos2::new(x + r * 1.5, y)],
            Stroke::new(r * 0.40, color.gamma_multiply(0.7)),
        );
        painter.circle_filled(Pos2::new(x, y), r * 0.55, color);
    }
}

fn draw_check_glow(
    painter: &egui::Painter,
    panel: Rect,
    board: Rect,
    cell: f32,
    at_bottom: bool,
    time: f64,
) {
    let pulse = 0.85 + 0.15 * (time * 5.3).sin() as f32;
    let clear = Color32::from_rgba_unmultiplied(255, 22, 14, 0);
    let height = (panel.height() * 0.62)
        .max(board.height() * 0.30)
        .min(panel.height());
    // Layered red light rising from our edge: a faint tall wash, a stronger
    // mid band, and a hot strip right at the edge.
    let red = |alpha: f32| Color32::from_rgba_unmultiplied(255, 22, 14, (alpha * pulse) as u8);
    let rect = if at_bottom {
        Rect::from_min_max(
            Pos2::new(panel.left(), panel.bottom() - height),
            Pos2::new(panel.right(), panel.bottom()),
        )
    } else {
        Rect::from_min_max(
            Pos2::new(panel.left(), panel.top()),
            Pos2::new(panel.right(), panel.top() + height),
        )
    };
    if at_bottom {
        paint_vertical_gradient(painter, rect, clear, red(70.0));
        let mid = Rect::from_min_max(
            Pos2::new(panel.left(), panel.bottom() - height * 0.45),
            Pos2::new(panel.right(), panel.bottom()),
        );
        paint_vertical_gradient(painter, mid, clear, red(120.0));
    } else {
        paint_vertical_gradient(painter, rect, red(70.0), clear);
        let mid = Rect::from_min_max(
            Pos2::new(panel.left(), panel.top()),
            Pos2::new(panel.right(), panel.top() + height * 0.45),
        );
        paint_vertical_gradient(painter, mid, red(120.0), clear);
    }

    let bar = if at_bottom {
        Rect::from_min_max(
            Pos2::new(panel.left(), panel.bottom() - cell * 0.30),
            Pos2::new(panel.right(), panel.bottom()),
        )
    } else {
        Rect::from_min_max(
            Pos2::new(panel.left(), panel.top()),
            Pos2::new(panel.right(), panel.top() + cell * 0.30),
        )
    };
    painter.rect_filled(
        bar,
        0.0,
        Color32::from_rgba_unmultiplied(255, 48, 22, (110.0 * pulse) as u8),
    );

    // Hot glow blobs along the *entire* edge of the panel (not just the
    // board's width), filling the empty margins beside/under the board.
    let count = (panel.width() / (cell * 0.55)).ceil().max(8.0) as usize;
    for i in 0..count {
        let t = (i as f32 + 0.5) / count as f32;
        let x = panel.left() + t * panel.width();
        let y = if at_bottom {
            panel.bottom()
        } else {
            panel.top()
        };
        let flicker = 0.72 + 0.28 * (time * 3.1 + i as f64 * 0.61).sin() as f32;
        for (radius, alpha) in [(2.1, 16.0), (1.3, 30.0), (0.7, 46.0)] {
            painter.circle_filled(
                Pos2::new(x, y),
                cell * radius * flicker,
                Color32::from_rgba_unmultiplied(255, 30, 18, (alpha * pulse) as u8),
            );
        }
    }
    // Corner fires: extra glow where the side margins meet our edge.
    let corners = [
        Pos2::new(
            panel.left(),
            if at_bottom {
                panel.bottom()
            } else {
                panel.top()
            },
        ),
        Pos2::new(
            panel.right(),
            if at_bottom {
                panel.bottom()
            } else {
                panel.top()
            },
        ),
    ];
    for corner in corners {
        painter.circle_filled(
            corner,
            cell * 2.6 * (0.8 + 0.2 * (time * 4.0).sin() as f32),
            Color32::from_rgba_unmultiplied(255, 36, 16, (30.0 * pulse) as u8),
        );
    }
    let _ = board;
}

fn flame_tongue(
    painter: &egui::Painter,
    x: f32,
    base_y: f32,
    height: f32,
    width: f32,
    lean: f32,
    pulse: f32,
) {
    let left = Pos2::new(x - width, base_y);
    let right = Pos2::new(x + width, base_y);
    let tip = Pos2::new(x + lean, base_y - height);
    // Faint outer halo so the tongue reads bigger than its bright core.
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(x - width * 1.9, base_y),
            Pos2::new(x + width * 1.9, base_y),
            Pos2::new(x + lean * 1.5, base_y - height * 1.30),
        ],
        fire_color(FIRE_RED, 52.0, pulse),
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![left, right, tip],
        fire_color(FIRE_RED, 178.0, pulse),
        Stroke::NONE,
    ));

    let mid_base = base_y - height * 0.16;
    let mid_tip = Pos2::new(x + lean * 0.68, base_y - height * 0.74);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(x - width * 0.70, mid_base),
            Pos2::new(x + width * 0.70, mid_base),
            mid_tip,
        ],
        fire_color(FIRE_ORANGE, 228.0, pulse),
        Stroke::NONE,
    ));

    let core_base = base_y - height * 0.28;
    let core_tip = Pos2::new(x + lean * 0.32, base_y - height * 0.48);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(x - width * 0.30, core_base),
            Pos2::new(x + width * 0.30, core_base),
            core_tip,
        ],
        fire_color(FIRE_YELLOW, 248.0, pulse),
        Stroke::NONE,
    ));

    painter.circle_filled(
        Pos2::new(x + lean * 0.15, base_y - height * 0.12),
        width * 0.42,
        fire_color(FIRE_CORE, 235.0, pulse),
    );
}

fn draw_check_fire(
    painter: &egui::Painter,
    panel: Rect,
    board: Rect,
    cell: f32,
    at_bottom: bool,
    time: f64,
) {
    let edge = if at_bottom {
        board.bottom()
    } else {
        board.top()
    };
    // `sign` points from our edge into the panel: +1 flames rise upward
    // from the bottom, -1 they lick downward from the top.
    let sign = if at_bottom { 1.0 } else { -1.0 };
    let pulse = 0.86 + 0.14 * (time * 7.0).sin() as f32;
    // Glow spans the whole panel width, using the empty margins left and
    // right of the board, not just the board's own edge.
    let glow_count = (panel.width() / (cell * 0.24)).ceil().max(24.0) as usize;

    for i in 0..glow_count {
        let t = (i as f32 + 0.5) / glow_count as f32;
        let x = panel.left() + t * panel.width();
        let flicker = 0.78 + 0.22 * (time * 4.5 + i as f64 * 0.7).sin() as f32;
        for (radius, color, alpha) in [
            (1.70, FIRE_RED, 26.0),
            (1.05, FIRE_RED, 42.0),
            (0.55, FIRE_ORANGE, 55.0),
            (0.26, FIRE_YELLOW, 70.0),
        ] {
            painter.circle_filled(
                Pos2::new(x, edge),
                cell * radius * flicker,
                fire_color(color, alpha, pulse),
            );
        }
    }

    let base_y = edge + sign * cell * 0.06;
    // A wall of fire along our whole side: the board's edge extended to the
    // panel's left/right edges through the empty margins.
    let flames = (panel.width() / (cell * 0.16)).ceil().max(24.0) as usize;

    for i in 0..flames {
        let t = (i as f32 + 0.5) / flames as f32;
        let phase = time * 3.4 + i as f64 * 1.73;
        let sway = (phase * 0.8).sin() as f32;
        let x = panel.left() + t * panel.width() + sway * cell * 0.045;
        let h = sign * cell * (1.05 + 0.85 * ((phase * 1.3).sin() * 0.5 + 0.5) as f32);
        let w = cell * (0.115 + 0.045 * ((phase * 0.9 + 1.2).sin() * 0.5 + 0.5) as f32);
        let lean = cell * 0.13 * ((phase * 1.1 + 0.6).sin()) as f32;
        flame_tongue(painter, x, base_y, h, w, lean, pulse);
    }

    // Second, taller wall right at the panel's own edge (bottom for us,
    // top for RODEO), also spanning the full width.
    let outer_base = if at_bottom {
        panel.bottom() + cell * 0.10
    } else {
        panel.top() - cell * 0.10
    };
    let outer_flames = (panel.width() / (cell * 0.18)).ceil().max(20.0) as usize;
    for i in 0..outer_flames {
        let t = (i as f32 + 0.5) / outer_flames as f32;
        let phase = time * 3.9 + i as f64 * 1.37;
        let sway = (phase * 0.7).sin() as f32;
        let x = panel.left() + t * panel.width() + sway * cell * 0.06;
        let h = sign * cell * (0.85 + 1.05 * ((phase * 1.2).sin() * 0.5 + 0.5) as f32);
        let w = cell * (0.105 + 0.042 * ((phase * 1.4).sin() * 0.5 + 0.5) as f32);
        let lean = cell * 0.11 * ((phase * 0.9 + 0.4).sin()) as f32;
        flame_tongue(painter, x, outer_base, h, w, lean, pulse);
    }

    // Flame columns climbing the empty left/right margins on our half of
    // the panel, so the fire wraps the whole side, corners included.
    let side_start = if at_bottom {
        panel.bottom()
    } else {
        panel.top()
    };
    let side_end = board.center().y;
    let side_fire = 9;
    for side in 0..2 {
        let x = if side == 0 {
            panel.left() + cell * 0.16
        } else {
            panel.right() - cell * 0.16
        };
        for i in 0..side_fire {
            let t = i as f32 / (side_fire - 1) as f32;
            let y = side_start + (side_end - side_start) * t;
            let phase = time * 4.1 + i as f64 * 1.91 + side as f64 * 2.7;
            let h =
                sign * cell * (0.75 + 0.75 * ((phase * 1.1).sin() * 0.5 + 0.5) as f32 + t * 0.35);
            let w = cell * (0.085 + 0.035 * ((phase * 1.5).sin() * 0.5 + 0.5) as f32);
            let lean = cell * 0.12 * ((phase * 0.8 + 0.9).sin()) as f32
                + if side == 0 { cell * 0.05 } else { -cell * 0.05 };
            flame_tongue(painter, x, y + sign * cell * 0.08, h, w, lean, pulse);
        }
    }

    // Sparks drifting across the full width of our side.
    let sparks = (flames / 2).max(14);
    for i in 0..sparks {
        let t = ((time * 0.85 + i as f64 * 0.37) % 1.0) as f32;
        let x = panel.left() + ((i as f32 * 0.618).fract()) * panel.width();
        let y = if at_bottom {
            panel.bottom() - t * cell * 2.60
        } else {
            panel.top() + t * cell * 2.60
        };
        let alpha = (1.0 - t) * 235.0;
        painter.circle_filled(
            Pos2::new(x, y),
            cell * (0.016 + 0.020 * (1.0 - t)),
            fire_color(FIRE_CORE, alpha, pulse),
        );
    }

    // Burning lines: along the board edge (extended across the margins)
    // and along the panel edge itself.
    painter.line_segment(
        [
            Pos2::new(panel.left(), edge),
            Pos2::new(panel.right(), edge),
        ],
        Stroke::new(cell * 0.030, fire_color(FIRE_YELLOW, 150.0, pulse)),
    );
    let panel_edge_y = if at_bottom {
        panel.bottom()
    } else {
        panel.top()
    };
    painter.line_segment(
        [
            Pos2::new(panel.left(), panel_edge_y),
            Pos2::new(panel.right(), panel_edge_y),
        ],
        Stroke::new(cell * 0.038, fire_color(FIRE_ORANGE, 165.0, pulse)),
    );
    // And up both side margins of our half.
    for x in [panel.left(), panel.right()] {
        painter.line_segment(
            [Pos2::new(x, panel_edge_y), Pos2::new(x, board.center().y)],
            Stroke::new(cell * 0.026, fire_color(FIRE_RED, 120.0, pulse)),
        );
    }
}

/// A crown worn over the top of a piece's head: three spikes with ball
/// tips over a base band. Sized to sit across the king/queen crown area.
fn draw_crown(
    painter: &egui::Painter,
    center: Pos2,
    cell: f32,
    fill: Color32,
    outline_color: Color32,
) {
    let half = cell * 0.26;
    // Sit a little lower, down over the piece's own crown/head.
    let base_y = center.y - cell * 0.24;
    let tip_y = center.y - cell * 0.40;
    let mid_tip_y = tip_y - cell * 0.03;
    let valley_y = center.y - cell * 0.32;
    let cx = center.x;
    let stroke = Stroke::new((cell * 0.025).max(1.0), outline_color);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(cx - half, base_y),
            Pos2::new(cx - half, tip_y + cell * 0.02),
            Pos2::new(cx - half * 0.5, valley_y),
            Pos2::new(cx, mid_tip_y),
            Pos2::new(cx + half * 0.5, valley_y),
            Pos2::new(cx + half, tip_y + cell * 0.02),
            Pos2::new(cx + half, base_y),
        ],
        fill,
        stroke,
    ));
    // Ball tips.
    for (x, y) in [
        (cx - half, tip_y + cell * 0.02),
        (cx, mid_tip_y),
        (cx + half, tip_y + cell * 0.02),
    ] {
        painter.circle_filled(Pos2::new(x, y), cell * 0.045, fill);
        painter.circle_stroke(Pos2::new(x, y), cell * 0.045, stroke);
    }
    // Base band.
    painter.line_segment(
        [
            Pos2::new(cx - half, base_y - cell * 0.045),
            Pos2::new(cx + half, base_y - cell * 0.045),
        ],
        Stroke::new(cell * 0.035, outline_color.gamma_multiply(0.55)),
    );
}

fn draw_check_pulse(painter: &egui::Painter, center: Pos2, cell: f32, time: f64) {
    let pulse = ((time * 6.0).sin() * 0.5 + 0.5) as f32;
    let radius = cell * (0.39 + 0.035 * pulse);
    painter.circle_stroke(
        center,
        radius * 1.16,
        Stroke::new(cell * 0.07, fire_color(CHECK_TEXT, 34.0, 1.0)),
    );
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(
            cell * 0.028,
            fire_color(CHECK_TEXT, 150.0 + 70.0 * pulse, 1.0),
        ),
    );
}

struct PieceArt<'a> {
    painter: &'a egui::Painter,
    center: Pos2,
    scale: f32,
    fill: Color32,
    light: Color32,
    shade: Color32,
    outline: Color32,
    accent: Color32,
    highlight: Color32,
}

impl<'a> PieceArt<'a> {
    fn new(painter: &'a egui::Painter, center: Pos2, cell: f32, color: Color) -> Self {
        let (fill, light, shade, outline, accent, highlight) = if color == Color::White {
            (
                Color32::from_rgb(242, 232, 214),
                Color32::from_rgb(255, 249, 236),
                Color32::from_rgb(194, 176, 146),
                Color32::from_rgb(57, 43, 31),
                Color32::from_rgb(176, 128, 60),
                Color32::from_rgba_unmultiplied(255, 255, 255, 78),
            )
        } else {
            (
                Color32::from_rgb(39, 40, 47),
                Color32::from_rgb(74, 76, 88),
                Color32::from_rgb(18, 19, 24),
                Color32::from_rgb(8, 9, 13),
                Color32::from_rgb(216, 174, 90),
                Color32::from_rgba_unmultiplied(154, 172, 204, 58),
            )
        };

        Self {
            painter,
            center,
            scale: cell * 0.82,
            fill,
            light,
            shade,
            outline,
            accent,
            highlight,
        }
    }

    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.center + Vec2::new(x * self.scale, y * self.scale)
    }

    fn stroke(&self) -> Stroke {
        Stroke::new(self.scale * 0.020, self.outline)
    }

    fn thin_stroke(&self, color: Color32, width: f32) -> Stroke {
        Stroke::new(self.scale * width, color)
    }

    fn poly(&self, points: &[(f32, f32)], fill: Color32, stroke: Stroke) {
        let points = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter
            .add(egui::Shape::convex_polygon(points, fill, stroke));
    }

    fn ell(&self, x: f32, y: f32, rx: f32, ry: f32, fill: Color32) {
        self.painter.add(egui::Shape::ellipse_filled(
            self.p(x, y),
            Vec2::new(rx * self.scale, ry * self.scale),
            fill,
        ));
    }

    fn ell_stroke(&self, x: f32, y: f32, rx: f32, ry: f32) {
        self.painter.add(egui::Shape::ellipse_stroke(
            self.p(x, y),
            Vec2::new(rx * self.scale, ry * self.scale),
            self.stroke(),
        ));
    }

    fn circle(&self, x: f32, y: f32, radius: f32, fill: Color32) {
        self.painter
            .circle_filled(self.p(x, y), radius * self.scale, fill);
    }

    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: Stroke) {
        self.painter
            .line_segment([self.p(x1, y1), self.p(x2, y2)], stroke);
    }

    fn contour(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(egui::Shape::line(points, self.stroke()));
    }

    fn base(&self) {
        self.ell(0.0, 0.45, 0.36, 0.10, Color32::from_black_alpha(68));
        self.ell(0.0, 0.415, 0.335, 0.085, self.shade);
        self.poly(
            &[(-0.33, 0.35), (-0.30, 0.415), (0.30, 0.415), (0.33, 0.35)],
            self.fill,
            self.stroke(),
        );
        self.ell(0.0, 0.35, 0.33, 0.062, self.fill);
        self.ell_stroke(0.0, 0.35, 0.33, 0.062);
        self.ell(0.0, 0.328, 0.255, 0.038, self.light);
        self.line(
            -0.275,
            0.392,
            0.275,
            0.392,
            self.thin_stroke(self.shade, 0.012),
        );
    }

    fn sheen(&self, points: &[(f32, f32)]) {
        self.poly(points, self.highlight, Stroke::NONE);
    }

    fn pawn(&self) {
        self.base();
        self.poly(
            &[(-0.15, 0.34), (-0.11, 0.065), (0.11, 0.065), (0.15, 0.34)],
            self.fill,
            self.stroke(),
        );
        self.ell(0.0, 0.06, 0.13, 0.044, self.fill);
        self.ell_stroke(0.0, 0.06, 0.13, 0.044);
        self.ell(0.0, -0.105, 0.145, 0.145, self.fill);
        self.ell_stroke(0.0, -0.105, 0.145, 0.145);
        self.ell(-0.048, -0.152, 0.052, 0.042, self.light);
        self.sheen(&[
            (-0.072, 0.30),
            (-0.055, 0.10),
            (-0.032, 0.10),
            (-0.048, 0.30),
        ]);
    }

    fn rook(&self) {
        self.base();
        self.poly(
            &[(-0.21, 0.34), (-0.18, -0.045), (0.18, -0.045), (0.21, 0.34)],
            self.fill,
            self.stroke(),
        );
        self.ell(0.0, 0.30, 0.20, 0.040, self.light);
        self.poly(
            &[
                (-0.255, -0.14),
                (-0.255, -0.045),
                (0.255, -0.045),
                (0.255, -0.14),
            ],
            self.fill,
            self.stroke(),
        );
        for x in [-0.195, -0.065, 0.065, 0.195] {
            self.poly(
                &[
                    (x - 0.055, -0.305),
                    (x + 0.055, -0.305),
                    (x + 0.055, -0.125),
                    (x - 0.055, -0.125),
                ],
                self.fill,
                self.stroke(),
            );
        }
        self.line(-0.16, 0.12, 0.16, 0.12, self.thin_stroke(self.shade, 0.012));
        self.line(
            -0.18,
            0.235,
            0.18,
            0.235,
            self.thin_stroke(self.shade, 0.012),
        );
        self.sheen(&[
            (-0.12, 0.30),
            (-0.10, -0.01),
            (-0.06, -0.01),
            (-0.075, 0.30),
        ]);
    }

    fn knight(&self) {
        self.base();
        self.poly(
            &[(-0.165, 0.34), (-0.15, -0.10), (0.10, -0.10), (0.095, 0.34)],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[
                (-0.15, -0.10),
                (-0.175, -0.25),
                (-0.13, -0.35),
                (0.0, -0.22),
                (0.12, -0.10),
                (0.10, -0.04),
            ],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[
                (-0.175, -0.15),
                (-0.18, -0.28),
                (-0.13, -0.35),
                (-0.07, -0.385),
                (0.08, -0.355),
                (0.17, -0.265),
                (0.12, -0.14),
                (0.0, -0.10),
            ],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[
                (0.08, -0.30),
                (0.25, -0.285),
                (0.305, -0.23),
                (0.295, -0.155),
                (0.17, -0.13),
                (0.08, -0.18),
            ],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[(0.02, -0.15), (0.25, -0.115), (0.16, -0.09), (-0.01, -0.11)],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[(0.12, -0.14), (0.25, -0.115), (0.10, -0.06)],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[(-0.11, -0.29), (-0.08, -0.44), (-0.02, -0.33)],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[(0.01, -0.33), (0.06, -0.44), (0.10, -0.30)],
            self.fill,
            Stroke::NONE,
        );
        self.poly(
            &[(-0.18, -0.06), (-0.22, 0.02), (-0.15, 0.02)],
            self.shade,
            Stroke::NONE,
        );
        self.poly(
            &[(-0.19, 0.06), (-0.22, 0.14), (-0.15, 0.12)],
            self.shade,
            Stroke::NONE,
        );
        self.poly(
            &[(-0.18, 0.18), (-0.20, 0.26), (-0.14, 0.24)],
            self.shade,
            Stroke::NONE,
        );
        self.contour(&[
            (-0.17, 0.34),
            (-0.16, 0.10),
            (-0.16, -0.10),
            (-0.18, -0.25),
            (-0.13, -0.35),
            (-0.08, -0.39),
            (-0.06, -0.49),
            (-0.01, -0.39),
            (0.01, -0.38),
            (0.05, -0.47),
            (0.10, -0.36),
            (0.16, -0.30),
            (0.25, -0.29),
            (0.31, -0.23),
            (0.30, -0.15),
            (0.25, -0.115),
            (0.16, -0.10),
            (0.10, -0.06),
            (0.10, 0.34),
        ]);
        self.circle(0.068, -0.282, 0.018, self.outline);
        self.circle(0.271, -0.202, 0.012, self.outline);
        self.line(
            0.20,
            -0.145,
            0.29,
            -0.155,
            self.thin_stroke(self.shade, 0.010),
        );
        self.line(
            0.05,
            -0.135,
            0.16,
            -0.12,
            self.thin_stroke(self.shade, 0.010),
        );
        self.sheen(&[
            (-0.105, 0.29),
            (-0.09, 0.03),
            (-0.055, 0.02),
            (-0.065, 0.29),
        ]);
    }

    fn bishop(&self) {
        self.base();
        self.poly(
            &[(-0.14, 0.34), (-0.10, 0.025), (0.10, 0.025), (0.14, 0.34)],
            self.fill,
            self.stroke(),
        );
        self.ell(0.0, 0.025, 0.13, 0.040, self.fill);
        self.ell_stroke(0.0, 0.025, 0.13, 0.040);
        self.ell(0.0, -0.055, 0.15, 0.045, self.fill);
        self.ell_stroke(0.0, -0.055, 0.15, 0.045);
        self.poly(
            &[
                (-0.16, -0.07),
                (-0.13, -0.22),
                (0.0, -0.43),
                (0.13, -0.22),
                (0.16, -0.07),
                (0.0, 0.0),
            ],
            self.fill,
            self.stroke(),
        );
        self.circle(0.0, -0.43, 0.025, self.accent);
        self.line(
            0.0,
            -0.34,
            0.055,
            -0.15,
            self.thin_stroke(self.accent, 0.022),
        );
        self.sheen(&[
            (-0.075, 0.30),
            (-0.055, 0.055),
            (-0.028, 0.055),
            (-0.045, 0.30),
        ]);
    }

    fn queen(&self) {
        self.base();
        self.poly(
            &[(-0.18, 0.34), (-0.12, 0.025), (0.12, 0.025), (0.18, 0.34)],
            self.fill,
            self.stroke(),
        );
        self.ell(0.0, 0.015, 0.155, 0.043, self.fill);
        self.ell_stroke(0.0, 0.015, 0.155, 0.043);
        self.ell(0.0, -0.06, 0.19, 0.055, self.fill);
        self.ell_stroke(0.0, -0.06, 0.19, 0.055);

        for (x, peak, half) in [
            (-0.20, -0.30, 0.052),
            (-0.10, -0.385, 0.048),
            (0.0, -0.435, 0.044),
            (0.10, -0.385, 0.048),
            (0.20, -0.30, 0.052),
        ] {
            self.poly(
                &[(x - half, -0.12), (x + half, -0.12), (x, peak)],
                self.fill,
                self.stroke(),
            );
            self.circle(x, peak, 0.024, self.accent);
        }

        self.poly(
            &[
                (-0.235, -0.145),
                (-0.235, -0.065),
                (0.235, -0.065),
                (0.235, -0.145),
            ],
            self.fill,
            self.stroke(),
        );
        for x in [-0.12, 0.0, 0.12] {
            self.circle(x, -0.105, 0.018, self.accent);
        }
        self.sheen(&[
            (-0.105, 0.30),
            (-0.075, 0.045),
            (-0.042, 0.045),
            (-0.065, 0.30),
        ]);
    }

    fn king(&self) {
        self.base();
        self.poly(
            &[(-0.19, 0.34), (-0.13, 0.025), (0.13, 0.025), (0.19, 0.34)],
            self.fill,
            self.stroke(),
        );
        self.ell(0.0, 0.015, 0.16, 0.044, self.fill);
        self.ell_stroke(0.0, 0.015, 0.16, 0.044);
        self.ell(0.0, -0.065, 0.20, 0.058, self.fill);
        self.ell_stroke(0.0, -0.065, 0.20, 0.058);

        for (x, peak) in [(-0.17, -0.30), (0.17, -0.30)] {
            self.poly(
                &[(x - 0.055, -0.13), (x + 0.055, -0.13), (x, peak)],
                self.fill,
                self.stroke(),
            );
            self.circle(x, peak, 0.024, self.accent);
        }
        self.poly(
            &[
                (-0.105, -0.13),
                (-0.08, -0.30),
                (0.08, -0.30),
                (0.105, -0.13),
            ],
            self.fill,
            self.stroke(),
        );
        self.poly(
            &[
                (-0.235, -0.145),
                (-0.235, -0.065),
                (0.235, -0.065),
                (0.235, -0.145),
            ],
            self.fill,
            self.stroke(),
        );

        self.poly(
            &[
                (-0.038, -0.46),
                (-0.038, -0.225),
                (0.038, -0.225),
                (0.038, -0.46),
            ],
            self.fill,
            self.stroke(),
        );
        self.poly(
            &[
                (-0.115, -0.365),
                (0.115, -0.365),
                (0.115, -0.302),
                (-0.115, -0.302),
            ],
            self.fill,
            self.stroke(),
        );
        self.poly(
            &[
                (-0.018, -0.438),
                (-0.018, -0.245),
                (0.018, -0.245),
                (0.018, -0.438),
            ],
            self.accent,
            Stroke::NONE,
        );
        self.poly(
            &[
                (-0.092, -0.347),
                (0.092, -0.347),
                (0.092, -0.320),
                (-0.092, -0.320),
            ],
            self.accent,
            Stroke::NONE,
        );
        for x in [-0.13, 0.0, 0.13] {
            self.circle(x, -0.105, 0.017, self.accent);
        }
        self.sheen(&[
            (-0.11, 0.30),
            (-0.08, 0.045),
            (-0.045, 0.045),
            (-0.07, 0.30),
        ]);
    }
}

fn square_to_screen(sq: u8, orientation: Color) -> (usize, usize) {
    let file = (sq & 7) as usize;
    let rank = (sq >> 3) as usize;
    match orientation {
        Color::White => (file, 7 - rank),
        Color::Black => (7 - file, rank),
    }
}

fn square_rect(sq: u8, board: Rect, cell: f32, orientation: Color) -> Rect {
    let (col, row) = square_to_screen(sq, orientation);
    Rect::from_min_size(
        board.min + Vec2::new(col as f32 * cell, row as f32 * cell),
        Vec2::splat(cell),
    )
}

fn screen_to_square(pos: Pos2, board: Rect, cell: f32, orientation: Color) -> Option<u8> {
    let col = ((pos.x - board.left()) / cell).floor() as i32;
    let row = ((pos.y - board.top()) / cell).floor() as i32;
    if !(0..8).contains(&col) || !(0..8).contains(&row) {
        return None;
    }
    let (file, rank) = match orientation {
        Color::White => (col, 7 - row),
        Color::Black => (7 - col, row),
    };
    Some((rank * 8 + file) as u8)
}

fn draw_piece(painter: &egui::Painter, center: Pos2, cell: f32, code: u8) {
    let color = code_color(code);
    let kind = code_kind(code);
    let art = PieceArt::new(painter, center, cell, color);

    match kind {
        PieceType::Pawn => art.pawn(),
        PieceType::Rook => art.rook(),
        PieceType::Knight => art.knight(),
        PieceType::Bishop => art.bishop(),
        PieceType::Queen => art.queen(),
        PieceType::King => art.king(),
    }
}

fn draw_coordinates(painter: &egui::Painter, board: Rect, cell: f32, orientation: Color) {
    let font = FontId::proportional(cell * 0.16);
    let color = Color32::from_rgba_unmultiplied(40, 40, 40, 145);
    let (bottom_rank, left_file) = match orientation {
        Color::White => (0u8, 0u8),
        Color::Black => (7u8, 7u8),
    };

    for i in 0..8u8 {
        let file_sq = bottom_rank * 8 + i;
        let (col, row) = square_to_screen(file_sq, orientation);
        let file_rect = Rect::from_min_size(
            board.min + Vec2::new(col as f32 * cell, row as f32 * cell),
            Vec2::splat(cell),
        );
        let file_char = (b'a' + i) as char;
        painter.text(
            file_rect.right_bottom() - Vec2::new(cell * 0.10, cell * 0.06),
            Align2::RIGHT_BOTTOM,
            file_char,
            font.clone(),
            color,
        );

        let rank_sq = i * 8 + left_file;
        let (col_r, row_r) = square_to_screen(rank_sq, orientation);
        let rank_rect = Rect::from_min_size(
            board.min + Vec2::new(col_r as f32 * cell, row_r as f32 * cell),
            Vec2::splat(cell),
        );
        let rank_char = (b'1' + i) as char;
        painter.text(
            rank_rect.left_top() + Vec2::new(cell * 0.08, cell * 0.04),
            Align2::LEFT_TOP,
            rank_char,
            font.clone(),
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_board() -> Rect {
        Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::splat(560.0))
    }

    #[test]
    fn coordinates_round_trip() {
        let cell = 70.0;
        for orientation in [Color::White, Color::Black] {
            for sq in 0..64u8 {
                let rect = square_rect(sq, test_board(), cell, orientation);
                let round_trip = screen_to_square(rect.center(), test_board(), cell, orientation);
                assert_eq!(
                    round_trip,
                    Some(sq),
                    "orientation {orientation:?}, square {sq}"
                );
            }
        }
    }

    #[test]
    fn square_colors_match_a_real_board() {
        let is_light = |sq: u8| (sq + (sq >> 3)) % 2 == 1;
        assert!(!is_light(0), "a1 should be dark");
        assert!(is_light(7), "h1 should be light");
        assert!(is_light(56), "a8 should be light");
        assert!(!is_light(63), "h8 should be dark");
    }

    #[test]
    fn human_can_play_e2e4() {
        let mut app = RodeoApp::fresh();
        app.on_square_click(12, 0.0); // e2
        assert_eq!(app.selected, Some(12));
        app.on_square_click(28, 0.0); // e4
        assert_eq!(app.position.side, Color::Black);
        let last = app.last_move.expect("last move");
        assert_eq!((last.from, last.to), (12, 28));
        assert!(app.selected.is_none());
        assert!(!app.legal.is_empty());
    }

    #[test]
    fn opponent_piece_cannot_be_selected() {
        let mut app = RodeoApp::fresh();
        app.on_square_click(52, 0.0); // e7, a black pawn
        assert!(app.selected.is_none());
        assert_eq!(app.position.side, Color::White);
    }

    #[test]
    fn engine_replies_when_human_is_black() {
        let mut app = RodeoApp::fresh();
        app.human_color = Color::Black;
        app.reset_game();
        app.maybe_start_engine(0.0);
        let rx = app.rx.take().expect("engine search started");
        let (generation, searcher, result) = rx
            .recv_timeout(Duration::from_secs(20))
            .expect("engine reply");
        assert_eq!(generation, app.generation);
        assert!(
            result.best_move.is_some(),
            "engine must return a legal move"
        );
        app.searcher = Some(searcher);
    }

    #[test]
    fn capture_updates_material_history_and_dialogue() {
        let mut app = RodeoApp::fresh_with_dialogue();
        for now in [0.5, 4.0, 8.0, 12.0] {
            app.dialogue.update(now, true, true, true, 38.0);
        }
        app.position =
            rodeo::board::fen::parse_fen("4k3/8/8/8/8/8/4p3/4K2R w - - 0 1").expect("valid fen");
        app.refresh();
        app.on_square_click(4, 12.0); // e1
        app.on_square_click(12, 12.0); // e2, captures the pawn
        assert_eq!(app.material.advantage(Color::White), 5);
        assert_eq!(app.material_flash, Some((5, 12.0)));
        assert_eq!(app.move_history.len(), 1);
        assert!(app.dialogue.has_pending());
    }

    #[test]
    fn app_starts_on_the_welcome_screen() {
        let app = RodeoApp::with_config(GuiConfig::default(), 0.0);
        assert_eq!(app.screen, Screen::Welcome);
    }

    #[test]
    fn free_play_has_no_opening_gate_and_story_does() {
        let mut story = RodeoApp::fresh_with_dialogue();
        story.reset_game();
        assert!(story.dialogue.opening_gate_active(0.5));
        assert!(story.story_enabled());

        let mut free = RodeoApp::fresh_with_dialogue();
        free.config.mode = GameMode::FreePlay;
        free.reset_game();
        assert!(!free.story_enabled());
        assert_eq!(free.effective_voices(), (false, false));
        assert!(!free.dialogue.opening_gate_active(0.5));
        // White to move and immediately playable.
        assert!(free.is_human_turn(0.5));
    }

    #[test]
    fn rodeo_checkmate_starts_the_finale_only_in_story() {
        // Fool's mate (1. f3 e5 2. g4 ...Qh4#): White is mated.
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2";

        let mut story = RodeoApp::fresh_with_dialogue();
        story.position = rodeo::board::fen::parse_fen(fen).expect("fen");
        story.refresh();
        story.apply_move_common(Move::new(59, 31), 1.0); // d8 -> h4
        assert!(story.game_over);
        assert!(story.finale.is_active());
        assert_eq!(
            story.finale.phase(2.0),
            Some(crate::finale::FinalePhase::Prepare)
        );
        assert_eq!(
            story.finale.phase(1.0 + crate::finale::WHITE_AT),
            Some(crate::finale::FinalePhase::WhiteOut)
        );

        let mut free = RodeoApp::fresh();
        free.position = rodeo::board::fen::parse_fen(fen).expect("fen");
        free.refresh();
        free.apply_move_common(Move::new(59, 31), 1.0);
        assert!(free.game_over);
        assert!(!free.finale.is_active());
    }

    #[test]
    fn crowned_queen_is_tracked_and_lost_on_capture() {
        // Human is White, so RODEO's crowned queen starts on d8 (59).
        let mut app = RodeoApp::fresh_with_dialogue();
        assert_eq!(app.rodeo_queen, Some(59));

        // Fool's mate setup: ...Qd8-h4 moves the crowned queen to h4 (31).
        app.position = rodeo::board::fen::parse_fen(
            "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2",
        )
        .expect("fen");
        app.refresh();
        app.apply_move_common(Move::new(59, 31), 1.0);
        assert_eq!(app.rodeo_queen, Some(31));

        // Capturing her removes the crown for good.
        let mut app = RodeoApp::fresh();
        app.position =
            rodeo::board::fen::parse_fen("4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1").expect("fen");
        app.rodeo_queen = Some(35); // d5
        app.refresh();
        app.apply_move_common(Move::new(28, 35), 1.0); // e4 pawn captures d5
        assert_eq!(app.rodeo_queen, None);
    }

    #[test]
    fn promotion_never_becomes_the_crowned_queen() {
        // RODEO (Black) promotes a pawn; the tracked queen stays on d8.
        let mut app = RodeoApp::fresh();
        app.position =
            rodeo::board::fen::parse_fen("4k2q/8/8/8/8/8/p7/4K3 b - - 0 1").expect("fen");
        app.refresh();
        let mut promo = Move::new(8, 0);
        promo.promo = PieceType::Queen.index() as u8;
        app.apply_move_common(promo, 1.0);
        assert_eq!(
            code_kind(app.position.board[0]),
            PieceType::Queen,
            "promotion produced a queen"
        );
        assert_eq!(app.rodeo_queen, Some(59));
        assert_ne!(app.rodeo_queen, Some(0));
    }

    #[test]
    fn promotion_defaults_to_queen() {
        let mut app = RodeoApp::fresh();
        app.position =
            rodeo::board::fen::parse_fen("7k/P7/8/8/8/8/8/7K w - - 0 1").expect("valid fen");
        app.refresh();
        app.on_square_click(48, 0.0); // a7
        app.on_square_click(56, 0.0); // a8
        let last = app.last_move.expect("promotion");
        assert_eq!(last.promo as usize, PieceType::Queen.index());
    }
}
