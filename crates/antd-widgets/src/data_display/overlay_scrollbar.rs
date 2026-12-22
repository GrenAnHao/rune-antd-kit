//! Re-exports the shared zero-commit `Live`-driven overlay scrollbar primitive from
//! `antd-primitives` so `Listy`, `Table`, and desktop widgets share one single implementation.

pub use antd_primitives::primitives::overlay_scrollbar::{
    OverlayScrollBarHandles, OverlayScrollBarInsets, OverlayScrollBarStyle, ScrollBarConfig,
    ScrollBarVisibility, build_scrollbar_track, get_or_init_handles,
};
