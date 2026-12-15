//! Checkmate cinematic, played when RODEO checkmates the human in Story mode.
//!
//! Timeline (seconds from the mating move):
//! - `0.0..=1.2`  RODEO appears and a sword fades in beside him.
//! - `1.2..=3.0`  RODEO advances to the right, onto the king's x coordinate.
//! - `3.0..=3.4`  The whole screen floods white.
//! - `3.4..=4.4`  On white: black silhouettes of RODEO (sword raised over the
//!   king) and the human king.
//! - `4.4..=5.0`  The sword is thrown straight up and plunges straight down
//!   (pure Y-axis motion) onto the king's crown.
//! - `5.0..=6.6`  Strike holds, cracks spider over the king, white fades out.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub const WHITE_AT: f32 = 3.0;
pub const THROW_AT: f32 = 4.4;
pub const STRIKE_AT: f32 = 5.0;
pub const END_AT: f32 = 6.6;

const SILHOUETTE: Color32 = Color32::from_rgb(8, 8, 10);
// Locked character identity (see character.rs): yellow star head, top hat,
// olive-brown fur collar, dark brown outfit, striped tie.
const STAR: Color32 = Color32::from_rgb(250, 205, 64);
const HAT: Color32 = Color32::from_rgb(12, 12, 14);
const FUR: Color32 = Color32::from_rgb(107, 96, 62);
const OUTFIT: Color32 = Color32::from_rgb(62, 42, 26);
const TROUSERS: Color32 = Color32::from_rgb(48, 32, 20);
const SHOE: Color32 = Color32::from_rgb(28, 20, 14);
const TIE_GREEN: Color32 = Color32::from_rgb(34, 120, 52);
const TIE_BLACK: Color32 = Color32::from_rgb(14, 18, 14);
const BLADE: Color32 = Color32::from_rgb(196, 204, 214);
const BLADE_DARK: Color32 = Color32::from_rgb(120, 130, 144);
const GUARD: Color32 = Color32::from_rgb(190, 150, 76);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinalePhase {
    /// RODEO gets his sword.
    Prepare,
    /// RODEO moves right, over the king's x.
    Advance,
    /// Screen floods white.
    WhiteOut,
    /// White world: silhouettes, sword raised.
    Hold,
    /// Sword flies up, then plunges down the Y axis.
    Throw,
    /// Sword in the crown; white fades away.
    Strike,
}

pub fn phase_at(elapsed: f32) -> Option<FinalePhase> {
    if elapsed < 0.0 || elapsed >= END_AT {
        return None;
    }
    Some(if elapsed < 1.2 {
        FinalePhase::Prepare
    } else if elapsed < WHITE_AT {
        FinalePhase::Advance
    } else if elapsed < 3.4 {
        FinalePhase::WhiteOut
    } else if elapsed < THROW_AT {
        FinalePhase::Hold
    } else if elapsed < STRIKE_AT {
        FinalePhase::Throw
    } else {
        FinalePhase::Strike
    })
}

