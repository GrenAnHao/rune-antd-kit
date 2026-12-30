//! Flagship visual block programming editor (`BlocklyWorkspace`) aligned with
//! `RaspberryPiFoundation/blockly`.

pub mod codegen;
pub mod model;
pub mod presets;
pub mod renderer;
pub mod runtime;
pub mod workspace;

pub use codegen::generate_code;
pub use model::{
    BlockCategory, BlockDefinition, BlockField, BlockInstance, BlockRowSpec, BlockShapeKind,
    BlockWorkspace, BlocklyJsonBlocksSection, BlocklyJsonConnection, BlocklyJsonDocument,
    BlocklyJsonInput, BlocklyJsonNode, BlocklyPreset, BlocklyRendererStyle, BlocklyVariableDef,
    CodeTarget, ConnectionKind, DeletedSubtree, MutatorAction, MutatorState, RowSegment,
    ValueCheck,
};
pub use presets::{block_catalog, catalog_by_category, find_definition, load_preset};
pub use renderer::{
    BlockMetrics, BlockViewport, ConnectionAnchor, FIT_MAX_ZOOM, FIT_MIN_ZOOM, FieldBox, HitTarget,
    MeasuredRow, MeasuredValueSlot, MutatorButtonBox, PaintOverlayState, SnapCandidate,
    SnapTargetKind, WorkspaceLayout, block_label_ink, block_surface_colors,
    build_block_outline_polygon, build_single_block_preview_scene, compute_fit_viewport,
    compute_fit_viewport_with_insets, compute_preview_viewport, find_nearest_snap, hit_test,
    layout_workspace, measure_block, opaque_over, paint_grid_background,
    paint_single_block_preview, paint_workspace, scaled_field_chevron_font_size,
    scaled_field_font_size, scaled_field_gap, scaled_field_line_height, scaled_field_padding_x,
    scaled_label_box_width, scaled_label_font_size, scaled_label_line_height,
    scaled_mutator_font_size, scaled_mutator_line_height,
};
pub use runtime::{BlocklyRuntime, BlocklyValue, HardwareState, RuntimeStatus, StepResult};
pub use workspace::{
    BlocklyController, BlocklyPart, BlocklyPresetChangeFn, BlocklyRendererChangeFn,
    BlocklyWorkspace, BlocklyWorkspaceChangeFn, InspectorTab,
};
