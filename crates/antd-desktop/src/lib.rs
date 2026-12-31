//! `antd-desktop`: Native desktop widget suite for `antd-rune`.
//!
//! This crate implements desktop-first productivity components (custom window chrome,
//! pointer-anchored context menus, scoped shortcut registry, command palette, native host-backed
//! file/folder pickers, virtual data grid, and split/dock workspace) using only core foundation
//! layers (`antd-tokens` and `antd-primitives`) without depending on `antd-widgets`.
//!
//! All built-in UI strings, tooltips, accessibility labels, and count formatters are driven lazily
//! through [`DesktopLocale`] (via [`UiCtx::locale_ext`](antd_primitives::UiCtx::locale_ext)), with
//! automatic `en-US` / `zh-CN` derivation and full override support through
//! [`AntLocale::with_ext`](antd_tokens::AntLocale::with_ext) and
//! [`ConfigProvider::locale`](antd_tokens::ConfigProvider::locale).

#![forbid(unsafe_code)]

mod action_button;
#[cfg(feature = "ai")]
pub mod ai;
pub mod audio_waveform;
pub mod blockly;
#[cfg(feature = "charts")]
pub mod charts;
pub mod command_palette;
pub mod compare_slider;
pub mod confetti_cannon;
pub mod context_menu;
pub mod data_grid;
#[cfg(feature = "devtools")]
pub mod devtools;
pub mod dock;
pub mod file_picker;
pub mod floating_block;
pub(crate) mod inline_controls;
#[cfg(feature = "brand-icons")]
pub mod brand_icons;
#[cfg(feature = "industrial")]
pub mod industrial;
pub mod locale;
pub mod magnifier;
pub mod markdown;
pub mod mermaid;
#[cfg(feature = "node-graph")]
pub mod node_graph;
pub mod prelude;
pub mod preview_slider;
pub mod property_grid;
pub mod ribbon;
pub mod screenshot;
pub mod shortcuts;
#[cfg(feature = "signal")]
pub mod signal;
pub mod time_bar;
pub mod video_player;
pub mod window_chrome;

