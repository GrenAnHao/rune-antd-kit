//! Pure-Rust offline vector polygon tables for [`GeoRegionScope::World`] and
//! [`GeoRegionScope::China`] (zero network calls, zero external GeoJSON assets).

/// Offline geographic scope supported by [`ChoroplethMap`](super::ChoroplethMap) and
/// [`GeoScatterMap`](super::GeoScatterMap).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GeoRegionScope {
    #[default]
    World,
    China,
}

/// Static polygon descriptor in `(longitude, latitude)` degrees.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GeoFeature {
    pub code: &'static str,
    pub name_en: &'static str,
    pub name_zh: &'static str,
    pub polygon: &'static [(f32, f32)],
}

/// Bounding box `[lon_min, lon_max, lat_min, lat_max]` for each scope.
pub(crate) fn scope_bounds(scope: GeoRegionScope) -> [f32; 4] {
    match scope {
        GeoRegionScope::World => [-170.0, 180.0, -56.0, 78.0],
        GeoRegionScope::China => [72.0, 136.0, 17.0, 54.5],
    }
}

/// Projects `(lon, lat)` to viewport `[x, y]` with equirectangular scaling preserving aspect ratio.
pub(crate) fn project_lon_lat(
    lon: f32,
    lat: f32,
    bounds: [f32; 4],
    w: f32,
    h: f32,
    zoom: f32,
) -> [f32; 2] {
    let [lon_min, lon_max, lat_min, lat_max] = bounds;
    let d_lon = (lon_max - lon_min).max(1.0);
    let d_lat = (lat_max - lat_min).max(1.0);
    let pad = 14.0_f32;
    let avail_w = (w - pad * 2.0).max(10.0);
    let avail_h = (h - pad * 2.0).max(10.0);
    let sx = avail_w / d_lon;
    let sy = avail_h / d_lat;
    let s = sx.min(sy) * zoom.clamp(0.8, 3.0);
    let ox = (w - d_lon * s) * 0.5;
    let oy = (h - d_lat * s) * 0.5;
    [ox + (lon - lon_min) * s, oy + (lat_max - lat) * s]
}

/// Ray-casting point-in-polygon hit test in projected screen space.
pub(crate) fn point_in_polygon(pt: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let [px, py] = pt;
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let [xi, yi] = poly[i];
        let [xj, yj] = poly[j];
        let dy = yj - yi;
        let denom = if dy.abs() < 1e-6 {
            1e-6_f32.copysign(dy)
        } else {
            dy
        };
        let intersects = ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / denom + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Returns static offline features for the given geographic scope.
pub(crate) fn features_for(scope: GeoRegionScope) -> &'static [GeoFeature] {
    match scope {
        GeoRegionScope::World => WORLD_FEATURES,
        GeoRegionScope::China => CHINA_FEATURES,
    }
}

