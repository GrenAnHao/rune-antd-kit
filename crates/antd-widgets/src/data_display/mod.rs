//! Ant Design `Data Display` category (all 20 display components).

#[cfg(feature = "data-display")]
pub mod avatar_badge;
#[cfg(feature = "data-display")]
pub mod calendar;
#[cfg(feature = "data-display")]
pub mod calendar_carousel;
#[cfg(feature = "data-display")]
pub mod card;
#[cfg(feature = "data-display")]
pub mod cards_stats;
#[cfg(feature = "data-display")]
pub mod carousel;
#[cfg(feature = "data-display")]
pub mod collapse;
#[cfg(feature = "data-display")]
pub mod collapse_desc;
#[cfg(feature = "data-display")]
pub mod image;
#[cfg(feature = "data-display")]
pub mod listy;
#[cfg(feature = "data-display")]
pub mod list_table;
#[cfg(feature = "data-display")]
pub(crate) mod overlay_scrollbar;
#[cfg(feature = "data-display")]
pub use overlay_scrollbar::ScrollBarVisibility;
#[cfg(feature = "data-display")]
pub mod popover;
#[cfg(feature = "data-display")]
pub mod popups_tour;
#[cfg(feature = "data-display")]
pub mod qrcode;
#[cfg(feature = "data-display")]
pub mod segmented_timeline;
#[cfg(feature = "data-display")]
pub mod table;
#[cfg(feature = "data-display")]
pub mod table_column;
#[cfg(feature = "data-display")]
pub mod table_filter;
#[cfg(any(feature = "data-display", feature = "__tag"))]
pub mod tag;
#[cfg(feature = "data-display")]
pub mod tag_badge_avatar;
#[cfg(any(feature = "data-display", feature = "__tooltip"))]
pub mod tooltip;
#[cfg(feature = "data-display")]
pub mod tour;
#[cfg(feature = "data-display")]
pub mod tree;

#[cfg(feature = "data-display")]
pub use avatar_badge::{
    Avatar, AvatarGroup, AvatarPart, AvatarShape, AvatarSize, Badge, BadgePart, BadgeRibbon,
    BadgeSize, BadgeStatus, RibbonPlacement, parse_css_color,
};
#[cfg(feature = "data-display")]
pub use calendar::{Calendar, CalendarHeaderCtx, CalendarMode, CalendarPart, iso_week_number};
#[cfg(feature = "data-display")]
pub use card::{Card, CardGrid, CardMeta, CardPart, CardTab, CardType};
#[cfg(feature = "data-display")]
pub use carousel::{Carousel, CarouselPart, DotPosition};
#[cfg(feature = "data-display")]
pub use collapse::{
    Collapse, CollapsePanel, CollapsePart, CollapsibleType, ExpandIconPlacement,
};
#[cfg(feature = "data-display")]
pub use collapse_desc::{
    Countdown, DescriptionItem, DescriptionSpan, Descriptions, DescriptionsLayout,
    DescriptionsPart, Empty, EmptyPart, Statistic, StatisticPart, format_statistic_number,
};
#[cfg(feature = "data-display")]
pub use image::{
    AntImage, ImageCoverPlacement, ImageGroupUiState, ImagePart, ImagePlaceholder, ImagePreviewCtx,
    ImagePreviewGroup, ImageRenderFn, ImageSource, ImageTransform, PreviewImageItem,
};
#[cfg(feature = "data-display")]
pub use listy::{
    Listy, ListyGroupSpec, ListyPart, ListyReorderHandler, ListyScrollAlign, ListyScrollHandler,
    ListyScrollTo, array_move,
};
#[cfg(feature = "data-display")]
pub use popover::{Popover, PopoverPart, PopoverTrigger};
#[cfg(feature = "data-display")]
pub use qrcode::{
    QrCode, QrCodePart, QrErrorLevel, QrStatus, QrStatusInfo, QrStatusRenderFn, QrType,
    encode_qr_matrix, encode_qr_matrix_with_level, qr_svg_markup,
};
#[cfg(feature = "data-display")]
pub use segmented_timeline::{
    Segmented, SegmentedOption, SegmentedPart, SegmentedShape, Timeline, TimelineColor,
    TimelineItem, TimelineMode, TimelineOrientation, TimelinePart, TimelineTitleSpan,
    TimelineVariant,
};
#[cfg(feature = "data-display")]
pub use table::{
    ColumnWidth, SortOrder, TABLE_EXPAND_COLUMN, TABLE_SELECTION_COLUMN, Table, TableCellSpan,
    TableColumn, TableColumnDefaults, TableExpandIconProps, TableExpandable,
    TableFilterDropdownCtx, TableFilterMode, TableFilterOption, TableFixed, TablePaginationConfig,
    TablePaginationPosition, TablePart, TableRowSelection, TableSelectionItem,
    TableSelectionItemKind, TableSelectionType, TableSortState, TableSorterTooltipMode,
    TableSticky, TableSummaryCell, TableSummaryFixed, TableSummaryRow,
    reset_table_filters_in_store,
};
#[cfg(any(feature = "data-display", feature = "__tag"))]
pub use tag::{CheckableTag, Tag, TagColor, TagGroup, TagGroupItem, TagPart, TagVariant};
#[cfg(any(feature = "data-display", feature = "__tooltip"))]
pub use tooltip::{Tooltip, TooltipGroup, TooltipPart, TooltipTrigger};
#[cfg(feature = "data-display")]
pub use tour::{ActionsRenderInfo, Tour, TourGap, TourPart, TourStep, TourType};
#[cfg(feature = "data-display")]
pub use tree::{
    DirectoryTree, Tree, TreeAllowDrop, TreeDragInfo, TreeDropInfo, TreeDropPosition,
    TreeExpandAction, TreeNode, TreePart, TreeScrollAlign, apply_tree_drop, collect_leaf_keys,
    collect_search_expand_keys, compute_node_check_state, insert_tree_node_children,
    is_tree_descendant, toggle_tree_node_checked, toggle_tree_node_checked_strict,
};

#[cfg(all(test, feature = "data-display"))]
mod tests;
