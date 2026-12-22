//! Ant Design `Tag`, `CheckableTag`, and `TagGroup` (`Data Display`) with v6 variants, icons,
//! disabled state, animated add/close transitions, 1:1 drag-reorder with Escape rollback,
//! and semantic `TagPart` overrides.

use rune::Color;
use rune::Cursor;
use rune::El;
use rune::Transition;
use rune::Tx;
use rune::el;
use rune::row;
use rune::text;
use rune_headless::Acts;
use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::primitives::IconSource;
use crate::primitives::PartModifiers;
use crate::theme::AntTheme;
use crate::types::PresetColor;
use crate::types::linear_to_srgb;
use crate::types::relative_luminance;
use crate::types::rgba;
use std::rc::Rc;
use antd_primitives::dnd::CollisionDetection;
use antd_primitives::dnd::DndContext;
use antd_primitives::dnd::SortableDragStyle;
use antd_primitives::dnd::SortingStrategy;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TagClosedState(bool);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CheckableTagState(bool);

/// Semantic sub-part keys for customizing `Tag` and `CheckableTag`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TagPart {
    Root,
    Icon,
    Label,
    Close,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TagColor {
    #[default]
    Default,
    Success,
    Processing,
    Warning,
    Error,
    Preset(PresetColor),
    Custom(Color),
}

/// Ant Design v6 `Tag` surface variant (`Filled` default, `Outlined`, `Solid`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TagVariant {
    #[default]
    Filled,
    Outlined,
    Solid,
}

fn custom_tag_tint(c: Color, dark: bool) -> Color {
    let r = linear_to_srgb(c.r).clamp(0.0, 1.0);
    let g = linear_to_srgb(c.g).clamp(0.0, 1.0);
    let b = linear_to_srgb(c.b).clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let l = (max + min) * 0.5;
    let (h, s) = if d <= 1e-6 {
        (0.0, 0.0)
    } else {
        let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        let h = if (max - r).abs() <= 1e-6 {
            ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
        } else if (max - g).abs() <= 1e-6 {
            ((b - r) / d + 2.0) * 60.0
        } else {
            ((r - g) / d + 4.0) * 60.0
        };
        (h, s)
    };
    let target_l: f32 = if dark { 0.16 } else { 0.95 };
    let c_ch = (1.0 - (2.0 * target_l - 1.0).abs()) * s;
    let x = c_ch * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = target_l - c_ch * 0.5;
    let (r1, g1, b1) = match h {
        h if h < 60.0 => (c_ch, x, 0.0),
        h if h < 120.0 => (x, c_ch, 0.0),
        h if h < 180.0 => (0.0, c_ch, x),
        h if h < 240.0 => (0.0, x, c_ch),
        h if h < 300.0 => (x, 0.0, c_ch),
        _ => (c_ch, 0.0, x),
    };
    rgba(
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        1.0,
    )
}

/// Ant Design categorical `Tag` supporting 13 presets, semantic statuses, icons, disabled state,
/// click/dashed-add mode, close `×`, animated presence, and `TagPart` customization.
pub struct Tag {
    key: Option<String>,
    label: String,
    color: TagColor,
    bordered: Option<bool>,
    solid: bool,
    variant: Option<TagVariant>,
    disabled: bool,
    block: bool,
    dashed: bool,
    href_style: bool,
    animated: bool,
    icon: Option<IconSource>,
    icon_spin: bool,
    closable: bool,
    close_icon: Option<IconSource>,
    close_label: Option<String>,
    on_close: Option<rune::TxHandler>,
    on_press: Option<rune::TxHandler>,
    parts: PartModifiers<TagPart>,
}

impl Tag {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            key: None,
            label: label.into(),
            color: TagColor::Default,
            bordered: None,
            solid: false,
            variant: None,
            disabled: false,
            block: false,
            dashed: false,
            href_style: false,
            animated: false,
            icon: None,
            icon_spin: false,
            closable: false,
            close_icon: None,
            close_label: None,
            on_close: None,
            on_press: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn color(mut self, color: TagColor) -> Self {
        self.color = color;
        self
    }

