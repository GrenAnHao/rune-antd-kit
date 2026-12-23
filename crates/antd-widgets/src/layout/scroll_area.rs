//! Reusable scroll viewport container backed by the shared zero-commit `Live` overlay scrollbar.

use std::rc::Rc;

use rune::{Color, El, ScrollPos, ScrollSpec, col};

use antd_primitives::primitives::overlay_scrollbar::{
    ScrollBarConfig, build_scrollbar_track, get_or_init_handles,
};
pub use antd_primitives::primitives::overlay_scrollbar::{
    OverlayScrollBarInsets, OverlayScrollBarStyle, ScrollBarVisibility,
};

use crate::context::UiCtx;
use crate::primitives::PartModifiers;
use crate::theme::AntTheme;

/// Semantic sub-parts of [`ScrollArea`] customisable via [`PartModifiers<ScrollAreaPart>`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollAreaPart {
    #[default]
    Root,
    Viewport,
}

/// Bounded scroll container with an automatic `Live`-driven overlay scrollbar that hides when
/// content fits and drags with zero view rebuilds.
pub struct ScrollArea {
    key: String,
    scroll_y: bool,
    scroll_x: bool,
    stick_bottom: bool,
    scrollbar: ScrollBarVisibility,
    style: Option<OverlayScrollBarStyle>,
    insets: OverlayScrollBarInsets,
    padding: Option<[f32; 4]>,
    gap: Option<f32>,
    bg: Option<Color>,
    width: Option<f32>,
    height: Option<f32>,
    full_width: bool,
    grow: Option<f32>,
    children: Vec<El>,
    parts: PartModifiers<ScrollAreaPart>,
}

