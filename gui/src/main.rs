#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use rodeo::board::movegen::generate_legal;
use rodeo::board::position::Position;
use rodeo::board::{code_color, code_kind, move_to_uci, Color, Move, PieceType};
use rodeo::engine::search::{SearchResult, Searcher};
use rodeo::engine::time::SearchLimits;
use rodeo::personality::{messages, Event};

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

const CHESS_FONT_PATHS: &[&str] = &[
    "/usr/share/fonts/gnu-free/FreeSerif.otf",
    "/usr/share/fonts/truetype/freefont/FreeSerif.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "C:\\Windows\\Fonts\\seguisym.ttf",
    "C:\\Windows\\Fonts\\DejaVuSans.ttf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/System/Library/Fonts/Apple Symbols.ttf",
];

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RODEO")
            .with_inner_size([880.0, 700.0])
            .with_min_inner_size([640.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "RODEO",
        options,
        Box::new(|cc| Ok(Box::new(RodeoApp::new(cc)))),
    )
}

struct RodeoApp {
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
    has_chess_font: bool,
}

impl RodeoApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let has_chess_font = install_chess_font(&cc.egui_ctx);
        RodeoApp::fresh(has_chess_font)
    }

    fn fresh(has_chess_font: bool) -> Self {
        let mut app = RodeoApp {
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
            has_chess_font,
        };
        app.reset_game();
        app
    }

    fn reset_game(&mut self) {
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
        self.message = messages::line(Event::NewGame).to_string();
        self.refresh();
    }

    fn refresh(&mut self) {
        self.legal = generate_legal(&mut self.position);

        if self.legal.is_empty() {
            self.game_over = true;
            if self.position.in_check(self.position.side) {
                self.status = if self.position.side == self.human_color {
                    "Checkmate. RODEO wins.".to_owned()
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
            self.status = "Draw by fifty-move rule.".to_owned();
            return;
        }
        if self.position.insufficient_material() {
            self.game_over = true;
            self.status = "Draw by insufficient material.".to_owned();
            return;
        }
        if self.position.repetition_count() >= 2 {
            self.game_over = true;
            self.status = "Draw by threefold repetition.".to_owned();
            return;
        }

        self.game_over = false;
        self.status = if self.position.in_check(self.position.side) {
            if self.position.side == self.human_color {
                "You are in check.".to_owned()
            } else {
                "RODEO is in check.".to_owned()
            }
        } else if self.position.side == self.human_color {
            "Your move.".to_owned()
        } else {
            "RODEO to move.".to_owned()
        };
    }

    fn is_human_turn(&self) -> bool {
        !self.game_over && self.rx.is_none() && self.position.side == self.human_color
    }

    fn maybe_start_engine(&mut self) {
        if self.game_over || self.rx.is_some() || self.position.side == self.human_color {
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
        self.message = "RODEO is thinking...".to_owned();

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

        match rx.try_recv() {
            Ok((generation, searcher, result)) => {
                if generation == self.generation {
                    self.current_stop = None;
                    self.searcher = Some(searcher);
                    if let Some(mv) = result.best_move {
                        self.apply_engine_move(mv, &result);
                    } else {
                        self.refresh();
                        self.message = "No legal moves.".to_owned();
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.rx = Some(rx);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.current_stop = None;
                self.message = messages::line(Event::Error).to_owned();
            }
        }
    }

    fn apply_engine_move(&mut self, mv: Move, result: &SearchResult) {
        let uci = move_to_uci(&mv);
        self.position.make_move(mv);
        self.last_move = Some(mv);
        self.last_move_at = 0.0;
        self.selected = None;
        self.engine_info = format!(
            "depth {}  ·  eval {}  ·  {} nodes  ·  {} ms",
            result.depth,
            format_score(result.score),
            result.nodes,
            result.time_ms
        );
        let quip = messages::QUIPS
            [(self.position.fullmove as usize + mv.to as usize) % messages::QUIPS.len()];
        self.message = format!("RODEO: {uci} — {quip}");
        self.refresh();
    }

    fn apply_human_move(&mut self, mv: Move) {
        let uci = move_to_uci(&mv);
        self.position.make_move(mv);
        self.last_move = Some(mv);
        self.last_move_at = 0.0;
        self.selected = None;
        self.message = format!("You: {uci}");
        self.refresh();
    }

    fn on_square_click(&mut self, sq: u8) {
        if !self.is_human_turn() {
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
                self.apply_human_move(mv);
                return;
            }
        }

        if self.own_piece_at(sq) {
            self.selected = Some(sq);
        } else {
            self.selected = None;
        }
    }

    fn own_piece_at(&self, sq: u8) -> bool {
        let code = self.position.board[sq as usize];
        code != 0 && code_color(code) == self.position.side
    }

    fn draw_board(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_rect_before_wrap();
        let board_px = (avail.width().min(avail.height()) - 32.0).max(240.0);
        let board_rect = Rect::from_center_size(avail.center(), Vec2::splat(board_px));
        let cell = board_px / 8.0;
        let response = ui.interact(
            board_rect,
            ui.scope_id().with("rodeo_board"),
            Sense::click(),
        );
        let painter = ui.painter_at(board_rect);

        let now = ui.input(|i| i.time);
        if self.last_move.is_some() && now - self.last_move_at < 2.0 {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }

        let hover_sq = response
            .hover_pos()
            .and_then(|p| screen_to_square(p, board_rect, cell, self.human_color));
        let check_sq = if self.position.in_check(self.position.side) {
            Some(self.position.king_square(self.position.side))
        } else {
            None
        };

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
            } else if hover_sq == Some(sq) && self.is_human_turn() {
                painter.rect_filled(rect, 0.0, HOVER);
            }

            if check_sq == Some(sq) {
                painter.rect_filled(rect, 0.0, CHECK);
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

        draw_coordinates(&painter, board_rect, cell, self.human_color);

        for sq in 0..64u8 {
            let code = self.position.board[sq as usize];
            if code == 0 {
                continue;
            }
            let rect = square_rect(sq, board_rect, cell, self.human_color);
            draw_piece(&painter, rect.center(), cell, code, self.has_chess_font);
        }

        if response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                if let Some(sq) = screen_to_square(pos, board_rect, cell, self.human_color) {
                    self.on_square_click(sq);
                }
            }
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("controls")
            .resizable(false)
            .exact_size(268.0)
            .frame(
                egui::Frame::default()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ui, |ui| {
                ui.heading(
                    egui::RichText::new("RODEO")
                        .size(36.0)
                        .strong()
                        .color(ACCENT),
                );
                ui.label(
                    egui::RichText::new("Relevant One Damn Eye Open Opponent")
                        .small()
                        .color(MUTED),
                );

                ui.add_space(14.0);
                let status_color = if self.game_over {
                    ACCENT
                } else {
                    Color32::WHITE
                };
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

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.label("Play as");
                    if ui
                        .selectable_label(self.human_color == Color::White, "White")
                        .clicked()
                        && self.human_color != Color::White
                    {
                        self.human_color = Color::White;
                        self.reset_game();
                    }
                    if ui
                        .selectable_label(self.human_color == Color::Black, "Black")
                        .clicked()
                        && self.human_color != Color::Black
                    {
                        self.human_color = Color::Black;
                        self.reset_game();
                    }
                });

                ui.add_space(10.0);
                ui.add(egui::Slider::new(&mut self.depth, 1..=12).text("engine depth"));
                ui.add_space(12.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 36.0],
                        egui::Button::new(egui::RichText::new("New game").strong()),
                    )
                    .clicked()
                {
                    self.reset_game();
                }

                ui.add_space(18.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "Click a piece, then a highlighted square. Promotion auto-queens.",
                    )
                    .small()
                    .color(MUTED),
                );

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        egui::RichText::new("RODEO v0.1.0  ·  zero-dependency engine")
                            .small()
                            .color(MUTED),
                    );
                });
            });
    }
}

