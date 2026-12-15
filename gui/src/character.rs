use eframe::egui::{self, Color32, Pos2, Sense, Shape, Stroke, Vec2};

use crate::observer::GameEvent;

// RODEO — identity locked to the reference character. Do not redesign:
// bright yellow five-pointed star head, one vertical green reptilian eye,
// tall black top hat on the upper point, olive-brown fur collar, compact
// body in dark brown, green-and-black striped tie, dark shoes.
const STAR: Color32 = Color32::from_rgb(250, 205, 64);
const STAR_OUTLINE: Color32 = Color32::from_rgb(110, 76, 18);
const HAT: Color32 = Color32::from_rgb(12, 12, 14);
const FUR: Color32 = Color32::from_rgb(107, 96, 62);
const FUR_DARK: Color32 = Color32::from_rgb(84, 74, 48);
const OUTFIT: Color32 = Color32::from_rgb(62, 42, 26);
const TROUSERS: Color32 = Color32::from_rgb(48, 32, 20);
const SHOE: Color32 = Color32::from_rgb(28, 20, 14);
const TIE_GREEN: Color32 = Color32::from_rgb(34, 120, 52);
const TIE_BLACK: Color32 = Color32::from_rgb(14, 18, 14);
const SCLERA: Color32 = Color32::from_rgb(245, 245, 235);
const IRIS: Color32 = Color32::from_rgb(46, 160, 60);
const IRIS_DARK: Color32 = Color32::from_rgb(26, 104, 38);
const PUPIL: Color32 = Color32::from_rgb(6, 8, 6);
const LASH: Color32 = Color32::from_rgb(10, 10, 10);

/// FullBody for the main menu; Portrait (head and shoulders) for the small
/// in-game panel image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterView {
    FullBody,
    Portrait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EyeState {
    Neutral,
    Amused,
    Annoyed,
    Angry,
    Surprised,
    Tired,
    Menacing,
}

/// Smoothly interpolated eye parameters. The *target* comes from the
/// current EyeState; the shown values ease toward it every frame, so
/// expressions morph instead of snapping. Lid coverage is capped so no
/// expression ever looks like a closed eye (blink aside).
#[derive(Clone, Copy, Debug)]
struct EyeParams {
    top_lid: f32,
    bottom_lid: f32,
    slant: f32,
    pupil_scale: f32,
    eye_scale: f32,
    lash_droop: f32,
    lash_spread: f32,
}

impl EyeParams {
    fn for_state(state: EyeState) -> Self {
        match state {
            EyeState::Neutral => Self {
                top_lid: 0.07,
                bottom_lid: 0.0,
                slant: 0.0,
                pupil_scale: 1.0,
                eye_scale: 1.0,
                lash_droop: 0.0,
                lash_spread: 1.0,
            },
            // Happy: gentle bottom-lid crescent, lashes lifted — eye stays open.
            EyeState::Amused => Self {
                top_lid: 0.12,
                bottom_lid: 0.30,
                slant: 0.0,
                pupil_scale: 0.9,
                eye_scale: 1.03,
                lash_droop: -0.25,
                lash_spread: 1.12,
            },
            EyeState::Annoyed => Self {
                top_lid: 0.30,
                bottom_lid: 0.05,
                slant: 0.14,
                pupil_scale: 0.92,
                eye_scale: 1.0,
                lash_droop: 0.45,
                lash_spread: 0.98,
            },
            // Angry glare: slanted lid, but still clearly an open eye.
            EyeState::Angry => Self {
                top_lid: 0.38,
                bottom_lid: 0.08,
                slant: 0.26,
                pupil_scale: 0.82,
                eye_scale: 1.05,
                lash_droop: 0.9,
                lash_spread: 0.94,
            },
            // Shocked: wide eye, tiny pupil, lashes splayed up.
            EyeState::Surprised => Self {
                top_lid: 0.0,
                bottom_lid: 0.0,
                slant: 0.0,
                pupil_scale: 0.55,
                eye_scale: 1.20,
                lash_droop: -0.55,
                lash_spread: 1.30,
            },
            EyeState::Tired => Self {
                top_lid: 0.34,
                bottom_lid: 0.16,
                slant: 0.0,
                pupil_scale: 0.95,
                eye_scale: 0.98,
                lash_droop: 0.65,
                lash_spread: 0.92,
            },
            EyeState::Menacing => Self {
                top_lid: 0.42,
                bottom_lid: 0.06,
                slant: 0.28,
                pupil_scale: 0.68,
                eye_scale: 1.06,
                lash_droop: 0.9,
                lash_spread: 0.94,
            },
        }
    }