/// Y of the thrown sword's tip during the plunge. Pure Y-axis motion: the x
/// never changes, the blade rises briefly to `peak_y`, then accelerates
/// downward into `strike_y` (the king's crown).
pub fn thrown_tip_y(elapsed: f32, hand_y: f32, peak_y: f32, strike_y: f32) -> f32 {
    if elapsed < THROW_AT {
        return hand_y;
    }
    if elapsed < THROW_AT + 0.22 {
        let t = (elapsed - THROW_AT) / 0.22;
        return hand_y + (peak_y - hand_y) * ease_out(t);
    }
    let t = ((elapsed - THROW_AT - 0.22) / (STRIKE_AT - THROW_AT - 0.22)).clamp(0.0, 1.0);
    peak_y + (strike_y - peak_y) * t * t
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

#[derive(Clone, Copy, Default)]
pub struct Finale {
    started_at: Option<f32>,
}

impl Finale {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&mut self, now: f32) {
        self.started_at = Some(now);
    }

    pub fn clear(&mut self) {
        self.started_at = None;
    }

    pub fn is_active(&self) -> bool {
        self.started_at.is_some()
    }

    #[allow(dead_code)]
    pub fn phase(&self, now: f32) -> Option<FinalePhase> {
        let started = self.started_at?;
        phase_at(now - started)
    }

    /// Draws over the whole screen. Returns false once the cinematic is over
    /// (caller should clear it).
    pub fn draw(&self, painter: &Painter, screen: Rect, now: f32) -> bool {
        let Some(started) = self.started_at else {
            return false;
        };
        let elapsed = now - started;
        let Some(phase) = phase_at(elapsed) else {
            return false;
        };

        let width = screen.width();
        let height = screen.height();
        let base_y = screen.top() + height * 0.80;
        // White-phase layout: RODEO stands left, the king to his right, and
        // RODEO's raised hand (hence the sword's x) is over the king.
        let king_x = screen.left() + width * 0.72;
        let king_h = height * 0.30;
        let rodeo_h = height * 0.52;
        let white_rodeo_x = screen.left() + width * 0.52;
        let dark_rodeo_h = height * 0.42;

        // --- dark phase: RODEO gets the sword and advances right ---
        let dark_t = (elapsed / WHITE_AT).clamp(0.0, 1.0);
        let dark_x = screen.left() + width * (0.26 + 0.42 * ease_in_out(dark_t));
        let dark_base = screen.top() + height * 0.88;
        let glint = ease_out(((elapsed - 0.35) / 0.7).clamp(0.0, 1.0));

        if elapsed < WHITE_AT {
            let hand = Pos2::new(
                dark_x + dark_rodeo_h * 0.34,
                dark_base - dark_rodeo_h * 0.58,
            );
            draw_rodeo(
                painter,
                Pos2::new(dark_x, dark_base),
                dark_rodeo_h,
                false,
                hand,
                1.0,
            );
            if glint > 0.0 {
                // Sword point-down in his hand while he advances.
                draw_sword(painter, hand, dark_rodeo_h * 0.55, true, glint, false);
            }
        }

        // --- white flood ---
        let white_alpha = if elapsed < WHITE_AT {
            0.0
        } else if elapsed < 3.4 {
            ((elapsed - WHITE_AT) / 0.4).clamp(0.0, 1.0)
        } else if elapsed < 5.9 {
            1.0
        } else {
            1.0 - ((elapsed - 5.9) / 0.7).clamp(0.0, 1.0)
        };
        if white_alpha > 0.0 {
            painter.rect_filled(
                screen,
                0.0,
                Color32::from_white_alpha((white_alpha * 255.0) as u8),
            );
        }

        // --- white world: silhouettes only ---
        if elapsed >= WHITE_AT && white_alpha > 0.0 {
            let shake = if phase == FinalePhase::Strike {
                let decay = (1.0 - ((elapsed - STRIKE_AT) / 0.5).clamp(0.0, 1.0)).max(0.0);
                (elapsed * 55.0).sin() * height * 0.006 * decay
            } else {
                0.0
            };
            // RODEO's hand hovers exactly over the king's crown: same x.
            let hand = Pos2::new(king_x, base_y - rodeo_h * 0.92 + shake);
            draw_rodeo(
                painter,
                Pos2::new(white_rodeo_x + shake, base_y),
                rodeo_h,
                true,
                hand,
                white_alpha,
            );
            draw_king(
                painter,
                Pos2::new(king_x + shake, base_y),
                king_h,
                white_alpha,
                phase == FinalePhase::Strike,
                elapsed,
            );

            let blade_len = rodeo_h * 0.62;
            let crown_y = base_y - king_h * 0.86;
            match phase {
                FinalePhase::Throw => {
                    let tip_y = thrown_tip_y(elapsed, hand.y, crown_y - king_h * 0.85, crown_y);
                    // Blade points down along the king's x (pure Y motion).
                    draw_sword(
                        painter,
                        Pos2::new(king_x, tip_y),
                        blade_len,
                        true,
                        1.0,
                        true,
                    );
                }
                FinalePhase::Strike => {
                    // Blade buried in the crown, hilt up.
                    draw_sword(
                        painter,
                        Pos2::new(king_x, crown_y),
                        blade_len,
                        true,
                        1.0,
                        true,
                    );
                }
                _ => {
                    // Raised in RODEO's hand over the king, blade up.
                    draw_sword(painter, hand, blade_len, false, 1.0, true);
                }
            }
        }

        true
    }
}