    pub fn preset(mut self, preset: PresetColor) -> Self {
        self.color = TagColor::Preset(preset);
        self
    }

    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = Some(bordered);
        self
    }

    pub fn solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }

    /// Ant Design v6 `variant` (`Outlined` | `Filled` | `Solid`).
    pub fn variant(mut self, variant: TagVariant) -> Self {
        self.variant = Some(variant);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn block(mut self, block: bool) -> Self {
        self.block = block;
        self
    }

    /// Dashed surface styling matching `+ New Tag` trigger (`tag/demo/control.tsx`).
    pub fn dashed(mut self, dashed: bool) -> Self {
        self.dashed = dashed;
        self
    }

    /// Link-style tag cursor & decoration (`tag/demo/basic.tsx`).
    pub fn href_style(mut self, is_link: bool) -> Self {
        self.href_style = is_link;
        self
    }

    /// Enables smooth scale+fade entrance transition (`tag/demo/animation.tsx`).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Spins the leading icon (matching Ant Design `processing` Tag with `<SyncOutlined spin />`).
    pub fn icon_spin(mut self, spin: bool) -> Self {
        self.icon_spin = spin;
        self
    }

    /// Shows the `×` close button with uncontrolled self-hide fallback if `on_close` is omitted.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Customizes the tag close button icon (defaults to `CloseOutlined`).
    pub fn close_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.closable = true;
        self.close_icon = Some(icon.into());
        self
    }

    /// Customizes the tag close button with a text label (`tag/demo/customize.tsx`).
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.closable = true;
        self.close_label = Some(label.into());
        self
    }

    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.closable = true;
        self.on_close = Some(rune::TxHandler::new(f));
        self
    }

    pub fn on_close_handler(mut self, h: rune::TxHandler) -> Self {
        self.closable = true;
        self.on_close = Some(h);
        self
    }

    /// Makes the whole tag interactive on press (useful for `+ New Tag` or link tags).
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_press = Some(rune::TxHandler::new(f));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TagPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: TagPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();
        if self.on_close.is_none() && self.closable {
            if let Some(ref k) = self.key {
                if store
                    .get::<TagClosedState>(scope, k)
                    .is_some_and(|st| st.0)
                {
                    return el().w(0.0).h(0.0);
                }
            }
        }

        let effective_variant = self.variant.unwrap_or(if self.solid {
            TagVariant::Solid
        } else if self.bordered == Some(true) {
            TagVariant::Outlined
        } else {
            TagVariant::Filled
        });
        let is_solid = effective_variant == TagVariant::Solid;
        let show_border = effective_variant == TagVariant::Outlined;

        let ramp_fg = |ramp: &crate::theme::ColorRamp| {
            if theme.dark { ramp.text } else { ramp.steps[6] }
        };
        let (bg, border_c, fg) = if self.disabled {
            (
                theme.color_bg_container_disabled,
                theme.color_border,
                theme.color_text_disabled,
            )
        } else if self.dashed {
            (theme.color_bg_container, theme.color_border, theme.color_text)
        } else {
            match self.color {
                TagColor::Default => match effective_variant {
                    TagVariant::Solid => (
                        theme.color_text_base,
                        theme.color_text_base,
                        theme.color_bg_base,
                    ),
                    TagVariant::Outlined => (theme.color_fill_tertiary, theme.color_border, theme.color_text),
                    TagVariant::Filled => (theme.color_fill_tertiary, Color::TRANSPARENT, theme.color_text),
                },
                TagColor::Success => {
                    if is_solid {
                        (theme.success.base, theme.success.base, theme.color_text_light_solid)
                    } else {
                        (theme.success.bg, theme.success.border, theme.success.base)
                    }
                }
                TagColor::Processing => {
                    if is_solid {
                        (theme.info.base, theme.info.base, theme.color_text_light_solid)
                    } else {
                        (theme.info.bg, theme.info.border, theme.info.base)
                    }
                }
                TagColor::Warning => {
                    if is_solid {
                        (theme.warning.base, theme.warning.base, theme.color_text_light_solid)
                    } else {
                        (theme.warning.bg, theme.warning.border, theme.warning.base)
                    }
                }
                TagColor::Error => {
                    if is_solid {
                        (theme.error.base, theme.error.base, theme.color_text_light_solid)
                    } else {
                        (theme.error.bg, theme.error.border, theme.error.base)
                    }
                }
                TagColor::Preset(p) => {
                    let ramp = theme.preset(p);
                    if is_solid {
                        (ramp.base, ramp.base, theme.color_text_light_solid)
                    } else {
                        (ramp.bg, ramp.border, ramp_fg(&ramp))
                    }
                }
                TagColor::Custom(c) => match effective_variant {
                    TagVariant::Filled => {
                        (custom_tag_tint(c, theme.dark), Color::TRANSPARENT, c)
                    }
                    TagVariant::Outlined => {
                        (custom_tag_tint(c, theme.dark), c, c)
                    }
                    TagVariant::Solid => {
                        let custom_fg = if relative_luminance(c) > 0.62 {
                            theme.color_text
                        } else {
                            theme.color_text_light_solid
                        };
                        (c, c, custom_fg)
                    }
                },
            }
        };

        let mut tag = row()
            .px(7.0)
            .h(22.0)
            .gap(4.0)
            .center_y()
            .radius(theme.border_radius_sm)
            .fill(bg);
        if self.block {
            tag = tag.w_full();
        } else {
            tag = tag.w_fit();
        }
        if let Some(key) = &self.key {
            tag = tag.key(key.clone());
        }
        if self.disabled {
            tag = tag.cursor(Cursor::NotAllowed);
        } else if self.on_press.is_some() || self.href_style {
            tag = tag
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .hover_fill(theme.color_fill_secondary);
            if let Some(ph) = self.on_press {
                tag = tag.on_press(ph);
            }
        }
        if self.dashed {
            tag = tag.border(1.0, border_c).border_layout().border_dash(3.0, 2.0);
        } else if show_border && (!is_solid || matches!(self.color, TagColor::Custom(_))) {
            let show_custom_outline = matches!(self.color, TagColor::Custom(_))
                && effective_variant == TagVariant::Outlined
                && !self.solid;
            if !matches!(self.color, TagColor::Custom(_)) || show_custom_outline {
                tag = tag.border(1.0, border_c).border_layout();
            }
        }
        if let Some(ic) = self.icon {
            let ic_el = AntIcon::new(ic)
                .size(12.0)
                .color(fg)
                .spin(self.icon_spin)
                .build(cx);
            tag = tag.child(self.parts.apply_part(TagPart::Icon, ic_el, theme));
        }
        let lbl_el = text(self.label).font(theme.font_sm()).color(fg);
        tag = tag.child(self.parts.apply_part(TagPart::Label, lbl_el, theme));

        if self.closable {
            let is_solid_style = !self.disabled
                && (is_solid
                    || (matches!(self.color, TagColor::Custom(_))
                        && effective_variant == TagVariant::Solid));
            let close_fg = if self.disabled {
                theme.color_text_disabled
            } else if matches!(self.color, TagColor::Default) && !is_solid_style {
                theme.color_text_tertiary
            } else {
                fg.alpha(0.75)
            };
            let close_hover_fg = if matches!(self.color, TagColor::Default) && !is_solid_style {
                theme.color_text
            } else {
                fg
            };
            let close_hover_bg = if is_solid_style {
                Color::WHITE.alpha(0.18)
            } else {
                theme.color_fill_secondary
            };
            let close_handler = if self.disabled {
                None
            } else if let Some(h) = self.on_close {
                Some(h)
            } else {
                self.key.clone().map(|k| {
                    let st = store.clone();
                    let sc = scope.to_owned();
                    rune::TxHandler::from_erased(move |_, _| {
                        st.set(&sc, &k, TagClosedState(true));
                    })
                })
            };
            let mut x = el()
                .key(format!("{}-close", self.key.as_deref().unwrap_or("tag")))
                .role("button")
                .label(cx.locale().common.close.clone())
                .h(14.0)
                .radius(theme.border_radius_xs)
                .center()
                .focusable(!self.disabled)
                .keyboard_focus_only();
            if self.close_label.is_some() {
                x = x.w_fit().px(3.0);
            } else {
                x = x.w(14.0);
            }
            if self.disabled {
                x = x.disabled(true).cursor(Cursor::NotAllowed);
            } else {
                x = x
                    .hover_group_pointer()
                    .hover_fill(close_hover_bg)
                    .cursor(Cursor::Pointer);
                if let Some(ch) = close_handler {
                    x = x.on_press(ch);
                }
            }
            let close_child = if let Some(lbl) = self.close_label {
                text(lbl)
                    .font(rune::TextStyle::new(11.0, 400.0).lh(14.0))
                    .color(close_fg)
            } else {
                let close_src = self
                    .close_icon
                    .unwrap_or_else(|| (&crate::icons::CLOSE).into());
                let mut close_ic = AntIcon::new(close_src).size(10.0).color(close_fg);
                if !self.disabled {
                    close_ic = close_ic.group_color(close_hover_fg);
                }
                close_ic.build(cx)
            };
            let close_el = self.parts.apply_part(TagPart::Close, x.child(close_child), theme);
            tag = tag.child(close_el);
        }

        if self.animated && theme.motion {
            tag = tag.transition(Transition::scale(0.8).combined(Transition::opacity()));
        }
        self.parts.apply_root(tag, theme)
    }
}