    fn ease_toward(&mut self, target: Self, alpha: f32) {
        let mix = |a: &mut f32, b: f32| *a += (b - *a) * alpha;
        mix(&mut self.top_lid, target.top_lid);
        mix(&mut self.bottom_lid, target.bottom_lid);
        mix(&mut self.slant, target.slant);
        mix(&mut self.pupil_scale, target.pupil_scale);
        mix(&mut self.eye_scale, target.eye_scale);
        mix(&mut self.lash_droop, target.lash_droop);
        mix(&mut self.lash_spread, target.lash_spread);
    }
}

pub struct RodeoCharacter {
    expression: EyeState,
    base: EyeState,
    until: f32,
    params: EyeParams,
    last_update: f32,
}

impl Default for RodeoCharacter {
    fn default() -> Self {
        Self::new()
    }
}

impl RodeoCharacter {
    pub fn new() -> Self {
        Self {
            expression: EyeState::Neutral,
            base: EyeState::Neutral,
            until: 0.0,
            params: EyeParams::for_state(EyeState::Neutral),
            last_update: 0.0,
        }
    }

    pub fn reset(&mut self, now: f32) {
        self.expression = EyeState::Neutral;
        self.base = EyeState::Neutral;
        self.until = now;
        self.params = EyeParams::for_state(EyeState::Neutral);
        self.last_update = now;
    }

    pub fn react(&mut self, event: GameEvent, now: f32) {
        let (state, duration) = match event {
            GameEvent::HumanPieceCaptured(_) => (EyeState::Amused, 3.4),
            GameEvent::RodeoPieceCaptured(_) => (EyeState::Annoyed, 3.6),
            GameEvent::HumanLosesQueen => (EyeState::Amused, 5.0),
            GameEvent::RodeoLosesQueen => (EyeState::Angry, 5.5),
            GameEvent::HumanBlunder => (EyeState::Amused, 4.8),
            GameEvent::RodeoBlunder => (EyeState::Annoyed, 4.0),
            GameEvent::HumanInCheck => (EyeState::Menacing, 4.2),
            GameEvent::RodeoInCheck => (EyeState::Surprised, 2.8),
            GameEvent::Promotion => (EyeState::Surprised, 2.4),
            GameEvent::CheckmateRodeoWins | GameEvent::FastCheckmateRodeoWins => {
                (EyeState::Menacing, 12.0)
            }
            GameEvent::CheckmateHumanWins => (EyeState::Surprised, 6.0),
            GameEvent::Stalemate => (EyeState::Annoyed, 5.0),
            GameEvent::TimeoutRodeoWins => (EyeState::Menacing, 10.0),
            GameEvent::TimeoutHumanWins => (EyeState::Surprised, 5.0),
            GameEvent::MajorMaterialLoss
            | GameEvent::FirstCaptureBefore
            | GameEvent::FirstCaptureAfter
            | GameEvent::GameStarted => (EyeState::Neutral, 0.0),
        };

        if duration > 0.0 {
            self.expression = state;
            self.until = now + duration;
        }
    }

