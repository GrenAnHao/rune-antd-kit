//! Mode C — Dispatcher for all 71 dedicated Ant Design v6 component documentation pages.

pub mod affix_doc;
pub mod alert_doc;
pub mod anchor_doc;
pub mod app_doc;
pub mod auto_complete_doc;
pub mod avatar_doc;
pub mod badge_doc;
pub mod border_beam_doc;
pub mod breadcrumb_doc;
pub mod button_doc;
pub mod calendar_doc;
pub mod card_doc;
pub mod carousel_doc;
pub mod cascader_doc;
pub mod checkbox_doc;
pub mod collapse_doc;
pub mod color_picker_doc;
pub mod config_provider_doc;
pub mod date_picker_doc;
pub mod descriptions_doc;
pub mod divider_doc;
pub mod drawer_doc;
pub mod dropdown_doc;
pub mod empty_doc;
pub mod flex_doc;
pub mod float_button_doc;
pub mod form_doc;
pub mod grid_doc;
pub mod icon_doc;
pub mod icon_brand_demos;
pub mod image_assets;
pub mod image_doc;
pub mod input_doc;
pub mod input_number_doc;
pub mod layout_doc;
pub mod listy_doc;
pub mod masonry_doc;
pub mod mentions_doc;
pub mod menu_doc;
pub mod message_doc;
pub mod modal_doc;
pub mod notification_canvas_window_demo;
pub mod notification_desktop_demos;
pub mod notification_doc;
pub mod pagination_doc;
pub mod popconfirm_doc;
pub mod popover_doc;
pub mod progress_doc;
pub mod qrcode_doc;
pub mod radio_doc;
pub mod rate_doc;
pub mod result_doc;
pub mod segmented_doc;
pub mod select_doc;
pub mod skeleton_doc;
pub mod slider_doc;
pub mod space_doc;
pub mod spin_doc;
pub mod splitter_doc;
pub mod statistic_doc;
pub mod steps_doc;
pub mod switch_doc;
pub mod table_doc;
pub mod tabs_doc;
pub mod tag_doc;
pub mod time_picker_doc;
pub mod timeline_doc;
pub mod tooltip_doc;
pub mod tour_doc;
pub mod transfer_doc;
pub mod tree_doc;
pub mod tree_select_doc;
pub mod typography_doc;
pub mod upload_doc;
pub mod watermark_doc;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::{ALL_COMPONENTS, find_component};
use crate::state::GalleryState;

/// Reads (or initializes with `Default`) scoped per-doc demo state inside `cx.store()`.
pub(super) fn read_doc<T: Clone + Default + 'static>(cx: &UiCtx, key: &str) -> T {
    cx.store().get_or_insert_with(cx.scope(), key, T::default)
}

/// Mutates scoped per-doc demo state inside `GalleryState::store` under `"doc/{slug}"`.
pub(super) fn mutate_doc<T: Clone + Default + 'static>(
    st: &GalleryState,
    slug: &str,
    key: &str,
    f: impl FnOnce(&mut T),
) {
    st.store.update(format!("doc/{slug}"), key, T::default, f);
}

