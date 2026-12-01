// =============================================================================
//  CODE BY CLAUDE
//  Vibe-coded UI, isolated from the rest of the app and replaceable.
// =============================================================================

use eframe::egui::{self, Color32, FontId, Pos2, Vec2, epaint::FontsView, vec2};

use super::layout::{self, Layout};
use crate::model::{BlockType, Diagram};

pub(super) const CONTENT_FONT: f32 = 14.0;
pub(super) const TITLE_FONT: f32 = 13.0;
pub(super) const TITLE_GAP: f32 = 9.0;
const PADDING: Vec2 = vec2(14.0, 10.0);
const INSCRIBED_PADDING: Vec2 = vec2(16.0, 8.0);
const MIN_RECTANGLE_SIZE: Vec2 = vec2(120.0, 44.0);
const MIN_ELLIPSE_SIZE: Vec2 = vec2(120.0, 48.0);
const MIN_DIAMOND_SIZE: Vec2 = vec2(140.0, 72.0);

pub(super) struct Document {
    pub name: String,
    pub diagram: Diagram,
    pub texts: Vec<NodeText>,
    pub layout: Layout,
    pub start: Pos2,
    pub title_row_h: f32,
    pub content_row_h: f32,
}

pub(super) struct NodeText {
    pub title: Vec<String>,
    pub content: Vec<String>,
    pub size: Vec2,
}

impl Document {
    pub fn new(ctx: &egui::Context, name: String, diagram: Diagram) -> Self {
        let title_font = FontId::proportional(TITLE_FONT);
        let content_font = FontId::proportional(CONTENT_FONT);

        let (texts, title_row_h, content_row_h) = ctx.fonts_mut(|fonts| {
            let title_row_h = fonts.row_height(&title_font);
            let content_row_h = fonts.row_height(&content_font);
            let texts: Vec<NodeText> = diagram
                .blocks
                .iter()
                .map(|block| {
                    let width = wrap_width(block.block_type);
                    let (title, title_w) = block
                        .title
                        .as_ref()
                        .map_or((Vec::new(), 0.0), |t| wrap(fonts, &t.text, &title_font, width));
                    let (content, content_w) = wrap(fonts, &block.content.text, &content_font, width);
                    let mut h =
                        title.len() as f32 * title_row_h + content.len() as f32 * content_row_h;
                    if !title.is_empty() && !content.is_empty() {
                        h += TITLE_GAP;
                    }
                    NodeText { title, content, size: vec2(title_w.max(content_w), h) }
                })
                .collect();
            (texts, title_row_h, content_row_h)
        });

        let sizes: Vec<Vec2> = diagram
            .blocks
            .iter()
            .zip(&texts)
            .map(|(b, t)| shape_size(b.block_type, t.size))
            .collect();
        let layout = layout::compute(&diagram, &sizes);
        let start = layout
            .nodes
            .iter()
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .map_or(Pos2::ZERO, |r| r.center_top());

        Self { name, diagram, texts, layout, start, title_row_h, content_row_h }
    }

    pub fn node_at(&self, world: Pos2) -> Option<usize> {
        self.layout.nodes.iter().rposition(|r| r.contains(world))
    }
}

fn wrap(fonts: &mut FontsView<'_>, text: &str, font: &FontId, width: f32) -> (Vec<String>, f32) {
    if text.is_empty() {
        return (Vec::new(), 0.0);
    }
    let galley = fonts.layout(text.to_owned(), font.clone(), Color32::WHITE, width);
    let lines = galley.rows.iter().map(|r| r.text().trim_end().to_owned()).collect();
    (lines, galley.size().x)
}

fn wrap_width(kind: BlockType) -> f32 {
    match kind {
        BlockType::Rectangle => 220.0,
        BlockType::Ellipse => 170.0,
        BlockType::Diamond => 150.0,
    }
}

fn shape_size(kind: BlockType, text: Vec2) -> Vec2 {
    match kind {
        BlockType::Rectangle => (text + 2.0 * PADDING).max(MIN_RECTANGLE_SIZE),
        BlockType::Ellipse => {
            (text * std::f32::consts::SQRT_2 + INSCRIBED_PADDING).max(MIN_ELLIPSE_SIZE)
        }
        BlockType::Diamond => (text * 2.0 + INSCRIBED_PADDING).max(MIN_DIAMOND_SIZE),
    }
}
