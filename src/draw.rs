// Mine: Apple continuous corners (superellipse, exponent 5) and mind-map curves.

use crate::addr::CellAddr;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// Apple icon squircles are superellipses with this exponent.
const APPLE_EXPONENT: f32 = 5.0;
const CARD_INSET: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellLink {
    pub from: CellAddr,
    pub to: CellAddr,
}

impl CellLink {
    pub fn connects(self, a: CellAddr, b: CellAddr) -> bool {
        (self.from == a && self.to == b) || (self.from == b && self.to == a)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub points: [Pos2; 4],
}

/// Insert an undirected link. A cell does not connect to itself.
pub fn upsert_link(links: &mut Vec<CellLink>, from: CellAddr, to: CellAddr) -> Option<usize> {
    if from == to {
        return None;
    }
    if let Some(index) = links.iter().position(|link| link.connects(from, to)) {
        return Some(index);
    }
    links.push(CellLink { from, to });
    Some(links.len() - 1)
}

pub fn card_rect(cell: Rect) -> Rect {
    let card = cell.shrink(CARD_INSET);
    if card.width() < 8.0 || card.height() < 8.0 {
        cell
    } else {
        card
    }
}

/// Radius large enough that the corner reads as Apple's, still leaving a straight edge.
pub fn apple_radius(rect: Rect) -> f32 {
    let shorter = rect.width().min(rect.height());
    (shorter * 0.46).clamp(7.0, 18.0).min(shorter * 0.5 - 0.5)
}

pub fn apple_squircle(rect: Rect) -> Vec<Pos2> {
    squircle_rect(rect, apple_radius(rect), APPLE_EXPONENT, 8)
}

pub fn mindmap_curve(from: Rect, to: Rect) -> Curve {
    let (start, leave) = port(from, to.center());
    let (end, arrive) = port(to, from.center());
    let chord = end - start;
    let distance = chord.length().max(1.0);
    let handle = (distance * 0.46).clamp(28.0, 180.0);
    let mut control_start = start + leave * handle;
    let mut control_end = end + arrive * handle;
    // Mine: facing ports would be a straight rule. A small shared bow makes a branch.
    if leave.dot(arrive) < -0.85 {
        let perpendicular = vec2(-leave.y, leave.x);
        let bow = (distance * 0.12).clamp(8.0, 28.0);
        control_start += perpendicular * bow;
        control_end += perpendicular * bow;
    }
    Curve {
        points: [start, control_start, control_end, end],
    }
}

pub fn mindmap_curve_to_point(from: Rect, to: Pos2) -> Curve {
    let (start, leave) = port(from, to);
    let distance = start.distance(to).max(1.0);
    let handle = (distance * 0.42).clamp(18.0, 160.0);
    Curve {
        points: [
            start,
            start + leave * handle,
            to - leave * handle * 0.35,
            to,
        ],
    }
}

pub fn cubic_at(points: [Pos2; 4], t: f32) -> Pos2 {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    pos2(
        weights[0] * points[0].x
            + weights[1] * points[1].x
            + weights[2] * points[2].x
            + weights[3] * points[3].x,
        weights[0] * points[0].y
            + weights[1] * points[1].y
            + weights[2] * points[2].y
            + weights[3] * points[3].y,
    )
}

pub fn distance_to_curve(points: [Pos2; 4], point: Pos2) -> f32 {
    let mut best = f32::MAX;
    for step in 0..=32 {
        let t = step as f32 / 32.0;
        best = best.min(cubic_at(points, t).distance(point));
    }
    best
}

fn squircle_rect(rect: Rect, radius: f32, exponent: f32, steps: usize) -> Vec<Pos2> {
    let radius = radius
        .min(rect.width() * 0.5 - 0.25)
        .min(rect.height() * 0.5 - 0.25)
        .max(0.0);
    let mut points = Vec::with_capacity(steps * 4);
    for corner in [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomRight,
        Corner::BottomLeft,
    ] {
        for step in 0..steps {
            let t = step as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
            points.push(corner_point(rect, radius, exponent, corner, t));
        }
    }
    points
}

#[derive(Clone, Copy)]
enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

fn corner_point(rect: Rect, radius: f32, exponent: f32, corner: Corner, t: f32) -> Pos2 {
    let e = 2.0 / exponent;
    let (sin_t, cos_t) = (raised(t.sin(), e), raised(t.cos(), e));
    let (x, y) = match corner {
        Corner::TopLeft => (
            rect.left() + radius - radius * cos_t,
            rect.top() + radius - radius * sin_t,
        ),
        Corner::TopRight => (
            rect.right() - radius + radius * sin_t,
            rect.top() + radius - radius * cos_t,
        ),
        Corner::BottomRight => (
            rect.right() - radius + radius * cos_t,
            rect.bottom() - radius + radius * sin_t,
        ),
        Corner::BottomLeft => (
            rect.left() + radius - radius * sin_t,
            rect.bottom() - radius + radius * cos_t,
        ),
    };
    pos2(x, y)
}

fn raised(unit: f32, exponent: f32) -> f32 {
    unit.abs().powf(exponent)
}

fn port(rect: Rect, toward: Pos2) -> (Pos2, Vec2) {
    let center = rect.center();
    let delta = toward - center;
    if delta.x.abs() >= delta.y.abs() {
        if delta.x >= 0.0 {
            (pos2(rect.right(), center.y), vec2(1.0, 0.0))
        } else {
            (pos2(rect.left(), center.y), vec2(-1.0, 0.0))
        }
    } else if delta.y >= 0.0 {
        (pos2(center.x, rect.bottom()), vec2(0.0, 1.0))
    } else {
        (pos2(center.x, rect.top()), vec2(0.0, -1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    #[test]
    fn squircle_stays_inside_the_card_and_is_fuller_than_a_circle() {
        let card = rect(10.0, 20.0, 140.0, 36.0);
        let radius = 12.0;
        let points = squircle_rect(card, radius, APPLE_EXPONENT, 8);
        assert_eq!(points.len(), 32);
        for point in &points {
            assert!(point.x >= card.left() - 0.05 && point.x <= card.right() + 0.05);
            assert!(point.y >= card.top() - 0.05 && point.y <= card.bottom() + 0.05);
        }
        let outer = pos2(card.right(), card.top());
        let apple = corner_point(
            card,
            radius,
            APPLE_EXPONENT,
            Corner::TopRight,
            std::f32::consts::FRAC_PI_4,
        );
        let circle = corner_point(
            card,
            radius,
            2.0,
            Corner::TopRight,
            std::f32::consts::FRAC_PI_4,
        );
        assert!(apple.distance(outer) < circle.distance(outer));
    }

    #[test]
    fn side_by_side_cells_get_a_bowed_branch() {
        let from = rect(0.0, 0.0, 90.0, 28.0);
        let to = rect(150.0, 4.0, 90.0, 28.0);
        let curve = mindmap_curve(from, to);
        assert!((curve.points[0].x - from.right()).abs() < 0.01);
        assert!((curve.points[3].x - to.left()).abs() < 0.01);
        let mid = cubic_at(curve.points, 0.5);
        assert!((mid.y - from.center().y).abs() > 4.0);
        assert!(distance_to_curve(curve.points, mid) < 0.2);
    }

    #[test]
    fn stacked_cells_leave_through_the_facing_edges() {
        let from = rect(0.0, 0.0, 80.0, 28.0);
        let to = rect(6.0, 70.0, 80.0, 28.0);
        let curve = mindmap_curve(from, to);
        assert!((curve.points[0].y - from.bottom()).abs() < 0.01);
        assert!((curve.points[3].y - to.top()).abs() < 0.01);
    }

    #[test]
    fn links_are_unique_and_skip_a_cell_connected_to_itself() {
        let a = CellAddr::new(0, 0);
        let b = CellAddr::new(1, 0);
        let mut links = Vec::new();
        assert_eq!(upsert_link(&mut links, a, a), None);
        assert_eq!(upsert_link(&mut links, a, b), Some(0));
        assert_eq!(upsert_link(&mut links, b, a), Some(0));
        assert_eq!(links.len(), 1);
    }
}
