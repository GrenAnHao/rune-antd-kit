//! Recursive block measurement, 3-style Blockly rendering (`Zelos`, `Geras`, `Thrasos`),
//! opaque-stroke GPU `rune::Shape` emission, hit testing, and magnetic snap lookup.

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{FRAC_PI_2, PI};

use antd_tokens::alpha_over;
use antd_tokens::types::{contrast_ratio, hex, mix};
use rune::{Color, LineCap, Shape};

use super::model::{
    BlockField, BlockInstance, BlockRowSpec, BlockShapeKind, BlockWorkspace, BlocklyRendererStyle,
    MutatorState, RowSegment, ValueCheck,
};

// Core world-space layout metrics (pixels at zoom = 1.0).
const FONT_SIZE: f32 = 12.5;
const INLINE_ROW_MIN_H: f32 = 34.0;
const VALUE_ROW_MIN_H: f32 = 28.0;
const COLLAPSED_H: f32 = 30.0;
const EMPTY_SLOT_W: f32 = 40.0;
const EMPTY_BOOL_SLOT_W: f32 = 46.0;
const EMPTY_SLOT_H: f32 = 24.0;
const MOUTH_MIN_H: f32 = 30.0;
const MOUTH_LABEL_ROW_H: f32 = 24.0;
const MOUTH_BOTTOM_BAR_H: f32 = 18.0;
const MOUTH_INDENT_X: f32 = 22.0;
const MOUTH_EMPTY_TAIL_PAD: f32 = 6.0;
const MOUTH_MIN_ARM_W: f32 = 96.0;
const PAD_LEFT_STMT: f32 = 12.0;
const PAD_RIGHT_STMT: f32 = 12.0;
const PAD_LEFT_VALUE: f32 = 10.0;
const PAD_RIGHT_VALUE: f32 = 10.0;
const PAD_LEFT_GERAS_LUG: f32 = 14.0;
const PAD_LEFT_BOOL_ZELOS: f32 = 16.0;
const PAD_RIGHT_BOOL_ZELOS: f32 = 16.0;
const PAD_TOP_HAT: f32 = 14.0;
const PAD_BOTTOM_STMT: f32 = 4.0;
const ITEM_GAP: f32 = 6.0;
const ROW_V_PAD: f32 = 5.0;
const FIELD_H: f32 = 24.0;
const MUTATOR_BTN_H: f32 = 20.0;
const MUTATOR_BTN_W_SYMBOL: f32 = 20.0;
const MUTATOR_BTN_W_ELSE: f32 = 38.0;
const NOTCH_X: f32 = 16.0;
const NOTCH_W: f32 = 28.0;
const NOTCH_DEPTH: f32 = 6.0;
const GERAS_LUG_W: f32 = 7.0;
const MIN_ZOOM: f32 = 0.4;
const MAX_ZOOM: f32 = 2.0;
/// Minimum zoom factor applied by automatic `compute_fit_viewport` framing.
pub const FIT_MIN_ZOOM: f32 = 0.65;
/// Maximum zoom factor applied by automatic `compute_fit_viewport` framing.
pub const FIT_MAX_ZOOM: f32 = 1.05;
const MAX_LAYOUT_DEPTH: usize = 64;

/// Pan & zoom camera transform for the Blockly workspace canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockViewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}

impl Default for BlockViewport {
    fn default() -> Self {
        Self {
            pan_x: 32.0,
            pan_y: 28.0,
            zoom: 1.0,
        }
    }
}

impl BlockViewport {
    pub fn world_to_screen(self, pt: [f32; 2]) -> [f32; 2] {
        let z = safe_zoom(self.zoom);
        let px = safe_f32(self.pan_x, 0.0);
        let py = safe_f32(self.pan_y, 0.0);
        [
            safe_f32(pt[0], 0.0) * z + px,
            safe_f32(pt[1], 0.0) * z + py,
        ]
    }

    pub fn screen_to_world(self, pt: [f32; 2]) -> [f32; 2] {
        let z = safe_zoom(self.zoom).max(0.05);
        let px = safe_f32(self.pan_x, 0.0);
        let py = safe_f32(self.pan_y, 0.0);
        [
            (safe_f32(pt[0], 0.0) - px) / z,
            (safe_f32(pt[1], 0.0) - py) / z,
        ]
    }