fn faded(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha.clamp(0.0, 1.0))
}

/// Full-body RODEO. `ground` is the centre of his feet; `hand` is where the
/// sword grip sits (his arm stretches to it).
fn draw_rodeo(
    painter: &Painter,
    ground: Pos2,
    height: f32,
    silhouette: bool,
    hand: Pos2,
    alpha: f32,
) {
    let pick = |c: Color32| if silhouette { SILHOUETTE } else { c };
    let (star, hat, fur, outfit, trousers, shoe, tie_green, tie_black) = (
        pick(STAR),
        pick(HAT),
        pick(FUR),
        pick(OUTFIT),
        pick(TROUSERS),
        pick(SHOE),
        pick(TIE_GREEN),
        pick(TIE_BLACK),
    );
    let h = height;
    let p = |x: f32, y: f32| Pos2::new(ground.x + x * h, ground.y - y * h);
    let poly = |points: &[(f32, f32)], fill: Color32| {
        let pts: Vec<Pos2> = points.iter().map(|&(x, y)| p(x, y)).collect();
        painter.add(Shape::convex_polygon(pts, faded(fill, alpha), Stroke::NONE));
    };

    // Shoes and trousers (compact legs).
    for cx in [-0.10_f32, 0.10] {
        painter.add(Shape::ellipse_filled(
            p(cx, 0.02),
            Vec2::new(h * 0.085, h * 0.028),
            faded(shoe, alpha),
        ));
    }
    poly(
        &[(-0.13, 0.05), (-0.02, 0.05), (-0.03, 0.17), (-0.12, 0.17)],
        trousers,
    );
    poly(
        &[(0.02, 0.05), (0.13, 0.05), (0.12, 0.17), (0.03, 0.17)],
        trousers,
    );
    // Star head first: clothes drawn over its lower points (neck inside).
    let star_center = p(0.0, 0.64);
    let mut star_pts: Vec<Pos2> = Vec::with_capacity(10);
    for i in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let radius = if i % 2 == 0 { h * 0.26 } else { h * 0.118 };
        star_pts.push(star_center + Vec2::new(angle.cos(), angle.sin()) * radius);
    }
    for i in 0..star_pts.len() {
        painter.add(Shape::convex_polygon(
            vec![star_center, star_pts[i], star_pts[(i + 1) % star_pts.len()]],
            faded(star, alpha),
            Stroke::NONE,
        ));
    }
    // Dark brown upper outfit and arms.
    poly(
        &[(-0.16, 0.17), (0.16, 0.17), (0.14, 0.46), (-0.14, 0.46)],
        outfit,
    );
    painter.add(Shape::ellipse_filled(
        p(0.0, 0.455),
        Vec2::new(h * 0.14, h * 0.030),
        faded(outfit, alpha),
    ));
    poly(
        &[(-0.15, 0.42), (-0.21, 0.40), (-0.20, 0.17), (-0.14, 0.18)],
        outfit,
    );
    // Green-and-black diagonally striped tie.
    poly(
        &[
            (-0.035, 0.385),
            (0.035, 0.385),
            (0.045, 0.275),
            (0.0, 0.235),
            (-0.045, 0.275),
        ],
        tie_green,
    );
    for (y, shift) in [(0.360_f32, 0.0_f32), (0.330, 0.006), (0.300, 0.003)] {
        painter.line_segment(
            [p(-0.038 + shift, y), p(0.038 + shift, y - 0.022)],
            Stroke::new(h * 0.014, faded(tie_black, alpha)),
        );
    }
    // Broad olive-brown fur collar around the lower head.
    for (i, cx) in [-0.20_f32, -0.12, -0.04, 0.04, 0.12, 0.20]
        .iter()
        .enumerate()
    {
        painter.circle_filled(
            p(*cx, 0.475 - 0.02 * (1.0 - (cx * 5.0).abs())),
            h * if i % 2 == 0 { 0.062 } else { 0.070 },
            faded(fur, alpha),
        );
    }
    // The single green eye, only in the coloured phase (a silhouette is
    // pure black by definition).
    if !silhouette {
        let eye = p(0.0, 0.620);
        painter.add(Shape::ellipse_filled(
            eye,
            Vec2::new(h * 0.030, h * 0.055),
            faded(Color32::from_rgb(245, 245, 235), alpha),
        ));
        painter.add(Shape::ellipse_filled(
            eye,
            Vec2::new(h * 0.021, h * 0.042),
            faded(Color32::from_rgb(46, 160, 60), alpha),
        ));
        painter.add(Shape::ellipse_filled(
            eye,
            Vec2::new(h * 0.007, h * 0.028),
            faded(Color32::BLACK, alpha),
        ));
        for side in [-0.6_f32, 0.0, 0.6] {
            painter.line_segment(
                [
                    Pos2::new(eye.x + side * h * 0.030, eye.y - h * 0.052),
                    Pos2::new(eye.x + side * h * 0.042, eye.y - h * 0.052 - h * 0.016),
                ],
                Stroke::new(h * 0.006, faded(Color32::BLACK, alpha)),
            );
        }
    }
    // Tall black top hat on the upper point: crown + brim.
    poly(
        &[(-0.075, 0.80), (-0.062, 0.97), (0.062, 0.97), (0.075, 0.80)],
        hat,
    );
    painter.add(Shape::ellipse_filled(
        p(0.0, 0.805),
        Vec2::new(h * 0.135, h * 0.024),
        faded(hat, alpha),
    ));

    // Arm reaching to the sword grip.
    let shoulder = p(0.13, 0.42);
    painter.line_segment(
        [shoulder, hand],
        Stroke::new(h * 0.050, faded(outfit, alpha)),
    );
    painter.circle_filled(hand, h * 0.032, faded(star, alpha));
}

