// Mine: note sheet window. Cells keep a default size until their text needs more room.

use eframe::egui;

use crate::addr::{CellAddr, column_name};
use crate::formula::{Value, compare_sentence};
use crate::layout::{
    ContentSize, DEFAULT_CELL_HEIGHT, DEFAULT_CELL_WIDTH, GridMetrics, grid_metrics,
};
use crate::sheet::{COL_COUNT, ROW_COUNT, Sheet};
use std::collections::HashMap;

const HEADER_W: f32 = 52.0;
const HEADER_H: f32 = 28.0;
const CELL_FONT_SIZE: f32 = 15.0;

const PAPER: egui::Color32 = egui::Color32::from_rgb(246, 242, 234);
const INK: egui::Color32 = egui::Color32::from_rgb(42, 38, 34);
const MUTED: egui::Color32 = egui::Color32::from_rgb(110, 100, 86);
const GRID: egui::Color32 = egui::Color32::from_rgb(226, 216, 198);
const HEADER_BG: egui::Color32 = egui::Color32::from_rgb(236, 228, 214);
const HEADER_MARK: egui::Color32 = egui::Color32::from_rgb(226, 214, 194);
const CELL_BG: egui::Color32 = egui::Color32::from_rgb(255, 252, 247);
const BAR_BG: egui::Color32 = egui::Color32::from_rgb(255, 252, 247);
const TEAL: egui::Color32 = egui::Color32::from_rgb(31, 90, 86);
const TEAL_WASH: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(47, 111, 106, 48);
const CLAY: egui::Color32 = egui::Color32::from_rgb(154, 77, 47);
const CLAY_WASH: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(176, 92, 48, 46);
const HOVER: egui::Color32 = egui::Color32::from_rgb(248, 244, 235);
const FORMULA_INK: egui::Color32 = egui::Color32::from_rgb(30, 77, 123);
const ERROR_INK: egui::Color32 = egui::Color32::from_rgb(155, 58, 58);

pub struct NoteApp {
    sheet: Sheet,
    selection: CellAddr,
    compare: Option<CellAddr>,
    draft: String,
    dirty: bool,
    focus_formula: bool,
    focus_grid: bool,
    suppress_nav: bool,
    scroll_to: Option<CellAddr>,
    line_height: f32,
    formula_id: Option<egui::Id>,
}

impl NoteApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_style(&cc.egui_ctx);
        Self {
            sheet: Sheet::new(COL_COUNT, ROW_COUNT),
            selection: CellAddr::new(0, 0),
            compare: None,
            draft: String::new(),
            dirty: false,
            focus_formula: false,
            focus_grid: true,
            suppress_nav: false,
            scroll_to: None,
            line_height: CELL_FONT_SIZE + 3.0,
            formula_id: None,
        }
    }

    fn commit(&mut self) {
        let text = normalize_newlines(&self.draft);
        self.draft = text.clone();
        self.sheet.set(self.selection, text);
        self.dirty = false;
    }

    fn begin_edit(&mut self) {
        self.draft = self.sheet.raw(self.selection);
        self.dirty = true;
        self.focus_formula = true;
    }

    fn revert_edit(&mut self) {
        self.draft = self.sheet.raw(self.selection);
        self.dirty = false;
        self.focus_grid = true;
    }

    fn select(&mut self, addr: CellAddr, shift: bool) {
        if !self.sheet.in_bounds(addr) {
            return;
        }
        if self.dirty {
            self.commit();
        }
        if shift {
            self.compare = Some(addr);
            self.scroll_to = Some(addr);
            return;
        }
        self.selection = addr;
        self.compare = None;
        self.draft = self.sheet.raw(addr);
        self.dirty = false;
        self.scroll_to = Some(addr);
    }

    fn move_sel(&mut self, delta_col: isize, delta_row: isize) {
        if self.dirty {
            self.commit();
        }
        self.selection = offset_addr(self.selection, delta_col, delta_row);
        self.compare = None;
        self.draft = self.sheet.raw(self.selection);
        self.dirty = false;
        self.scroll_to = Some(self.selection);
    }

    fn shift_move(&mut self, delta_col: isize, delta_row: isize) {
        if self.dirty {
            self.commit();
        }
        let base = self.compare.unwrap_or(self.selection);
        let next = offset_addr(base, delta_col, delta_row);
        self.compare = Some(next);
        self.scroll_to = Some(next);
    }

    fn clear_selected(&mut self) {
        self.draft.clear();
        self.sheet.set(self.selection, String::new());
        self.dirty = false;
    }

    fn cell_text(&self, addr: CellAddr) -> String {
        if self.dirty && addr == self.selection {
            return self.draft.clone();
        }
        self.sheet.display(addr)
    }

    fn layout_content(&self, ctx: &egui::Context) -> (HashMap<CellAddr, ContentSize>, f32) {
        let font = cell_font();
        ctx.fonts_mut(|fonts| {
            let line_height = fonts.row_height(&font).max(CELL_FONT_SIZE);
            let mut content = HashMap::new();
            for (addr, _) in self.sheet.entries() {
                if self.dirty && addr == self.selection {
                    continue;
                }
                let text = self.sheet.display(addr);
                if text.is_empty() {
                    continue;
                }
                content.insert(addr, measure_block(fonts, &font, &text, line_height));
            }
            if self.dirty && !self.draft.is_empty() {
                content.insert(
                    self.selection,
                    measure_block(fonts, &font, &self.draft, line_height),
                );
            }
            (content, line_height)
        })
    }
}