pub(crate) const WORLD_FEATURES: &[GeoFeature] = &[
    GeoFeature {
        code: "CA",
        name_en: "Canada",
        name_zh: "加拿大",
        polygon: &[
            (-141.0, 69.0), (-124.0, 70.0), (-100.0, 71.0), (-78.0, 68.0), (-64.0, 60.0),
            (-55.0, 52.0), (-67.0, 45.0), (-82.0, 42.5), (-95.0, 49.0), (-123.0, 49.0),
            (-136.0, 57.0), (-141.0, 60.0),
        ],
    },
    GeoFeature {
        code: "US",
        name_en: "United States",
        name_zh: "美国",
        polygon: &[
            (-124.5, 48.5), (-95.0, 49.0), (-82.0, 42.5), (-67.0, 45.0), (-70.0, 41.5),
            (-76.0, 36.0), (-80.5, 25.2), (-84.0, 29.8), (-97.2, 26.0), (-105.0, 31.2),
            (-117.2, 32.5), (-124.5, 40.5),
        ],
    },
    GeoFeature {
        code: "MX",
        name_en: "Mexico",
        name_zh: "墨西哥",
        polygon: &[
            (-117.0, 32.5), (-105.0, 31.2), (-97.2, 26.0), (-94.5, 18.0), (-87.0, 21.0),
            (-92.0, 15.0), (-104.5, 19.0), (-111.0, 25.0),
        ],
    },
    GeoFeature {
        code: "BR",
        name_en: "Brazil",
        name_zh: "巴西",
        polygon: &[
            (-70.0, 2.0), (-60.0, 4.5), (-50.0, 0.5), (-35.0, -6.5), (-38.5, -14.0),
            (-42.0, -23.0), (-53.0, -33.5), (-58.0, -26.0), (-60.0, -18.0), (-71.0, -10.0),
        ],
    },
    GeoFeature {
        code: "AR",
        name_en: "South Cone",
        name_zh: "南美南部",
        polygon: &[
            (-71.0, -18.0), (-60.0, -18.0), (-58.0, -26.0), (-53.0, -33.5), (-65.0, -43.0),
            (-69.0, -54.5), (-74.0, -50.0), (-72.0, -33.0),
        ],
    },
    GeoFeature {
        code: "CO",
        name_en: "Andean North",
        name_zh: "安第斯北区",
        polygon: &[
            (-79.0, 9.0), (-72.0, 12.0), (-62.0, 8.5), (-60.0, 4.5), (-70.0, 2.0),
            (-71.0, -10.0), (-71.0, -18.0), (-80.5, -4.5),
        ],
    },
    GeoFeature {
        code: "GL",
        name_en: "Greenland",
        name_zh: "格陵兰",
        polygon: &[
            (-52.0, 60.0), (-36.0, 65.0), (-20.0, 74.0), (-34.0, 77.5), (-56.0, 76.0),
            (-60.0, 68.0),
        ],
    },
    GeoFeature {
        code: "EU",
        name_en: "Western Europe",
        name_zh: "西欧",
        polygon: &[
            (-9.5, 37.0), (-5.0, 43.0), (-4.0, 48.0), (4.0, 52.0), (9.5, 54.5),
            (15.0, 54.0), (16.5, 48.0), (13.0, 41.0), (5.0, 43.0), (2.0, 39.0), (-5.5, 36.0),
        ],
    },
    GeoFeature {
        code: "GB",
        name_en: "United Kingdom",
        name_zh: "英国",
        polygon: &[
            (-5.5, 50.0), (1.5, 51.5), (0.0, 54.5), (-2.0, 58.2), (-6.0, 57.5), (-5.0, 53.0),
        ],
    },
    GeoFeature {
        code: "NO",
        name_en: "Nordics",
        name_zh: "北欧",
        polygon: &[
            (5.0, 59.0), (10.0, 64.0), (18.0, 69.5), (30.0, 70.0), (29.0, 61.0),
            (20.0, 60.0), (13.0, 56.0),
        ],
    },
    GeoFeature {
        code: "RU",
        name_en: "Russia",
        name_zh: "俄罗斯",
        polygon: &[
            (28.0, 60.0), (42.0, 68.0), (72.0, 72.0), (110.0, 74.0), (150.0, 70.0),
            (172.0, 66.0), (158.0, 54.0), (134.0, 46.0), (120.0, 53.0), (88.0, 49.0),
            (60.0, 51.0), (40.0, 46.0), (30.0, 52.0),
        ],
    },
    GeoFeature {
        code: "AFN",
        name_en: "North Africa",
        name_zh: "北非",
        polygon: &[
            (-17.0, 15.0), (-11.0, 31.0), (10.0, 36.5), (25.0, 31.5), (35.0, 29.0),
            (40.0, 12.0), (22.0, 8.0), (-10.0, 7.0),
        ],
    },
    GeoFeature {
        code: "AFS",
        name_en: "Sub-Saharan Africa",
        name_zh: "撒哈拉以南非洲",
        polygon: &[
            (8.0, 8.0), (22.0, 8.0), (40.0, 12.0), (50.0, 10.5), (41.0, -5.0),
            (35.0, -24.0), (24.0, -34.0), (17.0, -32.0), (12.0, -10.0),
        ],
    },
    GeoFeature {
        code: "ME",
        name_en: "Middle East",
        name_zh: "中东",
        polygon: &[
            (28.0, 37.0), (44.0, 40.0), (56.0, 36.0), (59.0, 22.0), (46.0, 14.0),
            (35.0, 29.0), (34.0, 36.0),
        ],
    },
    GeoFeature {
        code: "KZ",
        name_en: "Central Asia",
        name_zh: "中亚",
        polygon: &[
            (50.0, 46.0), (60.0, 51.0), (88.0, 49.0), (80.0, 39.0), (66.0, 36.0), (54.0, 38.0),
        ],
    },
    GeoFeature {
        code: "IN",
        name_en: "India",
        name_zh: "印度",
        polygon: &[
            (68.0, 24.0), (74.0, 34.0), (82.0, 30.0), (92.0, 26.5), (88.0, 21.0),
            (80.0, 13.0), (77.0, 8.0), (72.5, 19.0),
        ],
    },
    GeoFeature {
        code: "CN",
        name_en: "China",
        name_zh: "中国",
        polygon: &[
            (74.0, 39.5), (87.0, 49.0), (105.0, 42.5), (120.0, 53.0), (134.0, 48.0),
            (130.0, 41.0), (122.0, 39.0), (122.5, 31.0), (118.0, 23.5), (109.0, 20.5),
            (100.0, 22.0), (92.0, 28.0), (80.0, 32.0),
        ],
    },
    GeoFeature {
        code: "SEA",
        name_en: "Southeast Asia",
        name_zh: "东南亚",
        polygon: &[
            (94.0, 21.0), (102.0, 22.0), (109.0, 18.0), (108.0, 9.0), (103.5, 1.5),
            (116.0, 1.0), (121.0, 14.0), (118.0, -7.0), (106.0, -7.5), (96.0, 5.0),
        ],
    },
    GeoFeature {
        code: "JP",
        name_en: "Japan",
        name_zh: "日本",
        polygon: &[
            (130.0, 31.0), (136.0, 34.0), (141.0, 38.0), (145.0, 44.0), (140.5, 43.0),
            (135.0, 36.0), (129.5, 33.5),
        ],
    },
    GeoFeature {
        code: "AU",
        name_en: "Australia",
        name_zh: "澳大利亚",
        polygon: &[
            (114.0, -22.0), (129.0, -12.0), (142.0, -11.0), (153.5, -26.0), (149.5, -37.5),
            (138.0, -35.5), (124.0, -33.5), (114.0, -32.0),
        ],
    },
];