/// Vertical sword. `grip` is the handle centre; `point_down` flips the blade.
/// In silhouette mode the whole sword is black.
fn draw_sword(
    painter: &Painter,
    grip: Pos2,
    len: f32,
    point_down: bool,
    alpha: f32,
    silhouette: bool,
) {
    let (blade, guard, dark) = if silhouette {
        (SILHOUETTE, SILHOUETTE, SILHOUETTE)
    } else {
        (BLADE, GUARD, BLADE_DARK)
    };
    let dir = if point_down { 1.0 } else { -1.0 };
    let blade_w = len * 0.055;
    let tip = Pos2::new(grip.x, grip.y + dir * len);
    let blade_base = Pos2::new(grip.x, grip.y + dir * len * 0.16);
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(blade_base.x - blade_w, blade_base.y),
            Pos2::new(blade_base.x + blade_w, blade_base.y),
            tip,
        ],
        faded(blade, alpha),
        Stroke::NONE,
    ));
    // Fuller line.
    painter.line_segment(
        [Pos2::new(grip.x, grip.y + dir * len * 0.2), tip],
        Stroke::new(blade_w * 0.35, faded(dark, alpha)),
    );
    // Crossguard.
    let guard_half = len * 0.11;
    painter.line_segment(
        [
            Pos2::new(grip.x - guard_half, blade_base.y),
            Pos2::new(grip.x + guard_half, blade_base.y),
        ],
        Stroke::new(len * 0.035, faded(guard, alpha)),
    );
    // Grip + pommel (opposite the blade).
    let grip_end = Pos2::new(grip.x, grip.y - dir * len * 0.16);
    painter.line_segment(
        [grip, grip_end],
        Stroke::new(len * 0.045, faded(dark, alpha)),
    );
    painter.circle_filled(
        Pos2::new(grip.x, grip.y - dir * len * 0.20),
        len * 0.038,
        faded(guard, alpha),
    );
}

