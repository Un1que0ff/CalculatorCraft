//! Corner designs for buttons, the display and panels.

use eframe::egui::{Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CornerShape {
    Square,
    #[default]
    Round,
    /// Smooth "superellipse" corners (like app icons).
    Squircle,
    /// Cut off at 45°.
    Cut,
    /// Scooped inwards (a concave quarter circle).
    Scoop,
    /// Fully round ends.
    Pill,
}

impl CornerShape {
    pub const ALL: [CornerShape; 6] =
        [CornerShape::Square, CornerShape::Round, CornerShape::Squircle, CornerShape::Cut, CornerShape::Scoop, CornerShape::Pill];
    pub fn label(self) -> &'static str {
        match self {
            CornerShape::Square => "Square",
            CornerShape::Round => "Round",
            CornerShape::Squircle => "Squircle",
            CornerShape::Cut => "Cut",
            CornerShape::Scoop => "Scoop",
            CornerShape::Pill => "Pill",
        }
    }
}

/// `corners` = which corners get the shape: top-left, top-right, bottom-right, bottom-left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CornerStyle {
    pub shape: CornerShape,
    pub radius: f32,
    pub corners: [bool; 4],
}

impl Default for CornerStyle {
    fn default() -> Self {
        Self { shape: CornerShape::Round, radius: 10.0, corners: [true; 4] }
    }
}

impl CornerStyle {
    pub fn new(shape: CornerShape, radius: f32) -> Self {
        Self { shape, radius, corners: [true; 4] }
    }

    /// The radius actually used for each corner at this size (0 = square corner).
    fn radii(&self, rect: Rect) -> [f32; 4] {
        let max = rect.width().min(rect.height()) / 2.0;
        let r = match self.shape {
            CornerShape::Square => 0.0,
            CornerShape::Pill => max,
            CornerShape::Squircle => (self.radius * 1.5).min(max),
            _ => self.radius.min(max),
        }
        .max(0.0);
        let mut out = [0.0; 4];
        for i in 0..4 {
            if self.corners[i] {
                out[i] = r;
            }
        }
        out
    }
}

fn arc(out: &mut Vec<Pos2>, center: Pos2, r: f32, start: f32, steps: usize, power: Option<f32>) {
    // Quarter turn from `start` (radians), clockwise on screen (y down).
    for k in 0..=steps {
        let t = start + std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
        // cos(π/2) is not exactly 0 in f32, and the squircle's root turns that tiny error
        // into a visible step backwards.
        let snap = |v: f32| if v.abs() < 1e-5 { 0.0 } else { v };
        let (c, s) = (snap(t.cos()), snap(t.sin()));
        let (x, y) = match power {
            Some(n) => (c.signum() * c.abs().powf(2.0 / n), s.signum() * s.abs().powf(2.0 / n)),
            None => (c, s),
        };
        out.push(center + vec2(x * r, y * r));
    }
}

/// The outline of the shape, clockwise from the top-left corner.
pub fn outline(rect: Rect, style: &CornerStyle) -> Vec<Pos2> {
    use std::f32::consts::PI;
    let [nw, ne, se, sw] = style.radii(rect);
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let mut pts = Vec::with_capacity(64);
    let steps = 10;
    // Each corner: (corner point, radius, start angle for round arcs, inward centre)
    let corners = [
        (pos2(l, t), nw, PI, pos2(l + nw, t + nw)),
        (pos2(r, t), ne, -PI / 2.0, pos2(r - ne, t + ne)),
        (pos2(r, b), se, 0.0, pos2(r - se, b - se)),
        (pos2(l, b), sw, PI / 2.0, pos2(l + sw, b - sw)),
    ];
    for (i, (corner, rad, start, centre)) in corners.into_iter().enumerate() {
        if rad <= 0.5 {
            pts.push(corner);
            continue;
        }
        match style.shape {
            CornerShape::Cut => {
                // Two points: along the incoming edge, then along the outgoing edge.
                let (a, bpt) = match i {
                    0 => (pos2(l, t + rad), pos2(l + rad, t)),
                    1 => (pos2(r - rad, t), pos2(r, t + rad)),
                    2 => (pos2(r, b - rad), pos2(r - rad, b)),
                    _ => (pos2(l + rad, b), pos2(l, b - rad)),
                };
                pts.push(a);
                pts.push(bpt);
            }
            CornerShape::Scoop => {
                // Concave: circle centred on the corner itself, going the other way round.
                let s = start + PI; // opposite quarter
                let mut tmp = Vec::new();
                for k in 0..=steps {
                    let tt = s + PI / 2.0 * k as f32 / steps as f32;
                    tmp.push(corner + vec2(tt.cos() * rad, tt.sin() * rad));
                }
                tmp.reverse();
                pts.extend(tmp);
            }
            CornerShape::Squircle => arc(&mut pts, centre, rad, start, steps * 2, Some(4.0)),
            _ => arc(&mut pts, centre, rad, start, steps, None),
        }
    }
    // Corners that meet (no straight edge between them) give the same point twice, and
    // egui's convex fill draws spikes across the window from repeated points.
    pts.dedup_by(|p, kept| (*p - *kept).length() < 0.05);
    while pts.len() > 3 && (pts[0] - pts[pts.len() - 1]).length() < 0.05 {
        pts.pop();
    }
    pts
}

