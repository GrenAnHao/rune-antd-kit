//! Ant Design 24-column responsive `Grid` (`Row`, `Col`, `Breakpoint`, `ScreenMap`) (`Layout`).

use rune::{El, GridTrack, col, el, row};

use super::flex::{FlexAlign, FlexJustify};
use crate::context::UiCtx;
use crate::primitives::PartModifiers;

/// Semantic sub-parts of [`Row`] / [`Col`] customisable via [`PartModifiers<GridPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridPart {
    Row,
    Col,
}

/// Flex sizing mode for [`Col`] (`grid/demo/flex-stretch.tsx`, `flex="100px"`, `flex="auto"`, `flex={2}`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColFlex {
    Grow(f32),
    Auto,
    Px(f32),
    None,
}

pub use antd_tokens::breakpoint::{Breakpoint, ScreenMap, active_breakpoints};

/// One column in a 24-column responsive Ant Design `Row`.
pub struct Col {
    key: Option<String>,
    span: u8,
    offset: u8,
    push: u8,
    pull: u8,
    order: i32,
    xs: Option<u8>,
    sm: Option<u8>,
    md: Option<u8>,
    lg: Option<u8>,
    xl: Option<u8>,
    xxl: Option<u8>,
    flex: Option<ColFlex>,
    child: El,
}