#[cfg(feature = "ai")]
pub use ai::{
    ActionIcon, ActionIconPart, ActionIconPressFn, ActionIconSize, ActionIconVariant,
    ChatActionsVisibility, ChatAttachment, ChatAttachmentChip, ChatBubble, ChatBubblePart,
    ChatCitationClickFn, ChatComposer, ChatComposerPart, ChatContent, ChatFeedback, ChatInput,
    ChatItem, ChatLayout, ChatList, ChatListEntry, ChatListPart, ChatMessageAction,
    ChatMessageActionFn, ChatRemoveAttachmentFn, ChatRole, ChatSendFn, ChatStopFn, CodeBlock,
    DraggablePanel, DraggablePanelPart, DraggablePanelPlacement, EditableText,
    EditableTextCommitFn, EditableTextEditingChangeFn, EditableTextPart, EditableTextTrigger,
    ModelBadge, ModelBadgePart, PanelExpandChangeFn, PanelSizeChangeFn, PromptCard, PromptChip,
    PromptSelectFn, PromptSuggestions, PromptSuggestionsPart, SearchBar, SearchBarChangeFn,
    SearchBarPart, SideNav, SideNavItem, SideNavPart, SideNavSelectFn, Snippet, SnippetPart,
    ThinkingExpandFn, ThinkingPanel, ThinkingPanelPart, ThoughtChain, ThoughtChainPart,
    ThoughtStep, ThoughtStepStatus, TokenStatus, TokenTag, TokenTagMode, TokenTagPart,
    TokenTagStyle, WelcomeActionFn, WelcomeBanner, WelcomeBannerPart, WelcomeQuickAction,
    estimate_tokens, ensure_aa_contrast, format_compact_tokens, format_duration_ms,
};
pub use audio_waveform::{
    AudioCueAddFn, AudioCueMarker, AudioCueSelectFn, AudioLoopToggleFn, AudioPlayToggleFn,
    AudioSeekFn, AudioSelectionFn, AudioViewportFn, AudioWaveform, AudioWaveformChannelLayout,
    AudioWaveformMode, AudioWaveformPart, AudioWaveformRegion, AudioWaveformSource,
};
pub use blockly::{
    BlockCategory, BlockDefinition, BlockField, BlockInstance, BlockMetrics, BlockRowSpec,
    BlockShapeKind, BlockViewport, BlockWorkspace, BlocklyController, BlocklyJsonBlocksSection,
    BlocklyJsonConnection, BlocklyJsonDocument, BlocklyJsonInput, BlocklyJsonNode, BlocklyPart,
    BlocklyPreset, BlocklyPresetChangeFn, BlocklyRendererChangeFn, BlocklyRendererStyle,
    BlocklyRuntime, BlocklyValue, BlocklyVariableDef, BlocklyWorkspace, BlocklyWorkspaceChangeFn,
    CodeTarget, ConnectionAnchor, ConnectionKind, DeletedSubtree, FieldBox, HardwareState,
    HitTarget, InspectorTab, MeasuredRow, MeasuredValueSlot, MutatorAction, MutatorButtonBox,
    MutatorState, PaintOverlayState, RowSegment, RuntimeStatus, SnapCandidate, SnapTargetKind,
    StepResult, ValueCheck, WorkspaceLayout, block_catalog, block_label_ink, block_surface_colors,
    build_block_outline_polygon, catalog_by_category,
    compute_fit_viewport as compute_blockly_fit_viewport, find_definition,
    find_nearest_snap, generate_code, hit_test, layout_workspace, load_preset, measure_block,
    opaque_over, paint_grid_background, paint_single_block_preview, paint_workspace,
};
pub use command_palette::{CommandPalette, CommandSpec, FuzzyMatch, fuzzy_match_score};
pub use compare_slider::{CompareChangeFn, CompareOrientation, CompareSlider, CompareSliderPart};
pub use confetti_cannon::{
    ConfettiCannon, ConfettiCannonContainer, ConfettiCannonPart, ConfettiEmitterSpec,
    ConfettiOptions, ConfettiShape, default_confetti_colors,
};
pub use context_menu::{
    ContextMenu, ContextMenuActionFn, ContextMenuArea, ContextMenuCheckFn, ContextMenuExt,
    ContextMenuItem, ContextMenuOpenFn, ContextMenuPart, ContextMenuSelectFn, StandardEditAction,
};
pub use data_grid::{
    A1Coord, ActiveRowEdit, CheckTriState, DataGridPart, FilterBuilderNode, FilterBuilderOp,
    FormulaError, FormulaSuggestion, GridActiveChart, GridAggEditDistributeFn,
    GridAggEditStrategy, GridAggFunc, GridAggregation, GridAlign, GridAsyncFlushedFn,
    GridAutoGroupColumnDef, GridAutoSizeStrategy, GridBatchEdit, GridBatchLifecycleFn,
    GridBlankFilterPolicy, GridBodyScrollFn, GridCellChange, GridCellChangeFn,
    GridCellClickEvent, GridCellClickFn, GridCellDataType, GridCellEditEvent, GridCellEditEventFn,
    GridCellEditRequest, GridCellEditRequestFn, GridCellEditorKind, GridCellRange, GridCellRender,
    GridCellSelectionChangeFn, GridCellStyle, GridCellStyleFn, GridCellValidator, GridCellValue,
    GridChartEvent, GridChartEventFn, GridChartEventKind, GridChartKind, GridChartModel,
    GridChartSeries, GridClipboardCellHook, GridColSpanFn, GridColumn, GridColumnEditorSelector,
    GridColumnGroup, GridColumnGroupInfo, GridColumnGroupShow, GridColumnInfo,
    GridColumnReorderFn, GridColumnResizeFn, GridColumnSchema, GridColumnState,
    GridColumnStateEntry, GridColumnVisibleFn, GridContextMenuItemsFn, GridCopyFn, GridCustomAggFn,
    GridCustomSortFn, GridDataTypeDef, GridDateEditorSpec, GridDefaultColDef,
    GridDefaultColGroupDef, GridDetailGridInfo, GridDetailHeightFn, GridDetailRenderFn,
    GridEditSource, GridEditType, GridEditableFn, GridEditorOption, GridXlsxExportOptions,
    GridXlsxSheet, GridExportCsvFn, GridExportXlsxFn, GridExportPdfFn,
    GridExternalFilterPassFn, GridExternalFilterPresentFn, GridFillHandleDirection,
    GridFilterChangeFn, GridFilterCondition, GridFilterFn, GridFilterLogic, GridFilterOption,
    GridFilterType, GridFindChangeFn, GridFindMatch, GridFindOptions, GridFindState,
    GridFindTextFn, GridFormula, GridFormulaColumn, GridFormulaValue, GridFullWidthPredicate,
    GridGrandTotalPosition, GridGroupConfig, GridGroupDisplayType, GridGroupOpenedFn,
    GridGroupSelects, GridHandle, GridHeaderValueGetter, GridInfiniteEntry, GridInfiniteFetchFn,
    GridInfiniteFilterModel, GridInfiniteGroup, GridInfiniteGroupedFetchFn,
    GridInfiniteGroupedResponse, GridInfiniteRequest, GridInfiniteResponse, GridInfiniteStats,
    GridKeyCreator, GridLargeTextEditorSpec, GridLoseFocusPolicy, GridMainMenuItemsFn,
    GridMultiFilter, GridMutableRows, GridNavDecision, GridNavigateCellFn, GridNavigateCellParams,
    GridNote, GridNoteChangeFn, GridNoteTrigger, GridNullsOrder, GridNumberEditorSpec,
    GridNumericFn, GridPaginationChangeFn, GridPanelTab, GridPasteError, GridPasteErrorsFn,
    GridPdfExportOptions, GridPdfExportResult, GridPdfFont, GridPin, GridPinChangeFn,
    GridPinnedRow, GridPinnedRowChangeFn, GridPivotField, GridPivotResult, GridPivotRow,
    GridPivotSpec, GridPivotValue, GridPostSortFn, GridQuickFilterTextFn, GridRowClickEvent,
    GridRowClickFn, GridRowDisabledFn, GridRowDropZone, GridRowEditEventFn, GridRowGroupChangeFn,
    GridRowGroupPanelShow, GridRowHeightFn, GridRowKeyFn, GridRowMasterFn, GridRowNode,
    GridRowPin, GridRowPinFn, GridRowReorderFn, GridRowSelection, GridRowSpanFn, GridRowStyleFn,
    GridRows, GridSchema, GridScrollAlign, GridScrollTarget, GridSelectAllScope,
    GridSelectionChangeFn, GridSelectionSnapshot, GridSelectionUpdate, GridServerFindFn,
    GridSideBarPanel, GridSortChangeFn, GridSortOrder, GridSortState, GridSorter, GridState,
    GridStateUpdatedFn, GridStatusBarItem, GridStoreRefreshedFn, GridStoreState,
    GridSuppressKeyboardFn, GridTextFn, GridToolbarAlign, GridToolbarBuiltin, GridToolbarButton,
    GridToolbarItem, GridTotalRowPosition, GridTransaction, GridTransactionResult,
    GridTreeFilterMode, GridTreeMode, GridTreeMoveFn, GridTreeParentFn, GridUndoAction,
    GridValueEquals, GridValueFormatter, GridValueGetter, GridValueParser, GridValueSetter,
    GridViewportFeed, GridVisualCell, SafeRegex, SelectionAgg, VirtualDataGrid, add_cell_range,
    advanced_filter_matches, apply_grid_state, apply_server_side_transaction, batch_edits,
    build_pivot, build_sparkline_bars_live, build_sparkline_bars_shader, cancel_batch_edit,
    cell_ranges, clear_range_selection, clear_undo_redo_stacks, close_grid_chart,
    commit_batch_edit, compute_auto_fit_width, copy_selection_to_host, create_range_chart,
    data_grid_has_active_projection, default_parse_value, dispatch_row_drop_to_zone,
    ensure_column_visible, ensure_row_visible, estimate_text_width, estimate_wrapped_row_height,
    evaluate_formula, evaluate_formula_dag, export_xlsx_multi_sheet, extract_referenced_ranges,
    find_active_match, find_clear_active, find_go_to, find_next, find_previous, find_refresh,
    find_set_options, find_set_search_value, find_state, find_total_matches,
    flash_transaction_cells, flatten_nested_tree, get_advanced_filter, get_note,
    grid_row_element_key, grid_row_key_prefix, infer_data_type,
    infinite_refresh, infinite_stats, is_batch_editing, is_column_group_opened, is_copy_shortcut,
    is_formula_text, is_pivot_mode, notify_rows_changed, pagination_current_page,
    pagination_go_to_next_page, pagination_go_to_page, pagination_go_to_previous_page,
    pagination_page_size, pagination_set_page_size, pagination_total_pages, parse_iso_date,
    redo_cell_editing, redo_stack_size, refresh_notes, refresh_server_side, render_grid_chart,
    retry_server_side_loads, revert_batch_edit, row_group_columns, serialize_selection_tsv,
    set_advanced_filter, set_cell_ranges, set_column_group_opened, set_note, set_pivot_columns,
    set_pivot_mode, set_row_group_columns, set_value_columns, snapshot_column_state,
    snapshot_grid_state, start_batch_edit, suggest_formula_completions, undo_cell_editing,
    undo_stack_size, validate_advanced_filter, validate_formula,
};
pub use dock::{
    DockPanel, DockPanelPart, DockTab, DockTabState, SashDragStep, SplitAxis, SplitWorkspace,
    SplitWorkspacePart, TabReorderFn, WorkspaceNode, apply_sash_drag_step,
    effective_split_ratios, normalize_ratios, snap_threshold,
};
pub use file_picker::{
    DirectoryPicker, DropHoverState, FileDropZone, FilePicker, PathInput, PathPickerMode,
    PickerValidationError, normalize_path, normalize_path_str,
};
#[cfg(feature = "industrial")]
pub use industrial::{
    AlarmAckFn, AlarmBanner, AlarmBannerPart, AlarmClearFn, AlarmEntry, AlarmSeverity,
    AlarmSilenceFn, AnalogMultimeter, AnalogMultimeterPart, AttitudeIndicator,
    AttitudeIndicatorPart, BargraphMeter, BargraphMeterPart, BargraphOrientation, BitAccess,
    BitOrder, BitRegister, BitRegisterPart, BitToggleFn, BitWidth, BreakerChangeFn, BreakerLotoFn,
    BreakerState, CircuitBreaker, CircuitBreakerPart, CompassHeading, CompassHeadingPart,
    DialGauge, DialGaugePart, DialGaugeStyle, DigitalReadout, DigitalReadoutPart, EStopButton,
    EStopChangeFn, EStopPart, EStopTravelFn, FaderChangeFn, FaderOrientation, FlowDirection,
    GaugeBand, HeadingBugChangeFn, KeyInsertedFn, KeyPosition, KeySwitch, KeySwitchChangeFn,
    KeySwitchPart, KnifeSwitch, KnobChangeFn, KnobDragMode, LampMotion, LampShape, LampState,
    LedIndicator, LevelFillStyle, LevelMeter, LevelMeterPart, LevelOrientation, LevelThresholds,
    LinearFader, LinearFaderPart, MultimeterRange, MultimeterRangeFn, PIDFaceplate,
    PIDFaceplatePart, PidChangeFn, PidMode, PidState, PipeFlow, PipeFlowPart, PipeGeometry,
    PumpMotor, PumpMotorPart, PumpState, PumpToggleFn, RadialGauge, ReadoutDisplayMode,
    RealtimeTrend, RealtimeTrendPart, RotaryKnob, RotaryKnobPart, SafetySwitch,
    SafetySwitchChangeFn, SafetySwitchPart, SafetySwitchState, SafetySwitchTravelFn,
    SelectorChangeFn, SelectorSwitch, SelectorSwitchPart, SevenSegment, StatusLamp, StatusLampPart,
    Synchroscope, SynchroscopePart, TankGauge, ThermometerGauge, ThermometerPart, ThresholdZone,
    ThrottleLever, ToggleChangeFn, ToggleMode, TogglePosition, ToggleSwitch, ToggleSwitchPart,
    TravelChangeFn, TrendAlarmBand, TrendChannel, TrendChannelSource, TrendFreezeFn, TrendToggleFn,
    TrendWindow, TrendWindowFn, ValveActuator, ValveActuatorPart, ValveChangeFn, ValveKind,
    ValveState, ensure_industrial_aa_contrast, format_eng_value,
};
pub use floating_block::{
    FloatingBlock, FloatingBlockArea, FloatingBlockExt, FloatingBlockPart, FloatingEasing,
};
#[cfg(feature = "charts")]
pub use charts::{
    ActiveGraphChain, AnimateType, AnnotationBadge, AnnotationLayout, BarChart, BarChartPart,
    BarLayoutMode, BarModeChangeFn, BarOrientation, BarSeries, BarSeriesToggleFn, BarSortOrder,
    BidirectionalBarChart, BidirectionalBarItem, BidirectionalBarPart, BidirectionalOrientation,
    BoxDatum, BoxPlot, BoxPlotPart, BoxPlotSelectEvent, BoxPlotSelectFn, BrushChangeFn,
    BrushPoint, BrushRect, BrushRegionPart, BrushXState, BubbleChart, BulletChart, BulletItem,
    BulletOrientation, BulletPart, BulletRange, BulletSelectEvent, BulletSelectFn, CalendarCell,
    CandlestickChart, ChartAnimate, ChartAnnotation, ChartBrushRegion, ChartColorScale,
    ChartEasing, ChartElementVisualState, ChartEnterAnim, ChartHoverEvent, ChartHoverFn,
    ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup, ChartReferenceLine,
    ChartRegionAnnotation, ChartSelectEvent, ChartSelectFn, ChartSlider, ChartSliderChangeFn,
    ChartSliderPart, ChartSliderRange, ChartStateStyle, ChartTheme, ChartTooltipRow,
    ChartWatermark, ChordChart, ChordLink, ChordNode, ChordPart, ChordSelectEvent, ChordSelectFn,
    ChoroplethMap, CirclePackingChart, CirclePackingNode, CirclePackingPart,
    CirclePackingSelectEvent, CirclePackingSelectFn, ColumnChart, CrosshairMode, CrosshairSpec,
    DataLabelPlacement, Dendrogram, DendrogramGraph, DendrogramLayout, DendrogramNode,
    DendrogramPart, DensityHeatmapChart, DensityHeatmapConfig, DensityHeatmapPart, DensityPoint,
    DetailCardSpec, DotMap, DualAxesBarMode, DualAxesChart, DualAxesMode, DualAxesPart,
    ElementStateToken, FacetPanel, FacetPart, FacetPoint, FacetRectChart, Fishbone, FishboneGraph,
    FishboneNode, FishbonePart, FlowAnalysisGraph, FlowDirectionGraph, FlowGraph, FlowNodeStatus,
    FunnelChart, FunnelOrientation, FunnelPart, FunnelSelectEvent, FunnelSelectFn,
    FunnelShapeMode, FunnelStage, FunnelVariant, GRAPH_MAX_PAN, GRAPH_MAX_ZOOM, GRAPH_MIN_ZOOM,
    GRAPH_TRANSITION_MS, GaugeChart, GaugePart, GaugePointerStyle, GaugeRange, GaugeStyle,
    GeoClassifyMode, GeoColorRamp, GeoFeature, GeoFlyLine, GeoMapData, GeoMapPart, GeoPointDatum,
    GeoPointSelectEvent, GeoPointSelectFn, GeoRegionDatum, GeoRegionScope, GeoRegionSelectEvent,
    GeoRegionSelectFn, GeoScatterMap, GraphCameraTransition, GraphDirection, GraphMinimapSpec,
    GraphToolbarCallbacks, GraphToolbarSpec, GraphViewportState, Heatmap, HeatmapCellFn,
    HeatmapColorScale, HeatmapMode, HeatmapPart, HeatmapScale, HeatmapShape, HighlightMode,
    HistogramBin, HistogramBinning, HistogramChart, HistogramMode, HistogramPart,
    IndentedDirection, IndentedTree, IndentedTreeNode, IndentedTreePart, IntervalTargetAnnotation,
    LabelCandidate, LegendFilterState, LineAreaChart, LineAreaChartPart, LineAreaMode,
    LineBadgeAnnotation, LineCurveChangeFn, LineCurveMode, LineSeries, LineSeriesToggleFn,
    LiquidChart, LiquidPart, LiquidShape, MINIMAP_DEFAULT_H, MINIMAP_DEFAULT_W, MapProjection,
    MindMap, MindMapDirection, MindMapStyle, MinimapEdgeSeg, MinimapNodeBox, MixChart, MixLayout,
    MixPart, MixView, NeighborhoodHops, NetworkEdge, NetworkGraph, NetworkGraphPart, NetworkLayout,
    NetworkNode, OhlcBar, OrganizationChart, OrganizationGraph, PackedCircle, PieDonutChart,
    PieDonutChartPart, PieLabelMode, PieSlice, PieSliceToggleFn, PlacedLabel, PlotClickFn,
    RadarChart, RadarGridShape, RadarPart, RadarSeries, RadialBarChart, RadialBarItem,
    RadialBarMode, RadialBarPart, RadialBarSelectEvent, RadialBarSelectFn, RadialCenterMode,
    RelationEdge, RelationGraph, RelationGraphMode, RelationGraphPart, RelationNode,
    RingProgress, RingProgressPart, RoseChart, RoseLayoutMode, RosePart, RoseSelectEvent,
    RoseSelectFn, RoseSeries, SankeyAlign, SankeyChart, SankeyEdgeColor, SankeyLink, SankeyNode,
    SankeyNodeSort, SankeyPart, SankeySelectEvent, SankeySelectFn, ScatterChart,
    ScatterMatrixChart, ScatterMatrixPart, ScatterPart, ScatterPoint, ScatterQuadrant,
    ScatterSeries, ScatterShape, Sparkline, SparklineKind, SparklinePart, SplomDimension,
    StockChart, StockColorScheme, StockPart, StockSelectEvent, StockSelectFn, SunburstChart,
    SunburstNode, SunburstPart, SunburstSelectEvent, SunburstSelectFn, TinyArea, TinyColumn,
    TinyLine, TinyProgress, TinyProgressPart, TinyRing, TinyRingProgress, TooltipPlacement,
    TooltipRect,
    TreemapChart, TreemapNode, TreemapPart, TreemapSelectEvent, TreemapSelectFn, VennChart,
    VennIntersection, VennPart, VennSelectEvent, VennSelectFn, VennSet, ViolinChart,
    ViolinDisplayMode, ViolinGroup, ViolinPart, ViolinStats, WaterfallChart, WaterfallItem,
    WaterfallItemKind, WaterfallPart, WaterfallSelectEvent, WaterfallSelectFn, WordCloudChart,
    WordCloudItem, WordCloudMask, WordCloudPart, WordCloudPlacement, WordCloudRotation,
    WordCloudSelectEvent, WordCloudSelectFn, apply_graph_node_motion, apply_node_drag_offset,
    attach_brush_x, best_contrast_ink, build_brush_x_overlay, build_detail_card,
    build_gliding_tooltip_card, build_graph_minimap, build_graph_toolbar,
    build_persistent_live_tooltip_card, center_on_node, chart_enter_progress, chart_hover_cb,
    chart_palette, chart_palette_10, chart_palette_20, chart_sector_sweep_shader_spec,
    chart_select_cb, clamp_pan, collect_match_ids, compute_active_chain, compute_circle_packing,
    compute_funnel_trapezoids, compute_graph_active_chain, compute_graph_active_neighbors,
    compute_histogram_bins, compute_jaccard, compute_linear_regression, compute_nice_bounds,
    compute_sankey_layers, compute_splom_density, compute_tooltip_rect,
    compute_tooltip_rect_with_placement, compute_tree_active_chain,
    compute_visible_world_rect, compute_word_cloud_layout, compute_word_cloud_layout_with_mask,
    compute_word_cloud_layout_with_rotation, count_descendants, ensure_chart_aa_contrast,
    estimate_label_size, estimate_tooltip_content_height, estimate_tooltip_size, estimate_word_box,
    fit_view_transform,
    format_chart_number, graph_chain_opacity, graph_icon_button, graph_layout_anim,
    liquid_outline_points, liquid_shader_spec, matches_query, minimap_transform,
    nearest_band_index, nearest_calendar_cell, nearest_grid_cell, paint_annotations,
    paint_axis_crosshair, place_non_overlapping_labels, point_in_word_cloud_mask, read_brush_x,
    render_annotation_badges, render_gliding_tooltip, render_gliding_tooltip_placed,
    render_gliding_tooltip_with_placement,
    render_persistent_tooltip, render_placed_labels, resolve_element_state, resolve_state_token,
    sanitize_zoom, sync_chart_live_f32, sync_chart_live_vec2, sync_graph_camera_transition,
    toggle_selection_key, wrap_chart_with_legend, write_brush_x, zoom_around_center,
};
#[cfg(feature = "devtools")]
pub use devtools::{
    AnsiSpan, CommandConsole, DiagnosticItem, DiagnosticSeverity, DiagnosticsPanel,
    DiagnosticsPart, DiffHunk, DiffHunkAction, DiffHunkActionFn, DiffLine, DiffLineKind,
    DiffViewMode, DiffViewer, DiffViewerPart, FILE_ICON_CSS, FILE_ICON_ENV, FILE_ICON_JS,
    FILE_ICON_JSON, FILE_ICON_KANBAN, FILE_ICON_RUST, FILE_ICON_TOML, FILE_ICON_TS, FILE_ICON_WGSL,
    FILE_ICON_YAML, FileTree, FileTreeNode, FileTreePart, GitFileStatus, JsonTree, JsonTreePart,
    KanbanBoard, KanbanBoardPart, KanbanCard, KanbanColumn, KanbanPriority, KeyValueEditor,
    KeyValueEditorPart, KeyValueExportFormat, KeyValueRow, LogDataSource, LogEntry, LogLevel,
    LogViewer, LogViewerPart, ObjectInspector, ProblemsList, TerminalLine, TerminalPanel,
    TerminalPart, compute_diff_hunks, compute_diff_hunks_with_options,
    compute_inline_diff_multi_spans, compute_inline_diff_spans, detect_language_from_name,
    eval_builtin_command, file_type_icon, find_match_ranges, folder_icon, generate_demo_log_entry,
    highlight_code_line, parse_ansi_sgr, parse_dotenv_to_rows, preset_llm_api,
    preset_rust_prod, preset_scada_edge, serialize_rows_to_dotenv,
};
#[cfg(feature = "node-graph")]
pub use node_graph::{
    AlignmentGuide, BackgroundVariant, ConnectEndEvent, ConnectEndFn, ConnectionCandidate,
    ConnectionValidatorFn, EdgePathGeometry, EdgeRenderContext, EdgeRendererFn, EdgeType,
    FloatingEdgeParams, FlowCanvas, FlowController, GROUP_COLLAPSED_HEIGHT, GROUP_COLLAPSED_WIDTH,
    GROUP_MIN_HEIGHT, GROUP_MIN_WIDTH, GraphDocument, GraphDocumentChangeFn, GraphEdge,
    GraphEdgeTypeChangeFn, GraphHistory, GraphLayoutCategory, GraphLayoutKind, GraphNode,
    GraphPanel, GraphPresetChangeFn, GraphSelection, GraphViewport, HandlePosition, HandleSide,
    LayoutDirection, MarkerType, MinimapNodeColorFn, NODE_MIN_WIDTH, NODE_WIDTH, NodeExtent,
    NodeGraph, NodeGraphPart, NodeGraphPreset, NodeKind, NodeMutateFn, NodeParamUpdateFn,
    NodePort, NodeRenderContext, NodeRendererFn, NodeStatus, PanelPosition, PortDataType,
    PortDirection, QuickAddItem, ai_agent_workflow_preset, ai_video_pipeline_preset,
    apply_graph_layout, apply_graph_layout_with_focus, auto_layout_document, auto_layout_lr,
    auto_layout_tb, compute_alignment_guides, compute_dag_waves, compute_fit_viewport,
    compute_floating_edge_params, compute_floating_endpoints, default_custom_node_renderers,
    default_quick_add_items,
    flow_nodrag, flow_nopan, flow_nowheel, game_logic_blueprint_preset,
    infinite_whiteboard_preset, large_blueprint_120_preset, procedural_3d_modeling_preset,
    refit_group_containers, sample_cubic_bezier, sample_edge_path, sample_edge_path_with_options,
    sample_polyline_midpoint, scale_font, scale_lh, scada_process_flow_preset, snap_to_grid,
    stage_minimap_node_color, subflow_pipeline_preset,
};
pub use locale::{
    AiLocale, AudioWaveformLocale, ChartsLocale, CommandPaletteLocale, CompareSliderLocale,
    ContextMenuLocale, DataGridLocale, DesktopLocale, DevtoolsLocale, DockWorkspaceLocale,
    FilePickerLocale, IndustrialLocale, MagnifierLocale, MarkdownLocale, MermaidLocale,
    NodeGraphLocale, PropertyGridLocale, RibbonLocale, ScreenshotLocale, ShortcutLocale,
    SignalLocale, TimeBarLocale, VideoPlayerLocale, WindowChromeLocale,
};
#[cfg(feature = "signal")]
pub use signal::{
    BodeMargins, BodePlot, BodePlotPart, BodePoint, BubbleKind, Complex, ConstellationMetrics,
    ConstellationPart, ConstellationPlot, DecodedBubble, EyeDiagram, EyeDiagramPart, EyeMetrics,
    FftPlot, FftResult, HarmonicMarker, IqSample, LogicAnalyzer, LogicAnalyzerPart, LogicBusGroup,
    LogicChannel, LogicProtocol, ModulationScheme, Oscilloscope, OscilloscopePart,
    ScientificColormap, ScopeCoupling, ScopeDisplayMode, ScopeMathOp, ScopeMeasurements,
    ScopeTriggerState, Spectrogram, SpectrogramData, SpectrogramPart, SpectrumAnalyzer,
    SpectrumPart, SpectrumPeak, SpectrumScale, WaterfallPlot, WindowFunction, apply_coupling,
    build_colorbar_pixels, compute_bode_margins, compute_constellation_metrics,
    compute_eye_metrics, compute_fft_spectrum, compute_math_trace, compute_stft, decode_i2c,
    decode_spi, decode_uart, ensure_signal_aa_contrast, fft_radix2_in_place,
    ideal_constellation_points, measure_waveform, pid_loop_bode, sample_colormap_color,
    sample_colormap_rgb8, second_order_rlc_bode, snap_to_nearest_edge, synthesize_am_signal,
    synthesize_chirp_signal, synthesize_constellation, synthesize_formant_signal,
    synthesize_fsk_signal, synthesize_i2c_capture, synthesize_multitone_signal,
    synthesize_noisy_square_signal, synthesize_serdes_eye, synthesize_spi_capture,
    synthesize_uart_capture, window_coefficients, window_coherent_gain,
};
pub use magnifier::{Magnifier, MagnifierPart, MagnifierSample, MagnifierSampleFn, MagnifierShape};
pub use markdown::{
    BlockActionCtx, BlockActionsRenderFn, BlockBodyCtx, BlockBodyRenderFn, BlockChrome,
    BlockChromePart, BlockCopyFn, BlockExpandChangeFn, BlockVariant, Markdown, MarkdownAlertCtx,
    MarkdownAlertKind, MarkdownAlertRenderFn, MarkdownCase, MarkdownCitation,
    MarkdownCitationClickFn, MarkdownCodeActionsRenderFn, MarkdownCodeBodyRenderFn,
    MarkdownCodeMeta, MarkdownComponents, MarkdownCopyCodeFn, MarkdownCustomRenderFn,
    MarkdownDialect, MarkdownFenceCtx, MarkdownFenceRenderFn, MarkdownHighlight,
    MarkdownInlineMathCtx, MarkdownInlineMathRenderFn, MarkdownPart, MarkdownPreviewChangeFn,
    MarkdownRevealUnit, MarkdownTagCtx, MarkdownTagRenderFn, MarkdownTypography, MarkdownVariant,
    SyntaxMarkdown, block_icon_button, find_markdown_matches, format_block_title,
    pretty_language_name,
};
pub use mermaid::{
    Mermaid, MermaidActionCtx, MermaidActionsRenderFn, MermaidBodyCtx, MermaidBodyRenderFn,
    MermaidCopyFn, MermaidError, MermaidExpandChangeFn, MermaidExportSvgFn, MermaidHover,
    MermaidPart, MermaidPreviewChangeFn, MermaidTheme, MermaidThemeMeta, MermaidVariant,
    SyntaxMermaid, is_mermaid_supported, mermaid_themes, mermaid_web_ready_generation,
    render_mermaid_svg, render_mermaid_svg_bare, reset_mermaid_web_queue,
    tick_mermaid_web_queue,
};
pub use preview_slider::{
    PreviewHoverChangeFn, PreviewSlider, PreviewSliderPart, PreviewSlotFn, PreviewValueChangeFn,
};
pub use property_grid::{
    ActivePropertyFn, LabelWidthChangeFn, PropertyAlign, PropertyChangeFn, PropertyEnumOption,
    PropertyGrid, PropertyGridPart, PropertyItem, PropertyKind, PropertyValue,
};
pub use ribbon::{
    Ribbon, RibbonCollapseChangeFn, RibbonCommand, RibbonCommandFn, RibbonCommandKind,
    RibbonGroup, RibbonMenuItem, RibbonPart, RibbonTab, RibbonTabChangeFn,
};
pub use screenshot::{
    CropRect, ScreenshotActionFn, ScreenshotConfirmFn, ScreenshotOpenFn, ScreenshotOverlay,
    ScreenshotPart, ScreenshotSelectionFn,
};
pub use shortcuts::{
    KeyChord, PlatformTarget, ShortcutBinding, ShortcutConflict, ShortcutRegistry, ShortcutScope,
};
pub use time_bar::{
    TimeBar, TimeBarPart, TimeChangeFn, TimeHotspot, TimeHotspotClickFn, TimeTrack,
    TimeTrackClickFn, TimeTrackHit, TimeTrackSelectFn, TimeWindowChangeFn,
};
pub use video_player::{
    DEFAULT_PLAYBACK_RATES, VideoAudioTrackChangeFn, VideoChapter, VideoChapterSelectFn,
    VideoControlsLayout, VideoFitChangeFn, VideoFullscreenChangeFn, VideoLoopChangeFn,
    VideoMuteChangeFn, VideoPlayToggleFn, VideoPlaybackSnapshot, VideoPlayer,
    VideoPlayerController, VideoPlayerPart, VideoRateChangeFn, VideoSeekFn, VideoSourceOpenFn,
    VideoSubtitleChangeFn, VideoSubtitleFormat, VideoSubtitleTrack, VideoVolumeChangeFn,
    format_video_time,
};
pub use window_chrome::{
    CaptionStyle, TitleBar, TitleBarDragMode, WindowActionFn, WindowChromePart, WindowFrame,
    sync_rune_caption_labels,
};

/// Returns all custom WGSL [`rune::ShaderSpec`]s used by `antd-primitives` and `antd-desktop`,
/// deduplicated by `content_hash()`.
pub fn builtin_shaders() -> Vec<rune::ShaderSpec> {
    #[cfg_attr(not(any(feature = "industrial", feature = "charts")), allow(unused_mut))]
    let mut out = antd_primitives::builtin_shaders();
    #[cfg(feature = "industrial")]
    {
        let spec = industrial::status_alarm::shader_spec();
        if !out
            .iter()
            .any(|s: &rune::ShaderSpec| s.content_hash() == spec.content_hash())
        {
            out.push(spec);
        }
    }
    #[cfg(feature = "charts")]
    {
        for spec in [
            charts::liquid::shader_spec(),
            charts::plot_kit::chart_sector_sweep_shader_spec(),
        ] {
            if !out
                .iter()
                .any(|s: &rune::ShaderSpec| s.content_hash() == spec.content_hash())
            {
                out.push(spec);
            }
        }
    }
    out
}