pub(crate) const CHINA_FEATURES: &[GeoFeature] = &[
    GeoFeature {
        code: "NW",
        name_en: "Northwest",
        name_zh: "西北",
        polygon: &[
            (74.0, 39.5), (87.5, 49.0), (96.0, 43.5), (106.0, 42.0), (111.0, 37.5),
            (108.5, 32.5), (99.0, 34.0), (90.0, 36.0), (79.5, 35.5),
        ],
    },
    GeoFeature {
        code: "NC",
        name_en: "North China",
        name_zh: "华北",
        polygon: &[
            (106.0, 42.0), (119.5, 49.5), (121.0, 44.0), (120.0, 39.5), (119.0, 37.5),
            (115.0, 35.5), (111.0, 35.0), (111.0, 37.5),
        ],
    },
    GeoFeature {
        code: "NE",
        name_en: "Northeast",
        name_zh: "东北",
        polygon: &[
            (119.5, 49.5), (124.0, 53.5), (134.8, 48.2), (131.5, 42.5), (124.0, 39.5),
            (120.0, 39.5), (121.0, 44.0),
        ],
    },
    GeoFeature {
        code: "EC",
        name_en: "East China",
        name_zh: "华东",
        polygon: &[
            (115.0, 35.5), (119.0, 37.5), (122.4, 37.2), (122.0, 31.2), (121.2, 27.5),
            (118.2, 24.0), (114.8, 25.0), (114.5, 30.5), (115.5, 34.0),
        ],
    },
    GeoFeature {
        code: "CC",
        name_en: "Central China",
        name_zh: "华中",
        polygon: &[
            (108.5, 32.5), (111.0, 35.0), (115.0, 35.5), (115.5, 34.0), (114.5, 30.5),
            (114.8, 25.0), (110.2, 25.0), (108.8, 29.0),
        ],
    },
    GeoFeature {
        code: "SC",
        name_en: "South China",
        name_zh: "华南",
        polygon: &[
            (105.0, 22.8), (110.2, 25.0), (114.8, 25.0), (117.5, 23.6), (113.5, 21.6),
            (109.5, 20.4), (108.5, 18.3), (106.5, 20.5),
        ],
    },
    GeoFeature {
        code: "SW",
        name_en: "Southwest",
        name_zh: "西南",
        polygon: &[
            (79.5, 35.5), (90.0, 36.0), (99.0, 34.0), (108.5, 32.5), (108.8, 29.0),
            (110.2, 25.0), (105.0, 22.8), (98.5, 23.5), (92.0, 27.8), (85.0, 28.5),
        ],
    },
    GeoFeature {
        code: "TW",
        name_en: "Taiwan",
        name_zh: "台湾",
        polygon: &[
            (120.2, 22.0), (121.6, 25.2), (122.0, 24.4), (121.2, 22.2),
        ],
    },
];
