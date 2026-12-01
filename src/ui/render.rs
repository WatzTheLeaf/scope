// =============================================================================
//  CODE BY CLAUDE
//  Vibe-coded UI, isolated from the rest of the app and replaceable.
// =============================================================================

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use super::document::{CONTENT_FONT, Document, TITLE_FONT, TITLE_GAP};
use super::view::View;
use crate::model::BlockType;

const LABEL_FONT: f32 = 12.0;
const MIN_TEXT_PX: f32 = 5.0;
const MIN_SHAPE_PX: f32 = 6.0;
const CULL_MARGIN_PX: f32 = 16.0;
const LABEL_PADDING: f32 = 2.0;
const LABEL_CORNER_RADIUS: u8 = 3;
const NODE_CORNER_RADIUS: f32 = 6.0;
const ARROWHEAD_HALF_WIDTH: f32 = 0.45;
const HOVERED_NODE_STROKE_FACTOR: f32 = 1.6;
const SEPARATOR_OPACITY: f32 = 0.5;

const EDGE_WIDTH: ZoomScaled = ZoomScaled { base: 1.4, min: 1.0, max: 3.0 };
const HOVERED_EDGE_WIDTH: ZoomScaled = ZoomScaled { base: 2.2, min: 1.6, max: 4.5 };
const ARROWHEAD_SIZE: ZoomScaled = ZoomScaled { base: 9.0, min: 4.0, max: 18.0 };
const NODE_STROKE_WIDTH: ZoomScaled = ZoomScaled { base: 1.5, min: 0.8, max: 3.0 };
const SEPARATOR_WIDTH: ZoomScaled = ZoomScaled { base: 1.0, min: 0.5, max: 1.5 };

#[derive(Clone, Copy)]
struct ZoomScaled {
    base: f32,
    min: f32,
    max: f32,
}

impl ZoomScaled {
    fn at(self, zoom: f32) -> f32 {
        (self.base * zoom).clamp(self.min, self.max)
    }
}

#[derive(Clone, Copy)]
pub(super) struct ShapeColors {
    fill: Color32,
    stroke: Color32,
}

pub(super) struct Palette {
    pub background: Color32,
    pub text: Color32,
    pub muted: Color32,
    edge: Color32,
    highlight: Color32,
    rectangle: ShapeColors,
    ellipse: ShapeColors,
    diamond: ShapeColors,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn shape(fill: u32, stroke: u32) -> ShapeColors {
    ShapeColors { fill: hex(fill), stroke: hex(stroke) }
}

const DARK: Palette = Palette {
    background: hex(0x1B1D22),
    text: hex(0xE8EAED),
    muted: hex(0x8B919C),
    edge: hex(0xA3A9B5),
    highlight: hex(0x4DABF7),
    rectangle: shape(0x1E2D4A, 0x6C9CF0),
    ellipse: shape(0x1C3A2A, 0x57C285),
    diamond: shape(0x3D3118, 0xE3A936),
};

const LIGHT: Palette = Palette {
    background: hex(0xF7F8FA),
    text: hex(0x1F2328),
    muted: hex(0x6B7280),
    edge: hex(0x4A5160),
    highlight: hex(0x1C7ED6),
    rectangle: shape(0xE7F0FF, 0x3B6FD8),
    ellipse: shape(0xE6F6EC, 0x2F9E5B),
    diamond: shape(0xFFF4DB, 0xC07F00),
};

impl Palette {
    pub fn for_theme(dark: bool) -> &'static Palette {
        if dark { &DARK } else { &LIGHT }
    }

    fn shape(&self, kind: BlockType) -> ShapeColors {
        match kind {
            BlockType::Rectangle => self.rectangle,
            BlockType::Ellipse => self.ellipse,
            BlockType::Diamond => self.diamond,
        }
    }
}

pub(super) struct Renderer<'a> {
    pub painter: &'a egui::Painter,
    pub view: &'a View,
    pub canvas: Rect,
    pub palette: &'a Palette,
    pub doc: &'a Document,
}

