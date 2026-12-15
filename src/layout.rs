// Mine: default cell size, then grow a column or row when content needs the room.
// GridMetrics::cell_rect is the anchor a later "line from cell to cell" feature can use.

use crate::addr::CellAddr;
use std::collections::HashMap;
use std::ops::Range;

pub const DEFAULT_CELL_WIDTH: f32 = 112.0;
pub const DEFAULT_CELL_HEIGHT: f32 = 28.0;
pub const CELL_PAD_X: f32 = 16.0;
pub const CELL_PAD_Y: f32 = 8.0;
pub const MAX_CELL_WIDTH: f32 = 520.0;
pub const MAX_CELL_HEIGHT: f32 = 180.0;

/// Text block size before cell padding. Empty content is zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct GridMetrics {
    pub col_widths: Vec<f32>,
    pub row_heights: Vec<f32>,
    pub col_x: Vec<f32>,
    pub row_y: Vec<f32>,
}

impl GridMetrics {
    pub fn total_width(&self) -> f32 {
        self.col_x.last().copied().unwrap_or(0.0)
    }

    pub fn total_height(&self) -> f32 {
        self.row_y.last().copied().unwrap_or(0.0)
    }

    pub fn cell_rect(&self, addr: CellAddr, origin_x: f32, origin_y: f32) -> (f32, f32, f32, f32) {
        let x0 = origin_x + self.col_x[addr.col];
        let y0 = origin_y + self.row_y[addr.row];
        let x1 = origin_x + self.col_x[addr.col + 1];
        let y1 = origin_y + self.row_y[addr.row + 1];
        (x0, y0, x1, y1)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<CellAddr> {
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let col = edge_index(&self.col_x, x)?;
        let row = edge_index(&self.row_y, y)?;
        if col >= self.col_widths.len() || row >= self.row_heights.len() {
            return None;
        }
        Some(CellAddr::new(col, row))
    }

    pub fn visible_cols(&self, x0: f32, x1: f32) -> Range<usize> {
        visible_span(&self.col_x, self.col_widths.len(), x0, x1)
    }

    pub fn visible_rows(&self, y0: f32, y1: f32) -> Range<usize> {
        visible_span(&self.row_y, self.row_heights.len(), y0, y1)
    }
}

pub fn grid_metrics(
    cols: usize,
    rows: usize,
    content: &HashMap<CellAddr, ContentSize>,
) -> GridMetrics {
    let mut col_widths = vec![DEFAULT_CELL_WIDTH; cols];
    let mut row_heights = vec![DEFAULT_CELL_HEIGHT; rows];

    for (addr, size) in content {
        if addr.col >= cols || addr.row >= rows {
            continue;
        }
        let wanted_w = (size.width + CELL_PAD_X).min(MAX_CELL_WIDTH);
        let wanted_h = (size.height + CELL_PAD_Y).min(MAX_CELL_HEIGHT);
        if wanted_w > col_widths[addr.col] {
            col_widths[addr.col] = wanted_w;
        }
        if wanted_h > row_heights[addr.row] {
            row_heights[addr.row] = wanted_h;
        }
    }

    GridMetrics {
        col_x: prefix(&col_widths),
        row_y: prefix(&row_heights),
        col_widths,
        row_heights,
    }
}

fn prefix(sizes: &[f32]) -> Vec<f32> {
    let mut edges = Vec::with_capacity(sizes.len() + 1);
    edges.push(0.0);
    for size in sizes {
        let next = edges.last().copied().unwrap_or(0.0) + *size;
        edges.push(next);
    }
    edges
}

fn edge_index(edges: &[f32], position: f32) -> Option<usize> {
    if edges.len() < 2 || position < 0.0 {
        return None;
    }
    match edges.binary_search_by(|edge| {
        edge.partial_cmp(&position)
            .unwrap_or(std::cmp::Ordering::Equal)
    }) {
        Ok(index) => Some(index),
        Err(index) => Some(index.saturating_sub(1)),
    }
}

fn visible_span(edges: &[f32], count: usize, start: f32, end: f32) -> Range<usize> {
    if count == 0 || end <= start {
        return 0..0;
    }
    let first = edges
        .partition_point(|edge| *edge <= start)
        .saturating_sub(1);
    let last = edges.partition_point(|edge| *edge < end).min(count);
    first.min(last)..last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_grid_uses_the_default_size() {
        let metrics = grid_metrics(3, 2, &HashMap::new());
        assert!(
            metrics
                .col_widths
                .iter()
                .all(|width| *width == DEFAULT_CELL_WIDTH)
        );
        assert!(
            metrics
                .row_heights
                .iter()
                .all(|height| *height == DEFAULT_CELL_HEIGHT)
        );
        assert_eq!(metrics.total_width(), DEFAULT_CELL_WIDTH * 3.0);
        assert_eq!(metrics.hit(0.0, 0.0), Some(CellAddr::new(0, 0)));
        assert_eq!(
            metrics.hit(DEFAULT_CELL_WIDTH, 0.0),
            Some(CellAddr::new(1, 0))
        );
        assert_eq!(metrics.hit(metrics.total_width(), 0.0), None);
        assert_eq!(metrics.hit(-1.0, 0.0), None);
    }

    #[test]
    fn wide_content_grows_only_that_column() {
        let mut content = HashMap::new();
        content.insert(
            CellAddr::new(1, 0),
            ContentSize {
                width: 300.0,
                height: 10.0,
            },
        );
        content.insert(
            CellAddr::new(1, 1),
            ContentSize {
                width: 40.0,
                height: 10.0,
            },
        );
        let metrics = grid_metrics(3, 2, &content);
        assert_eq!(metrics.col_widths[0], DEFAULT_CELL_WIDTH);
        assert_eq!(metrics.col_widths[1], 300.0 + CELL_PAD_X);
        assert_eq!(metrics.col_widths[2], DEFAULT_CELL_WIDTH);
        assert!(
            metrics
                .row_heights
                .iter()
                .all(|height| *height == DEFAULT_CELL_HEIGHT)
        );
    }

    #[test]
    fn short_content_stays_at_the_default_size() {
        let mut content = HashMap::new();
        content.insert(
            CellAddr::new(0, 0),
            ContentSize {
                width: 12.0,
                height: 8.0,
            },
        );
        let metrics = grid_metrics(1, 1, &content);
        assert_eq!(metrics.col_widths[0], DEFAULT_CELL_WIDTH);
        assert_eq!(metrics.row_heights[0], DEFAULT_CELL_HEIGHT);
    }

    #[test]
    fn tall_content_grows_only_that_row_and_width_is_capped() {
        let mut content = HashMap::new();
        content.insert(
            CellAddr::new(0, 1),
            ContentSize {
                width: 5_000.0,
                height: 90.0,
            },
        );
        let metrics = grid_metrics(2, 3, &content);
        assert_eq!(metrics.col_widths[0], MAX_CELL_WIDTH);
        assert_eq!(metrics.col_widths[1], DEFAULT_CELL_WIDTH);
        assert_eq!(metrics.row_heights[0], DEFAULT_CELL_HEIGHT);
        assert_eq!(metrics.row_heights[1], 90.0 + CELL_PAD_Y);
        assert_eq!(metrics.row_heights[2], DEFAULT_CELL_HEIGHT);
    }

    #[test]
    fn visible_span_covers_partial_cells() {
        let metrics = grid_metrics(4, 1, &HashMap::new());
        assert_eq!(metrics.visible_cols(10.0, DEFAULT_CELL_WIDTH + 4.0), 0..2);
        assert_eq!(
            metrics.visible_cols(DEFAULT_CELL_WIDTH, DEFAULT_CELL_WIDTH),
            0..0
        );
    }
}