impl eframe::App for NoteApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("masthead").show(ui, |ui| self.masthead(ui));
        egui::Panel::top("formula").show(ui, |ui| self.formula_bar(ui));
        egui::Panel::top("compare").show(ui, |ui| self.compare_bar(ui));

        let (content, line_height) = self.layout_content(&ctx);
        self.line_height = line_height;
        let metrics = grid_metrics(self.sheet.cols(), self.sheet.rows(), &content);

        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui, &metrics));
        egui::CentralPanel::default().show(ui, |ui| self.grid(ui, &metrics));
        self.suppress_nav = false;
    }
}

impl NoteApp {
    fn masthead(&self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Note Sheet")
                    .size(22.0)
                    .strong()
                    .color(INK),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(self.selection.label())
                        .size(16.0)
                        .strong()
                        .color(TEAL),
                );
            });
        });
        ui.label(
            egui::RichText::new("Cells keep a default size, then grow to fit what you type.")
                .size(13.0)
                .color(MUTED),
        );
        ui.add_space(6.0);
    }

    fn formula_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("fx").strong().size(15.0).color(TEAL));
            let width = ui.available_width();
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.draft)
                    .desired_width(width)
                    .font(cell_font())
                    .hint_text("Value or =A1+B1"),
            );
            self.formula_id = Some(response.id);
            if self.focus_formula {
                response.request_focus();
                self.focus_formula = false;
            }
            if response.changed() {
                self.dirty = true;
            }
            let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
            let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
            let formula_active = response.has_focus() || response.lost_focus();
            if formula_active && escape {
                self.revert_edit();
                self.suppress_nav = true;
            } else if response.lost_focus() && self.dirty {
                self.commit();
                if enter {
                    self.move_sel(0, 1);
                    self.focus_grid = true;
                    self.suppress_nav = true;
                }
            } else if response.lost_focus() && enter {
                self.move_sel(0, 1);
                self.focus_grid = true;
                self.suppress_nav = true;
            }
        });
        ui.add_space(4.0);
    }

    fn compare_bar(&self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        let text = if let Some(other) = self.compare {
            compare_sentence(
                &self.selection.label(),
                &self.shown_value(self.selection),
                &other.label(),
                &self.shown_value(other),
            )
        } else {
            "Shift+Click a second cell to compare.  =A1+B1 joins text with a space (\"hai\" + \"dunia\" → \"hai dunia\") and adds numbers.  =A1=B1 compares.".to_string()
        };
        let color = if self.compare.is_some() { INK } else { MUTED };
        ui.label(egui::RichText::new(text).size(13.5).color(color));
        ui.add_space(4.0);
    }

    fn shown_value(&self, addr: CellAddr) -> Value {
        if self.dirty && addr == self.selection {
            if self.draft.is_empty() {
                Value::Empty
            } else {
                Value::Text(self.draft.clone())
            }
        } else {
            self.sheet.value(addr)
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui, metrics: &GridMetrics) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(size_status(metrics, self.selection))
                    .size(12.5)
                    .color(MUTED),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(
                        "Type to edit  ·  Enter confirms  ·  Esc cancels  ·  Shift+Click compares",
                    )
                    .size(12.5)
                    .color(MUTED),
                );
            });
        });
        ui.add_space(4.0);
    }

    fn grid(&mut self, ui: &mut egui::Ui, metrics: &GridMetrics) {
        let available = ui.available_rect_before_wrap();
        let body = egui::Rect::from_min_max(
            available.min + egui::vec2(HEADER_W, HEADER_H),
            available.max,
        );
        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        let scroll = egui::ScrollArea::both()
            .id_salt("grid")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(&mut body_ui, |ui| {
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(metrics.total_width(), metrics.total_height()),
                    egui::Sense::click(),
                );
                self.paint_cells(ui, metrics, rect);
                self.handle_grid_input(ui, metrics, rect, &response);
                if let Some(addr) = self.scroll_to.take() {
                    ui.scroll_to_rect(
                        cell_rect(metrics, addr, rect.min),
                        Some(egui::Align::Center),
                    );
                }
                response
            });
        let offset = scroll.state.clamped_offset();
        self.paint_headers(ui, metrics, scroll.inner_rect, offset);
    }

    fn paint_cells(&self, ui: &mut egui::Ui, metrics: &GridMetrics, rect: egui::Rect) {
        let painter = ui.painter_at(rect);
        let view = ui.clip_rect().intersect(rect);
        let x0 = view.min.x - rect.min.x;
        let x1 = view.max.x - rect.min.x;
        let y0 = view.min.y - rect.min.y;
        let y1 = view.max.y - rect.min.y;
        let cols = metrics.visible_cols(x0, x1);
        let rows = metrics.visible_rows(y0, y1);
        let hover = ui
            .input(|input| input.pointer.hover_pos())
            .filter(|pos| rect.contains(*pos))
            .and_then(|pos| metrics.hit(pos.x - rect.min.x, pos.y - rect.min.y));

        for row in rows {
            for col in cols.clone() {
                let addr = CellAddr::new(col, row);
                let cell = cell_rect(metrics, addr, rect.min);
                let mut fill = CELL_BG;
                if hover == Some(addr) && addr != self.selection && self.compare != Some(addr) {
                    fill = HOVER;
                }
                if self.compare == Some(addr) && addr != self.selection {
                    fill = CLAY_WASH;
                }
                if addr == self.selection {
                    fill = TEAL_WASH;
                }
                painter.rect_filled(cell, 0.0, fill);
                painter.rect_stroke(
                    cell,
                    0.0,
                    egui::Stroke::new(1.0, GRID),
                    egui::StrokeKind::Inside,
                );

                let text = self.cell_text(addr);
                if !text.is_empty() {
                    paint_cell_text(
                        &painter,
                        cell,
                        &text,
                        self.text_color(addr, &text),
                        self.line_height,
                    );
                }
                if self.sheet.raw(addr).starts_with('=') && !(self.dirty && addr == self.selection)
                {
                    painter.circle_filled(cell.left_top() + egui::vec2(6.0, 6.0), 2.4, TEAL);
                }
            }
        }

        let selected = cell_rect(metrics, self.selection, rect.min);
        painter.rect_stroke(
            selected,
            0.0,
            egui::Stroke::new(2.0, TEAL),
            egui::StrokeKind::Inside,
        );
        if let Some(other) = self.compare.filter(|addr| *addr != self.selection) {
            painter.rect_stroke(
                cell_rect(metrics, other, rect.min),
                0.0,
                egui::Stroke::new(2.0, CLAY),
                egui::StrokeKind::Inside,
            );
        }
    }

    fn text_color(&self, addr: CellAddr, text: &str) -> egui::Color32 {
        if self.dirty && addr == self.selection && self.draft.starts_with('=') {
            return FORMULA_INK;
        }
        if text.starts_with('#')
            && matches!(self.sheet.value(addr), Value::Error(_))
            && !(self.dirty && addr == self.selection)
        {
            return ERROR_INK;
        }
        INK
    }

    fn handle_grid_input(
        &mut self,
        ui: &mut egui::Ui,
        metrics: &GridMetrics,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        if self.focus_grid {
            response.request_focus();
            self.focus_grid = false;
        }
        if let Some(pos) = response.interact_pointer_pos()
            && let Some(addr) = metrics.hit(pos.x - rect.min.x, pos.y - rect.min.y)
        {
            let shift = ui.input(|input| input.modifiers.shift);
            if response.double_clicked() {
                self.select(addr, false);
                self.begin_edit();
            } else if response.clicked() {
                self.select(addr, shift);
            }
        }

        let formula_focused = self
            .formula_id
            .is_some_and(|id| ui.memory(|memory| memory.has_focus(id)));
        if !response.has_focus() || formula_focused || self.suppress_nav {
            return;
        }

        if let Some(text) = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Text(text) if !text.chars().any(char::is_control) => {
                    Some(text.clone())
                }
                _ => None,
            })
        }) {
            self.draft = text;
            self.dirty = true;
            self.focus_formula = true;
            return;
        }

        if ui.input_mut(|input| {
            input.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                || input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
        }) {
            self.clear_selected();
            return;
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
            self.begin_edit();
            return;
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            self.move_sel(0, 1);
            return;
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
            self.move_sel(1, 0);
            return;
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)) {
            self.move_sel(-1, 0);
            return;
        }

        let shift_key = [
            (egui::Key::ArrowLeft, -1, 0),
            (egui::Key::ArrowRight, 1, 0),
            (egui::Key::ArrowUp, 0, -1),
            (egui::Key::ArrowDown, 0, 1),
        ];
        for (key, col, row) in shift_key {
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, key)) {
                self.shift_move(col, row);
                return;
            }
        }
        let plain = [
            (egui::Key::ArrowLeft, -1, 0),
            (egui::Key::ArrowRight, 1, 0),
            (egui::Key::ArrowUp, 0, -1),
            (egui::Key::ArrowDown, 0, 1),
        ];
        for (key, col, row) in plain {
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key)) {
                self.move_sel(col, row);
                return;
            }
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Home)) {
            self.move_sel(-(self.selection.col as isize), 0);
        } else if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::End)) {
            self.move_sel((COL_COUNT as isize - 1) - self.selection.col as isize, 0);
        } else if ui
            .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown))
        {
            self.move_sel(0, 20);
        } else if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp))
        {
            self.move_sel(0, -20);
        }
    }

    fn paint_headers(
        &self,
        ui: &mut egui::Ui,
        metrics: &GridMetrics,
        inner: egui::Rect,
        offset: egui::Vec2,
    ) {
        let painter = ui.painter();
        // Mine: headers share the scroll viewport so letters stay lined up with the cells.
        let corner = egui::Rect::from_min_max(
            inner.min - egui::vec2(HEADER_W, HEADER_H),
            inner.min,
        );
        let col_header = egui::Rect::from_min_max(
            egui::pos2(inner.min.x, inner.min.y - HEADER_H),
            egui::pos2(inner.max.x, inner.min.y),
        );
        let row_header = egui::Rect::from_min_max(
            egui::pos2(inner.min.x - HEADER_W, inner.min.y),
            egui::pos2(inner.min.x, inner.max.y),
        );

        let col_painter = painter.with_clip_rect(col_header);
        let x0 = offset.x;
        let x1 = offset.x + col_header.width();
        for col in metrics.visible_cols(x0, x1) {
            let x = col_header.min.x + metrics.col_x[col] - offset.x;
            let rect = egui::Rect::from_min_size(
                egui::pos2(x, col_header.min.y),
                egui::vec2(metrics.col_widths[col], HEADER_H),
            );
            let marked =
                col == self.selection.col || self.compare.is_some_and(|addr| addr.col == col);
            col_painter.rect_filled(rect, 0.0, if marked { HEADER_MARK } else { HEADER_BG });
            col_painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, GRID),
                egui::StrokeKind::Inside,
            );
            col_painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                column_name(col),
                egui::FontId::proportional(13.0),
                if marked { TEAL } else { MUTED },
            );
        }

        let row_painter = painter.with_clip_rect(row_header);
        let y0 = offset.y;
        let y1 = offset.y + row_header.height();
        for row in metrics.visible_rows(y0, y1) {
            let y = row_header.min.y + metrics.row_y[row] - offset.y;
            let rect = egui::Rect::from_min_size(
                egui::pos2(row_header.min.x, y),
                egui::vec2(HEADER_W, metrics.row_heights[row]),
            );
            let marked =
                row == self.selection.row || self.compare.is_some_and(|addr| addr.row == row);
            row_painter.rect_filled(rect, 0.0, if marked { HEADER_MARK } else { HEADER_BG });
            row_painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, GRID),
                egui::StrokeKind::Inside,
            );
            row_painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{}", row + 1),
                egui::FontId::proportional(13.0),
                if marked { TEAL } else { MUTED },
            );
        }

        painter.rect_filled(corner, 0.0, HEADER_BG);
        painter.rect_stroke(
            corner,
            0.0,
            egui::Stroke::new(1.0, GRID),
            egui::StrokeKind::Inside,
        );
        painter.line_segment(
            [
                corner.left_top() + egui::vec2(8.0, HEADER_H - 8.0),
                corner.right_bottom() + egui::vec2(-8.0, -8.0),
            ],
            egui::Stroke::new(1.0, GRID),
        );
    }
}