impl Col {
    pub fn new(span: u8, child: El) -> Self {
        Self {
            key: None,
            span: span.min(24),
            offset: 0,
            push: 0,
            pull: 0,
            order: 0,
            xs: None,
            sm: None,
            md: None,
            lg: None,
            xl: None,
            xxl: None,
            flex: None,
            child,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn offset(mut self, offset: u8) -> Self {
        self.offset = offset.min(23);
        self
    }

    /// Shifts column right by `cols` grid tracks (matching Ant Design `Col.push`).
    pub fn push(mut self, cols: u8) -> Self {
        self.push = cols.min(24);
        self
    }

    /// Shifts column left by `cols` grid tracks (matching Ant Design `Col.pull`).
    pub fn pull(mut self, cols: u8) -> Self {
        self.pull = cols.min(24);
        self
    }

    /// Visual flex/grid sort order (smaller numbers render first, matching `Col.order`).
    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    pub fn xs(mut self, span: u8) -> Self { self.xs = Some(span.min(24)); self }
    pub fn sm(mut self, span: u8) -> Self { self.sm = Some(span.min(24)); self }
    pub fn md(mut self, span: u8) -> Self { self.md = Some(span.min(24)); self }
    pub fn lg(mut self, span: u8) -> Self { self.lg = Some(span.min(24)); self }
    pub fn xl(mut self, span: u8) -> Self { self.xl = Some(span.min(24)); self }
    pub fn xxl(mut self, span: u8) -> Self { self.xxl = Some(span.min(24)); self }

    /// Configures flex sizing for `Col` (`flex="100px"`, `flex="auto"`, `flex={2}`, `flex="none"`).
    pub fn flex(mut self, flex: ColFlex) -> Self {
        self.flex = Some(flex);
        self
    }

    pub fn flex_grow(mut self, ratio: f32) -> Self {
        self.flex = Some(ColFlex::Grow(ratio.max(0.0)));
        self
    }

    pub fn flex_px(mut self, px: f32) -> Self {
        self.flex = Some(ColFlex::Px(px.max(0.0)));
        self
    }

    /// Resolves effective column span (`0` hides the column) via mobile-first Ant Design cascade.
    pub fn resolve_span(&self, bp: Breakpoint) -> u8 {
        let mut s = self.span;
        if let Some(v) = self.xs { s = v; }
        if bp >= Breakpoint::Sm && let Some(v) = self.sm { s = v; }
        if bp >= Breakpoint::Md && let Some(v) = self.md { s = v; }
        if bp >= Breakpoint::Lg && let Some(v) = self.lg { s = v; }
        if bp >= Breakpoint::Xl && let Some(v) = self.xl { s = v; }
        if bp >= Breakpoint::Xxl && let Some(v) = self.xxl { s = v; }
        s.min(24)
    }
}

/// 24-column responsive CSS-Grid/Flex-backed row (`Row` + `Col`) with `(gx, gy)` gutters,
/// responsive gutter maps, `flex-stretch`, `wrap`, vertical `align`, `order`, and `push`/`pull`.
pub struct Row {
    key: Option<String>,
    gutter_x: f32,
    gutter_y: f32,
    responsive_gutter_x: Option<[f32; 6]>,
    wrap: bool,
    align: FlexAlign,
    justify: FlexJustify,
    cols: Vec<Col>,
    parts: PartModifiers<GridPart>,
}

impl Row {
    pub fn new() -> Self {
        Self {
            key: None,
            gutter_x: 0.0,
            gutter_y: 0.0,
            responsive_gutter_x: None,
            wrap: true,
            align: FlexAlign::Stretch,
            justify: FlexJustify::Start,
            cols: Vec::new(),
            parts: PartModifiers::default(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn gutter(mut self, x: f32, y: f32) -> Self {
        self.gutter_x = x.max(0.0);
        self.gutter_y = y.max(0.0);
        self.responsive_gutter_x = None;
        self
    }

    /// Configures responsive horizontal gutter (`[xs, sm, md, lg, xl, xxl]`) plus vertical gutter `y`.
    pub fn gutter_responsive(mut self, xs_to_xxl: [f32; 6], y: f32) -> Self {
        self.responsive_gutter_x = Some(xs_to_xxl);
        self.gutter_y = y.max(0.0);
        self
    }

    /// Controls wrapping in flex-column rows (`wrap={false}` for `grid/demo/flex-stretch.tsx`).
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Sets vertical alignment of columns inside each row track (`Start`, `Center`, `End`, `Stretch`).
    pub fn align(mut self, align: FlexAlign) -> Self {
        self.align = align;
        self
    }

    /// Sets horizontal alignment (`Start`, `Center`, `End`, `SpaceBetween`, `SpaceAround`, `SpaceEvenly`).
    pub fn justify(mut self, justify: FlexJustify) -> Self {
        self.justify = justify;
        self
    }

    pub fn col(mut self, c: Col) -> Self {
        self.cols.push(c);
        self
    }

    pub fn cols(mut self, cols: impl IntoIterator<Item = Col>) -> Self {
        self.cols.extend(cols);
        self
    }

    /// Customises semantic sub-parts (`Row`, `Col`).
    pub fn parts(mut self, parts: PartModifiers<GridPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(mut self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let bp = theme.breakpoint();
        let gx = self.responsive_gutter_x.map_or(self.gutter_x, |arr| {
            let idx = match bp {
                Breakpoint::Xs => 0,
                Breakpoint::Sm => 1,
                Breakpoint::Md => 2,
                Breakpoint::Lg => 3,
                Breakpoint::Xl => 4,
                Breakpoint::Xxl => 5,
            };
            arr[idx].max(0.0)
        });
        let gy = self.gutter_y;

        if self.cols.iter().any(|c| c.order != 0) {
            self.cols.sort_by_key(|c| c.order);
        }

        if self.cols.iter().any(|c| c.flex.is_some()) {
            let mut r = row().w_full().min_w(0.0).gaps(gy, gx);
            if self.wrap {
                r = r.flex_wrap();
            }
            r = match self.justify {
                FlexJustify::Start => r.justify_start(),
                FlexJustify::Center => r.justify_center(),
                FlexJustify::End => r.justify_end(),
                FlexJustify::SpaceBetween => r.justify_between(),
                FlexJustify::SpaceAround => r.justify_around(),
                FlexJustify::SpaceEvenly => r.justify_evenly(),
            };
            r = match self.align {
                FlexAlign::Start => r.items_start(),
                FlexAlign::Center => r.items_center(),
                FlexAlign::End => r.items_end(),
                FlexAlign::Baseline => r.items_baseline(),
                FlexAlign::Stretch => r.items_stretch(),
            };
            if let Some(key) = self.key {
                r = r.key(key);
            }
            let children = self.cols.into_iter().filter_map(|c| {
                let span = c.resolve_span(bp);
                if span == 0 && c.flex.is_none() {
                    return None;
                }
                let mut cell = col().min_w(0.0);
                cell = match c.flex {
                    Some(ColFlex::Grow(ratio)) => cell.w(0.0).grow(ratio.max(0.01)),
                    Some(ColFlex::Auto) => cell.w(0.0).grow(1.0),
                    Some(ColFlex::Px(px)) => cell.w(px).shrink_by(0.0),
                    Some(ColFlex::None) => cell.w_fit().shrink_by(0.0),
                    None => cell.w(0.0).grow(span as f32),
                };
                if let Some(key) = c.key {
                    cell = cell.key(key);
                }
                Some(self.parts.apply_part(GridPart::Col, cell.child(c.child), theme))
            });
            let r = self.parts.apply_part(GridPart::Row, r.children(children), theme);
            return self.parts.apply_root(r, theme);
        }

        let tracks = vec![GridTrack::fr(1.0); 24];
        let mut g = el()
            .w_full()
            .min_w(0.0)
            .grid_columns(&tracks)
            .gaps(gy, 0.0);
        g = match self.align {
            FlexAlign::Start => g.items_start(),
            FlexAlign::Center => g.items_center(),
            FlexAlign::End => g.items_end(),
            FlexAlign::Baseline => g.items_baseline(),
            FlexAlign::Stretch => g.items_stretch(),
        };
        if let Some(key) = self.key {
            g = g.key(key);
        }

        let mut children = Vec::new();
        let mut cur_col = 0usize;
        let mut cur_row = 0usize;
        for c in self.cols {
            let span = c.resolve_span(bp);
            if span == 0 {
                continue;
            }
            let offset = if span >= 24 { 0 } else { c.offset.min(24 - span) };
            let need = offset as usize + span as usize;
            if cur_col + need > 24 {
                cur_row += 1;
                cur_col = 0;
            }
            let flow_col = cur_col + offset as usize;
            let visual_col = (flow_col as i32 + c.push as i32 - c.pull as i32)
                .clamp(0, (24 - span) as i32) as usize;
            let mut cell = col()
                .w_full()
                .min_w(0.0)
                .grid_place(visual_col, span as usize, cur_row, 1);
            if gx > 0.0 {
                let left_pad = gx * (visual_col as f32 / 24.0);
                let right_pad = gx * ((24 - visual_col - span as usize) as f32 / 24.0);
                cell = cell.pl(left_pad).pr(right_pad);
            }
            cell = cell.child(c.child);
            if let Some(key) = c.key {
                cell = cell.key(key);
            }
            children.push(self.parts.apply_part(GridPart::Col, cell, theme));
            cur_col = flow_col + span as usize;
        }
        let g = self.parts.apply_part(GridPart::Row, g.children(children), theme);
        self.parts.apply_root(g, theme)
    }
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use rune::el;

    use super::{Col, Row};
    use crate::testing::RuneTestHarness;

    #[test]
    fn grid_24_gutter_aligns_outer_edges_flush() {
        let mut h = RuneTestHarness::new(
            (),
            |_, ui| {
                let c = |k: &str| el().key(k).w_full().h(40.0);
                el().w_full().h_full().child(
                    rune::col()
                        .w(1120.0)
                        .gap(16.0)
                        .child(
                            Row::new()
                                .key("r4")
                                .gutter(20.0, 20.0)
                                .cols([
                                    Col::new(6, c("c4-0")),
                                    Col::new(6, c("c4-1")),
                                    Col::new(6, c("c4-2")),
                                    Col::new(6, c("c4-3")),
                                ])
                                .build(ui),
                        )
                        .child(
                            Row::new()
                                .key("r2")
                                .gutter(20.0, 20.0)
                                .cols([Col::new(12, c("c2-0")), Col::new(12, c("c2-1"))])
                                .build(ui),
                        )
                        .child(
                            el().w(1200.0).child(
                                Row::new()
                                    .key("r-asym")
                                    .gutter(24.0, 0.0)
                                    .cols([Col::new(8, c("ca-0")), Col::new(16, c("ca-1"))])
                                    .build(ui),
                            ),
                        ),
                )
            },
            (1300.0, 300.0),
        );
        h.pump_frames(2, 1.0 / 60.0);

        let rect_of = |key: &str| {
            h.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing element {key}"))
                .rect
        };

        let r4 = rect_of("r4");
        let c4 = [
            rect_of("c4-0"),
            rect_of("c4-1"),
            rect_of("c4-2"),
            rect_of("c4-3"),
        ];
        assert!((c4[0][0] - r4[0]).abs() < 0.5, "c4-0 left={:?} r4={r4:?}", c4[0]);
        assert!(
            ((c4[3][0] + c4[3][2]) - (r4[0] + r4[2])).abs() < 0.5,
            "c4-3 right={:?} r4={r4:?}",
            c4[3]
        );
        for (i, item) in c4.iter().enumerate() {
            assert!((item[2] - 265.0).abs() < 0.5, "c4-{i} width={:?}", item);
        }
        for i in 0..3 {
            let gap = c4[i + 1][0] - (c4[i][0] + c4[i][2]);
            assert!((gap - 20.0).abs() < 0.5, "c4 gap {i}={gap}");
        }

        let r2 = rect_of("r2");
        let c2 = [rect_of("c2-0"), rect_of("c2-1")];
        assert!((c2[0][0] - r2[0]).abs() < 0.5, "c2-0 left={:?} r2={r2:?}", c2[0]);
        assert!(
            ((c2[1][0] + c2[1][2]) - (r2[0] + r2[2])).abs() < 0.5,
            "c2-1 right={:?} r2={r2:?}",
            c2[1]
        );
        assert!((c2[0][2] - 550.0).abs() < 0.5, "c2-0 width={:?}", c2[0]);
        assert!((c2[1][2] - 550.0).abs() < 0.5, "c2-1 width={:?}", c2[1]);
        assert!((c2[1][0] - (c2[0][0] + c2[0][2]) - 20.0).abs() < 0.5);

        let ra = rect_of("r-asym");
        let ca0 = rect_of("ca-0");
        let ca1 = rect_of("ca-1");
        assert!((ca0[0] - ra[0]).abs() < 0.5, "ca-0 left={ca0:?} ra={ra:?}");
        assert!(
            ((ca1[0] + ca1[2]) - (ra[0] + ra[2])).abs() < 0.5,
            "ca-1 right={ca1:?} ra={ra:?}"
        );
        assert!((ca1[0] - (ca0[0] + ca0[2]) - 24.0).abs() < 0.5);
    }
}