    pub fn update(&mut self, now: f32, fullmove: u32, game_over: bool) {
        // Ease the shown eye toward the target expression first, so
        // transitions are smooth even while an expression is held.
        let dt = (now - self.last_update).clamp(0.0, 0.1);
        self.last_update = now;
        let alpha = 1.0 - (-dt * 9.0).exp();
        self.params
            .ease_toward(EyeParams::for_state(self.expression), alpha);

        if now < self.until {
            return;
        }
        self.base = if !game_over && fullmove >= 40 {
            EyeState::Tired
        } else {
            EyeState::Neutral
        };
        self.expression = self.base;
    }

    #[cfg(test)]
    pub fn expression(&self) -> EyeState {
        self.expression
    }

    pub fn draw(&self, ui: &mut egui::Ui, size: f32, now: f32, view: CharacterView) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let painter = ui.painter();
        let s = size;
        // Subtle idle bob; the silhouette and proportions never change.
        let bob = (now * 1.25).sin() as f32 * s * 0.004;
        let p = |x: f32, y: f32| Pos2::new(rect.min.x + x * s, rect.min.y + y * s + bob);
        let center = rect.center();

        painter.circle_filled(center, s * 0.49, Color32::from_rgb(10, 10, 14));
        painter.circle_stroke(
            center,
            s * 0.49,
            Stroke::new(
                (s * 0.022).max(1.0),
                Color32::from_rgba_unmultiplied(212, 172, 92, 82),
            ),
        );

        let outline = Stroke::new((s * 0.013).max(0.8), STAR_OUTLINE);
        let poly = |points: &[(f32, f32)], fill: Color32, stroke: Stroke| {
            let pts: Vec<Pos2> = points.iter().map(|&(x, y)| p(x, y)).collect();
            painter.add(Shape::convex_polygon(pts, fill, stroke));
        };

        // Portrait: head and shoulders only, sized to fill the circular
        // frame without spilling outside it (star points tucked under the
        // shoulders like a neck inside the clothes).
        if view == CharacterView::Portrait {
            let star = star_points(p(0.5, 0.42), s * 0.395, s * 0.172);
            for i in 0..star.len() {
                let a = star[i];
                let b = star[(i + 1) % star.len()];
                painter.add(Shape::convex_polygon(
                    vec![p(0.5, 0.42), a, b],
                    STAR,
                    Stroke::NONE,
                ));
            }
            let mut outline_pts = star.clone();
            outline_pts.push(star[0]);
            painter.add(Shape::line(outline_pts, outline));
            // Rounded star tips.
            for i in (0..star.len()).step_by(2) {
                painter.circle_filled(star[i], s * 0.395 * 0.075, STAR);
            }
            // Shoulders: one wide ellipse that stays inside the circle and
            // covers the star's lower points.
            painter.add(Shape::ellipse_filled(
                p(0.5, 0.835),
                Vec2::new(s * 0.335, s * 0.165),
                OUTFIT,
            ));
            // Tie top, below the collar.
            poly(
                &[
                    (0.484, 0.810),
                    (0.516, 0.810),
                    (0.512, 0.855),
                    (0.488, 0.855),
                ],
                TIE_GREEN,
                Stroke::NONE,
            );
            poly(
                &[
                    (0.488, 0.855),
                    (0.512, 0.855),
                    (0.521, 0.940),
                    (0.500, 0.985),
                    (0.479, 0.940),
                ],
                TIE_GREEN,
                Stroke::NONE,
            );
            painter.line_segment(
                [p(0.486, 0.880), p(0.514, 0.900)],
                Stroke::new((s * 0.020).max(1.0), TIE_BLACK),
            );
            // Fur collar over the neck junction.
            for (i, cx) in [0.25_f32, 0.335, 0.42, 0.5, 0.58, 0.665, 0.75]
                .iter()
                .enumerate()
            {
                let cy = 0.715 - 0.035 * (1.0 - ((cx - 0.5) * 3.4).abs()).max(0.0);
                let r = s * if i % 2 == 0 { 0.070 } else { 0.078 };
                painter.circle_filled(p(*cx, cy), r, if i % 2 == 0 { FUR } else { FUR_DARK });
            }
            // Top hat on the upper point.
            poly(
                &[
                    (0.428, 0.170),
                    (0.440, 0.030),
                    (0.560, 0.030),
                    (0.572, 0.170),
                ],
                HAT,
                outline,
            );
            painter.add(Shape::ellipse_filled(
                p(0.5, 0.175),
                Vec2::new(s * 0.165, s * 0.033),
                HAT,
            ));
            painter.add(Shape::ellipse_stroke(
                p(0.5, 0.175),
                Vec2::new(s * 0.165, s * 0.033),
                outline,
            ));
            let eye = p(0.5, 0.455);
            if self.blinking(now) {
                self.draw_closed_eye(painter, eye, s * 1.42);
            } else {
                let look = self.look_offset(ui, eye, s * 1.42);
                self.draw_eye(painter, eye, s * 1.42, look, now);
            }
            return;
        }

