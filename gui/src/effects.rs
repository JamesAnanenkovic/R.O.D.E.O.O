use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};
use rodeo::board::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Capture {
        square: u8,
        color: Color,
        value: i32,
    },
    Promotion {
        square: u8,
        color: Color,
    },
    Checkmate {
        winner: Color,
    },
}

#[derive(Clone, Copy, Debug)]
struct Effect {
    kind: EffectKind,
    started_at: f32,
    duration: f32,
}

#[derive(Default)]
pub struct Effects {
    items: Vec<Effect>,
}

impl Effects {
    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn push_capture(&mut self, now: f32, enabled: bool, square: u8, color: Color, value: i32) {
        if !enabled {
            return;
        }
        let duration = if value >= 9 { 0.85 } else { 0.55 };
        self.items.push(Effect {
            kind: EffectKind::Capture {
                square,
                color,
                value,
            },
            started_at: now,
            duration,
        });
    }

    pub fn push_promotion(&mut self, now: f32, enabled: bool, square: u8, color: Color) {
        if !enabled {
            return;
        }
        self.items.push(Effect {
            kind: EffectKind::Promotion { square, color },
            started_at: now,
            duration: 1.2,
        });
    }

    pub fn push_checkmate(&mut self, now: f32, enabled: bool, winner: Color) {
        if !enabled {
            return;
        }
        self.items.push(Effect {
            kind: EffectKind::Checkmate { winner },
            started_at: now,
            duration: 2.0,
        });
    }

    pub fn update(&mut self, now: f32) {
        self.items
            .retain(|effect| now - effect.started_at < effect.duration);
    }

    pub fn is_active(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn draw(&self, painter: &egui::Painter, board_rect: Rect, human_white: bool, now: f32) {
        let square_size = board_rect.width() / 8.0;
        for effect in &self.items {
            let t = ((now - effect.started_at) / effect.duration).clamp(0.0, 1.0);
            match effect.kind {
                EffectKind::Capture {
                    square,
                    color,
                    value,
                } => {
                    let center = square_center(board_rect, human_white, square);
                    let accent = if color == Color::Black {
                        Color32::from_rgb(220, 178, 92)
                    } else {
                        Color32::from_rgb(232, 226, 212)
                    };
                    let alpha = ((1.0 - t) * 225.0) as u8;
                    let radius = square_size * (0.18 + t * 0.58);
                    painter.circle_stroke(
                        center,
                        radius,
                        Stroke::new(2.0, accent.gamma_multiply(alpha as f32 / 255.0)),
                    );
                    let particles = if value >= 9 { 9 } else { 5 };
                    for i in 0..particles {
                        let angle = std::f32::consts::TAU * i as f32 / particles as f32;
                        let distance = square_size * (0.16 + t * 0.48);
                        let direction = Vec2::new(angle.cos(), angle.sin());
                        let position = center + direction * distance;
                        let size = (1.0 + (1.0 - t) * 2.4).max(0.5);
                        painter.circle_filled(
                            position,
                            size,
                            accent.gamma_multiply((1.0 - t) * 0.9),
                        );
                    }
                }
                EffectKind::Promotion { square, color } => {
                    let center = square_center(board_rect, human_white, square);
                    let accent = if color == Color::White {
                        Color32::from_rgb(250, 218, 132)
                    } else {
                        Color32::from_rgb(205, 160, 76)
                    };
                    let alpha = ((1.0 - t) * 240.0) as u8;
                    for ring in 0..3 {
                        let radius = square_size * (0.22 + t * 0.38 + ring as f32 * 0.12);
                        painter.circle_stroke(
                            center,
                            radius,
                            Stroke::new(2.0, accent.gamma_multiply(alpha as f32 / 255.0)),
                        );
                    }
                    for i in 0..8 {
                        let angle = std::f32::consts::TAU * i as f32 / 8.0;
                        let direction = Vec2::new(angle.cos(), angle.sin());
                        let start = center + direction * square_size * (0.24 + t * 0.3);
                        let end = center + direction * square_size * (0.44 + t * 0.3);
                        painter.line_segment(
                            [start, end],
                            Stroke::new(1.5, accent.gamma_multiply((1.0 - t) * 0.8)),
                        );
                    }
                }
                EffectKind::Checkmate { winner } => {
                    let accent = if winner == Color::White {
                        Color32::from_rgb(242, 212, 136)
                    } else {
                        Color32::from_rgb(226, 168, 88)
                    };
                    let pulse = (t * std::f32::consts::PI).sin();
                    let alpha = (pulse * 0.75).max(0.0);
                    painter.rect_stroke(
                        board_rect.expand(4.0 * pulse),
                        10.0,
                        Stroke::new(3.0, accent.gamma_multiply(alpha)),
                        StrokeKind::Inside,
                    );
                }
            }
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.items.len()
    }
}

fn square_center(board_rect: Rect, human_white: bool, square: u8) -> Pos2 {
    let file = square % 8;
    let rank = square / 8;
    let (x, y) = if human_white {
        (file as f32, (7 - rank) as f32)
    } else {
        ((7 - file) as f32, rank as f32)
    };
    let cell = board_rect.width() / 8.0;
    Pos2::new(
        board_rect.left() + (x + 0.5) * cell,
        board_rect.top() + (y + 0.5) * cell,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_expire() {
        let mut effects = Effects::default();
        effects.push_capture(1.0, true, 12, Color::Black, 1);
        assert_eq!(effects.len(), 1);
        effects.update(1.3);
        assert_eq!(effects.len(), 1);
        effects.update(2.0);
        assert_eq!(effects.len(), 0);
    }

    #[test]
    fn disabled_effects_are_ignored() {
        let mut effects = Effects::default();
        effects.push_capture(1.0, false, 12, Color::Black, 1);
        effects.push_promotion(1.0, false, 12, Color::White);
        effects.push_checkmate(1.0, false, Color::White);
        assert_eq!(effects.len(), 0);
    }
}