/// Interactive toggleable pill (`Tag.CheckableTag`) supporting leading icon & uncontrolled fallback.
pub struct CheckableTag {
    key: String,
    label: String,
    checked: bool,
    disabled: bool,
    icon: Option<IconSource>,
    has_handler: bool,
    acts: Acts,
    parts: PartModifiers<TagPart>,
}

impl CheckableTag {
    pub fn new(key: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            checked,
            disabled: false,
            icon: None,
            has_handler: false,
            acts: Acts::new(),
            parts: PartModifiers::new(),
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.has_handler = true;
        self.acts.press(f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TagPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();
        let is_checked = if self.has_handler {
            self.checked
        } else {
            store
                .get::<CheckableTagState>(scope, &self.key)
                .map_or(self.checked, |st| st.0)
        };
        let (bg, fg) = if self.disabled {
            (theme.color_bg_container_disabled, theme.color_text_disabled)
        } else if is_checked {
            (theme.primary.base, theme.components.button_primary_color)
        } else {
            (Color::TRANSPARENT, theme.color_text)
        };
        let hover_fg = if is_checked { fg } else { theme.primary.base };
        let mut lbl = text(self.label.clone()).font(theme.font_sm()).color(fg);
        if !self.disabled {
            lbl = lbl.group_color(hover_fg);
        }
        let mut t = row()
            .key(self.key.clone())
            .role("checkbox")
            .label(self.label)
            .checked(is_checked)
            .w_fit()
            .px(7.0)
            .h(22.0)
            .gap(4.0)
            .center_y()
            .radius(theme.border_radius_sm)
            .fill(bg)
            .focusable(!self.disabled)
            .keyboard_focus_only();
        if let Some(ic) = self.icon {
            let mut ic_b = AntIcon::new(ic).size(12.0).color(fg);
            if !self.disabled {
                ic_b = ic_b.group_color(hover_fg);
            }
            t = t.child(self.parts.apply_part(TagPart::Icon, ic_b.build(cx), theme));
        }
        t = t.child(self.parts.apply_part(TagPart::Label, lbl, theme));
        if self.disabled {
            return self.parts.apply_root(t.disabled(true).cursor(Cursor::NotAllowed), theme);
        }
        t = t
            .hover_group_pointer()
            .hover_fill(if is_checked {
                theme.primary.hover
            } else {
                theme.color_fill_secondary
            })
            .cursor(Cursor::Pointer);
        let built = if self.has_handler {
            self.acts.apply(t, true)
        } else {
            let st = store.clone();
            let sc = scope.to_owned();
            let k = self.key;
            let initial = self.checked;
            t.on_press(rune::TxHandler::from_erased(move |_, _| {
                st.update(&sc, &k, || CheckableTagState(initial), |entry| {
                    entry.0 = !entry.0;
                });
            }))
        };
        self.parts.apply_root(built, theme)
    }
}

// ─── Merged from `tag_group.rs (TagGroup, TagGroupItem)` ────────────────────────────────────────────────

/// Entry inside [`TagGroup`].
#[derive(Clone)]
pub struct TagGroupItem {
    pub id: String,
    pub label: String,
    pub color: TagColor,
    pub variant: Option<TagVariant>,
    pub closable: bool,
    pub icon: Option<IconSource>,
}

impl TagGroupItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color: TagColor::Default,
            variant: None,
            closable: false,
            icon: None,
        }
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    pub fn color(mut self, color: TagColor) -> Self {
        self.color = color;
        self
    }
}