/// Paint `rect` with the corner design, a fill and an optional outline.
pub fn paint(painter: &Painter, rect: Rect, style: &CornerStyle, fill: Color32, stroke: Stroke) {
    match style.shape {
        CornerShape::Square | CornerShape::Round | CornerShape::Pill => {
            let [nw, ne, se, sw] = style.radii(rect);
            let cr = |v: f32| v.round().clamp(0.0, 255.0) as u8;
            painter.rect(rect, CornerRadius { nw: cr(nw), ne: cr(ne), se: cr(se), sw: cr(sw) }, fill, stroke, StrokeKind::Inside);
        }
        CornerShape::Squircle | CornerShape::Cut => {
            let pts = outline(rect, style);
            painter.add(Shape::convex_polygon(pts, fill, stroke));
        }
        CornerShape::Scoop => {
            // Not convex: fill as a fan from the centre, then a thin outline for smooth edges.
            let pts = outline(rect, style);
            let mut mesh = Mesh::default();
            let c = rect.center();
            mesh.colored_vertex(c, fill);
            for p in &pts {
                mesh.colored_vertex(*p, fill);
            }
            let n = pts.len() as u32;
            for k in 0..n {
                mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
            }
            painter.add(Shape::mesh(mesh));
            painter.add(Shape::closed_line(pts.clone(), Stroke::new(1.0, fill)));
            if stroke.width > 0.0 {
                painter.add(Shape::closed_line(pts, stroke));
            }
        }
    }
}

/// BrowserCraft's glow on a selected / accent item: a light sheen fading out
/// from the top and a bright line along the top edge, drawn inside the shape.
pub fn sheen(painter: &Painter, rect: Rect, style: &CornerStyle) {
    if rect.height() < 4.0 {
        return;
    }
    fade(painter, rect, style, Color32::from_white_alpha(56), false, 0.7);
    // The top highlight, between the two top corners.
    let [nw, ne, _, _] = style.radii(rect);
    let y = rect.top() + 0.75;
    let (x0, x1) = (rect.left() + nw.max(1.0), rect.right() - ne.max(1.0));
    if x1 > x0 {
        painter.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, Color32::from_white_alpha(90)));
    }
}