impl Renderer<'_> {
    pub fn draw(&self, hovered: Option<usize>) {
        let z = self.view.zoom;
        let visible = self.view.visible_world(self.canvas);
        let layout = &self.doc.layout;
        let arrows = &self.doc.diagram.arrows;
        let margin = CULL_MARGIN_PX / z;
        let visible_edges = || {
            layout
                .edges
                .iter()
                .enumerate()
                .filter(move |(_, r)| r.bbox.expand(margin).intersects(visible))
        };
        let touches_hovered =
            |e: usize| hovered.is_some_and(|h| arrows[e].source == h || arrows[e].target == h);

        let edge_stroke = Stroke::new(EDGE_WIDTH.at(z), self.palette.edge);
        let hover_stroke = Stroke::new(HOVERED_EDGE_WIDTH.at(z), self.palette.highlight);
        for highlighted in [false, true] {
            let stroke = if highlighted { hover_stroke } else { edge_stroke };
            for (_, route) in visible_edges().filter(|&(e, _)| touches_hovered(e) == highlighted) {
                self.draw_edge(&route.points, stroke);
            }
        }

        for (v, rect) in layout.nodes.iter().enumerate() {
            if rect.intersects(visible) {
                self.draw_node(v, *rect, hovered == Some(v));
            }
        }

        let label_size = LABEL_FONT * z;
        if label_size < MIN_TEXT_PX {
            return;
        }
        let font = FontId::proportional(label_size);
        for (e, route) in visible_edges() {
            let Some(label) = &arrows[e].label else { continue };
            let color = if touches_hovered(e) { self.palette.highlight } else { self.palette.text };
            let galley = self.painter.layout_no_wrap(label.clone(), font.clone(), color);
            let anchor = self.view.to_screen(self.canvas, route.label_anchor);
            let rect = route.label_align.anchor_size(anchor, galley.size());
            self.painter.rect_filled(
                rect.expand(LABEL_PADDING),
                CornerRadius::same(LABEL_CORNER_RADIUS),
                self.palette.background,
            );
            self.painter.galley(rect.min, galley, color);
        }
    }

    fn draw_edge(&self, world: &[Pos2], stroke: Stroke) {
        let mut pts: Vec<Pos2> = world.iter().map(|&p| self.view.to_screen(self.canvas, p)).collect();
        let n = pts.len();
        let tip = pts[n - 1];
        let along = tip - pts[n - 2];
        let len = along.length();
        if len <= f32::EPSILON {
            self.painter.line(pts, stroke);
            return;
        }
        let dir = along / len;
        let size = ARROWHEAD_SIZE.at(self.view.zoom).min(len);
        let base = tip - dir * size;
        pts[n - 1] = base;
        self.painter.line(pts, stroke);

        let normal = vec2(-dir.y, dir.x) * size * ARROWHEAD_HALF_WIDTH;
        let head = vec![tip, base + normal, base - normal];
        self.painter.add(Shape::convex_polygon(head, stroke.color, Stroke::NONE));
    }

    fn draw_node(&self, v: usize, world: Rect, hovered: bool) {
        let z = self.view.zoom;
        let kind = self.doc.diagram.blocks[v].block_type;
        let colors = self.palette.shape(kind);
        let r = self.view.rect_to_screen(self.canvas, world);
        let stroke_color = if hovered { self.palette.highlight } else { colors.stroke };
        let mut stroke_width = NODE_STROKE_WIDTH.at(z);
        if hovered {
            stroke_width *= HOVERED_NODE_STROKE_FACTOR;
        }
        let stroke = Stroke::new(stroke_width, stroke_color);

        if r.height() < MIN_SHAPE_PX {
            self.painter.rect_filled(r, CornerRadius::ZERO, stroke_color);
            return;
        }

        match kind {
            BlockType::Rectangle => {
                let radius = (NODE_CORNER_RADIUS * z).round().clamp(0.0, 255.0) as u8;
                self.painter.rect(r, CornerRadius::same(radius), colors.fill, stroke, StrokeKind::Inside);
            }
            BlockType::Ellipse => {
                let radius = r.size() / 2.0;
                self.painter.add(Shape::ellipse_filled(r.center(), radius, colors.fill));
                self.painter.add(Shape::ellipse_stroke(r.center(), radius, stroke));
            }
            BlockType::Diamond => {
                let points = vec![r.center_top(), r.right_center(), r.center_bottom(), r.left_center()];
                self.painter.add(Shape::convex_polygon(points, colors.fill, stroke));
            }
        }

        if CONTENT_FONT * z >= MIN_TEXT_PX {
            self.draw_node_text(v, kind, r, colors);
        }
    }

    fn draw_node_text(&self, v: usize, kind: BlockType, r: Rect, colors: ShapeColors) {
        let z = self.view.zoom;
        let c = r.center();
        let text = &self.doc.texts[v];
        let mut y = c.y - text.size.y * z / 2.0;
        if !text.title.is_empty() {
            let font = FontId::proportional(TITLE_FONT * z);
            for line in &text.title {
                self.painter.text(pos2(c.x, y), Align2::CENTER_TOP, line, font.clone(), colors.stroke);
                y += self.doc.title_row_h * z;
            }
            if !text.content.is_empty() {
                let half = match kind {
                    BlockType::Rectangle => r.width() / 2.0,
                    _ => text.size.x * z / 2.0,
                };
                let line_y = y + TITLE_GAP * z / 2.0;
                let sep = Stroke::new(SEPARATOR_WIDTH.at(z), colors.stroke.gamma_multiply(SEPARATOR_OPACITY));
                self.painter.hline((c.x - half)..=(c.x + half), line_y, sep);
                y += TITLE_GAP * z;
            }
        }
        let font = FontId::proportional(CONTENT_FONT * z);
        for line in &text.content {
            self.painter.text(pos2(c.x, y), Align2::CENTER_TOP, line, font.clone(), self.palette.text);
            y += self.doc.content_row_h * z;
        }
    }
}