#[derive(Clone, Default)]
struct TagGroupUiState {
    order: Vec<String>,
    closed: Vec<String>,
}

/// Animated & drag-reorderable group of [`TagGroupItem`]s (`tag/demo/animation.tsx`, `tag/demo/draggable.tsx`).
pub struct TagGroup {
    key: String,
    items: Vec<TagGroupItem>,
    gap: f32,
    animated: bool,
    draggable: bool,
    on_close: Option<Rc<dyn Fn(rune::StateAccess<'_>, &str, &mut Tx)>>,
    on_reorder: Option<Rc<dyn Fn(rune::StateAccess<'_>, Vec<String>, &mut Tx)>>,
    parts: PartModifiers<TagPart>,
}

impl TagGroup {
    pub fn new(key: impl Into<String>, items: Vec<TagGroupItem>) -> Self {
        Self {
            key: key.into(),
            items,
            gap: 8.0,
            animated: true,
            draggable: false,
            on_close: None,
            on_reorder: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }

    pub fn on_close<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(move |s: rune::StateAccess<'_>, id, tx| {
            f(s.downcast::<S>(), id, tx)
        }));
        self
    }

    pub fn on_reorder<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Vec<String>, &mut Tx) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(move |s: rune::StateAccess<'_>, ord, tx| {
            f(s.downcast::<S>(), ord, tx)
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TagPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();

        let incoming_ids: Vec<String> = self.items.iter().map(|i| i.id.clone()).collect();
        let st_snap = store.get_or_insert_with(scope, &self.key, || TagGroupUiState {
            order: incoming_ids.clone(),
            ..TagGroupUiState::default()
        });

        let controlled_order = self.on_reorder.is_some();
        let controlled_close = self.on_close.is_some();

        let effective_ids: Vec<String> = if controlled_order {
            incoming_ids
        } else {
            let mut merged: Vec<String> = st_snap
                .order
                .iter()
                .filter(|id| incoming_ids.contains(id))
                .cloned()
                .collect();
            for id in &incoming_ids {
                if !merged.contains(id) {
                    merged.push(id.clone());
                }
            }
            merged
        };

        let visible_ids: Vec<String> = effective_ids
            .into_iter()
            .filter(|id| controlled_close || !st_snap.closed.contains(id))
            .collect();

        let dnd = if self.draggable {
            let st_end = store.clone();
            let sc_end = scope.to_owned();
            let gk_end = self.key.clone();
            let reorder_cb = self.on_reorder.clone();
            let order_snap = visible_ids.clone();
            Some(
                DndContext::new(format!("{}/dnd", self.key))
                    .collision_detection(CollisionDetection::ClosestCenter)
                    .activation_distance(1.0)
                    .on_drag_end_erased(move |s, ev, tx| {
                        let Some(next) = ev.reordered_ids(&order_snap) else {
                            return;
                        };
                        if let Some(cb) = &reorder_cb {
                            cb(s, next, tx);
                        } else {
                            st_end.update(&sc_end, &gk_end, TagGroupUiState::default, |u| {
                                u.order = next.clone();
                            });
                        }
                    })
                    .open(cx),
            )
        } else {
            None
        };
        let sortable = dnd.as_ref().map(|d| {
            d.sortable(visible_ids.clone())
                .strategy(SortingStrategy::HorizontalList)
        });

        let mut container = row().key(self.key.clone()).gap(self.gap).flex_wrap().center_y();
        if self.animated && theme.motion {
            container = container.child_exit(
                Transition::scale(0.0).combined(Transition::opacity()),
            );
        }

        for id in &visible_ids {
            let Some(spec) = self.items.iter().find(|item| &item.id == id) else {
                continue;
            };
            let item_key = format!("{}/item/{}", self.key, spec.id);
            let mut tag = Tag::new(spec.label.clone())
                .key(item_key)
                .color(spec.color)
                .closable(spec.closable)
                .animated(self.animated)
                .parts(self.parts.clone());
            if let Some(v) = spec.variant {
                tag = tag.variant(v);
            }
            if let Some(ic) = &spec.icon {
                tag = tag.icon(ic.clone());
            }
            if spec.closable {
                let st_c = store.clone();
                let sc_c = scope.to_owned();
                let gk = self.key.clone();
                let tid = spec.id.clone();
                let user_close = self.on_close.clone();
                tag = tag.on_close_handler(rune::TxHandler::from_erased(move |s, tx| {
                    if let Some(cb) = &user_close {
                        cb(s, &tid, tx);
                    } else {
                        st_c.update(&sc_c, &gk, TagGroupUiState::default, |u| {
                            if !u.closed.contains(&tid) {
                                u.closed.push(tid.clone());
                            }
                        });
                    }
                }));
            }

            let mut built = tag.build(cx);
            if let Some(ref sc) = sortable {
                let s_item = sc
                    .item(&spec.id)
                    .drag_style(SortableDragStyle::TranslateOnly)
                    .cursor(Cursor::Move, Cursor::Move);
                built = s_item.attach_draggable_node(built, theme);
            }

            container = container.child(built);
        }

        container
    }
}
