//! Ant Design `Layout` category (`Divider`, `Flex`, `Grid`, `Layout`, `Masonry`, `Space`, `Splitter`).

pub mod divider;
pub mod flex;
pub mod grid;
// Mirrors Ant Design's Layout category and Layout component module name.
#[allow(clippy::module_inception)]
pub mod layout;
pub mod masonry;
pub mod scroll_area;
pub mod space;
pub mod splitter;
mod splitter_bar;
mod splitter_state;

pub use divider::{Divider, DividerDirection, DividerOrientation, DividerVariant};
pub use flex::{Flex, FlexAlign, FlexGap, FlexJustify};
pub use grid::{Breakpoint, Col, ColFlex, GridPart, Row, ScreenMap, active_breakpoints};
pub use layout::{
    Content, Footer, Header, Layout, LayoutPart, Sider, SiderCollapseType, SiderTheme,
};
pub use masonry::{Masonry, MasonryPart};
pub use scroll_area::{OverlayScrollBarInsets, OverlayScrollBarStyle, ScrollArea, ScrollAreaPart};
#[cfg(not(feature = "data-display"))]
pub use scroll_area::ScrollBarVisibility;
pub use space::{Space, SpaceAddon, SpaceCompact, SpaceDirection, SpacePart};
pub use splitter::{
    PanelCollapsible, ShowCollapsibleIcon, Splitter, SplitterLayout, SplitterPanel,
};