impl eframe::App for RodeoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if self.last_move_at == 0.0 && self.last_move.is_some() {
            self.last_move_at = now;
        }

        self.poll_engine(&ctx);
        self.maybe_start_engine();
        self.side_panel(ui);

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BACKGROUND))
            .show(ui, |ui| {
                self.draw_board(ui);
            });
    }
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

fn install_chess_font(ctx: &egui::Context) -> bool {
    for path in CHESS_FONT_PATHS {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };

        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "rodeo-chess".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("rodeo-chess".to_owned());
        }
        ctx.set_fonts(fonts);
        return true;
    }
    false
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

fn draw_piece(painter: &egui::Painter, center: Pos2, cell: f32, code: u8, use_unicode: bool) {
    let color = code_color(code);
    let kind = code_kind(code);
    let radius = cell * 0.39;

    let (fill, text, outline) = if color == Color::White {
        (
            Color32::from_rgb(248, 248, 246),
            Color32::from_rgb(28, 30, 34),
            Color32::from_rgb(198, 198, 198),
        )
    } else {
        (
            Color32::from_rgb(36, 38, 44),
            Color32::from_rgb(238, 238, 240),
            Color32::from_rgb(90, 92, 100),
        )
    };

    painter.circle_filled(
        center + Vec2::new(2.0, 3.0),
        radius,
        Color32::from_black_alpha(60),
    );
    painter.circle_filled(center, radius, fill);
    painter.circle_stroke(center, radius, Stroke::new(1.5, outline));

    if use_unicode {
        let glyph = match (color, kind) {
            (Color::White, PieceType::King) => "♔",
            (Color::White, PieceType::Queen) => "♕",
            (Color::White, PieceType::Rook) => "♖",
            (Color::White, PieceType::Bishop) => "♗",
            (Color::White, PieceType::Knight) => "♘",
            (Color::White, PieceType::Pawn) => "♙",
            (Color::Black, PieceType::King) => "♚",
            (Color::Black, PieceType::Queen) => "♛",
            (Color::Black, PieceType::Rook) => "♜",
            (Color::Black, PieceType::Bishop) => "♝",
            (Color::Black, PieceType::Knight) => "♞",
            (Color::Black, PieceType::Pawn) => "♟",
        };
        painter.text(
            center,
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(radius * 1.7),
            text,
        );
    } else {
        let letter = match kind {
            PieceType::King => "K",
            PieceType::Queen => "Q",
            PieceType::Rook => "R",
            PieceType::Bishop => "B",
            PieceType::Knight => "N",
            PieceType::Pawn => "P",
        };
        painter.text(
            center,
            Align2::CENTER_CENTER,
            letter,
            FontId::proportional(radius * 1.1),
            text,
        );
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
        let mut app = RodeoApp::fresh(false);
        app.on_square_click(12); // e2
        assert_eq!(app.selected, Some(12));
        app.on_square_click(28); // e4
        assert_eq!(app.position.side, Color::Black);
        let last = app.last_move.expect("last move");
        assert_eq!((last.from, last.to), (12, 28));
        assert!(app.selected.is_none());
        assert!(!app.legal.is_empty());
    }

    #[test]
    fn opponent_piece_cannot_be_selected() {
        let mut app = RodeoApp::fresh(false);
        app.on_square_click(52); // e7, a black pawn
        assert!(app.selected.is_none());
        assert_eq!(app.position.side, Color::White);
    }

    #[test]
    fn engine_replies_when_human_is_black() {
        let mut app = RodeoApp::fresh(false);
        app.human_color = Color::Black;
        app.reset_game();
        app.maybe_start_engine();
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
    fn promotion_defaults_to_queen() {
        let mut app = RodeoApp::fresh(false);
        app.position =
            rodeo::board::fen::parse_fen("7k/P7/8/8/8/8/8/7K w - - 0 1").expect("valid fen");
        app.refresh();
        app.on_square_click(48); // a7
        app.on_square_click(56); // a8
        let last = app.last_move.expect("promotion");
        assert_eq!(last.promo as usize, PieceType::Queen.index());
    }
}
