//! State container for the **Data Charts** showcase group (`chart-*`).

use antd_rune::charts::{BarLayoutMode, ChartLinkGroup, HeatmapScale, LineCurveMode};

const MAX_EVENT_LOG: usize = 12;

#[derive(Clone, Debug)]
pub struct ChartsShowcaseState {
    pub curve_mode: LineCurveMode,
    pub bar_mode: BarLayoutMode,
    pub heatmap_scale: HeatmapScale,
    pub last_heat_cell: Option<String>,
    pub line_show_labels: bool,
    pub link_group: ChartLinkGroup,
    pub anim_replay_all: u64,
    pub line_replay: u64,
    pub bar_replay: u64,
    pub pie_replay: u64,
    pub gauge_replay: u64,
    pub sunburst_replay: u64,
    pub event_log: Vec<String>,
}

impl Default for ChartsShowcaseState {
    fn default() -> Self {
        Self {
            curve_mode: LineCurveMode::Smooth,
            bar_mode: BarLayoutMode::Grouped,
            heatmap_scale: HeatmapScale::SequentialBlue,
            last_heat_cell: None,
            line_show_labels: false,
            link_group: ChartLinkGroup::new("gal-chart-link"),
            anim_replay_all: 0,
            line_replay: 0,
            bar_replay: 0,
            pie_replay: 0,
            gauge_replay: 0,
            sunburst_replay: 0,
            event_log: Vec::new(),
        }
    }
}

impl ChartsShowcaseState {
    pub fn push_event(&mut self, entry: String) {
        if self.event_log.first().is_some_and(|head| head == &entry) {
            return;
        }
        self.event_log.insert(0, entry);
        if self.event_log.len() > MAX_EVENT_LOG {
            self.event_log.truncate(MAX_EVENT_LOG);
        }
    }
}
