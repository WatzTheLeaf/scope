// =============================================================================
//  CODE BY CLAUDE
//  Vibe-coded UI, isolated from the rest of the app and replaceable.
// =============================================================================

use eframe::egui::{self, Pos2, Rect, Vec2, vec2};

const MIN_ZOOM: f32 = 0.0005;
const MAX_ZOOM: f32 = 8.0;
const VIEW_MARGIN: f32 = 24.0;
const MIN_INITIAL_FIT: f32 = 0.6;
const SCROLL_ZOOM_SPEED: f32 = 0.0015;

pub(super) struct View {
    pub zoom: f32,
    pub offset: Vec2,
    pub pending: Option<Reframe>,
}

#[derive(Clone, Copy)]
pub(super) enum Reframe {
    Initial,
    Fit,
    Actual,
}

impl Default for View {
    fn default() -> Self {
        Self { zoom: 1.0, offset: Vec2::ZERO, pending: None }
    }
}

impl View {
    pub fn to_screen(&self, canvas: Rect, p: Pos2) -> Pos2 {
        canvas.min + self.offset + p.to_vec2() * self.zoom
    }

    pub fn to_world(&self, canvas: Rect, p: Pos2) -> Pos2 {
        ((p - canvas.min - self.offset) / self.zoom).to_pos2()
    }

    pub fn rect_to_screen(&self, canvas: Rect, world: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(canvas, world.min), self.to_screen(canvas, world.max))
    }

    pub fn visible_world(&self, canvas: Rect) -> Rect {
        Rect::from_min_max(self.to_world(canvas, canvas.min), self.to_world(canvas, canvas.max))
    }

    pub fn handle_input(&mut self, ui: &egui::Ui, response: &egui::Response, bounds: Rect, start: Pos2) {
        let canvas = response.rect;
        if let Some(how) = self.pending.take() {
            self.reframe(canvas, bounds, start, how);
        }
        if response.dragged() {
            self.offset += response.drag_delta();
        }
        if response.double_clicked() {
            self.reframe(canvas, bounds, start, Reframe::Fit);
        }
        if let Some(pointer) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
            let factor = if pinch != 1.0 { pinch } else { (scroll.y * SCROLL_ZOOM_SPEED).exp() };
            if factor != 1.0 {
                self.zoom_around(canvas, pointer, factor);
            }
        }
    }

    fn zoom_around(&mut self, canvas: Rect, anchor: Pos2, factor: f32) {
        let world = self.to_world(canvas, anchor);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.offset = anchor - canvas.min - world.to_vec2() * self.zoom;
    }

    fn fit_zoom(canvas: Rect, bounds: Rect) -> f32 {
        let avail = (canvas.size() - Vec2::splat(2.0 * VIEW_MARGIN)).max(Vec2::splat(1.0));
        (avail.x / bounds.width()).min(avail.y / bounds.height()).clamp(MIN_ZOOM, MAX_ZOOM)
    }

    fn reframe(&mut self, canvas: Rect, bounds: Rect, start: Pos2, how: Reframe) {
        let fit = Self::fit_zoom(canvas, bounds);
        let center = |zoom: f32| canvas.size() / 2.0 - bounds.center().to_vec2() * zoom;
        let top = |zoom: f32| {
            vec2(canvas.width() / 2.0 - start.x * zoom, VIEW_MARGIN - start.y * zoom)
        };
        (self.zoom, self.offset) = match how {
            Reframe::Fit => (fit, center(fit)),
            Reframe::Actual => (1.0, top(1.0)),
            Reframe::Initial if fit >= 1.0 => (1.0, center(1.0)),
            Reframe::Initial if fit >= MIN_INITIAL_FIT => (fit, center(fit)),
            Reframe::Initial => (1.0, top(1.0)),
        };
    }
}