/// `color` fading out inside the shape: strongest at the bottom (or the top), gone at
/// `reach` of the height. BrowserCraft's glows are made of this.
pub fn fade(painter: &Painter, rect: Rect, style: &CornerStyle, color: Color32, from_bottom: bool, reach: f32) {
    let pts = outline(rect, style);
    if pts.len() < 3 || rect.height() < 2.0 {
        return;
    }
    let len = (rect.height() * reach).max(1.0);
    let at = |y: f32| {
        let d = if from_bottom { rect.bottom() - y } else { y - rect.top() };
        color.gamma_multiply(1.0 - (d / len).clamp(0.0, 1.0))
    };
    let mut mesh = Mesh::default();
    // Fan from a point on the strong edge's centre line keeps the fade smooth.
    let c = rect.center();
    mesh.colored_vertex(c, at(c.y));
    for p in &pts {
        mesh.colored_vertex(*p, at(p.y));
    }
    let n = pts.len() as u32;
    for k in 0..n {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// A soft glow just inside the shape's edge (CSS `inset 0 0 14px`), fading inwards.
pub fn inner_glow(painter: &Painter, rect: Rect, style: &CornerStyle, color: Color32, width: f32) {
    let steps = 6;
    let step = width / steps as f32;
    for k in 0..steps {
        let inset = 1.5 + k as f32 * step;
        let r = rect.shrink(inset);
        if r.width() < 2.0 || r.height() < 2.0 {
            break;
        }
        let a = (1.0 - k as f32 / steps as f32).powi(2) * 0.6;
        let st = CornerStyle { radius: (style.radius - inset).max(0.0), ..*style };
        paint(painter, r, &st, Color32::TRANSPARENT, Stroke::new(step + 0.3, color.gamma_multiply(a)));
    }
}

/// The same style with only some corners shaped (top-left, top-right, bottom-right, bottom-left).
pub fn only(style: &CornerStyle, corners: [bool; 4]) -> CornerStyle {
    CornerStyle { corners: [style.corners[0] && corners[0], style.corners[1] && corners[1], style.corners[2] && corners[2], style.corners[3] && corners[3]], ..*style }
}

/// egui CornerRadius for ordinary widgets (menus, text fields) from a roundness in px.
pub fn widget_radius(r: f32) -> CornerRadius {
    CornerRadius::same(r.round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Vec2;

    /// The real fill, through egui's tessellator: nothing may land outside the shape's box.
    /// (A step backwards in the outline made egui's mitre joins shoot wedges across the
    /// window, only at some button sizes.)
    #[test]
    fn fills_stay_inside() {
        use eframe::egui::epaint::{TessellationOptions, Tessellator};
        let mut bad = Vec::new();
        for shape in [CornerShape::Squircle, CornerShape::Cut, CornerShape::Round] {
            for ppp in [1.0, 1.25, 1.5, 2.0] {
                let mut tess = Tessellator::new(ppp, TessellationOptions::default(), [1, 1], Vec::new());
                for wi in 0..300 {
                    let w = 30.0 + wi as f32 * 0.37;
                    for h in [40.0, 85.3, 97.0, 120.0] {
                        let rect = Rect::from_min_size(pos2(18.3, 283.7), vec2(w, h));
                        for radius in [20.0, 60.0, 90.0] {
                            let pts = outline(rect, &CornerStyle::new(shape, radius));
                            let mut mesh = Mesh::default();
                            tess.tessellate_shape(Shape::convex_polygon(pts, Color32::WHITE, Stroke::NONE), &mut mesh);
                            if mesh.vertices.iter().any(|v| !rect.expand(3.0).contains(v.pos)) {
                                bad.push(format!("{shape:?} {w}x{h} r{radius} at {ppp}x"));
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} fills spill out, e.g. {:?}", bad.len(), &bad[..bad.len().min(6)]);
    }

    /// egui fills Squircle and Cut as convex polygons: a repeated point or a tiny step
    /// backwards (where two corners meet with no straight edge between them) makes the
    /// fill shoot spikes across the window.
    #[test]
    fn outlines_have_no_repeats_or_steps_back() {
        for shape in CornerShape::ALL {
            for (w, h) in [(80.0, 90.0), (90.0, 80.0), (60.0, 60.0), (120.0, 30.0), (30.5, 200.0), (79.3, 91.7)] {
                for radius in [6.0, 40.0, 60.0, 90.0, 400.0] {
                    for corners in [[true; 4], [true, true, false, false], [false, true, false, true]] {
                        let rect = Rect::from_min_size(pos2(18.3, 283.7), vec2(w, h));
                        let style = CornerStyle { shape, radius, corners };
                        let pts = outline(rect, &style);
                        let n = pts.len();
                        let dir = |i: usize| -> Vec2 { (pts[(i + 1) % n] - pts[i % n]).normalized() };
                        for i in 0..n {
                            let edge = (pts[(i + 1) % n] - pts[i]).length();
                            assert!(edge > 0.01, "{shape:?} {w}x{h} r{radius} {corners:?}: point {i} repeated");
                            if shape != CornerShape::Scoop {
                                let (a, b) = (dir(i), dir(i + 1));
                                assert!(a.dot(b) > -0.01, "{shape:?} {w}x{h} r{radius} {corners:?}: turns back at point {}", i + 1);
                                assert!(a.x * b.y - a.y * b.x > -0.01, "{shape:?} {w}x{h} r{radius} {corners:?}: not convex at point {}", i + 1);
                            }
                        }
                    }
                }
            }
        }
    }
}