        // Shoes.
        for cx in [0.405_f32, 0.595] {
            painter.add(Shape::ellipse_filled(
                p(cx, 0.925),
                Vec2::new(s * 0.078, s * 0.034),
                SHOE,
            ));
        }
        // Trousers: short legs (the torso carries most of the body).
        poly(
            &[(0.385, 0.76), (0.468, 0.76), (0.460, 0.915), (0.392, 0.915)],
            TROUSERS,
            Stroke::NONE,
        );
        poly(
            &[(0.532, 0.76), (0.615, 0.76), (0.608, 0.915), (0.540, 0.915)],
            TROUSERS,
            Stroke::NONE,
        );

        // Star head first: the clothes are drawn over its two lower points,
        // so they disappear under the outfit like a neck inside a collar.
        let star = star_points(p(0.5, 0.35), s * 0.275, s * 0.142);
        for i in 0..star.len() {
            let a = star[i];
            let b = star[(i + 1) % star.len()];
            let c = star_center(p(0.5, 0.35));
            painter.add(Shape::convex_polygon(vec![c, a, b], STAR, Stroke::NONE));
        }
        let mut outline_pts = star.clone();
        outline_pts.push(star[0]);
        painter.add(Shape::line(outline_pts, outline));
        // Rounded tips: small discs soften each point (hand-drawn feel).
        for i in (0..star.len()).step_by(2) {
            painter.circle_filled(star[i], s * 0.275 * 0.075, STAR);
        }

        // Dark brown upper outfit + arms, overlapping the star's bottom.
        poly(
            &[
                (0.335, 0.485),
                (0.665, 0.485),
                (0.630, 0.765),
                (0.370, 0.765),
            ],
            OUTFIT,
            Stroke::NONE,
        );
        // Smooth shoulder line where the head meets the clothes.
        painter.add(Shape::ellipse_filled(
            p(0.5, 0.50),
            Vec2::new(s * 0.165, s * 0.050),
            OUTFIT,
        ));
        poly(
            &[
                (0.335, 0.50),
                (0.290, 0.525),
                (0.268, 0.715),
                (0.318, 0.740),
            ],
            OUTFIT,
            Stroke::NONE,
        );
        poly(
            &[
                (0.665, 0.50),
                (0.710, 0.525),
                (0.732, 0.715),
                (0.682, 0.740),
            ],
            OUTFIT,
            Stroke::NONE,
        );
        // Hands (star-yellow, like the head).
        for cx in [0.293_f32, 0.707] {
            painter.circle_filled(p(cx, 0.747), s * 0.030, STAR);
        }
        self.draw_tie(&p, s, painter);

        // Broad olive-brown fur collar over the neck junction: drawn last
        // (over both star and clothes) so the seam looks smooth, with the
        // star's lower points vanishing under the outfit beneath it.
        for (i, cx) in [0.27_f32, 0.345, 0.42, 0.5, 0.58, 0.655, 0.73]
            .iter()
            .enumerate()
        {
            let cy = 0.545 - 0.040 * (1.0 - ((cx - 0.5) * 4.0).abs()).max(0.0);
            let r = s * if i % 2 == 0 { 0.070 } else { 0.078 };
            painter.circle_filled(p(*cx, cy), r, if i % 2 == 0 { FUR } else { FUR_DARK });
        }