/// Renders the dedicated official Ant Design v6 documentation page for `slug` (any of the 71 components,
/// or Tier-2 Desktop Suite routes).
pub fn render_component_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    if crate::charts_docs::is_charts_slug(slug) {
        return crate::charts_docs::render_charts_doc(slug, s, cx);
    }
    if crate::devtools_docs::is_devtools_slug(slug) {
        return crate::devtools_docs::render_devtools_doc(slug, s, cx);
    }
    if crate::node_graph_docs::is_node_graph_slug(slug) {
        return crate::node_graph_docs::render_node_graph_doc(slug, s, cx);
    }
    if crate::industrial_docs::is_industrial_slug(slug) {
        return crate::industrial_docs::render_industrial_doc(slug, s, cx);
    }
    if crate::ai_docs::is_ai_slug(slug) {
        return crate::ai_docs::render_ai_doc(slug, s, cx);
    }
    if crate::signal_docs::is_signal_slug(slug) {
        return crate::signal_docs::render_signal_doc(slug, s, cx);
    }
    if crate::desktop_docs::is_desktop_slug(slug) {
        return crate::desktop_docs::render_desktop_doc(slug, s, cx);
    }
    let meta = find_component(slug).unwrap_or(&ALL_COMPONENTS[0]);

    match meta.slug {
        // General (4)
        "button" => button_doc::render(meta, s, cx),
        "float-button" => float_button_doc::render(meta, s, cx),
        "icon" => icon_doc::render(meta, s, cx),
        "typography" => typography_doc::render(meta, s, cx),
        // Layout (7)
        "divider" => divider_doc::render(meta, s, cx),
        "flex" => flex_doc::render(meta, s, cx),
        "grid" => grid_doc::render(meta, s, cx),
        "layout" => layout_doc::render(meta, s, cx),
        "masonry" => masonry_doc::render(meta, s, cx),
        "space" => space_doc::render(meta, s, cx),
        "splitter" => splitter_doc::doc_splitter(meta, s, cx),
        // Navigation (7)
        "anchor" => anchor_doc::render(meta, s, cx),
        "breadcrumb" => breadcrumb_doc::render(meta, s, cx),
        "dropdown" => dropdown_doc::doc_dropdown(meta, s, cx),
        "menu" => menu_doc::doc_menu(meta, s, cx),
        "pagination" => pagination_doc::doc_pagination(meta, s, cx),
        "steps" => steps_doc::doc_steps(meta, s, cx),
        "tabs" => tabs_doc::render(meta, s, cx),
        // Data Entry (18)
        "auto-complete" => auto_complete_doc::render(meta, s, cx),
        "cascader" => cascader_doc::doc_cascader(meta, s, cx),
        "checkbox" => checkbox_doc::render(meta, s, cx),
        "color-picker" => color_picker_doc::render(meta, s, cx),
        "date-picker" => date_picker_doc::render(meta, s, cx),
        "form" => form_doc::doc_form(meta, s, cx),
        "input" => input_doc::render(meta, s, cx),
        "input-number" => input_number_doc::render(meta, s, cx),
        "mentions" => mentions_doc::doc_mentions(meta, s, cx),
        "radio" => radio_doc::render(meta, s, cx),
        "rate" => rate_doc::render(meta, s, cx),
        "select" => select_doc::doc_select(meta, s, cx),
        "slider" => slider_doc::render(meta, s, cx),
        "switch" => switch_doc::render(meta, s, cx),
        "time-picker" => time_picker_doc::render(meta, s, cx),
        "transfer" => transfer_doc::doc_transfer(meta, s, cx),
        "tree-select" => tree_select_doc::doc_tree_select(meta, s, cx),
        "upload" => upload_doc::doc_upload(meta, s, cx),
        // Data Display (20)
        "avatar" => avatar_doc::render(meta, s, cx),
        "badge" => badge_doc::render(meta, s, cx),
        "calendar" => calendar_doc::render(meta, s, cx),
        "card" => card_doc::render(meta, s, cx),
        "carousel" => carousel_doc::render(meta, s, cx),
        "collapse" => collapse_doc::render(meta, s, cx),
        "descriptions" => descriptions_doc::render(meta, s, cx),
        "empty" => empty_doc::render(meta, s, cx),
        "image" => image_doc::render(meta, s, cx),
        "listy" => listy_doc::doc_listy(meta, s, cx),
        "popover" => popover_doc::render(meta, s, cx),
        "qrcode" => qrcode_doc::render(meta, s, cx),
        "segmented" => segmented_doc::render(meta, s, cx),
        "statistic" => statistic_doc::render(meta, s, cx),
        "table" => table_doc::render(meta, s, cx),
        "tag" => tag_doc::render(meta, s, cx),
        "timeline" => timeline_doc::render(meta, s, cx),
        "tooltip" => tooltip_doc::render(meta, s, cx),
        "tour" => tour_doc::render(meta, s, cx),
        "tree" => tree_doc::render(meta, s, cx),
        // Feedback (11)
        "alert" => alert_doc::render(meta, s, cx),
        "drawer" => drawer_doc::render(meta, s, cx),
        "message" => message_doc::render(meta, s, cx),
        "modal" => modal_doc::render(meta, s, cx),
        "notification" => notification_doc::render(meta, s, cx),
        "popconfirm" => popconfirm_doc::render(meta, s, cx),
        "progress" => progress_doc::render(meta, s, cx),
        "result" => result_doc::render(meta, s, cx),
        "skeleton" => skeleton_doc::render(meta, s, cx),
        "spin" => spin_doc::render(meta, s, cx),
        "watermark" => watermark_doc::render(meta, s, cx),
        // Other (4)
        "affix" => affix_doc::render(meta, s, cx),
        "app" => app_doc::render(meta, s, cx),
        "border-beam" => border_beam_doc::render(meta, s, cx),
        "config-provider" => config_provider_doc::render(meta, s, cx),
        _ => alert_doc::render(meta, s, cx),
    }
}