impl ScrollArea {
    /// Creates a vertical [`ScrollArea`] keyed `key` with [`ScrollBarVisibility::Always`]
    /// (shown automatically whenever content overflows, hidden when it fits).
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            scroll_y: true,
            scroll_x: false,
            stick_bottom: false,
            scrollbar: ScrollBarVisibility::Always,
            style: None,
            insets: OverlayScrollBarInsets::ZERO,
            padding: None,
            gap: None,
            bg: None,
            width: None,
            height: None,
            full_width: false,
            grow: None,
            children: Vec::new(),
            parts: PartModifiers::default(),
        }
    }

    pub fn scroll_y(mut self, enabled: bool) -> Self {
        self.scroll_y = enabled;
        self
    }

    pub fn scroll_x(mut self, enabled: bool) -> Self {
        self.scroll_x = enabled;
        self
    }

    pub fn stick_bottom(mut self, enabled: bool) -> Self {
        self.stick_bottom = enabled;
        self
    }

    pub fn scrollbar(mut self, visibility: impl Into<ScrollBarVisibility>) -> Self {
        self.scrollbar = visibility.into();
        self
    }

    pub fn scrollbar_style(mut self, style: OverlayScrollBarStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub fn scrollbar_insets(mut self, insets: OverlayScrollBarInsets) -> Self {
        self.insets = insets;
        self
    }

    pub fn padding(mut self, p: f32) -> Self {
        self.padding = Some([p, p, p, p]);
        self
    }

    pub fn px(mut self, px: f32) -> Self {
        let [t, _, b, _] = self.padding.unwrap_or([0.0; 4]);
        self.padding = Some([t, px, b, px]);
        self
    }

    pub fn py(mut self, py: f32) -> Self {
        let [_, r, _, l] = self.padding.unwrap_or([0.0; 4]);
        self.padding = Some([py, r, py, l]);
        self
    }

    /// Sets viewport padding in `[top, right, bottom, left]` order.
    pub fn padding_sides(mut self, sides: [f32; 4]) -> Self {
        self.padding = Some(sides);
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    pub fn bg(mut self, bg: Color) -> Self {
        self.bg = Some(bg);
        self
    }

    pub fn w(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn w_full(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn h(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn grow(mut self, grow: f32) -> Self {
        self.grow = Some(grow);
        self
    }

    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ScrollAreaPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_part(
        mut self,
        part: ScrollAreaPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let with_bars = self.scrollbar != ScrollBarVisibility::Never && (self.scroll_y || self.scroll_x);
        let style = self.style.unwrap_or_else(|| OverlayScrollBarStyle::table(theme));

        let mut vp = col()
            .key(self.key.clone())
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0);
        if let Some([t, r, b, l]) = self.padding {
            vp = vp.pt(t).pr(r).pb(b).pl(l);
        }
        if let Some(gap) = self.gap {
            vp = vp.gap(gap);
        }
        vp = vp.children(self.children);
        vp = match (self.scroll_y, self.scroll_x) {
            (true, true) => vp.scroll_xy(),
            (true, false) => vp.scroll(ScrollSpec {
                stick_bottom: self.stick_bottom,
            }),
            (false, true) => vp.scroll_x(),
            (false, false) => vp,
        };

        let mut area = col().key(format!("{}/area", self.key)).min_h(0.0);
        if let Some(w) = self.width {
            area = area.w(w);
        } else if self.full_width || self.grow.is_none() {
            area = area.w_full().min_w(0.0);
        } else {
            area = area.min_w(0.0);
        }
        if let Some(h) = self.height {
            area = area.h(h);
        } else {
            area = area.h_full();
        }
        if let Some(g) = self.grow {
            area = area.grow(g);
        }
        if let Some(bg) = self.bg {
            area = area.fill(bg);
        }

        let handles = with_bars.then(|| {
            let h = get_or_init_handles(cx.store(), cx.scope(), &format!("{}/sb", self.key));
            h.configure(ScrollBarConfig {
                visibility: self.scrollbar,
                allow_v: self.scroll_y,
                allow_h: self.scroll_x,
                split_axes: false,
                gutter_h: false,
                insets: self.insets,
                style,
            });
            h
        });

        if let Some(ref h) = handles {
            let h_sync = Rc::clone(h);
            vp = vp.chain_scroll_offset(move |pos: ScrollPos| h_sync.sync(pos));
            let h_hover = Rc::clone(h);
            area = area.on_hover_change_any(move |hovered: bool, tx| {
                tx.live_only();
                h_hover.set_area_hovered(hovered);
            });
        }

        let vp = self.parts.apply_part(ScrollAreaPart::Viewport, vp, theme);
        area = area.child(vp);

        if let Some(h) = handles {
            if self.scroll_y {
                area = area.child(build_scrollbar_track(
                    Rc::clone(&h),
                    1,
                    &self.key,
                    self.key.clone(),
                    self.scrollbar,
                    style,
                ));
            }
            if self.scroll_x {
                area = area.child(build_scrollbar_track(
                    h,
                    0,
                    &self.key,
                    self.key.clone(),
                    self.scrollbar,
                    style,
                ));
            }
        }

        let area = self.parts.apply_part(ScrollAreaPart::Root, area, theme);
        self.parts.apply_root(area, theme)
    }
}

#[cfg(test)]
mod tests {
    use rune::el;

    use antd_primitives::primitives::overlay_scrollbar::get_or_init_handles;

    use super::ScrollArea;
    use crate::testing::RuneTestHarness;

    #[test]
    fn scroll_area_shows_draggable_bar_on_overflow_and_hides_when_content_fits() {
        let mut h = RuneTestHarness::new(
            (),
            |_, ui| {
                ScrollArea::new("sa-over")
                    .w(320.0)
                    .h(200.0)
                    .child(el().w_full().h(900.0))
                    .build(ui)
            },
            (360.0, 240.0),
        );
        h.pump_frames(3, 1.0 / 60.0);

        let area = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sa-over/area"))
            .unwrap()
            .rect;
        let track = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sa-over/v-scrollbar"))
            .unwrap()
            .rect;
        let thumb = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sa-over/v-scrollbar-thumb"))
            .unwrap()
            .rect;

        assert!(track[2] > 0.0 && track[3] > 0.0, "track={track:?}");
        assert!(thumb[2] > 0.0 && thumb[3] > 0.0, "thumb={thumb:?}");
        assert!(
            ((track[0] + track[2]) - (area[0] + area[2])).abs() < 1.0,
            "track must hug right edge: track={track:?}, area={area:?}"
        );

        let rebuilds0 = h.runtime().stats.rebuilds;
        let tx = thumb[0] + thumb[2] * 0.5;
        let ty = thumb[1] + thumb[3] * 0.5;
        h.runtime_mut().pointer_move(tx, ty);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(tx, ty);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(tx, ty + 80.0);
        h.pump_frames(2, 1.0 / 60.0);
        h.runtime_mut().pointer_up(tx, ty + 80.0);
        h.pump_frames(2, 1.0 / 60.0);

        let handles = get_or_init_handles(&h.store(), "", "sa-over/sb");
        assert!(handles.scroll_pos(1).offset[1] > 100.0, "drag must scroll viewport");
        assert_eq!(h.runtime().stats.rebuilds, rebuilds0, "drag must cause 0 rebuilds");

        let mut h_fit = RuneTestHarness::new(
            (),
            |_, ui| {
                ScrollArea::new("sa-fit")
                    .w(320.0)
                    .h(200.0)
                    .child(el().w_full().h(120.0))
                    .build(ui)
            },
            (360.0, 240.0),
        );
        h_fit.pump_frames(3, 1.0 / 60.0);
        let fit_track = h_fit
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("sa-fit/v-scrollbar"))
            .unwrap()
            .rect;
        assert!(fit_track[3].abs() < 0.5, "non-overflowing track must collapse: {fit_track:?}");
    }
}