/// The human king as a black silhouette, feet at `ground`.
fn draw_king(
    painter: &Painter,
    ground: Pos2,
    height: f32,
    alpha: f32,
    cracked: bool,
    elapsed: f32,
) {
    let h = height;
    let p = |x: f32, y: f32| Pos2::new(ground.x + x * h, ground.y - y * h);
    let poly = |points: &[(f32, f32)]| {
        let pts: Vec<Pos2> = points.iter().map(|&(x, y)| p(x, y)).collect();
        painter.add(Shape::convex_polygon(
            pts,
            faded(SILHOUETTE, alpha),
            Stroke::NONE,
        ));
    };

    // Base + robe.
    painter.add(Shape::ellipse_filled(
        p(0.0, 0.03),
        Vec2::new(h * 0.30, h * 0.045),
        faded(SILHOUETTE, alpha),
    ));
    poly(&[(-0.16, 0.52), (0.16, 0.52), (0.24, 0.05), (-0.24, 0.05)]);
    // Crown: three points.
    for cx in [-0.15_f32, 0.0, 0.15] {
        poly(&[
            (cx - 0.065, 0.52),
            (cx + 0.065, 0.52),
            (cx, if cx == 0.0 { 0.80 } else { 0.72 }),
        ]);
    }
    poly(&[(-0.20, 0.52), (0.20, 0.52), (0.20, 0.58), (-0.20, 0.58)]);
    // Cross above the crown.
    let cross_top = 0.86;
    poly(&[
        (-0.035, cross_top),
        (0.035, cross_top),
        (0.035, 0.80),
        (-0.035, 0.80),
    ]);
    poly(&[
        (-0.10, cross_top - 0.035),
        (0.10, cross_top - 0.035),
        (0.10, cross_top + 0.005),
        (-0.10, cross_top + 0.005),
    ]);

    if cracked {
        // Spider-web cracks knocked into the silhouette by the strike.
        let crown = p(0.0, 0.78);
        for i in 0..7 {
            let angle = (i as f32) * 0.9 + 0.4;
            let reach = h * (0.10 + 0.035 * ((i * 37 % 5) as f32));
            let mid = crown + Vec2::new(angle.sin() * reach * 0.5, (0.25 + 0.1 * i as f32) * reach);
            let end = crown
                + Vec2::new(
                    angle.sin() * reach,
                    (0.1 + 0.16 * i as f32) * reach - reach * 0.3,
                );
            painter.add(Shape::line(
                vec![crown, mid, end],
                Stroke::new(h * 0.012, Color32::from_white_alpha(220)),
            ));
        }
        let _ = elapsed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_follow_the_timeline() {
        assert_eq!(phase_at(0.0), Some(FinalePhase::Prepare));
        assert_eq!(phase_at(2.9), Some(FinalePhase::Advance));
        assert_eq!(phase_at(3.0), Some(FinalePhase::WhiteOut));
        assert_eq!(phase_at(4.0), Some(FinalePhase::Hold));
        assert_eq!(phase_at(4.6), Some(FinalePhase::Throw));
        assert_eq!(phase_at(5.5), Some(FinalePhase::Strike));
        assert_eq!(phase_at(END_AT), None);
        assert_eq!(phase_at(-1.0), None);
    }

    #[test]
    fn whiteout_starts_at_three_seconds() {
        assert!(WHITE_AT >= 3.0 && WHITE_AT < 3.4);
        assert_eq!(phase_at(WHITE_AT - 0.01), Some(FinalePhase::Advance));
        assert_eq!(phase_at(WHITE_AT), Some(FinalePhase::WhiteOut));
    }

    #[test]
    fn thrown_sword_moves_only_on_y_and_plunges_down() {
        let hand_y = 200.0;
        let peak_y = 60.0;
        let strike_y = 320.0;
        assert_eq!(
            thrown_tip_y(THROW_AT - 0.1, hand_y, peak_y, strike_y),
            hand_y
        );
        let rising = thrown_tip_y(THROW_AT + 0.1, hand_y, peak_y, strike_y);
        assert!(rising < hand_y && rising > peak_y, "rises first: {rising}");
        let mid = thrown_tip_y(THROW_AT + 0.35, hand_y, peak_y, strike_y);
        let late = thrown_tip_y(THROW_AT + 0.5, hand_y, peak_y, strike_y);
        assert!(
            mid > peak_y && mid < late && late < strike_y,
            "plunges: {mid} {late}"
        );
        assert_eq!(thrown_tip_y(STRIKE_AT, hand_y, peak_y, strike_y), strike_y);
    }

    #[test]
    fn finale_lifecycle() {
        let mut finale = Finale::new();
        assert!(!finale.is_active());
        assert_eq!(finale.phase(10.0), None);
        finale.start(10.0);
        assert!(finale.is_active());
        assert_eq!(finale.phase(11.0), Some(FinalePhase::Prepare));
        assert_eq!(finale.phase(10.0 + END_AT + 1.0), None);
        finale.clear();
        assert!(!finale.is_active());
    }
}