        // Tall black top hat, vertical, seated on the star's upper point.
        poly(
            &[
                (0.432, 0.135),
                (0.444, 0.020),
                (0.556, 0.020),
                (0.568, 0.135),
            ],
            HAT,
            outline,
        );
        painter.add(Shape::ellipse_filled(
            p(0.5, 0.140),
            Vec2::new(s * 0.145, s * 0.030),
            HAT,
        ));
        painter.add(Shape::ellipse_stroke(
            p(0.5, 0.140),
            Vec2::new(s * 0.145, s * 0.030),
            outline,
        ));

        // The one eye.
        let eye = p(0.5, 0.378);
        if self.blinking(now) {
            self.draw_closed_eye(painter, eye, s);
        } else {
            let look = self.look_offset(ui, eye, s);
            self.draw_eye(painter, eye, s, look, now);
        }
    }

    fn draw_tie(&self, p: &impl Fn(f32, f32) -> Pos2, s: f32, painter: &egui::Painter) {
        let stripe = Stroke::new((s * 0.016).max(1.0), TIE_BLACK);
        // Knot (sits just under the fur collar).
        painter.add(Shape::convex_polygon(
            vec![
                p(0.484, 0.558),
                p(0.516, 0.558),
                p(0.513, 0.600),
                p(0.487, 0.600),
            ],
            TIE_GREEN,
            Stroke::NONE,
        ));
        // Blade.
        painter.add(Shape::convex_polygon(
            vec![
                p(0.487, 0.600),
                p(0.513, 0.600),
                p(0.526, 0.715),
                p(0.500, 0.752),
                p(0.474, 0.715),
            ],
            TIE_GREEN,
            Stroke::NONE,
        ));
        // Diagonal black stripes, interpolated across the blade's width.
        for (t, shift) in [(0.18_f32, 0.000_f32), (0.45, 0.005), (0.72, 0.002)] {
            let y = 0.608 + 0.120 * t;
            let half = 0.0135 + 0.0095 * t;
            painter.line_segment(
                [p(0.5 - half + shift, y), p(0.5 + half + shift, y + 0.020)],
                stripe,
            );
        }
    }

    fn blinking(&self, now: f32) -> bool {
        ((now + 1.4) % 5.2) < 0.11
    }

    /// The pupil/iris drift toward the pointer when one exists (the eye
    /// follows the opponent), otherwise down toward the board.
    fn look_offset(&self, ui: &egui::Ui, eye: Pos2, s: f32) -> Vec2 {
        let target = ui.ctx().input(|i| i.pointer.latest_pos());
        let Some(target) = target else {
            return Vec2::new(0.0, s * 0.010);
        };
        let to = target - eye;
        let dist = to.length().max(1.0);
        let step = (dist * 0.10).min(s * 0.016);
        to / dist * step
    }

    fn draw_closed_eye(&self, painter: &egui::Painter, eye: Pos2, s: f32) {
        let rx = s * 0.058;
        let ry = s * 0.105;
        let left = Pos2::new(eye.x - rx, eye.y);
        let right = Pos2::new(eye.x + rx, eye.y);
        painter.add(Shape::line(
            vec![left, Pos2::new(eye.x, eye.y + ry * 0.14), right],
            Stroke::new((s * 0.016).max(1.0), PUPIL),
        ));
        self.draw_lashes(painter, eye, rx, ry, s, 1.0, 1.0);
    }

    fn draw_eye(&self, painter: &egui::Painter, eye: Pos2, s: f32, look: Vec2, now: f32) {
        let state = self.expression;
        // Shown (smoothed) parameters, eased toward the target state in
        // `update`. Lid fractions are capped in EyeParams::for_state so the
        // eye always reads open.
        let EyeParams {
            top_lid: top_frac,
            bottom_lid: bottom_frac,
            slant,
            pupil_scale,
            eye_scale,
            lash_droop: droop,
            lash_spread,
        } = self.params;
        let rx = s * 0.058 * eye_scale;
        let ry = s * 0.105 * eye_scale;
        let top = eye.y - ry;
        let bottom = eye.y + ry;

        // White sclera, then the green reptilian iris with a black vertical
        // slit pupil. The iris is never any other color.
        painter.add(Shape::ellipse_filled(eye, Vec2::new(rx, ry), SCLERA));
        painter.add(Shape::ellipse_stroke(
            eye,
            Vec2::new(rx, ry),
            Stroke::new((s * 0.010).max(0.8), STAR_OUTLINE),
        ));
        let mut iris_center = eye + look;
        match state {
            // Angry/menacing glare aims down at the board.
            EyeState::Angry | EyeState::Menacing => iris_center.y += s * 0.012,
            // Shocked: looks up, with a slight tremble.
            EyeState::Surprised => {
                iris_center.y -= s * 0.008;
                iris_center.x += (now * 31.0).sin() as f32 * s * 0.0016;
                iris_center.y += (now * 27.0).cos() as f32 * s * 0.0016;
            }
            _ => {}
        }
        painter.add(Shape::ellipse_filled(
            iris_center,
            Vec2::new(rx * 0.68, ry * 0.78),
            IRIS,
        ));
        painter.add(Shape::ellipse_stroke(
            iris_center,
            Vec2::new(rx * 0.68, ry * 0.78),
            Stroke::new((s * 0.008).max(0.8), IRIS_DARK),
        ));
        let (pupil_rx, pupil_ry) = (rx * 0.22 * pupil_scale, ry * 0.55 * pupil_scale);
        painter.add(Shape::ellipse_filled(
            iris_center,
            Vec2::new(pupil_rx, pupil_ry),
            PUPIL,
        ));

        // Eyelids are star-yellow covers over the single eye; expressions
        // change only how much of it they hide (and the pupil), never the
        // eye's green color or its vertical structure.
        if top_frac > 0.0 {
            let lid_y = top + 2.0 * ry * top_frac;
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(eye.x - rx, lid_y + ry * (0.18 + slant)),
                    Pos2::new(eye.x - rx * 0.62, top - ry * 0.06),
                    Pos2::new(eye.x + rx * 0.62, top - ry * 0.06),
                    Pos2::new(eye.x + rx, lid_y + ry * (0.18 - slant)),
                    Pos2::new(eye.x, lid_y + ry * 0.04),
                ],
                STAR,
                Stroke::NONE,
            ));
        }
        if bottom_frac > 0.0 {
            let lid_y = bottom - 2.0 * ry * bottom_frac;
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(eye.x - rx, lid_y - ry * 0.18),
                    Pos2::new(eye.x - rx * 0.62, bottom + ry * 0.06),
                    Pos2::new(eye.x + rx * 0.62, bottom + ry * 0.06),
                    Pos2::new(eye.x + rx, lid_y - ry * 0.18),
                    Pos2::new(eye.x, lid_y - ry * 0.04),
                ],
                STAR,
                Stroke::NONE,
            ));
        }

        self.draw_lashes(painter, eye, rx, ry, s, droop, lash_spread);
    }

    fn draw_lashes(
        &self,
        painter: &egui::Painter,
        eye: Pos2,
        rx: f32,
        ry: f32,
        s: f32,
        droop: f32,
        spread: f32,
    ) {
        let stroke = Stroke::new((s * 0.014).max(1.0), LASH);
        for side in [-0.62_f32, 0.0, 0.62] {
            let start = Pos2::new(eye.x + side * rx, eye.y - ry * 0.94);
            let end = Pos2::new(
                eye.x + side * rx * 1.45 * spread,
                eye.y - ry * 0.94 - s * 0.034 * spread + droop * s * 0.012 * side.abs(),
            );
            painter.line_segment([start, end], stroke);
        }
    }
}

