//! State container for the **Data Charts** showcase group (`chart-*`).

use antd_rune::charts::{BarLayoutMode, HeatmapScale, LineCurveMode};

#[derive(Clone, Debug)]
pub struct ChartsShowcaseState {
    pub curve_mode: LineCurveMode,
    pub bar_mode: BarLayoutMode,
    pub heatmap_scale: HeatmapScale,
    pub last_heat_cell: Option<String>,
    pub line_show_labels: bool,
}

impl Default for ChartsShowcaseState {
    fn default() -> Self {
        Self {
            curve_mode: LineCurveMode::Smooth,
            bar_mode: BarLayoutMode::Grouped,
            heatmap_scale: HeatmapScale::SequentialBlue,
            last_heat_cell: None,
            line_show_labels: false,
        }
    }
}