fn install_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = PAPER;
    visuals.window_fill = PAPER;
    visuals.extreme_bg_color = BAR_BG;
    visuals.override_text_color = Some(INK);
    visuals.selection.bg_fill = TEAL;
    visuals.selection.stroke.color = TEAL;
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 4.0);
    });
}

fn cell_font() -> egui::FontId {
    egui::FontId::proportional(CELL_FONT_SIZE)
}

fn cell_rect(metrics: &GridMetrics, addr: CellAddr, origin: egui::Pos2) -> egui::Rect {
    let (x0, y0, x1, y1) = metrics.cell_rect(addr, origin.x, origin.y);
    egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
}

fn paint_cell_text(
    painter: &egui::Painter,
    rect: egui::Rect,
    text: &str,
    color: egui::Color32,
    line_height: f32,
) {
    let painter = painter.with_clip_rect(rect);
    let font = cell_font();
    if text.contains('\n') {
        for (index, line) in text.split('\n').enumerate() {
            painter.text(
                rect.min + egui::vec2(8.0, 4.0 + index as f32 * line_height),
                egui::Align2::LEFT_TOP,
                line,
                font.clone(),
                color,
            );
        }
    } else {
        painter.text(
            egui::pos2(rect.min.x + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            font,
            color,
        );
    }
}

fn measure_block(
    fonts: &mut egui::epaint::FontsView<'_>,
    font: &egui::FontId,
    text: &str,
    line_height: f32,
) -> ContentSize {
    let mut width = 0.0f32;
    let mut lines = 0usize;
    for line in text.split('\n') {
        lines += 1;
        let galley = fonts.layout_no_wrap(line.to_owned(), font.clone(), egui::Color32::WHITE);
        width = width.max(galley.rect.width());
    }
    ContentSize {
        width,
        height: lines.max(1) as f32 * line_height,
    }
}

fn size_status(metrics: &GridMetrics, addr: CellAddr) -> String {
    let width = metrics.col_widths[addr.col];
    let height = metrics.row_heights[addr.row];
    let width_note = if width >= crate::layout::MAX_CELL_WIDTH - 0.5 {
        "width at the cap"
    } else if width > DEFAULT_CELL_WIDTH + 0.5 {
        "width fits content"
    } else {
        "default width"
    };
    let height_note = if height >= crate::layout::MAX_CELL_HEIGHT - 0.5 {
        "height at the cap"
    } else if height > DEFAULT_CELL_HEIGHT + 0.5 {
        "height fits content"
    } else {
        "default height"
    };
    format!(
        "Default cell {DEFAULT_CELL_WIDTH:.0}×{DEFAULT_CELL_HEIGHT:.0}    {} is {width:.0}×{height:.0}    {width_note}, {height_note}",
        addr.label()
    )
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn offset_addr(addr: CellAddr, delta_col: isize, delta_row: isize) -> CellAddr {
    let col = (addr.col as isize + delta_col).clamp(0, COL_COUNT as isize - 1) as usize;
    let row = (addr.row as isize + delta_row).clamp(0, ROW_COUNT as isize - 1) as usize;
    CellAddr::new(col, row)
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([760.0, 480.0])
            .with_title("Note Sheet"),
        ..Default::default()
    };
    eframe::run_native(
        "Note Sheet",
        options,
        Box::new(|cc| Ok(Box::new(NoteApp::new(cc)))),
    )
}