fn star_center(center: Pos2) -> Pos2 {
    center
}

/// Five-pointed star outline points (one point up), with small deterministic
/// radius variation so the outline keeps its hand-drawn imperfection.
fn star_points(center: Pos2, outer: f32, inner: f32) -> Vec<Pos2> {
    let outer_factors = [1.0_f32, 0.96, 1.03, 0.97, 1.01];
    let mut points = Vec::with_capacity(10);
    for i in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let (radius, factor) = if i % 2 == 0 {
            (outer, outer_factors[i / 2])
        } else {
            (inner, 1.0)
        };
        points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius * factor);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodeo::board::PieceType;

    #[test]
    fn opponent_mistakes_are_amusing() {
        let mut character = RodeoCharacter::new();
        character.react(GameEvent::HumanBlunder, 1.0);
        assert_eq!(character.expression(), EyeState::Amused);
    }

    #[test]
    fn rodeo_losing_the_queen_is_not_amusing() {
        let mut character = RodeoCharacter::new();
        character.react(GameEvent::RodeoLosesQueen, 1.0);
        assert_eq!(character.expression(), EyeState::Angry);
    }

    #[test]
    fn checkmate_is_confident_when_rodeo_wins() {
        let mut character = RodeoCharacter::new();
        character.react(GameEvent::CheckmateRodeoWins, 1.0);
        assert_eq!(character.expression(), EyeState::Menacing);
        character.react(GameEvent::FastCheckmateRodeoWins, 2.0);
        assert_eq!(character.expression(), EyeState::Menacing);
    }

    #[test]
    fn long_games_become_tired() {
        let mut character = RodeoCharacter::new();
        character.update(100.0, 45, false);
        assert_eq!(character.expression(), EyeState::Tired);
    }

    #[test]
    fn active_expressions_override_tiredness_until_they_expire() {
        let mut character = RodeoCharacter::new();
        character.react(GameEvent::HumanBlunder, 1.0);
        character.update(2.0, 45, false);
        assert_eq!(character.expression(), EyeState::Amused);
        character.update(10.0, 45, false);
        assert_eq!(character.expression(), EyeState::Tired);
    }

    #[test]
    fn captures_reveal_which_side_lost_material() {
        let mut character = RodeoCharacter::new();
        character.react(GameEvent::HumanPieceCaptured(PieceType::Knight), 1.0);
        assert_eq!(character.expression(), EyeState::Amused);
        character.react(GameEvent::RodeoPieceCaptured(PieceType::Knight), 2.0);
        assert_eq!(character.expression(), EyeState::Annoyed);
    }

    #[test]
    fn expressions_ease_smoothly_and_never_close_the_eye() {
        // No state's target coverage closes the eye.
        for state in [
            EyeState::Neutral,
            EyeState::Amused,
            EyeState::Annoyed,
            EyeState::Angry,
            EyeState::Surprised,
            EyeState::Tired,
            EyeState::Menacing,
        ] {
            let p = EyeParams::for_state(state);
            assert!(
                p.top_lid + p.bottom_lid < 0.55,
                "{state:?} covers too much of the eye"
            );
        }
        // Shown params ease toward the target instead of snapping.
        let mut character = RodeoCharacter::new();
        character.react(GameEvent::RodeoLosesQueen, 0.0); // Angry
        character.update(0.05, 1, false);
        let midway = character.params.top_lid;
        assert!(midway > 0.07 && midway < 0.38, "midway {midway}");
        for step in 1..40 {
            character.update(step as f32 * 0.05, 1, false);
        }
        assert!((character.params.top_lid - 0.38).abs() < 0.02);
    }

    #[test]
    fn star_has_five_points_one_up() {
        let pts = star_points(Pos2::new(0.0, 0.0), 10.0, 4.0);
        assert_eq!(pts.len(), 10);
        // First point straight up.
        assert!(pts[0].x.abs() < 0.01 && pts[0].y < -9.9);
    }
}