    pub fn zoom_at_screen_point(self, pt: [f32; 2], next_zoom: f32) -> Self {
        let z = safe_f32(next_zoom, 1.0).clamp(MIN_ZOOM, MAX_ZOOM);
        let world = self.screen_to_world(pt);
        Self {
            pan_x: safe_f32(pt[0], 0.0) - world[0] * z,
            pan_y: safe_f32(pt[1], 0.0) - world[1] * z,
            zoom: z,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldBox {
    pub field_index: usize,
    pub name: Option<String>,
    pub rect: [f32; 4],
    pub text: String,
    pub is_editable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MutatorButtonBox {
    pub action: &'static str,
    pub label: &'static str,
    pub rect: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredValueSlot {
    pub input_name: String,
    pub check: ValueCheck,
    pub rect: [f32; 4],
    pub child_id: Option<String>,
    pub is_shadow: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MeasuredRow {
    Inline {
        y: f32,
        height: f32,
        fields: Vec<FieldBox>,
        slots: Vec<MeasuredValueSlot>,
    },
    StatementMouth {
        name: String,
        label: String,
        label_rect: [f32; 4],
        mouth_y: f32,
        mouth_h: f32,
        indent_x: f32,
        first_child: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockMetrics {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub shape: BlockShapeKind,
    pub depth: usize,
    pub is_shadow: bool,
    pub collapsed: bool,
    pub disabled: bool,
    pub rows: Vec<MeasuredRow>,
    pub mutator_buttons: Vec<MutatorButtonBox>,
    pub has_previous: bool,
    pub has_next: bool,
    pub has_output: bool,
    pub output_check: Option<ValueCheck>,
    pub body_fill: Color,
    pub border_color: Color,
    pub bottom_shade: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SnapTargetKind {
    Previous,
    Next,
    Output(ValueCheck),
    ValueInput { name: String, check: ValueCheck },
    StatementMouth { name: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConnectionAnchor {
    pub block_id: String,
    pub kind: SnapTargetKind,
    pub world_pos: [f32; 2],
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorkspaceLayout {
    pub blocks: BTreeMap<String, BlockMetrics>,
    pub paint_order: Vec<String>,
    pub anchors: Vec<ConnectionAnchor>,
    pub world_bounds: Option<[f32; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapCandidate {
    pub moving_block_id: String,
    pub target_block_id: String,
    pub target_kind: SnapTargetKind,
    pub distance: f32,
    pub ghost_pos: [f32; 2],
    pub ghost_size: [f32; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HitTarget {
    MutatorButton {
        block_id: String,
        action: String,
    },
    Field {
        block_id: String,
        field_index: usize,
        name: String,
    },
    BlockBody {
        block_id: String,
    },
}

#[derive(Clone, Debug, Default)]
pub struct PaintOverlayState {
    pub selected_id: Option<String>,
    pub hovered_id: Option<String>,
    pub dragging_ids: Vec<String>,
    pub snap_candidate: Option<SnapCandidate>,
    pub active_exec_id: Option<String>,
}

#[inline]
fn safe_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[inline]
fn safe_zoom(z: f32) -> f32 {
    safe_f32(z, 1.0).clamp(MIN_ZOOM, MAX_ZOOM)
}

#[inline]
fn canvas_bg_color(dark: bool) -> Color {
    if dark { hex(0x13171F) } else { hex(0xF6F8FB) }
}

/// Blends `fg` over opaque `bg` and forces `a = 1.0` so Rune stays on the `KIND_SEGMENT` fast path.
pub fn opaque_over(fg: Color, bg: Color) -> Color {
    let base = Color { a: 1.0, ..bg };
    Color {
        a: 1.0,
        ..alpha_over(fg, base)
    }
}

/// Returns a WCAG AA (`>= 4.5:1`) ink color for labels drawn directly on `block_fill`.
pub fn block_label_ink(block_fill: Color) -> Color {
    let white = hex(0xFFFFFF);
    let dark = hex(0x141414);
    let black = hex(0x000000);
    let rw = contrast_ratio(white, block_fill);
    let rd = contrast_ratio(dark, block_fill);
    if rw >= 4.5 && rw >= rd {
        white
    } else if rd >= 4.5 {
        dark
    } else if rw >= contrast_ratio(black, block_fill) {
        white
    } else {
        black
    }
}

/// Derives `(fill, opaque_border, bottom_shade)` colors for a block given shadow/dark state.
pub fn block_surface_colors(base: Color, is_shadow: bool, dark: bool) -> (Color, Color, Color) {
    let canvas_bg = canvas_bg_color(dark);
    let fill = if is_shadow {
        if dark {
            opaque_over(mix(hex(0x202938), base, 0.44), canvas_bg)
        } else {
            opaque_over(mix(hex(0xFFFFFF), base, 0.50), canvas_bg)
        }
    } else if dark {
        opaque_over(mix(hex(0x0F172A), base, 0.08), canvas_bg)
    } else {
        opaque_over(base, canvas_bg)
    };
    let border_alpha = if is_shadow {
        if dark { 0.30 } else { 0.16 }
    } else if dark {
        0.34
    } else {
        0.24
    };
    let shade_alpha = if is_shadow { 0.16 } else { 0.30 };
    let border = opaque_over(Color::BLACK.alpha(border_alpha), fill);
    let bottom_shade = opaque_over(Color::BLACK.alpha(shade_alpha), fill);
    (fill, border, bottom_shade)
}

/// Estimates rendered pixel width of `text` generously so labels and capsules never clip.
pub(crate) fn estimate_text_width(text: &str, font_size: f32) -> f32 {
    let mut width = 0.0_f32;
    for ch in text.chars() {
        let advance = if is_wide_char(ch) {
            font_size * 1.10
        } else if matches!(ch, 'W' | 'M' | 'm' | 'w' | '@' | '%' | '#') {
            font_size * 0.82
        } else if matches!(
            ch,
            'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '1' | '.' | ',' | ':' | ';' | '|' | '!' | ' ' | '\'' | '`'
        ) {
            font_size * 0.38
        } else if ch.is_ascii_uppercase() {
            font_size * 0.68
        } else if ch.is_ascii_lowercase() {
            font_size * 0.56
        } else {
            font_size * 0.60
        };
        width += advance;
    }
    width + 2.0
}

/// Scales inline and mouth block label font size proportionally with `zoom` (soft floor `>= 6.0` px).
pub fn scaled_label_font_size(zoom: f32) -> f32 {
    (11.5 * safe_zoom(zoom)).clamp(6.0, 23.0)
}

/// Scales inline and mouth block label line height proportionally with `zoom`.
pub fn scaled_label_line_height(zoom: f32) -> f32 {
    (14.5 * safe_zoom(zoom)).clamp(8.0, 29.0)
}

/// Computes the screen-space pinned label container width so Rune never prematurely ellipsizes
/// labels that fit inside the block geometry across `0.4..=2.0` zoom.
pub fn scaled_label_box_width(text: &str, world_rect_w: f32, zoom: f32) -> f32 {
    let z = safe_zoom(zoom);
    let font_sz = scaled_label_font_size(z);
    let scaled_world = safe_f32(world_rect_w, 0.0).max(0.0) * z;
    let needed = estimate_text_width(text, font_sz) + (6.0 * z).max(4.0);
    scaled_world.max(needed)
}

/// Scales field capsule text font size proportionally with `zoom` (soft floor `>= 6.0` px).
pub fn scaled_field_font_size(zoom: f32) -> f32 {
    (11.0 * safe_zoom(zoom)).clamp(6.0, 22.0)
}

/// Scales field capsule text line height proportionally with `zoom`.
pub fn scaled_field_line_height(zoom: f32) -> f32 {
    (13.5 * safe_zoom(zoom)).clamp(7.5, 27.0)
}

/// Scales dropdown/variable chevron glyph font size proportionally with `zoom`.
pub fn scaled_field_chevron_font_size(zoom: f32) -> f32 {
    (scaled_field_font_size(zoom) * 0.80).clamp(5.5, 18.0)
}

/// Scales field capsule horizontal padding proportionally with `zoom`.
pub fn scaled_field_padding_x(zoom: f32) -> f32 {
    (4.5 * safe_zoom(zoom)).clamp(1.5, 9.0)
}

/// Scales field capsule internal gap proportionally with `zoom`.
pub fn scaled_field_gap(zoom: f32) -> f32 {
    (2.0 * safe_zoom(zoom)).clamp(0.5, 4.5)
}

/// Scales mutator button glyph font size proportionally with `zoom` (soft floor `>= 6.0` px).
pub fn scaled_mutator_font_size(zoom: f32) -> f32 {
    (10.0 * safe_zoom(zoom)).clamp(6.0, 20.0)
}

/// Scales mutator button glyph line height proportionally with `zoom`.
pub fn scaled_mutator_line_height(zoom: f32) -> f32 {
    (12.0 * safe_zoom(zoom)).clamp(7.5, 24.0)
}

#[inline]
fn is_wide_char(ch: char) -> bool {
    let u = ch as u32;
    (0x2E80..=0xA4CF).contains(&u)
        || (0xAC00..=0xD7AF).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0xFE10..=0xFE6F).contains(&u)
        || (0xFF00..=0xFFEF).contains(&u)
        || u >= 0x1F000
}

fn horizontal_padding(shape: BlockShapeKind, style: BlocklyRendererStyle) -> (f32, f32) {
    match (shape, style) {
        (BlockShapeKind::Boolean, BlocklyRendererStyle::Zelos) => {
            (PAD_LEFT_BOOL_ZELOS, PAD_RIGHT_BOOL_ZELOS)
        }
        (BlockShapeKind::Boolean, BlocklyRendererStyle::Geras) => {
            (PAD_LEFT_GERAS_LUG, PAD_RIGHT_BOOL_ZELOS)
        }
        (BlockShapeKind::Boolean, BlocklyRendererStyle::Thrasos) => (14.0, 14.0),
        (BlockShapeKind::Value, BlocklyRendererStyle::Geras) => {
            (PAD_LEFT_GERAS_LUG, PAD_RIGHT_VALUE)
        }
        (BlockShapeKind::Value, _) => (PAD_LEFT_VALUE, PAD_RIGHT_VALUE),
        _ => (PAD_LEFT_STMT, PAD_RIGHT_STMT),
    }
}

fn connector_flags(
    ws: &BlockWorkspace,
    block: &BlockInstance,
) -> (bool, bool, bool, Option<ValueCheck>) {
    if let Some(def) = ws.definition(&block.id) {
        (
            def.has_previous,
            def.has_next,
            def.output_check.is_some(),
            def.output_check,
        )
    } else {
        match block.shape {
            BlockShapeKind::Hat => (false, true, false, None),
            BlockShapeKind::Statement => (true, true, false, None),
            BlockShapeKind::Terminal => (true, false, false, None),
            BlockShapeKind::Value => (false, false, true, Some(ValueCheck::Any)),
            BlockShapeKind::Boolean => (false, false, true, Some(ValueCheck::Boolean)),
        }
    }
}

fn active_child_for_value_input(
    ws: &BlockWorkspace,
    block: &BlockInstance,
    input_name: &str,
) -> Option<(String, bool)> {
    if let Some(cid) = block.value_inputs.get(input_name)
        && let Some(child) = ws.blocks.get(cid)
    {
        return Some((cid.clone(), child.is_shadow));
    }
    None
}

fn effective_rows_or_fallback(ws: &BlockWorkspace, block: &BlockInstance) -> Vec<BlockRowSpec> {
    let rows = ws.effective_rows(block);
    if !rows.is_empty() {
        return rows;
    }
    // Synthesize minimal structural rows only when no registered BlockDefinition exists
    // (e.g. Phase 0 stub workspaces or custom blocks).
    let mut out = Vec::new();
    let mut first_segments: Vec<RowSegment> = block
        .fields
        .iter()
        .enumerate()
        .map(|(idx, _)| RowSegment::Field(idx))
        .collect();

    match &block.mutator {
        MutatorState::IfMutator {
            else_if_count,
            has_else,
        } => {
            first_segments.push(RowSegment::ValueInput("IF0".to_owned()));
            out.push(BlockRowSpec::Inline {
                segments: first_segments,
            });
            out.push(BlockRowSpec::StatementMouth {
                name: "DO0".to_owned(),
                label: "do".to_owned(),
                label_zh: "执行".to_owned(),
            });
            for i in 1..=*else_if_count {
                out.push(BlockRowSpec::Inline {
                    segments: vec![RowSegment::ValueInput(format!("IF{i}"))],
                });
                out.push(BlockRowSpec::StatementMouth {
                    name: format!("DO{i}"),
                    label: "else if".to_owned(),
                    label_zh: "否则如果".to_owned(),
                });
            }
            if *has_else {
                out.push(BlockRowSpec::StatementMouth {
                    name: "ELSE".to_owned(),
                    label: "else".to_owned(),
                    label_zh: "否则".to_owned(),
                });
            }
            return out;
        }
        MutatorState::ListCreateMutator { item_count }
        | MutatorState::TextJoinMutator { item_count } => {
            for i in 0..*item_count {
                first_segments.push(RowSegment::ValueInput(format!("ADD{i}")));
            }
        }
        MutatorState::ProcedureMutator { params } => {
            if block.kind.starts_with("procedures_call") {
                for i in 0..params.len() {
                    first_segments.push(RowSegment::ValueInput(format!("ARG{i}")));
                }
            }
        }
        MutatorState::None => {
            for key in block.value_inputs.keys() {
                first_segments.push(RowSegment::ValueInput(key.clone()));
            }
        }
    }

    if !first_segments.is_empty() || block.statement_inputs.is_empty() {
        out.push(BlockRowSpec::Inline {
            segments: first_segments,
        });
    }
    for key in block.statement_inputs.keys() {
        out.push(BlockRowSpec::StatementMouth {
            name: key.clone(),
            label: "do".to_owned(),
            label_zh: "执行".to_owned(),
        });
    }
    out
}

fn effective_slot_check(
    ws: &BlockWorkspace,
    block: &BlockInstance,
    input_name: &str,
    child_id: Option<&str>,
) -> ValueCheck {
    let check = ws.effective_input_check(block, input_name);
    if check != ValueCheck::Any {
        return check;
    }
    if input_name.starts_with("IF")
        || input_name == "BOOL"
        || input_name == "COND"
        || input_name == "CONDITION"
    {
        return ValueCheck::Boolean;
    }
    if let Some(cid) = child_id
        && let Some(child) = ws.blocks.get(cid)
        && let Some(out) = connector_flags(ws, child).3
    {
        return out;
    }
    ValueCheck::Any
}

fn mutator_button_specs(block: &BlockInstance) -> Vec<(&'static str, &'static str, f32)> {
    if block.collapsed || block.is_shadow {
        return Vec::new();
    }
    match &block.mutator {
        MutatorState::IfMutator { else_if_count, .. } => {
            let mut btns = vec![("+if", "+", MUTATOR_BTN_W_SYMBOL)];
            if *else_if_count > 0 {
                btns.push(("-if", "−", MUTATOR_BTN_W_SYMBOL));
            }
            btns.push(("else", "else", MUTATOR_BTN_W_ELSE));
            btns
        }
        MutatorState::ListCreateMutator { item_count }
        | MutatorState::TextJoinMutator { item_count } => {
            let mut btns = vec![("+item", "+", MUTATOR_BTN_W_SYMBOL)];
            if *item_count > 0 {
                btns.push(("-item", "−", MUTATOR_BTN_W_SYMBOL));
            }
            btns
        }
        MutatorState::ProcedureMutator { params } => {
            let mut btns = vec![("+param", "+", MUTATOR_BTN_W_SYMBOL)];
            if !params.is_empty() {
                btns.push(("-param", "−", MUTATOR_BTN_W_SYMBOL));
            }
            btns
        }
        MutatorState::None => Vec::new(),
    }
}

fn field_dimensions(field: &BlockField, is_zh: bool) -> (String, f32, f32, bool) {
    let text = field.display_text(is_zh);
    let est = estimate_text_width(&text, FONT_SIZE);
    match field {
        BlockField::Label { .. } => (text, (est + 4.0).max(12.0), 18.0, false),
        BlockField::NumberInput { .. } => (text, (est + 14.0).clamp(30.0, 124.0), FIELD_H, true),
        BlockField::TextInput { .. } => (text, (est + 14.0).clamp(38.0, 196.0), FIELD_H, true),
        BlockField::Dropdown { .. } => (text, (est + 25.0).clamp(36.0, 188.0), FIELD_H, true),
        BlockField::Checkbox { .. } => (text, 24.0, FIELD_H, true),
        BlockField::Colour { .. } => {
            let mono_est = estimate_text_width(&text, FONT_SIZE) * 1.12;
            (text, (mono_est + 30.0).clamp(80.0, 116.0), FIELD_H, true)
        }
        BlockField::Variable { .. } => (text, (est + 25.0).clamp(36.0, 168.0), FIELD_H, true),
    }
}

fn build_collapsed_label(block: &BlockInstance, is_zh: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    for f in &block.fields {
        let t = f.display_text(is_zh);
        if !t.is_empty() {
            parts.push(t);
            if parts.len() >= 2 {
                break;
            }
        }
    }
    if parts.is_empty() {
        format!("{} ...", block.kind)
    } else {
        format!("{} ...", parts.join(" "))
    }
}

fn disabled_surface_colors(
    fill: Color,
    border: Color,
    shade: Color,
    dark: bool,
) -> (Color, Color, Color) {
    let mute = if dark { hex(0x28303D) } else { hex(0xD8DDE6) };
    let df = opaque_over(mix(mute, fill, 0.56), canvas_bg_color(dark));
    let db = opaque_over(mix(mute, border, 0.45), df);
    let ds = opaque_over(mix(mute, shade, 0.45), df);
    (df, db, ds)
}

fn measure_block_inner(
    ws: &BlockWorkspace,
    id: &str,
    style: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
    depth: usize,
    visited: &mut BTreeSet<String>,
) -> Option<BlockMetrics> {
    if depth > MAX_LAYOUT_DEPTH || !visited.insert(id.to_owned()) {
        return None;
    }
    let block = ws.blocks.get(id)?;
    let (base_fill, base_border, base_shade) =
        block_surface_colors(block.category.color(), block.is_shadow, dark);
    let (body_fill, border_color, bottom_shade) = if block.disabled {
        disabled_surface_colors(base_fill, base_border, base_shade, dark)
    } else {
        (base_fill, base_border, base_shade)
    };
    let (has_previous, has_next, has_output, output_check) = connector_flags(ws, block);
    let (pad_left, pad_right) = horizontal_padding(block.shape, style);

    let result = if block.collapsed {
        let summary = build_collapsed_label(block, is_zh);
        let tw = estimate_text_width(&summary, FONT_SIZE).clamp(44.0, 220.0);
        let top_pad = if block.shape == BlockShapeKind::Hat {
            PAD_TOP_HAT
        } else {
            0.0
        };
        let row_h = COLLAPSED_H;
        let width = (pad_left + tw + pad_right).max(72.0);
        let height = top_pad + row_h;
        BlockMetrics {
            id: block.id.clone(),
            x: block.x,
            y: block.y,
            width,
            height,
            shape: block.shape,
            depth,
            is_shadow: block.is_shadow,
            collapsed: true,
            disabled: block.disabled,
            rows: vec![MeasuredRow::Inline {
                y: top_pad,
                height: row_h,
                fields: vec![FieldBox {
                    field_index: 0,
                    name: None,
                    rect: [pad_left, top_pad + (row_h - 18.0) * 0.5, tw, 18.0],
                    text: summary,
                    is_editable: false,
                }],
                slots: Vec::new(),
            }],
            mutator_buttons: Vec::new(),
            has_previous,
            has_next,
            has_output,
            output_check,
            body_fill,
            border_color,
            bottom_shade,
        }
    } else {
        let row_specs = effective_rows_or_fallback(ws, block);
        let has_mouth = row_specs
            .iter()
            .any(|r| matches!(r, BlockRowSpec::StatementMouth { .. }));
        let is_value_shape = matches!(block.shape, BlockShapeKind::Value | BlockShapeKind::Boolean);
        let min_row_h = if is_value_shape {
            VALUE_ROW_MIN_H
        } else {
            INLINE_ROW_MIN_H
        };
        let mut cur_y = if block.shape == BlockShapeKind::Hat {
            PAD_TOP_HAT
        } else {
            0.0
        };
        let mut max_arm_w = if has_mouth { MOUTH_MIN_ARM_W } else { 52.0 };
        let mut measured_rows = Vec::with_capacity(row_specs.len());
        let mut mutator_buttons = Vec::new();
        let mut mutator_placed = false;

        for spec in row_specs {
            match spec {
                BlockRowSpec::Inline { segments } => {
                    let mut cur_x = pad_left;
                    let mut max_item_h = if is_value_shape {
                        FIELD_H - 2.0
                    } else {
                        FIELD_H
                    };
                    struct RawField {
                        index: usize,
                        name: Option<String>,
                        x: f32,
                        w: f32,
                        h: f32,
                        text: String,
                        editable: bool,
                    }
                    struct RawSlot {
                        input_name: String,
                        check: ValueCheck,
                        x: f32,
                        w: f32,
                        h: f32,
                        child_id: Option<String>,
                        is_shadow: bool,
                    }
                    let mut raw_fields: Vec<RawField> = Vec::new();
                    let mut raw_slots: Vec<RawSlot> = Vec::new();

                    for seg in segments {
                        match seg {
                            RowSegment::Field(idx) => {
                                let Some(field) = block.fields.get(idx) else {
                                    continue;
                                };
                                let (txt, fw, fh, editable) = field_dimensions(field, is_zh);
                                max_item_h = max_item_h.max(fh);
                                raw_fields.push(RawField {
                                    index: idx,
                                    name: field.field_name().map(str::to_owned),
                                    x: cur_x,
                                    w: fw,
                                    h: fh,
                                    text: txt,
                                    editable,
                                });
                                cur_x += fw + ITEM_GAP;
                            }
                            RowSegment::ValueInput(input_name) => {
                                let child_pair =
                                    active_child_for_value_input(ws, block, &input_name);
                                let child_id = child_pair.as_ref().map(|(c, _)| c.clone());
                                let is_shadow = child_pair.as_ref().is_some_and(|(_, s)| *s);
                                let check = effective_slot_check(
                                    ws,
                                    block,
                                    &input_name,
                                    child_id.as_deref(),
                                );
                                let (sw, sh) = if let Some(ref cid) = child_id
                                    && let Some(cm) = measure_block_inner(
                                        ws,
                                        cid,
                                        style,
                                        is_zh,
                                        dark,
                                        depth + 1,
                                        visited,
                                    ) {
                                    (cm.width, cm.height)
                                } else {
                                    let w = if check == ValueCheck::Boolean {
                                        EMPTY_BOOL_SLOT_W
                                    } else {
                                        EMPTY_SLOT_W
                                    };
                                    (w, EMPTY_SLOT_H)
                                };
                                max_item_h = max_item_h.max(sh);
                                raw_slots.push(RawSlot {
                                    input_name,
                                    check,
                                    x: cur_x,
                                    w: sw,
                                    h: sh,
                                    child_id,
                                    is_shadow,
                                });
                                cur_x += sw + ITEM_GAP;
                            }
                        }
                    }

                    let mut row_buttons = Vec::new();
                    if !mutator_placed {
                        mutator_placed = true;
                        let specs = mutator_button_specs(block);
                        for (action, label, bw) in specs {
                            max_item_h = max_item_h.max(MUTATOR_BTN_H);
                            row_buttons.push((action, label, cur_x, bw));
                            cur_x += bw + 4.0;
                        }
                    }

                    if !raw_fields.is_empty() || !raw_slots.is_empty() || !row_buttons.is_empty() {
                        // Trim trailing gap.
                        cur_x = (cur_x - ITEM_GAP.min(cur_x - pad_left)).max(pad_left + 12.0);
                    }
                    let v_pad = if is_value_shape && raw_slots.is_empty() {
                        2.0
                    } else {
                        ROW_V_PAD
                    };
                    let row_h = (max_item_h + v_pad * 2.0).max(min_row_h);
                    for (action, label, bx, bw) in row_buttons {
                        mutator_buttons.push(MutatorButtonBox {
                            action,
                            label,
                            rect: [
                                bx,
                                cur_y + (row_h - MUTATOR_BTN_H) * 0.5,
                                bw,
                                MUTATOR_BTN_H,
                            ],
                        });
                    }
                    let fields = raw_fields
                        .into_iter()
                        .map(|f| FieldBox {
                            field_index: f.index,
                            name: f.name,
                            rect: [f.x, cur_y + (row_h - f.h) * 0.5, f.w, f.h],
                            text: f.text,
                            is_editable: f.editable,
                        })
                        .collect();
                    let slots = raw_slots
                        .into_iter()
                        .map(|s| MeasuredValueSlot {
                            input_name: s.input_name,
                            check: s.check,
                            rect: [s.x, cur_y + (row_h - s.h) * 0.5, s.w, s.h],
                            child_id: s.child_id,
                            is_shadow: s.is_shadow,
                        })
                        .collect();

                    max_arm_w = max_arm_w.max(cur_x + pad_right);
                    measured_rows.push(MeasuredRow::Inline {
                        y: cur_y,
                        height: row_h,
                        fields,
                        slots,
                    });
                    cur_y += row_h;
                }
                BlockRowSpec::StatementMouth {
                    name,
                    label,
                    label_zh,
                } => {
                    let lbl = if is_zh && !label_zh.is_empty() {
                        label_zh
                    } else {
                        label
                    };
                    let lbl_h = if lbl.is_empty() {
                        0.0
                    } else {
                        MOUTH_LABEL_ROW_H
                    };
                    let lbl_w = if lbl.is_empty() {
                        0.0
                    } else {
                        (estimate_text_width(&lbl, FONT_SIZE) + 4.0).max(16.0)
                    };
                    let label_rect = [
                        pad_left,
                        cur_y + (lbl_h - 18.0).max(0.0) * 0.5,
                        lbl_w,
                        if lbl.is_empty() { 0.0 } else { 18.0 },
                    ];
                    if !lbl.is_empty() {
                        max_arm_w = max_arm_w.max(pad_left + lbl_w + pad_right);
                    }
                    let mouth_y = cur_y + lbl_h;
                    let first_child = block
                        .statement_inputs
                        .get(&name)
                        .filter(|cid| ws.blocks.contains_key(*cid))
                        .cloned();

                    let chain_h = if let Some(ref fc) = first_child {
                        measure_statement_chain_height(
                            ws,
                            fc,
                            style,
                            is_zh,
                            dark,
                            depth + 1,
                            visited,
                        )
                    } else {
                        0.0
                    };
                    let mouth_h = if chain_h > 0.0 {
                        chain_h + MOUTH_EMPTY_TAIL_PAD
                    } else {
                        MOUTH_MIN_H
                    };

                    measured_rows.push(MeasuredRow::StatementMouth {
                        name,
                        label: lbl,
                        label_rect,
                        mouth_y,
                        mouth_h,
                        indent_x: MOUTH_INDENT_X,
                        first_child,
                    });
                    cur_y = mouth_y + mouth_h;
                }
            }
        }

        if has_mouth {
            cur_y += MOUTH_BOTTOM_BAR_H;
        } else if !is_value_shape && measured_rows.len() > 1 {
            cur_y += PAD_BOTTOM_STMT;
        }

        // Ensure blocks with no rows still stay valid and grabbable.
        if measured_rows.is_empty() {
            let row_h = min_row_h;
            measured_rows.push(MeasuredRow::Inline {
                y: cur_y,
                height: row_h,
                fields: Vec::new(),
                slots: Vec::new(),
            });
            cur_y += row_h;
        }

        BlockMetrics {
            id: block.id.clone(),
            x: block.x,
            y: block.y,
            width: max_arm_w.max(48.0),
            height: cur_y.max(VALUE_ROW_MIN_H),
            shape: block.shape,
            depth,
            is_shadow: block.is_shadow,
            collapsed: false,
            disabled: block.disabled,
            rows: measured_rows,
            mutator_buttons,
            has_previous,
            has_next,
            has_output,
            output_check,
            body_fill,
            border_color,
            bottom_shade,
        }
    };

    visited.remove(id);
    Some(result)
}

fn measure_statement_chain_height(
    ws: &BlockWorkspace,
    start_id: &str,
    style: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
    depth: usize,
    visited: &mut BTreeSet<String>,
) -> f32 {
    let mut total = 0.0_f32;
    let mut cur = Some(start_id.to_owned());
    let mut seen_chain = BTreeSet::new();
    while let Some(cid) = cur {
        if !seen_chain.insert(cid.clone()) {
            break;
        }
        let Some(m) = measure_block_inner(ws, &cid, style, is_zh, dark, depth, visited) else {
            break;
        };
        total += m.height;
        cur = ws.blocks.get(&cid).and_then(|b| b.next.clone());
    }
    total
}

/// Recursively measures a single block and all nested value/statement children.
pub fn measure_block(
    ws: &BlockWorkspace,
    id: &str,
    style: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
) -> Option<BlockMetrics> {
    let mut visited = BTreeSet::new();
    measure_block_inner(ws, id, style, is_zh, dark, 0, &mut visited)
}

#[derive(Clone, Copy)]
struct LayoutOpts {
    style: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
}

struct LayoutCtx<'a> {
    ws: &'a BlockWorkspace,
    opts: LayoutOpts,
    visited: BTreeSet<String>,
    layout: WorkspaceLayout,
}

fn place_block_recursive(
    ctx: &mut LayoutCtx<'_>,
    id: &str,
    world_x: f32,
    world_y: f32,
    depth: usize,
) -> Option<f32> {
    if depth > MAX_LAYOUT_DEPTH || !ctx.visited.insert(id.to_owned()) {
        return None;
    }
    let mut m = measure_block(ctx.ws, id, ctx.opts.style, ctx.opts.is_zh, ctx.opts.dark)?;
    m.x = safe_f32(world_x, 0.0);
    m.y = safe_f32(world_y, 0.0);
    m.depth = depth;

    // Collect children and anchors before moving `m` into `layout.blocks`.
    let mut value_children: Vec<(String, f32, f32)> = Vec::new();
    let mut mouth_children: Vec<(String, f32, f32)> = Vec::new();
    let mut local_anchors: Vec<ConnectionAnchor> = Vec::new();

    if !m.is_shadow {
        if m.has_previous {
            local_anchors.push(ConnectionAnchor {
                block_id: m.id.clone(),
                kind: SnapTargetKind::Previous,
                world_pos: [m.x + NOTCH_X, m.y],
                width: m.width,
                height: m.height,
            });
        }
        if m.has_next {
            local_anchors.push(ConnectionAnchor {
                block_id: m.id.clone(),
                kind: SnapTargetKind::Next,
                world_pos: [m.x + NOTCH_X, m.y + m.height],
                width: m.width,
                height: m.height,
            });
        }
        if m.has_output {
            local_anchors.push(ConnectionAnchor {
                block_id: m.id.clone(),
                kind: SnapTargetKind::Output(m.output_check.unwrap_or(ValueCheck::Any)),
                world_pos: [m.x, m.y + m.height * 0.5],
                width: m.width,
                height: m.height,
            });
        }
    }

    for row in &m.rows {
        match row {
            MeasuredRow::Inline { slots, .. } => {
                for slot in slots {
                    let sx = m.x + slot.rect[0];
                    let sy = m.y + slot.rect[1];
                    if !m.is_shadow && (slot.child_id.is_none() || slot.is_shadow) {
                        local_anchors.push(ConnectionAnchor {
                            block_id: m.id.clone(),
                            kind: SnapTargetKind::ValueInput {
                                name: slot.input_name.clone(),
                                check: slot.check,
                            },
                            world_pos: [sx, sy + slot.rect[3] * 0.5],
                            width: slot.rect[2],
                            height: slot.rect[3],
                        });
                    }
                    if let Some(ref cid) = slot.child_id {
                        value_children.push((cid.clone(), sx, sy));
                    }
                }
            }
            MeasuredRow::StatementMouth {
                name,
                mouth_y,
                indent_x,
                first_child,
                mouth_h,
                ..
            } => {
                let mx = m.x + *indent_x;
                let my = m.y + *mouth_y;
                if !m.is_shadow {
                    local_anchors.push(ConnectionAnchor {
                        block_id: m.id.clone(),
                        kind: SnapTargetKind::StatementMouth { name: name.clone() },
                        world_pos: [mx + NOTCH_X, my],
                        width: (m.width - *indent_x).max(60.0),
                        height: *mouth_h,
                    });
                }
                if let Some(fc) = first_child {
                    mouth_children.push((fc.clone(), mx, my));
                }
            }
        }
    }

    let block_height = m.height;
    let block_id = m.id.clone();
    ctx.layout.paint_order.push(block_id.clone());
    ctx.layout.blocks.insert(block_id, m);
    ctx.layout.anchors.extend(local_anchors);

    for (cid, cx, cy) in value_children {
        place_block_recursive(ctx, &cid, cx, cy, depth + 1);
    }
    for (fc, mx, my) in mouth_children {
        place_chain_recursive(ctx, &fc, mx, my, depth + 1);
    }

    ctx.visited.remove(id);
    Some(block_height)
}

fn place_chain_recursive(
    ctx: &mut LayoutCtx<'_>,
    start_id: &str,
    world_x: f32,
    start_y: f32,
    depth: usize,
) {
    let mut cur_y = start_y;
    let mut cur = Some(start_id.to_owned());
    let mut seen = BTreeSet::new();
    while let Some(cid) = cur {
        if !seen.insert(cid.clone()) {
            break;
        }
        let Some(h) = place_block_recursive(ctx, &cid, world_x, cur_y, depth) else {
            break;
        };
        cur_y += h;
        cur = ctx.ws.blocks.get(&cid).and_then(|b| b.next.clone());
    }
}

/// Lays out all top-level stacks and nested value/statement blocks back-to-front.
pub fn layout_workspace(
    ws: &BlockWorkspace,
    style: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
) -> WorkspaceLayout {
    let mut ctx = LayoutCtx {
        ws,
        opts: LayoutOpts { style, is_zh, dark },
        visited: BTreeSet::new(),
        layout: WorkspaceLayout::default(),
    };

    for top_id in &ws.top_blocks {
        let Some(top) = ws.blocks.get(top_id) else {
            continue;
        };
        place_chain_recursive(&mut ctx, top_id, top.x, top.y, 0);
    }

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for m in ctx.layout.blocks.values() {
        min_x = min_x.min(m.x);
        min_y = min_y.min(m.y);
        max_x = max_x.max(m.x + m.width);
        let bottom_extra = if m.has_next { NOTCH_DEPTH } else { 0.0 };
        max_y = max_y.max(m.y + m.height + bottom_extra);
    }
    if min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite() {
        ctx.layout.world_bounds = Some([
            min_x,
            min_y,
            (max_x - min_x).max(1.0),
            (max_y - min_y).max(1.0),
        ]);
    }
    ctx.layout
}

fn push_pt(pts: &mut Vec<[f32; 2]>, x: f32, y: f32) {
    if !x.is_finite() || !y.is_finite() {
        return;
    }
    if let Some(last) = pts.last()
        && (last[0] - x).abs() < 0.05
        && (last[1] - y).abs() < 0.05
    {
        return;
    }
    pts.push([x, y]);
}

fn push_arc(
    pts: &mut Vec<[f32; 2]>,
    center: [f32; 2],
    radius: f32,
    start: f32,
    end: f32,
    steps: usize,
) {
    let n = steps.max(2);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = start + (end - start) * t;
        push_pt(pts, center[0] + a.cos() * radius, center[1] + a.sin() * radius);
    }
}

fn cleanup_closed_polygon(pts: &mut Vec<[f32; 2]>) {
    while pts.len() > 2 {
        let first = pts[0];
        let last = *pts.last().unwrap();
        if (first[0] - last[0]).abs() < 0.05 && (first[1] - last[1]).abs() < 0.05 {
            pts.pop();
        } else {
            break;
        }
    }
}

fn push_notch_recess_lr(
    pts: &mut Vec<[f32; 2]>,
    nx: f32,
    y: f32,
    w: f32,
    depth: f32,
    style: BlocklyRendererStyle,
) {
    match style {
        BlocklyRendererStyle::Zelos => {
            push_pt(pts, nx, y);
            push_pt(pts, nx + 2.5, y + depth * 0.45);
            push_pt(pts, nx + 5.5, y + depth * 0.92);
            push_pt(pts, nx + 8.5, y + depth);
            push_pt(pts, nx + w - 8.5, y + depth);
            push_pt(pts, nx + w - 5.5, y + depth * 0.92);
            push_pt(pts, nx + w - 2.5, y + depth * 0.45);
            push_pt(pts, nx + w, y);
        }
        BlocklyRendererStyle::Geras => {
            push_pt(pts, nx, y);
            push_pt(pts, nx + 5.0, y + depth);
            push_pt(pts, nx + w - 5.0, y + depth);
            push_pt(pts, nx + w, y);
        }
        BlocklyRendererStyle::Thrasos => {
            push_pt(pts, nx, y);
            push_pt(pts, nx + 3.0, y + depth);
            push_pt(pts, nx + w - 3.0, y + depth);
            push_pt(pts, nx + w, y);
        }
    }
}

fn push_notch_tab_rl(
    pts: &mut Vec<[f32; 2]>,
    nx: f32,
    y: f32,
    w: f32,
    depth: f32,
    style: BlocklyRendererStyle,
) {
    match style {
        BlocklyRendererStyle::Zelos => {
            push_pt(pts, nx + w, y);
            push_pt(pts, nx + w - 2.5, y + depth * 0.45);
            push_pt(pts, nx + w - 5.5, y + depth * 0.92);
            push_pt(pts, nx + w - 8.5, y + depth);
            push_pt(pts, nx + 8.5, y + depth);
            push_pt(pts, nx + 5.5, y + depth * 0.92);
            push_pt(pts, nx + 2.5, y + depth * 0.45);
            push_pt(pts, nx, y);
        }
        BlocklyRendererStyle::Geras => {
            push_pt(pts, nx + w, y);
            push_pt(pts, nx + w - 5.0, y + depth);
            push_pt(pts, nx + 5.0, y + depth);
            push_pt(pts, nx, y);
        }
        BlocklyRendererStyle::Thrasos => {
            push_pt(pts, nx + w, y);
            push_pt(pts, nx + w - 3.0, y + depth);
            push_pt(pts, nx + 3.0, y + depth);
            push_pt(pts, nx, y);
        }
    }
}

fn build_value_polygon(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: BlocklyRendererStyle,
) -> Vec<[f32; 2]> {
    let mut pts = Vec::with_capacity(32);
    match style {
        BlocklyRendererStyle::Zelos => {
            let r = (h * 0.5).min(w * 0.5).max(2.0);
            push_pt(&mut pts, x + r, y);
            push_pt(&mut pts, x + w - r, y);
            push_arc(&mut pts, [x + w - r, y + r], r, -FRAC_PI_2, FRAC_PI_2, 8);
            push_pt(&mut pts, x + r, y + h);
            push_arc(&mut pts, [x + r, y + r], r, FRAC_PI_2, PI + FRAC_PI_2, 8);
        }
        BlocklyRendererStyle::Geras => {
            let bx = (x + GERAS_LUG_W).min(x + w - 10.0);
            let r = 4.0_f32.min((w - (bx - x)) * 0.25).min(h * 0.25).max(1.0);
            let lug_cy = y + h * 0.5;
            let lug_half = (h * 0.24).clamp(4.0, 7.5);
            push_pt(&mut pts, bx + r, y);
            push_pt(&mut pts, x + w - r, y);
            push_arc(&mut pts, [x + w - r, y + r], r, -FRAC_PI_2, 0.0, 3);
            push_pt(&mut pts, x + w, y + h - r);
            push_arc(&mut pts, [x + w - r, y + h - r], r, 0.0, FRAC_PI_2, 3);
            push_pt(&mut pts, bx + r, y + h);
            push_arc(&mut pts, [bx + r, y + h - r], r, FRAC_PI_2, PI, 3);
            push_pt(&mut pts, bx, lug_cy + lug_half);
            push_pt(&mut pts, x, lug_cy + lug_half * 0.52);
            push_pt(&mut pts, x, lug_cy - lug_half * 0.52);
            push_pt(&mut pts, bx, lug_cy - lug_half);
            push_pt(&mut pts, bx, y + r);
            push_arc(&mut pts, [bx + r, y + r], r, PI, PI + FRAC_PI_2, 3);
        }
        BlocklyRendererStyle::Thrasos => {
            let bx = (x + 5.0).min(x + w - 10.0);
            let lug_cy = y + h * 0.5;
            let lug_half = (h * 0.22).clamp(3.5, 6.5);
            push_pt(&mut pts, bx, y);
            push_pt(&mut pts, x + w, y);
            push_pt(&mut pts, x + w, y + h);
            push_pt(&mut pts, bx, y + h);
            push_pt(&mut pts, bx, lug_cy + lug_half);
            push_pt(&mut pts, x, lug_cy + lug_half * 0.72);
            push_pt(&mut pts, x, lug_cy - lug_half * 0.72);
            push_pt(&mut pts, bx, lug_cy - lug_half);
        }
    }
    cleanup_closed_polygon(&mut pts);
    pts
}

fn build_boolean_polygon(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: BlocklyRendererStyle,
) -> Vec<[f32; 2]> {
    let mut pts = Vec::with_capacity(16);
    match style {
        BlocklyRendererStyle::Zelos => {
            let tip = (h * 0.5).min(w * 0.35).max(4.0);
            push_pt(&mut pts, x + tip, y);
            push_pt(&mut pts, x + w - tip, y);
            push_pt(&mut pts, x + w, y + h * 0.5);
            push_pt(&mut pts, x + w - tip, y + h);
            push_pt(&mut pts, x + tip, y + h);
            push_pt(&mut pts, x, y + h * 0.5);
        }
        BlocklyRendererStyle::Geras => {
            let bx = (x + GERAS_LUG_W).min(x + w - 12.0);
            let rtip = (h * 0.38).min((x + w - bx) * 0.3).max(4.0);
            let lug_cy = y + h * 0.5;
            let lug_half = (h * 0.24).clamp(4.0, 7.5);
            push_pt(&mut pts, bx + 2.0, y);
            push_pt(&mut pts, x + w - rtip, y);
            push_pt(&mut pts, x + w, y + h * 0.5);
            push_pt(&mut pts, x + w - rtip, y + h);
            push_pt(&mut pts, bx + 2.0, y + h);
            push_pt(&mut pts, bx, y + h - 2.0);
            push_pt(&mut pts, bx, lug_cy + lug_half);
            push_pt(&mut pts, x, lug_cy + lug_half * 0.5);
            push_pt(&mut pts, x, lug_cy - lug_half * 0.5);
            push_pt(&mut pts, bx, lug_cy - lug_half);
            push_pt(&mut pts, bx, y + 2.0);
        }
        BlocklyRendererStyle::Thrasos => {
            let tip = (h * 0.36).min(12.0).min(w * 0.3).max(3.5);
            push_pt(&mut pts, x + tip, y);
            push_pt(&mut pts, x + w - tip, y);
            push_pt(&mut pts, x + w, y + h * 0.5);
            push_pt(&mut pts, x + w - tip, y + h);
            push_pt(&mut pts, x + tip, y + h);
            push_pt(&mut pts, x, y + h * 0.5);
        }
    }
    cleanup_closed_polygon(&mut pts);
    pts
}

fn build_statement_polygon(metrics: &BlockMetrics, style: BlocklyRendererStyle) -> Vec<[f32; 2]> {
    let x = safe_f32(metrics.x, 0.0);
    let y = safe_f32(metrics.y, 0.0);
    let w = safe_f32(metrics.width, 48.0).max(24.0);
    let h = safe_f32(metrics.height, 28.0).max(16.0);
    let is_hat = metrics.shape == BlockShapeKind::Hat;
    let body_top = if is_hat {
        (y + PAD_TOP_HAT).min(y + h * 0.48)
    } else {
        y
    };
    let corner_r = match style {
        BlocklyRendererStyle::Zelos => 5.0_f32.min(w * 0.15).min((y + h - body_top) * 0.2),
        BlocklyRendererStyle::Geras => 4.0_f32.min(w * 0.15).min((y + h - body_top) * 0.2),
        BlocklyRendererStyle::Thrasos => 1.5_f32,
    };
    let notch_w = NOTCH_W.min((w - NOTCH_X - 8.0).max(10.0));
    let mut pts = Vec::with_capacity(64);

    // Top edge.
    if is_hat {
        let dome_w = (w * 0.72).clamp(32.0, 108.0).min(w - corner_r);
        let dome_h = body_top - y;
        match style {
            BlocklyRendererStyle::Zelos => {
                let segs = 12usize;
                for i in 0..=segs {
                    let t = i as f32 / segs as f32;
                    let arch = (t * PI).sin();
                    push_pt(&mut pts, x + t * dome_w, body_top - arch * dome_h);
                }
            }
            BlocklyRendererStyle::Geras => {
                push_pt(&mut pts, x, body_top);
                push_pt(&mut pts, x + dome_w * 0.18, body_top - dome_h * 0.72);
                push_pt(&mut pts, x + dome_w * 0.5, y + 1.0);
                push_pt(&mut pts, x + dome_w * 0.82, body_top - dome_h * 0.72);
                push_pt(&mut pts, x + dome_w, body_top);
            }
            BlocklyRendererStyle::Thrasos => {
                push_pt(&mut pts, x, body_top);
                push_pt(&mut pts, x + 8.0, y + 3.0);
                push_pt(&mut pts, x + dome_w - 8.0, y + 3.0);
                push_pt(&mut pts, x + dome_w, body_top);
            }
        }
        push_pt(&mut pts, x + w - corner_r, body_top);
    } else {
        push_pt(&mut pts, x, body_top + corner_r);
        if corner_r >= 2.0 {
            push_arc(
                &mut pts,
                [x + corner_r, body_top + corner_r],
                corner_r,
                PI,
                PI + FRAC_PI_2,
                3,
            );
        } else {
            push_pt(&mut pts, x, body_top);
        }
        if metrics.has_previous && w > NOTCH_X + notch_w + 4.0 {
            push_notch_recess_lr(&mut pts, x + NOTCH_X, body_top, notch_w, NOTCH_DEPTH, style);
        }
        push_pt(&mut pts, x + w - corner_r, body_top);
    }

    // Top-right corner.
    if corner_r >= 2.0 {
        push_arc(
            &mut pts,
            [x + w - corner_r, body_top + corner_r],
            corner_r,
            -FRAC_PI_2,
            0.0,
            3,
        );
    } else {
        push_pt(&mut pts, x + w, body_top);
    }

    // Right side with continuous C/E statement mouths.
    let mouths: Vec<(f32, f32, f32)> = metrics
        .rows
        .iter()
        .filter_map(|row| match row {
            MeasuredRow::StatementMouth {
                mouth_y,
                mouth_h,
                indent_x,
                ..
            } => Some((*mouth_y, *mouth_h, *indent_x)),
            MeasuredRow::Inline { .. } => None,
        })
        .collect();

    for (mouth_y, mouth_h, indent_x) in mouths {
        let my_top = (y + mouth_y).clamp(body_top + 6.0, y + h - 8.0);
        let my_bot = (y + mouth_y + mouth_h).clamp(my_top + 8.0, y + h - 4.0);
        let inner_x = (x + indent_x).clamp(x + 8.0, x + w - 20.0);
        let inner_r = if style == BlocklyRendererStyle::Thrasos {
            1.0
        } else {
            4.0_f32.min((my_bot - my_top) * 0.25)
        };
        // Outer corner down into mouth ceiling.
        push_pt(&mut pts, x + w, my_top - corner_r);
        if corner_r >= 2.0 {
            push_arc(
                &mut pts,
                [x + w - corner_r, my_top - corner_r],
                corner_r,
                0.0,
                FRAC_PI_2,
                3,
            );
        } else {
            push_pt(&mut pts, x + w, my_top);
        }

        // Protruding male inner statement notch on mouth ceiling (right-to-left).
        let inner_avail = (x + w - corner_r) - (inner_x + inner_r);
        if inner_avail > NOTCH_X + 18.0 {
            let in_notch_w = NOTCH_W.min(inner_avail - NOTCH_X - 6.0);
            push_notch_tab_rl(
                &mut pts,
                inner_x + NOTCH_X,
                my_top,
                in_notch_w,
                NOTCH_DEPTH.min((my_bot - my_top) * 0.35),
                style,
            );
        }

        // Inner concave ceiling corner -> down left spine -> inner floor corner.
        push_pt(&mut pts, inner_x + inner_r, my_top);
        push_pt(&mut pts, inner_x, my_top + inner_r);
        push_pt(&mut pts, inner_x, my_bot - inner_r);
        push_pt(&mut pts, inner_x + inner_r, my_bot);

        // Out along mouth floor to next horizontal bar / bottom closing lip.
        push_pt(&mut pts, x + w - corner_r, my_bot);
        if corner_r >= 2.0 {
            push_arc(
                &mut pts,
                [x + w - corner_r, my_bot + corner_r],
                corner_r,
                -FRAC_PI_2,
                0.0,
                3,
            );
        } else {
            push_pt(&mut pts, x + w, my_bot);
        }
    }

    // Bottom-right corner.
    push_pt(&mut pts, x + w, y + h - corner_r);
    if corner_r >= 2.0 {
        push_arc(
            &mut pts,
            [x + w - corner_r, y + h - corner_r],
            corner_r,
            0.0,
            FRAC_PI_2,
            3,
        );
    } else {
        push_pt(&mut pts, x + w, y + h);
    }

    // Bottom edge with optional protruding male next notch tab (right-to-left).
    if metrics.has_next && w > NOTCH_X + notch_w + 4.0 {
        push_notch_tab_rl(&mut pts, x + NOTCH_X, y + h, notch_w, NOTCH_DEPTH, style);
    }

    // Bottom-left corner.
    push_pt(&mut pts, x + corner_r, y + h);
    if corner_r >= 2.0 {
        push_arc(
            &mut pts,
            [x + corner_r, y + h - corner_r],
            corner_r,
            FRAC_PI_2,
            PI,
            3,
        );
    } else {
        push_pt(&mut pts, x, y + h);
    }

    cleanup_closed_polygon(&mut pts);
    pts
}

/// Constructs the closed world-space outer silhouette polygon for `metrics` in `style`.
pub fn build_block_outline_polygon(
    metrics: &BlockMetrics,
    style: BlocklyRendererStyle,
) -> Vec<[f32; 2]> {
    let x = safe_f32(metrics.x, 0.0);
    let y = safe_f32(metrics.y, 0.0);
    let w = safe_f32(metrics.width, 48.0).max(20.0);
    let h = safe_f32(metrics.height, 28.0).max(16.0);
    match metrics.shape {
        BlockShapeKind::Value => build_value_polygon(x, y, w, h, style),
        BlockShapeKind::Boolean => build_boolean_polygon(x, y, w, h, style),
        BlockShapeKind::Hat | BlockShapeKind::Statement | BlockShapeKind::Terminal => {
            build_statement_polygon(metrics, style)
        }
    }
}

fn transform_poly(
    pts: &[[f32; 2]],
    vp: BlockViewport,
    offset_screen: [f32; 2],
) -> Vec<[f32; 2]> {
    pts.iter()
        .map(|p| {
            let s = vp.world_to_screen(*p);
            [s[0] + offset_screen[0], s[1] + offset_screen[1]]
        })
        .collect()
}

fn transform_local_poly(pts: &[[f32; 2]], vp: BlockViewport) -> Vec<[f32; 2]> {
    transform_poly(pts, vp, [0.0, 0.0])
}

/// Paints a zoom-adaptive Light/Dark grid background with strictly opaque (`a = 1.0`) strokes/dots.
pub fn paint_grid_background(box_sz: [f32; 2], vp: BlockViewport, dark: bool) -> Shape {
    let cw = safe_f32(box_sz[0], 0.0).max(1.0);
    let ch = safe_f32(box_sz[1], 0.0).max(1.0);
    let bg = canvas_bg_color(dark);
    let z = safe_zoom(vp.zoom);
    let base_world = if z < 0.6 { 48.0 } else { 24.0 };
    let step = (base_world * z).clamp(14.0, 64.0);
    let off_x = safe_f32(vp.pan_x, 0.0).rem_euclid(step);
    let off_y = safe_f32(vp.pan_y, 0.0).rem_euclid(step);

    let minor_dot = opaque_over(
        if dark {
            Color::WHITE.alpha(0.085)
        } else {
            Color::BLACK.alpha(0.11)
        },
        bg,
    );
    let major_cross = opaque_over(
        if dark {
            Color::WHITE.alpha(0.15)
        } else {
            Color::BLACK.alpha(0.16)
        },
        bg,
    );
    let minor_line = opaque_over(
        if dark {
            Color::WHITE.alpha(0.032)
        } else {
            Color::BLACK.alpha(0.038)
        },
        bg,
    );

    let major_step = step * 4.0;
    let maj_off_x = safe_f32(vp.pan_x, 0.0).rem_euclid(major_step);
    let maj_off_y = safe_f32(vp.pan_y, 0.0).rem_euclid(major_step);

    let mut shape = Shape::with_capacity(192);
    shape = shape.rect([0.0, 0.0, cw, ch], bg);

    // Subtle major grid lines (opaque `a = 1.0` -> `KIND_SEGMENT` fast path).
    let mut mx = maj_off_x;
    let mut guard = 0usize;
    while mx < cw && guard < 200 {
        shape = shape.segment([mx, 0.0], [mx, ch], 1.0, LineCap::Butt, minor_line);
        mx += major_step;
        guard += 1;
    }
    let mut my = maj_off_y;
    guard = 0;
    while my < ch && guard < 200 {
        shape = shape.segment([0.0, my], [cw, my], 1.0, LineCap::Butt, minor_line);
        my += major_step;
        guard += 1;
    }

    // Crisp dot matrix.
    let dot_sz = (2.0 * z).clamp(1.6, 3.2);
    let half_d = dot_sz * 0.5;
    let mut gx = off_x;
    let mut ix = 0usize;
    while gx < cw && ix < 160 {
        let mut gy = off_y;
        let mut iy = 0usize;
        while gy < ch && iy < 160 {
            shape = shape.rect([gx - half_d, gy - half_d, dot_sz, dot_sz], minor_dot);
            gy += step;
            iy += 1;
        }
        gx += step;
        ix += 1;
    }

    // Major crosshairs (`+`).
    let arm = (4.0 * z).clamp(2.5, 5.5);
    mx = maj_off_x;
    ix = 0;
    while mx < cw && ix < 60 {
        my = maj_off_y;
        let mut iy = 0usize;
        while my < ch && iy < 60 {
            shape = shape.segment([mx - arm, my], [mx + arm, my], 1.0, LineCap::Butt, major_cross);
            shape = shape.segment([mx, my - arm], [mx, my + arm], 1.0, LineCap::Butt, major_cross);
            my += major_step;
            iy += 1;
        }
        mx += major_step;
        ix += 1;
    }

    shape
}

fn paint_empty_slot_recess(
    mut shape: Shape,
    slot: &MeasuredValueSlot,
    metrics: &BlockMetrics,
    vp: BlockViewport,
    style: BlocklyRendererStyle,
) -> Shape {
    let sx = metrics.x + slot.rect[0];
    let sy = metrics.y + slot.rect[1];
    let sw = slot.rect[2].max(16.0);
    let sh = slot.rect[3].max(14.0);
    let recess_fill = opaque_over(Color::BLACK.alpha(0.24), metrics.body_fill);
    let border_hint = opaque_over(
        if contrast_ratio(hex(0x141414), metrics.body_fill) >= 4.5 {
            Color::BLACK.alpha(0.28)
        } else {
            Color::WHITE.alpha(0.28)
        },
        metrics.body_fill,
    );

    let poly_world = if slot.check == ValueCheck::Boolean {
        build_boolean_polygon(sx, sy, sw, sh, style)
    } else {
        match style {
            BlocklyRendererStyle::Zelos => build_value_polygon(sx, sy, sw, sh, style),
            BlocklyRendererStyle::Geras => {
                let mut pts = Vec::with_capacity(16);
                let r = 3.5_f32.min(sh * 0.25);
                push_pt(&mut pts, sx + r, sy);
                push_pt(&mut pts, sx + sw - r, sy);
                push_arc(&mut pts, [sx + sw - r, sy + r], r, -FRAC_PI_2, 0.0, 3);
                push_pt(&mut pts, sx + sw, sy + sh - r);
                push_arc(&mut pts, [sx + sw - r, sy + sh - r], r, 0.0, FRAC_PI_2, 3);
                push_pt(&mut pts, sx + r, sy + sh);
                push_arc(&mut pts, [sx + r, sy + sh - r], r, FRAC_PI_2, PI, 3);
                push_pt(&mut pts, sx, sy + r);
                push_arc(&mut pts, [sx + r, sy + r], r, PI, PI + FRAC_PI_2, 3);
                cleanup_closed_polygon(&mut pts);
                pts
            }
            BlocklyRendererStyle::Thrasos => vec![
                [sx, sy],
                [sx + sw, sy],
                [sx + sw, sy + sh],
                [sx, sy + sh],
            ],
        }
    };
    if poly_world.len() >= 3 {
        let poly = transform_local_poly(&poly_world, vp);
        shape = shape.fill(poly.clone(), recess_fill);
        shape = shape.stroke_with(poly, true, 1.0, LineCap::Round, border_hint);
    }
    shape
}

fn paint_disabled_hatch(
    mut shape: Shape,
    metrics: &BlockMetrics,
    vp: BlockViewport,
    dark: bool,
) -> Shape {
    let hatch_col = opaque_over(
        if dark {
            Color::WHITE.alpha(0.08)
        } else {
            Color::BLACK.alpha(0.09)
        },
        metrics.body_fill,
    );
    let band_h = metrics
        .rows
        .first()
        .map(|r| match r {
            MeasuredRow::Inline { y, height, .. } => *y + *height,
            MeasuredRow::StatementMouth { mouth_y, .. } => *mouth_y,
        })
        .unwrap_or(metrics.height)
        .min(metrics.height);
    let step = 12.0_f32;
    let mut ox = 8.0_f32;
    let y0 = metrics.y + if metrics.shape == BlockShapeKind::Hat {
        PAD_TOP_HAT + 2.0
    } else {
        4.0
    };
    let y1 = (metrics.y + band_h - 4.0).max(y0 + 2.0);
    while ox < metrics.width - 8.0 {
        let x0 = metrics.x + ox;
        let x1 = (x0 + (y1 - y0) * 0.6).min(metrics.x + metrics.width - 6.0);
        let p0 = vp.world_to_screen([x0, y1]);
        let p1 = vp.world_to_screen([x1, y0]);
        shape = shape.segment(p0, p1, 1.0, LineCap::Butt, hatch_col);
        ox += step;
    }
    shape
}

#[derive(Clone, Copy)]
struct BlockPaintFlags {
    dragging: bool,
    selected: bool,
    hovered: bool,
    active_exec: bool,
}

fn paint_geras_bevel(mut shape: Shape, metrics: &BlockMetrics, vp: BlockViewport) -> Shape {
    let z = safe_zoom(vp.zoom);
    let hi_col = opaque_over(Color::WHITE.alpha(0.36), metrics.body_fill);
    let lo_col = opaque_over(Color::BLACK.alpha(0.34), metrics.body_fill);
    let top_y = metrics.y
        + if metrics.shape == BlockShapeKind::Hat {
            PAD_TOP_HAT
        } else {
            0.0
        };
    let x_start = metrics.x
        + if matches!(metrics.shape, BlockShapeKind::Value | BlockShapeKind::Boolean) {
            GERAS_LUG_W + 2.0
        } else {
            4.0
        };
    let x_end = (metrics.x + metrics.width - 5.0).max(x_start + 4.0);
    let p0 = vp.world_to_screen([x_start, top_y + 1.5]);
    let p1 = vp.world_to_screen([x_end, top_y + 1.5]);
    shape = shape.segment(p0, p1, (1.4 * z).max(1.0), LineCap::Round, hi_col);

    // Subtle darkened bottom bevel edge.
    let b0 = vp.world_to_screen([x_start, metrics.y + metrics.height - 1.5]);
    let b1 = vp.world_to_screen([x_end, metrics.y + metrics.height - 1.5]);
    shape = shape.segment(b0, b1, (1.4 * z).max(1.0), LineCap::Round, lo_col);
    shape
}

fn paint_single_block(
    mut shape: Shape,
    metrics: &BlockMetrics,
    vp: BlockViewport,
    style: BlocklyRendererStyle,
    dark: bool,
    flags: BlockPaintFlags,
) -> Shape {
    let poly_world = build_block_outline_polygon(metrics, style);
    if poly_world.len() < 3 {
        return shape;
    }
    let z = safe_zoom(vp.zoom);
    let bg = canvas_bg_color(dark);
    let poly_screen = transform_local_poly(&poly_world, vp);

    // Solid offset drop shadow while dragging (pre-blended opaque `a = 1.0`).
    if flags.dragging {
        let drop_col = opaque_over(Color::BLACK.alpha(if dark { 0.44 } else { 0.24 }), bg);
        let drop_poly = transform_poly(&poly_world, vp, [6.0 * z, 8.0 * z]);
        shape = shape.fill(drop_poly, drop_col);
    }

    // Active executing block luminous halo, selection ring, or subtle hover ring.
    if flags.active_exec {
        let glow_outer = opaque_over(hex(0x00E5FF).alpha(0.38), bg);
        let glow_inner = hex(0x00E5FF);
        shape = shape.stroke_with(
            poly_screen.clone(),
            true,
            (9.0 * z).max(5.0),
            LineCap::Round,
            glow_outer,
        );
        shape = shape.stroke_with(
            poly_screen.clone(),
            true,
            (3.6 * z).max(2.2),
            LineCap::Round,
            glow_inner,
        );
    } else if flags.selected {
        let sel_col = if dark { hex(0xFFE066) } else { hex(0x1677FF) };
        let sel_outer = opaque_over(sel_col.alpha(0.34), bg);
        shape = shape.stroke_with(
            poly_screen.clone(),
            true,
            (6.0 * z).max(3.6),
            LineCap::Round,
            sel_outer,
        );
        shape = shape.stroke_with(
            poly_screen.clone(),
            true,
            (2.4 * z).max(1.5),
            LineCap::Round,
            sel_col,
        );
    } else if flags.hovered {
        let hov_col = opaque_over(
            if dark {
                Color::WHITE.alpha(0.36)
            } else {
                hex(0x1677FF).alpha(0.32)
            },
            bg,
        );
        shape = shape.stroke_with(
            poly_screen.clone(),
            true,
            (3.6 * z).max(2.0),
            LineCap::Round,
            hov_col,
        );
    }

    // Tactile micro-3D bottom offset shade behind the block body.
    let shade_poly = transform_poly(&poly_world, vp, [0.0, (2.6 * z).max(1.5)]);
    shape = shape.fill(shade_poly, metrics.bottom_shade);

    // Primary opaque fill + crisp opaque outline stroke (`KIND_SEGMENT` fast path).
    shape = shape.fill(poly_screen.clone(), metrics.body_fill);
    let border_w = match style {
        BlocklyRendererStyle::Thrasos => 1.0,
        BlocklyRendererStyle::Geras => (1.25 * z).max(1.0),
        BlocklyRendererStyle::Zelos => (1.15 * z).max(1.0),
    };
    shape = shape.stroke_with(
        poly_screen,
        true,
        border_w,
        LineCap::Round,
        metrics.border_color,
    );

    if style == BlocklyRendererStyle::Geras {
        shape = paint_geras_bevel(shape, metrics, vp);
    }

    if metrics.disabled {
        shape = paint_disabled_hatch(shape, metrics, vp, dark);
    }

    // Empty typed value slot recesses.
    for row in &metrics.rows {
        if let MeasuredRow::Inline { slots, .. } = row {
            for slot in slots {
                if slot.child_id.is_none() {
                    shape = paint_empty_slot_recess(shape, slot, metrics, vp, style);
                }
            }
        }
    }

    shape
}

fn paint_snap_ghost(
    mut shape: Shape,
    cand: &SnapCandidate,
    vp: BlockViewport,
    style: BlocklyRendererStyle,
    dark: bool,
) -> Shape {
    let z = safe_zoom(vp.zoom);
    let bg = canvas_bg_color(dark);
    let marker_bright = if dark { hex(0xFFE066) } else { hex(0x00C2FF) };
    let marker_glow = opaque_over(marker_bright.alpha(0.38), bg);

    match &cand.target_kind {
        SnapTargetKind::ValueInput { check, .. } => {
            let [gx, gy] = cand.ghost_pos;
            let gw = cand.ghost_size[0].max(32.0);
            let gh = cand.ghost_size[1].max(22.0);
            let poly_world = if *check == ValueCheck::Boolean {
                build_boolean_polygon(gx, gy, gw, gh, style)
            } else {
                build_value_polygon(gx, gy, gw, gh, style)
            };
            if poly_world.len() >= 3 {
                let poly = transform_local_poly(&poly_world, vp);
                shape = shape.stroke_with(
                    poly.clone(),
                    true,
                    (7.0 * z).max(4.5),
                    LineCap::Round,
                    marker_glow,
                );
                shape = shape.stroke_with(
                    poly,
                    true,
                    (3.0 * z).max(2.0),
                    LineCap::Round,
                    marker_bright,
                );
            }
        }
        SnapTargetKind::Previous | SnapTargetKind::Next | SnapTargetKind::StatementMouth { .. } => {
            let [gx, gy] = cand.ghost_pos;
            let gw = cand.ghost_size[0].max(64.0);
            let p0 = vp.world_to_screen([gx, gy]);
            let p1 = vp.world_to_screen([gx + gw, gy]);
            shape = shape.segment(p0, p1, (9.0 * z).max(5.5), LineCap::Round, marker_glow);
            shape = shape.segment(p0, p1, (4.0 * z).max(2.6), LineCap::Round, marker_bright);

            let notch_pt = vp.world_to_screen([gx + NOTCH_X + NOTCH_W * 0.5, gy]);
            let dot_r = (5.0 * z).max(3.5);
            shape = shape.rounded_rect(
                [notch_pt[0] - dot_r, notch_pt[1] - dot_r, dot_r * 2.0, dot_r * 2.0],
                dot_r,
                marker_bright,
            );
        }
        SnapTargetKind::Output(_) => {}
    }

    shape
}

/// Paints all laid-out blocks, shadow states, selection/hover/active halos, and snap ghost marker.
pub fn paint_workspace(
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    vp: BlockViewport,
    style: BlocklyRendererStyle,
    dark: bool,
    overlay: &PaintOverlayState,
) -> Shape {
    paint_workspace_filtered(ws, layout, vp, style, dark, overlay, None, None)
}

/// Variant of [`paint_workspace`] allowing selective inclusion or exclusion of block IDs
/// (used to draw an active flyout drag-out subtree above the flyout without double-painting).
#[allow(clippy::too_many_arguments)]
pub fn paint_workspace_filtered(
    _ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    vp: BlockViewport,
    style: BlocklyRendererStyle,
    dark: bool,
    overlay: &PaintOverlayState,
    include_ids: Option<&BTreeSet<&str>>,
    exclude_ids: Option<&BTreeSet<&str>>,
) -> Shape {
    let mut shape = Shape::with_capacity(layout.paint_order.len().saturating_mul(6) + 16);
    let dragging_set: BTreeSet<&str> = overlay.dragging_ids.iter().map(String::as_str).collect();

    for id in &layout.paint_order {
        if let Some(inc) = include_ids
            && !inc.contains(id.as_str())
        {
            continue;
        }
        if let Some(exc) = exclude_ids
            && exc.contains(id.as_str())
        {
            continue;
        }
        let Some(m) = layout.blocks.get(id) else {
            continue;
        };
        let flags = BlockPaintFlags {
            dragging: dragging_set.contains(id.as_str()),
            selected: overlay.selected_id.as_deref() == Some(id.as_str()),
            hovered: overlay.hovered_id.as_deref() == Some(id.as_str()),
            active_exec: overlay.active_exec_id.as_deref() == Some(id.as_str()),
        };
        shape = paint_single_block(shape, m, vp, style, dark, flags);
    }

    if include_ids.is_none()
        && let Some(ref cand) = overlay.snap_candidate
    {
        shape = paint_snap_ghost(shape, cand, vp, style, dark);
    }

    shape
}

/// Builds a standalone preview workspace and layout (including auto-spawned shadow blocks)
/// for a single catalog block `kind`.
pub fn build_single_block_preview_scene(
    kind: &str,
    style: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
) -> Option<(BlockWorkspace, WorkspaceLayout)> {
    let mut ws = BlockWorkspace::new();
    ws.create_block(kind, 0.0, 0.0)?;
    let layout = layout_workspace(&ws, style, is_zh, dark);
    layout.world_bounds?;
    Some((ws, layout))
}

/// Computes an aspect-preserving centered viewport fitting `layout.world_bounds` inside `box_sz`
/// with generous margins for borders, bevels, and 3D bottom offset shade.
pub fn compute_preview_viewport(layout: &WorkspaceLayout, box_sz: [f32; 2]) -> BlockViewport {
    let Some([bx, by, bw_world, bh_world]) = layout.world_bounds else {
        return BlockViewport::default();
    };
    let bw = safe_f32(box_sz[0], 180.0).max(40.0);
    let bh = safe_f32(box_sz[1], 48.0).max(28.0);
    let pad_x = 8.0_f32;
    let pad_top = 6.0_f32;
    let pad_bot = 8.0_f32;
    let scale = ((bw - pad_x * 2.0) / bw_world.max(1.0))
        .min((bh - pad_top - pad_bot) / bh_world.max(1.0))
        .clamp(MIN_ZOOM, 0.92);
    let draw_w = bw_world * scale;
    let draw_h = bh_world * scale;
    BlockViewport {
        pan_x: (bw - draw_w) * 0.5 - bx * scale,
        pan_y: pad_top + ((bh - pad_top - pad_bot) - draw_h) * 0.5 - by * scale,
        zoom: scale,
    }
}

/// Paints a centered standalone block preview (e.g. inside the Toolbox Flyout drawer).
pub fn paint_single_block_preview(
    kind: &str,
    style: BlocklyRendererStyle,
    is_zh: bool,
    dark: bool,
    box_sz: [f32; 2],
) -> (Shape, Option<BlockMetrics>) {
    let Some((ws, layout)) = build_single_block_preview_scene(kind, style, is_zh, dark) else {
        return (Shape::new(), None);
    };
    let root_id = ws.top_blocks.first().cloned();
    let m = root_id.and_then(|id| layout.blocks.get(&id).cloned());
    let vp = compute_preview_viewport(&layout, box_sz);
    let shape = paint_workspace(&ws, &layout, vp, style, dark, &PaintOverlayState::default());
    (shape, m)
}

#[inline]
fn point_in_rect(pt: [f32; 2], rect: [f32; 4]) -> bool {
    pt[0] >= rect[0] && pt[0] <= rect[0] + rect[2] && pt[1] >= rect[1] && pt[1] <= rect[1] + rect[3]
}

fn point_in_block_body(pt: [f32; 2], m: &BlockMetrics) -> bool {
    if !point_in_rect(pt, [m.x, m.y, m.width, m.height]) {
        return false;
    }
    // Treat empty air inside open C/E statement mouth cavities as pass-through.
    for row in &m.rows {
        if let MeasuredRow::StatementMouth {
            mouth_y,
            mouth_h,
            indent_x,
            ..
        } = row
        {
            let cavity_rect = [
                m.x + *indent_x,
                m.y + *mouth_y,
                (m.width - *indent_x).max(0.0),
                *mouth_h,
            ];
            if point_in_rect(pt, cavity_rect) {
                return false;
            }
        }
    }
    true
}

/// Hit-tests `world_pt` strictly front-to-back (`paint_order.iter().rev()`):
/// mutator buttons -> editable fields -> block body.
pub fn hit_test(layout: &WorkspaceLayout, world_pt: [f32; 2]) -> Option<HitTarget> {
    if !world_pt[0].is_finite() || !world_pt[1].is_finite() {
        return None;
    }
    for id in layout.paint_order.iter().rev() {
        let Some(m) = layout.blocks.get(id) else {
            continue;
        };
        let local = [world_pt[0] - m.x, world_pt[1] - m.y];

        for btn in &m.mutator_buttons {
            if point_in_rect(local, btn.rect) {
                return Some(HitTarget::MutatorButton {
                    block_id: m.id.clone(),
                    action: btn.action.to_owned(),
                });
            }
        }

        for row in &m.rows {
            if let MeasuredRow::Inline { fields, .. } = row {
                for f in fields {
                    if f.is_editable && point_in_rect(local, f.rect) {
                        return Some(HitTarget::Field {
                            block_id: m.id.clone(),
                            field_index: f.field_index,
                            name: f.name.clone().unwrap_or_default(),
                        });
                    }
                }
            }
        }

        if point_in_block_body(world_pt, m) {
            return Some(HitTarget::BlockBody {
                block_id: m.id.clone(),
            });
        }
    }
    None
}

fn collect_skip_subtree(ws: &BlockWorkspace, root_id: &str) -> BTreeSet<String> {
    let mut skip: BTreeSet<String> = ws.collect_subtree_ids(root_id).into_iter().collect();
    let mut stack = vec![root_id.to_owned()];
    while let Some(cur) = stack.pop() {
        if !skip.insert(cur.clone()) && cur != root_id {
            continue;
        }
        if let Some(b) = ws.blocks.get(&cur) {
            for cid in b.value_inputs.values() {
                if !skip.contains(cid) {
                    stack.push(cid.clone());
                }
            }
            for cid in b.shadow_inputs.values() {
                if !skip.contains(cid) {
                    stack.push(cid.clone());
                }
            }
            for cid in b.statement_inputs.values() {
                if !skip.contains(cid) {
                    stack.push(cid.clone());
                }
            }
            if let Some(ref next_id) = b.next
                && !skip.contains(next_id)
            {
                stack.push(next_id.clone());
            }
        }
    }
    for id in ws.blocks.keys() {
        if ws.is_descendant(root_id, id) {
            skip.insert(id.clone());
        }
    }
    skip
}

#[inline]
fn dist_2d(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}

#[derive(Clone, Copy)]
struct SnapPredicates<'a> {
    can_value: &'a dyn Fn(&str, &str, &str) -> bool,
    can_next: &'a dyn Fn(&str, &str) -> bool,
    can_statement: &'a dyn Fn(&str, &str, &str) -> bool,
}

fn find_nearest_snap_with(
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    moving_id: &str,
    moving_world_pos: [f32; 2],
    threshold_world: f32,
    preds: SnapPredicates<'_>,
) -> Option<SnapCandidate> {
    if !moving_world_pos[0].is_finite()
        || !moving_world_pos[1].is_finite()
        || !threshold_world.is_finite()
        || threshold_world <= 0.0
    {
        return None;
    }
    let moving = layout.blocks.get(moving_id)?;
    let skip_ids = collect_skip_subtree(ws, moving_id);
    let [mx, my] = moving_world_pos;
    let out_check = moving.output_check.unwrap_or(ValueCheck::Any);
    let moving_out_pt = [mx, my + moving.height * 0.5];
    let moving_prev_pt = [mx + NOTCH_X, my];
    let moving_next_pt = [mx + NOTCH_X, my + moving.height];

    let mut best: Option<SnapCandidate> = None;

    for anchor in &layout.anchors {
        if skip_ids.contains(&anchor.block_id) {
            continue;
        }
        let candidate = match &anchor.kind {
            SnapTargetKind::ValueInput { name, check } if moving.has_output => {
                if !out_check.is_compatible_with(*check)
                    || !(preds.can_value)(&anchor.block_id, name, moving_id)
                {
                    continue;
                }
                let d = dist_2d(moving_out_pt, anchor.world_pos);
                if d > threshold_world {
                    continue;
                }
                let gh = anchor.height.max(moving.height).max(EMPTY_SLOT_H);
                let gw = anchor.width.max(EMPTY_SLOT_W);
                Some(SnapCandidate {
                    moving_block_id: moving_id.to_owned(),
                    target_block_id: anchor.block_id.clone(),
                    target_kind: anchor.kind.clone(),
                    distance: d,
                    ghost_pos: [anchor.world_pos[0], anchor.world_pos[1] - gh * 0.5],
                    ghost_size: [gw, gh],
                })
            }
            SnapTargetKind::Next if moving.has_previous => {
                if !(preds.can_next)(&anchor.block_id, moving_id) {
                    continue;
                }
                let d = dist_2d(moving_prev_pt, anchor.world_pos);
                if d > threshold_world {
                    continue;
                }
                Some(SnapCandidate {
                    moving_block_id: moving_id.to_owned(),
                    target_block_id: anchor.block_id.clone(),
                    target_kind: anchor.kind.clone(),
                    distance: d,
                    ghost_pos: [anchor.world_pos[0] - NOTCH_X, anchor.world_pos[1]],
                    ghost_size: [anchor.width.max(moving.width), NOTCH_DEPTH],
                })
            }
            SnapTargetKind::StatementMouth { name } if moving.has_previous => {
                if !(preds.can_statement)(&anchor.block_id, name, moving_id) {
                    continue;
                }
                let d = dist_2d(moving_prev_pt, anchor.world_pos);
                if d > threshold_world {
                    continue;
                }
                Some(SnapCandidate {
                    moving_block_id: moving_id.to_owned(),
                    target_block_id: anchor.block_id.clone(),
                    target_kind: anchor.kind.clone(),
                    distance: d,
                    ghost_pos: [anchor.world_pos[0] - NOTCH_X, anchor.world_pos[1]],
                    ghost_size: [anchor.width.max(moving.width), NOTCH_DEPTH],
                })
            }
            SnapTargetKind::Previous if moving.has_next => {
                if !(preds.can_next)(moving_id, &anchor.block_id) {
                    continue;
                }
                let d = dist_2d(moving_next_pt, anchor.world_pos);
                if d > threshold_world {
                    continue;
                }
                Some(SnapCandidate {
                    moving_block_id: moving_id.to_owned(),
                    target_block_id: anchor.block_id.clone(),
                    target_kind: anchor.kind.clone(),
                    distance: d,
                    ghost_pos: [anchor.world_pos[0] - NOTCH_X, anchor.world_pos[1]],
                    ghost_size: [anchor.width.max(moving.width), NOTCH_DEPTH],
                })
            }
            _ => None,
        };

        if let Some(cand) = candidate
            && best
                .as_ref()
                .is_none_or(|cur| cand.distance + 1e-4 < cur.distance)
        {
            best = Some(cand);
        }
    }

    best
}

/// Finds the nearest compatible magnetic snap target within `threshold_world`, skipping the moving subtree.
pub fn find_nearest_snap(
    ws: &BlockWorkspace,
    layout: &WorkspaceLayout,
    moving_id: &str,
    moving_world_pos: [f32; 2],
    threshold_world: f32,
) -> Option<SnapCandidate> {
    let can_value = |p: &str, slot: &str, c: &str| ws.can_connect_value(p, slot, c);
    let can_next = |p: &str, n: &str| ws.can_connect_next(p, n);
    let can_statement = |p: &str, m: &str, c: &str| ws.can_connect_statement(p, m, c);
    find_nearest_snap_with(
        ws,
        layout,
        moving_id,
        moving_world_pos,
        threshold_world,
        SnapPredicates {
            can_value: &can_value,
            can_next: &can_next,
            can_statement: &can_statement,
        },
    )
}

/// Centers and scales `layout.world_bounds` inside `(canvas_w, canvas_h)`, clamped to
/// `FIT_MIN_ZOOM..=FIT_MAX_ZOOM` (`0.65..=1.05`). When clamped below full vertical/horizontal fit,
/// pins the top/left edge to the margin so the top hat block stays visible.
pub fn compute_fit_viewport(
    layout: &WorkspaceLayout,
    canvas_w: f32,
    canvas_h: f32,
) -> BlockViewport {
    compute_fit_viewport_with_insets(layout, canvas_w, canvas_h, 0.0, 0.0)
}

/// Centers and scales `layout.world_bounds` inside the unobscured sub-rect
/// `[left_inset, canvas_w - right_inset] x [0, canvas_h]` so canvas blocks clear an open
/// toolbox flyout or overlaid side chrome. When clamped below full fit, pins the left edge at
/// `left_inset + pad_x` so blocks never tuck behind the left overlay.
pub fn compute_fit_viewport_with_insets(
    layout: &WorkspaceLayout,
    canvas_w: f32,
    canvas_h: f32,
    left_inset: f32,
    right_inset: f32,
) -> BlockViewport {
    let Some([bx, by, bw, bh]) = layout.world_bounds else {
        return BlockViewport::default();
    };
    let cw = safe_f32(canvas_w, 0.0);
    let ch = safe_f32(canvas_h, 0.0);
    if cw <= 1.0 || ch <= 1.0 {
        return BlockViewport::default();
    }
    let left = safe_f32(left_inset, 0.0).clamp(0.0, (cw - 80.0).max(0.0));
    let right = safe_f32(right_inset, 0.0).clamp(0.0, (cw - left - 80.0).max(0.0));
    let eff_w = (cw - left - right).max(80.0);
    let bw = safe_f32(bw, 1.0).max(1.0);
    let bh = safe_f32(bh, 1.0).max(1.0);
    let bx = safe_f32(bx, 0.0);
    let by = safe_f32(by, 0.0);

    let pad_x = (eff_w * 0.05).clamp(16.0, 32.0).min(eff_w * 0.25);
    let pad_y = (ch * 0.05).clamp(16.0, 32.0).min(ch * 0.25);
    let avail_w = (eff_w - pad_x * 2.0).max(24.0);
    let avail_h = (ch - pad_y * 2.0).max(24.0);
    let zoom = (avail_w / bw)
        .min(avail_h / bh)
        .clamp(FIT_MIN_ZOOM, FIT_MAX_ZOOM);

    let pan_x = if bw * zoom + pad_x * 2.0 <= eff_w {
        left + (eff_w - bw * zoom) * 0.5 - bx * zoom
    } else {
        left + pad_x - bx * zoom
    };
    let pan_y = if bh * zoom + pad_y * 2.0 <= ch {
        (ch - bh * zoom) * 0.5 - by * zoom
    } else {
        pad_y - by * zoom
    };

    BlockViewport { pan_x, pan_y, zoom }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blockly::model::BlockCategory;

    fn make_block(
        id: &str,
        kind: &str,
        category: BlockCategory,
        shape: BlockShapeKind,
        x: f32,
        y: f32,
        fields: Vec<BlockField>,
    ) -> BlockInstance {
        BlockInstance {
            id: id.to_owned(),
            kind: kind.to_owned(),
            category,
            shape,
            x,
            y,
            is_shadow: false,
            collapsed: false,
            disabled: false,
            fields,
            mutator: MutatorState::None,
            value_inputs: BTreeMap::new(),
            shadow_inputs: BTreeMap::new(),
            statement_inputs: BTreeMap::new(),
            next: None,
            parent: None,
            parent_slot: None,
        }
    }

    fn insert_block(ws: &mut BlockWorkspace, block: BlockInstance, top: bool) {
        let id = block.id.clone();
        ws.blocks.insert(id.clone(), block);
        if top {
            ws.top_blocks.push(id);
        }
    }

    fn signed_polygon_area(pts: &[[f32; 2]]) -> f32 {
        let mut area = 0.0_f32;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            area += a[0] * b[1] - b[0] * a[1];
        }
        area * 0.5
    }

    fn sample_nested_workspace() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();

        // Build (12 + 8) * (5 - 2)
        let n12 = make_block(
            "n12",
            "math_number",
            BlockCategory::Math,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::NumberInput {
                name: "NUM".to_owned(),
                value: 12.0,
                min: None,
                max: None,
                step: None,
            }],
        );
        let n8 = make_block(
            "n8",
            "math_number",
            BlockCategory::Math,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::NumberInput {
                name: "NUM".to_owned(),
                value: 8.0,
                min: None,
                max: None,
                step: None,
            }],
        );
        let mut add = make_block(
            "add",
            "math_arithmetic",
            BlockCategory::Math,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::Dropdown {
                name: "OP".to_owned(),
                value: "ADD".to_owned(),
                options: vec![("ADD".to_owned(), "+".to_owned())],
            }],
        );
        add.value_inputs.insert("A".to_owned(), "n12".to_owned());
        add.value_inputs.insert("B".to_owned(), "n8".to_owned());

        let n5 = make_block(
            "n5",
            "math_number",
            BlockCategory::Math,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::NumberInput {
                name: "NUM".to_owned(),
                value: 5.0,
                min: None,
                max: None,
                step: None,
            }],
        );
        let n2 = make_block(
            "n2",
            "math_number",
            BlockCategory::Math,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::NumberInput {
                name: "NUM".to_owned(),
                value: 2.0,
                min: None,
                max: None,
                step: None,
            }],
        );
        let mut sub = make_block(
            "sub",
            "math_arithmetic",
            BlockCategory::Math,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::Dropdown {
                name: "OP".to_owned(),
                value: "MINUS".to_owned(),
                options: vec![("MINUS".to_owned(), "−".to_owned())],
            }],
        );
        sub.value_inputs.insert("A".to_owned(), "n5".to_owned());
        sub.value_inputs.insert("B".to_owned(), "n2".to_owned());

        let mut mul = make_block(
            "mul",
            "math_arithmetic",
            BlockCategory::Math,
            BlockShapeKind::Value,
            40.0,
            40.0,
            vec![BlockField::Dropdown {
                name: "OP".to_owned(),
                value: "MULTIPLY".to_owned(),
                options: vec![("MULTIPLY".to_owned(), "×".to_owned())],
            }],
        );
        mul.value_inputs.insert("A".to_owned(), "add".to_owned());
        mul.value_inputs.insert("B".to_owned(), "sub".to_owned());

        for b in [n12, n8, add, n5, n2, sub] {
            insert_block(&mut ws, b, false);
        }
        insert_block(&mut ws, mul, true);

        // Build Hat -> If(else_if=1, else=true) containing Repeat containing inner If -> Terminal
        let mut hat = make_block(
            "hat",
            "event_when_start",
            BlockCategory::Events,
            BlockShapeKind::Hat,
            320.0,
            30.0,
            vec![BlockField::Label {
                text: "when started".to_owned(),
                text_zh: "当启动时".to_owned(),
            }],
        );
        hat.next = Some("if_outer".to_owned());

        let cond_outer = make_block(
            "cond_outer",
            "logic_boolean",
            BlockCategory::Logic,
            BlockShapeKind::Boolean,
            0.0,
            0.0,
            vec![BlockField::Dropdown {
                name: "BOOL".to_owned(),
                value: "TRUE".to_owned(),
                options: vec![("TRUE".to_owned(), "true".to_owned())],
            }],
        );
        let cond_elseif = make_block(
            "cond_elseif",
            "logic_boolean",
            BlockCategory::Logic,
            BlockShapeKind::Boolean,
            0.0,
            0.0,
            vec![BlockField::Dropdown {
                name: "BOOL".to_owned(),
                value: "FALSE".to_owned(),
                options: vec![("FALSE".to_owned(), "false".to_owned())],
            }],
        );
        let mut inner_if = make_block(
            "if_inner",
            "controls_if",
            BlockCategory::Logic,
            BlockShapeKind::Statement,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "if".to_owned(),
                text_zh: "如果".to_owned(),
            }],
        );
        inner_if.mutator = MutatorState::IfMutator {
            else_if_count: 0,
            has_else: false,
        };
        let inner_stmt = make_block(
            "print_inner",
            "text_print",
            BlockCategory::Text,
            BlockShapeKind::Statement,
            0.0,
            0.0,
            vec![
                BlockField::Label {
                    text: "print".to_owned(),
                    text_zh: "输出".to_owned(),
                },
                BlockField::TextInput {
                    name: "TEXT".to_owned(),
                    value: "hello".to_owned(),
                },
            ],
        );
        inner_if
            .statement_inputs
            .insert("DO0".to_owned(), "print_inner".to_owned());

        let mut rep = make_block(
            "rep",
            "controls_repeat_ext",
            BlockCategory::Loops,
            BlockShapeKind::Statement,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "repeat".to_owned(),
                text_zh: "重复".to_owned(),
            }],
        );
        rep.statement_inputs
            .insert("DO".to_owned(), "if_inner".to_owned());

        let mut else_stmt = make_block(
            "else_stmt",
            "text_print",
            BlockCategory::Text,
            BlockShapeKind::Statement,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "else log".to_owned(),
                text_zh: "否则输出".to_owned(),
            }],
        );
        else_stmt.disabled = true;

        let mut if_outer = make_block(
            "if_outer",
            "controls_if",
            BlockCategory::Logic,
            BlockShapeKind::Statement,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "if".to_owned(),
                text_zh: "如果".to_owned(),
            }],
        );
        if_outer.mutator = MutatorState::IfMutator {
            else_if_count: 1,
            has_else: true,
        };
        if_outer
            .value_inputs
            .insert("IF0".to_owned(), "cond_outer".to_owned());
        if_outer
            .value_inputs
            .insert("IF1".to_owned(), "cond_elseif".to_owned());
        if_outer
            .statement_inputs
            .insert("DO0".to_owned(), "rep".to_owned());
        if_outer
            .statement_inputs
            .insert("ELSE".to_owned(), "else_stmt".to_owned());
        if_outer.next = Some("term".to_owned());

        let term = make_block(
            "term",
            "controls_flow_statements",
            BlockCategory::Loops,
            BlockShapeKind::Terminal,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "break".to_owned(),
                text_zh: "跳出循环".to_owned(),
            }],
        );

        for b in [cond_outer, cond_elseif, inner_stmt, inner_if, rep, else_stmt, if_outer, term] {
            insert_block(&mut ws, b, false);
        }
        insert_block(&mut ws, hat, true);

        ws
    }

    #[test]
    fn aa_contrast_guaranteed_for_all_categories() {
        for cat in BlockCategory::ALL {
            for dark in [false, true] {
                for is_shadow in [false, true] {
                    let (fill, border, shade) = block_surface_colors(cat.color(), is_shadow, dark);
                    assert_eq!(fill.a, 1.0, "{cat:?} fill must be opaque");
                    assert_eq!(border.a, 1.0, "{cat:?} border must be opaque");
                    assert_eq!(shade.a, 1.0, "{cat:?} shade must be opaque");

                    let ink = block_label_ink(fill);
                    let ratio = contrast_ratio(ink, fill);
                    assert!(
                        ratio >= 4.5,
                        "{cat:?} (dark={dark}, shadow={is_shadow}) contrast {ratio:.2} < 4.5"
                    );

                    let (df, db, ds) = disabled_surface_colors(fill, border, shade, dark);
                    assert_eq!(df.a, 1.0);
                    assert_eq!(db.a, 1.0);
                    assert_eq!(ds.a, 1.0);
                    let d_ratio = contrast_ratio(block_label_ink(df), df);
                    assert!(
                        d_ratio >= 4.5,
                        "{cat:?} disabled (dark={dark}, shadow={is_shadow}) contrast {d_ratio:.2} < 4.5"
                    );
                }
            }
            // Bright Events yellow-orange MUST use dark ink.
            if cat == BlockCategory::Events {
                let ink = block_label_ink(cat.color());
                assert!(ink.r < 0.05 && ink.g < 0.05 && ink.b < 0.05);
            }
        }
    }

    #[test]
    fn deep_nesting_expands_without_overlap() {
        let ws = sample_nested_workspace();
        for style in BlocklyRendererStyle::ALL {
            let layout = layout_workspace(&ws, style, false, false);
            let mul = layout.blocks.get("mul").unwrap();
            let add = layout.blocks.get("add").unwrap();
            let sub = layout.blocks.get("sub").unwrap();
            assert!(
                mul.width > add.width + sub.width,
                "parent mul width must enclose both nested arithmetic sub-blocks"
            );
            assert!(mul.height >= add.height.max(sub.height) + ROW_V_PAD * 2.0);
            // Left child must sit strictly left of right child.
            assert!(add.x + add.width <= sub.x, "nested value blocks must not overlap");

            // Statement nesting: if_outer encloses rep which encloses if_inner -> print_inner.
            let hat = layout.blocks.get("hat").unwrap();
            let if_outer = layout.blocks.get("if_outer").unwrap();
            let rep = layout.blocks.get("rep").unwrap();
            let if_inner = layout.blocks.get("if_inner").unwrap();
            let term = layout.blocks.get("term").unwrap();
            assert!((if_outer.y - (hat.y + hat.height)).abs() < 0.01);
            assert!(if_outer.height > rep.height);
            assert!(rep.height > if_inner.height);
            assert!(
                term.y >= if_outer.y + if_outer.height - 0.01,
                "next block must sit strictly below outer C/E block"
            );
            assert!(
                rep.x > if_outer.x && if_inner.x > rep.x,
                "nested statements must indent monotonically"
            );

            // Mutator buttons on controls_if.
            let actions: Vec<&str> = if_outer.mutator_buttons.iter().map(|b| b.action).collect();
            assert_eq!(actions, vec!["+if", "-if", "else"]);

            // Paint order puts deepest children after their parents.
            let pos = |id: &str| layout.paint_order.iter().position(|x| x == id).unwrap();
            assert!(pos("hat") < pos("if_outer"));
            assert!(pos("if_outer") < pos("rep"));
            assert!(pos("rep") < pos("if_inner"));
            assert!(pos("if_inner") < pos("print_inner"));
            assert!(pos("mul") < pos("add"));
            assert!(pos("add") < pos("n12"));

            assert!(layout.world_bounds.is_some());
        }
    }

    #[test]
    fn collapsed_block_renders_compact_pill_with_ellipsis() {
        let mut ws = BlockWorkspace::new();
        let mut b = make_block(
            "c1",
            "controls_if",
            BlockCategory::Logic,
            BlockShapeKind::Statement,
            10.0,
            20.0,
            vec![BlockField::Label {
                text: "if".to_owned(),
                text_zh: "如果".to_owned(),
            }],
        );
        b.mutator = MutatorState::IfMutator {
            else_if_count: 2,
            has_else: true,
        };
        b.collapsed = true;
        b.next = Some("c2".to_owned());
        let c2 = make_block(
            "c2",
            "text_print",
            BlockCategory::Text,
            BlockShapeKind::Statement,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "after".to_owned(),
                text_zh: "之后".to_owned(),
            }],
        );
        insert_block(&mut ws, b, true);
        insert_block(&mut ws, c2, false);

        let expanded = {
            let mut ws2 = ws.clone();
            ws2.get_mut("c1").unwrap().collapsed = false;
            measure_block(&ws2, "c1", BlocklyRendererStyle::Zelos, false, false).unwrap()
        };
        let layout = layout_workspace(&ws, BlocklyRendererStyle::Zelos, false, false);
        let m1 = layout.blocks.get("c1").unwrap();
        let m2 = layout.blocks.get("c2").unwrap();
        assert_eq!(m1.height, COLLAPSED_H);
        assert!(m1.height < expanded.height);
        assert!(m1.mutator_buttons.is_empty());
        assert!((m2.y - (m1.y + m1.height)).abs() < 0.01);
        match &m1.rows[0] {
            MeasuredRow::Inline { fields, .. } => assert!(fields[0].text.contains("...")),
            _ => panic!("expected collapsed inline row"),
        }
    }

    #[test]
    fn all_three_styles_emit_finite_non_degenerate_polygons_and_shapes() {
        let ws = sample_nested_workspace();
        for style in BlocklyRendererStyle::ALL {
            for dark in [false, true] {
                let layout = layout_workspace(&ws, style, false, dark);
                for m in layout.blocks.values() {
                    let poly = build_block_outline_polygon(m, style);
                    assert!(
                        poly.len() >= 3,
                        "{style:?} block {} has < 3 vertices",
                        m.id
                    );
                    for p in &poly {
                        assert!(p[0].is_finite() && p[1].is_finite());
                    }
                    let area = signed_polygon_area(&poly).abs();
                    assert!(area > 10.0, "{style:?} block {} degenerate area {area}", m.id);
                    assert_eq!(m.body_fill.a, 1.0);
                    assert_eq!(m.border_color.a, 1.0);
                    assert_eq!(m.bottom_shade.a, 1.0);
                }

                for zoom in [0.4_f32, 1.0, 2.0] {
                    let vp = BlockViewport {
                        pan_x: 16.0,
                        pan_y: 20.0,
                        zoom,
                    };
                    let _ = paint_grid_background([800.0, 600.0], vp, dark);
                    let overlay = PaintOverlayState {
                        selected_id: Some("if_outer".to_owned()),
                        hovered_id: Some("rep".to_owned()),
                        dragging_ids: vec!["mul".to_owned()],
                        active_exec_id: Some("print_inner".to_owned()),
                        snap_candidate: Some(SnapCandidate {
                            moving_block_id: "mul".to_owned(),
                            target_block_id: "if_outer".to_owned(),
                            target_kind: SnapTargetKind::Previous,
                            distance: 10.0,
                            ghost_pos: [320.0, 120.0],
                            ghost_size: [140.0, NOTCH_DEPTH],
                        }),
                    };
                    let _ = paint_workspace(&ws, &layout, vp, style, dark, &overlay);
                }
            }
        }

        // Verify the 3 styles actually produce distinct silhouette vertex geometry.
        let mut mul_polys = Vec::new();
        for style in BlocklyRendererStyle::ALL {
            let layout = layout_workspace(&ws, style, false, false);
            let m = layout.blocks.get("mul").unwrap();
            let poly = build_block_outline_polygon(m, style);
            assert!(poly.len() >= 3);
            mul_polys.push(poly);
        }
        assert_ne!(mul_polys[0], mul_polys[1]);
        assert_ne!(mul_polys[1], mul_polys[2]);
        assert_ne!(mul_polys[0], mul_polys[2]);
    }

    #[test]
    fn mutator_buttons_and_cjk_width_expansion() {
        let mut ws = BlockWorkspace::new();
        let mut list_b = make_block(
            "list_b",
            "lists_create_with",
            BlockCategory::Lists,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "list".to_owned(),
                text_zh: "创建列表".to_owned(),
            }],
        );
        list_b.mutator = MutatorState::ListCreateMutator { item_count: 2 };
        let mut join_b = make_block(
            "join_b",
            "text_join",
            BlockCategory::Text,
            BlockShapeKind::Value,
            0.0,
            60.0,
            vec![BlockField::Label {
                text: "join".to_owned(),
                text_zh: "拼接".to_owned(),
            }],
        );
        join_b.mutator = MutatorState::TextJoinMutator { item_count: 0 };
        let mut proc_b = make_block(
            "proc_b",
            "procedures_defreturn",
            BlockCategory::Functions,
            BlockShapeKind::Hat,
            0.0,
            120.0,
            vec![BlockField::Label {
                text: "fn".to_owned(),
                text_zh: "函数定义".to_owned(),
            }],
        );
        proc_b.mutator = MutatorState::ProcedureMutator {
            params: vec!["val".to_owned()],
        };
        insert_block(&mut ws, list_b, true);
        insert_block(&mut ws, join_b, true);
        insert_block(&mut ws, proc_b, true);

        let en = layout_workspace(&ws, BlocklyRendererStyle::Zelos, false, false);
        let zh = layout_workspace(&ws, BlocklyRendererStyle::Zelos, true, false);
        let list_m = en.blocks.get("list_b").unwrap();
        let join_m = en.blocks.get("join_b").unwrap();
        let proc_m = en.blocks.get("proc_b").unwrap();
        assert_eq!(
            list_m.mutator_buttons.iter().map(|b| b.action).collect::<Vec<_>>(),
            vec!["+item", "-item"]
        );
        assert_eq!(
            join_m.mutator_buttons.iter().map(|b| b.action).collect::<Vec<_>>(),
            vec!["+item"]
        );
        assert_eq!(
            proc_m.mutator_buttons.iter().map(|b| b.action).collect::<Vec<_>>(),
            vec!["+param", "-param"]
        );
        assert!(
            zh.blocks.get("list_b").unwrap().width > list_m.width,
            "CJK label should allocate wider horizontal bounds than short ASCII label"
        );
    }

    #[test]
    fn hit_test_priority_mutator_field_nested_child_parent() {
        let ws = sample_nested_workspace();
        let layout = layout_workspace(&ws, BlocklyRendererStyle::Zelos, false, false);

        // Mutator button beats block body.
        let if_outer = layout.blocks.get("if_outer").unwrap();
        let btn = &if_outer.mutator_buttons[0];
        let btn_pt = [
            if_outer.x + btn.rect[0] + btn.rect[2] * 0.5,
            if_outer.y + btn.rect[1] + btn.rect[3] * 0.5,
        ];
        assert_eq!(
            hit_test(&layout, btn_pt),
            Some(HitTarget::MutatorButton {
                block_id: "if_outer".to_owned(),
                action: "+if".to_owned(),
            })
        );

        // Editable field on deepest nested child beats both child and parent bodies.
        let n12 = layout.blocks.get("n12").unwrap();
        let field = match &n12.rows[0] {
            MeasuredRow::Inline { fields, .. } => &fields[0],
            _ => panic!("expected inline row"),
        };
        let field_pt = [
            n12.x + field.rect[0] + field.rect[2] * 0.5,
            n12.y + field.rect[1] + field.rect[3] * 0.5,
        ];
        assert_eq!(
            hit_test(&layout, field_pt),
            Some(HitTarget::Field {
                block_id: "n12".to_owned(),
                field_index: 0,
                name: "NUM".to_owned(),
            })
        );

        // Nested child body corner beats enclosing parent body.
        let add = layout.blocks.get("add").unwrap();
        let add_pt = [add.x + 2.0, add.y + 2.0];
        assert_eq!(
            hit_test(&layout, add_pt),
            Some(HitTarget::BlockBody {
                block_id: "add".to_owned(),
            })
        );

        // Open mouth empty space below nested child passes through (None).
        let (mouth_y, mouth_h, indent_x) = if_outer
            .rows
            .iter()
            .find_map(|r| match r {
                MeasuredRow::StatementMouth {
                    mouth_y,
                    mouth_h,
                    indent_x,
                    ..
                } => Some((*mouth_y, *mouth_h, *indent_x)),
                MeasuredRow::Inline { .. } => None,
            })
            .unwrap();
        let mouth_air_pt = [
            if_outer.x + indent_x + 20.0,
            if_outer.y + mouth_y + mouth_h - 3.0,
        ];
        assert_eq!(hit_test(&layout, mouth_air_pt), None);
    }

    #[test]
    fn find_nearest_snap_skips_descendants_and_enforces_types() {
        let mut ws = BlockWorkspace::new();
        let mut if_b = make_block(
            "if_b",
            "controls_if",
            BlockCategory::Logic,
            BlockShapeKind::Statement,
            100.0,
            100.0,
            vec![BlockField::Label {
                text: "if".to_owned(),
                text_zh: "如果".to_owned(),
            }],
        );
        if_b.mutator = MutatorState::IfMutator {
            else_if_count: 0,
            has_else: false,
        };
        let child_stmt = make_block(
            "child_stmt",
            "text_print",
            BlockCategory::Text,
            BlockShapeKind::Statement,
            0.0,
            0.0,
            vec![BlockField::Label {
                text: "child".to_owned(),
                text_zh: "子".to_owned(),
            }],
        );
        if_b.statement_inputs
            .insert("DO0".to_owned(), "child_stmt".to_owned());

        let num_b = make_block(
            "num_b",
            "math_number",
            BlockCategory::Math,
            BlockShapeKind::Value,
            20.0,
            20.0,
            vec![BlockField::NumberInput {
                name: "NUM".to_owned(),
                value: 42.0,
                min: None,
                max: None,
                step: None,
            }],
        );
        let bool_b = make_block(
            "bool_b",
            "logic_boolean",
            BlockCategory::Logic,
            BlockShapeKind::Boolean,
            20.0,
            80.0,
            vec![BlockField::Dropdown {
                name: "BOOL".to_owned(),
                value: "TRUE".to_owned(),
                options: vec![("TRUE".to_owned(), "true".to_owned())],
            }],
        );
        let loose_stmt = make_block(
            "loose_stmt",
            "text_print",
            BlockCategory::Text,
            BlockShapeKind::Statement,
            400.0,
            100.0,
            vec![BlockField::Label {
                text: "snap me".to_owned(),
                text_zh: "吸附".to_owned(),
            }],
        );

        insert_block(&mut ws, child_stmt, false);
        insert_block(&mut ws, if_b, true);
        insert_block(&mut ws, num_b, true);
        insert_block(&mut ws, bool_b, true);
        insert_block(&mut ws, loose_stmt, true);

        let mut layout = layout_workspace(&ws, BlocklyRendererStyle::Zelos, false, false);
        // Phase 0 stub catalog returns no `BlockDefinition` for `math_number`; explicitly stamp
        // its `Number` output check to verify `find_nearest_snap_with` enforces `ValueCheck` too.
        layout.blocks.get_mut("num_b").unwrap().output_check = Some(ValueCheck::Number);
        let if_slot_anchor = layout
            .anchors
            .iter()
            .find(|a| {
                a.block_id == "if_b"
                    && matches!(&a.kind, SnapTargetKind::ValueInput { name, .. } if name == "IF0")
            })
            .unwrap();

        let allow_all = |_: &str, _: &str, _: &str| true;
        let allow_next = |_: &str, _: &str| true;
        let preds = SnapPredicates {
            can_value: &allow_all,
            can_next: &allow_next,
            can_statement: &allow_all,
        };

        // Number block must NOT snap into Boolean IF0 slot.
        let num_snap = find_nearest_snap_with(
            &ws,
            &layout,
            "num_b",
            [if_slot_anchor.world_pos[0], if_slot_anchor.world_pos[1] - 14.0],
            40.0,
            preds,
        );
        assert!(num_snap.is_none());

        // Boolean block MUST snap into Boolean IF0 slot.
        let bool_snap = find_nearest_snap_with(
            &ws,
            &layout,
            "bool_b",
            [if_slot_anchor.world_pos[0], if_slot_anchor.world_pos[1] - 14.0],
            40.0,
            preds,
        )
        .unwrap();
        assert_eq!(bool_snap.target_block_id, "if_b");
        assert!(matches!(
            bool_snap.target_kind,
            SnapTargetKind::ValueInput { ref name, check: ValueCheck::Boolean } if name == "IF0"
        ));

        // Moving `if_b` over its own nested `child_stmt` must NEVER snap to itself or descendant.
        let child_m = layout.blocks.get("child_stmt").unwrap();
        let self_snap = find_nearest_snap_with(
            &ws,
            &layout,
            "if_b",
            [child_m.x, child_m.y + child_m.height],
            60.0,
            preds,
        );
        assert!(self_snap.is_none());

        // Loose statement near DO0 mouth snaps cleanly.
        let mouth_anchor = layout
            .anchors
            .iter()
            .find(|a| {
                a.block_id == "if_b"
                    && matches!(&a.kind, SnapTargetKind::StatementMouth { name } if name == "DO0")
            })
            .unwrap();
        let stmt_snap = find_nearest_snap_with(
            &ws,
            &layout,
            "loose_stmt",
            [mouth_anchor.world_pos[0] - NOTCH_X + 6.0, mouth_anchor.world_pos[1] + 5.0],
            40.0,
            preds,
        )
        .unwrap();
        assert_eq!(stmt_snap.target_block_id, "if_b");
        assert!(matches!(
            stmt_snap.target_kind,
            SnapTargetKind::StatementMouth { ref name } if name == "DO0"
        ));

        // Real `ws.can_connect_*` allows Boolean -> IF0 and rejects Number -> IF0 and cycles.
        let real_bool_snap = find_nearest_snap(
            &ws,
            &layout,
            "bool_b",
            [if_slot_anchor.world_pos[0], if_slot_anchor.world_pos[1] - 14.0],
            40.0,
        )
        .expect("real model allows Boolean into IF0");
        assert_eq!(real_bool_snap.target_block_id, "if_b");
        assert!(
            find_nearest_snap(
                &ws,
                &layout,
                "num_b",
                [if_slot_anchor.world_pos[0], if_slot_anchor.world_pos[1] - 14.0],
                40.0,
            )
            .is_none(),
            "real model rejects Number into Boolean IF0"
        );
        assert!(
            find_nearest_snap(
                &ws,
                &layout,
                "if_b",
                [child_m.x, child_m.y + child_m.height],
                60.0,
            )
            .is_none(),
            "real model rejects self/descendant cycle snap"
        );
    }

    #[test]
    fn compute_fit_viewport_centers_and_clamps_zoom() {
        let mut layout = WorkspaceLayout::default();
        assert_eq!(
            compute_fit_viewport(&layout, 800.0, 600.0),
            BlockViewport::default()
        );

        layout.world_bounds = Some([100.0, 50.0, 400.0, 300.0]);
        let vp = compute_fit_viewport(&layout, 800.0, 600.0);
        assert!((FIT_MIN_ZOOM..=FIT_MAX_ZOOM).contains(&vp.zoom));
        let center_screen = vp.world_to_screen([300.0, 200.0]);
        assert!((center_screen[0] - 400.0).abs() < 1.0);
        assert!((center_screen[1] - 300.0).abs() < 1.0);

        // Extremely huge workspace clamps to FIT_MIN_ZOOM (0.65) and pins top-left inside margin.
        layout.world_bounds = Some([0.0, 0.0, 10000.0, 10000.0]);
        let huge_vp = compute_fit_viewport(&layout, 600.0, 400.0);
        assert_eq!(huge_vp.zoom, FIT_MIN_ZOOM);
        let top_left = huge_vp.world_to_screen([0.0, 0.0]);
        assert!(top_left[0] >= 16.0 && top_left[1] >= 16.0);

        // Tiny workspace clamps to FIT_MAX_ZOOM (1.05).
        layout.world_bounds = Some([0.0, 0.0, 20.0, 20.0]);
        assert_eq!(compute_fit_viewport(&layout, 800.0, 600.0).zoom, FIT_MAX_ZOOM);
    }

    #[test]
    fn fit_viewport_fibonacci_and_smart_temp_zoom_ranges() {
        use crate::blockly::model::BlocklyPreset;
        use crate::blockly::presets::load_preset;

        for is_zh in [false, true] {
            let fib = load_preset(BlocklyPreset::FibonacciAlgorithm, is_zh);
            let fib_lay = layout_workspace(&fib, BlocklyRendererStyle::Zelos, is_zh, false);
            for (cw, ch) in [(760.0, 560.0), (680.0, 540.0), (1140.0, 770.0), (960.0, 700.0)] {
                let vp = compute_fit_viewport(&fib_lay, cw, ch);
                assert!(
                    (FIT_MIN_ZOOM..=FIT_MAX_ZOOM).contains(&vp.zoom),
                    "Fibonacci zoom {} out of [{FIT_MIN_ZOOM}, {FIT_MAX_ZOOM}] at {cw}x{ch} (zh={is_zh})",
                    vp.zoom
                );
                assert!(
                    (0.90..=1.05).contains(&vp.zoom),
                    "Fibonacci should open in 0.90..=1.05, got {} at {cw}x{ch} (zh={is_zh})",
                    vp.zoom
                );
            }

            let temp = load_preset(BlocklyPreset::SmartTempController, is_zh);
            let temp_lay = layout_workspace(&temp, BlocklyRendererStyle::Zelos, is_zh, false);
            let [bx, by, _, _] = temp_lay.world_bounds.expect("SmartTemp world bounds");
            for (cw, ch) in [(1140.0, 770.0), (960.0, 700.0)] {
                let vp = compute_fit_viewport(&temp_lay, cw, ch);
                assert!(
                    (0.75..=0.90).contains(&vp.zoom),
                    "SmartTemp focus/tall zoom should be 0.75..=0.90, got {} at {cw}x{ch} (zh={is_zh})",
                    vp.zoom
                );
                assert!(vp.world_to_screen([bx, by])[1] >= 12.0);
            }
            for (cw, ch) in [(760.0, 560.0), (680.0, 540.0)] {
                let vp = compute_fit_viewport(&temp_lay, cw, ch);
                assert!(
                    (FIT_MIN_ZOOM..=FIT_MAX_ZOOM).contains(&vp.zoom),
                    "SmartTemp doc zoom {} out of range at {cw}x{ch} (zh={is_zh})",
                    vp.zoom
                );
                assert!(
                    vp.world_to_screen([bx, by])[1] >= 12.0,
                    "SmartTemp top hat block must remain visible at {cw}x{ch} (zh={is_zh})"
                );
            }
        }
    }

    #[test]
    fn snug_pill_width_sizing_and_shadow_balance() {
        let plus_field = BlockField::Dropdown {
            name: "OP".to_owned(),
            value: "ADD".to_owned(),
            options: vec![("ADD".to_owned(), "+".to_owned())],
        };
        let a_field = BlockField::Variable {
            name: "VAR".to_owned(),
            var_name: "a".to_owned(),
        };
        let b_field = BlockField::Variable {
            name: "VAR".to_owned(),
            var_name: "b".to_owned(),
        };
        let next_field = BlockField::Variable {
            name: "VAR".to_owned(),
            var_name: "next_val".to_owned(),
        };

        let (_, w_plus, _, _) = field_dimensions(&plus_field, false);
        let (_, w_a, _, _) = field_dimensions(&a_field, false);
        let (_, w_b, _, _) = field_dimensions(&b_field, false);
        let (_, w_next, _, _) = field_dimensions(&next_field, false);

        for (lbl, w) in [("+", w_plus), ("a", w_a), ("b", w_b)] {
            assert!(
                (36.0..=42.0).contains(&w),
                "pill `{lbl}` world width {w:.2} should stay snug inside 36..=42"
            );
            assert!(
                w_next - w >= 25.0,
                "`next_val` ({w_next:.2}) must be clearly wider than `{lbl}` ({w:.2})"
            );
        }
        assert!(
            w_next <= estimate_text_width("next_val", FONT_SIZE) + 28.0,
            "`next_val` pill width {w_next:.2} has excessive slack"
        );

        let mut ws = BlockWorkspace::new();
        let mut sh_num = make_block(
            "sh0",
            "math_number",
            BlockCategory::Math,
            BlockShapeKind::Value,
            0.0,
            0.0,
            vec![BlockField::NumberInput {
                name: "NUM".to_owned(),
                value: 0.0,
                min: None,
                max: None,
                step: None,
            }],
        );
        sh_num.is_shadow = true;
        insert_block(&mut ws, sh_num, true);

        for style in BlocklyRendererStyle::ALL {
            let m = measure_block(&ws, "sh0", style, false, false).expect("shadow num metrics");
            assert_eq!(m.height, 28.0, "shadow number pill height in {style:?}");
            assert!(
                m.width <= 54.0,
                "shadow number pill width {:.2} too wide in {style:?}",
                m.width
            );
        }

        let colour_field = BlockField::Colour {
            name: "COLOUR".to_owned(),
            hex: "#FF4D4F".to_owned(),
        };
        let (_, w_colour, _, _) = field_dimensions(&colour_field, false);
        assert!(
            w_colour >= 80.0,
            "colour pill `#FF4D4F` width {w_colour:.2} must fit swatch dot + mono hex without ellipsis"
        );
    }

    #[test]
    fn scaled_label_box_width_prevents_premature_truncation_across_zooms() {
        let labels = [
            "当启动时",
            "设置",
            "重复",
            "执行",
            "追加到列表",
            "元素",
            "打印",
            "when started",
            "next_val",
        ];
        let zooms = [0.4_f32, 0.54, 1.0, 1.4, 2.0];
        let mut prev_font = 0.0_f32;
        for z in zooms {
            let font_sz = scaled_label_font_size(z);
            assert!(font_sz >= 6.0, "label font at zoom={z} fell below 6.0px: {font_sz}");
            assert!(font_sz >= prev_font, "label font must scale monotonically with zoom");
            prev_font = font_sz;
            for lbl in labels {
                let world_w = estimate_text_width(lbl, FONT_SIZE) + 4.0;
                let box_w = scaled_label_box_width(lbl, world_w, z);
                let needed = estimate_text_width(lbl, font_sz);
                assert!(
                    box_w >= needed + 3.5,
                    "label `{lbl}` at zoom={z} box_w={box_w:.2} < needed+3.5 ({:.2})",
                    needed + 3.5
                );
            }
        }
    }
}
