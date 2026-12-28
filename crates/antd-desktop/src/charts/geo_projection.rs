//! Cartographic projections ([`MapProjection`]), pre-triangulated `rune::Area` caches
//! (`OnceLock`, zero `thread_local!`), viewport transforms, and ray-cast `MultiPolygon` hit testing.

use std::f32::consts::FRAC_PI_4;
use std::sync::{Arc, OnceLock};

use rune::{Area, FillRule, Path};

use super::geo_data::{GeoMapData, GeoRegionScope};

/// Geographic projection used by [`ChoroplethMap`](super::ChoroplethMap) and
/// [`GeoScatterMap`](super::GeoScatterMap).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapProjection {
    /// Natural Earth pseudocylindrical projection (Tom Patterson / Šavrič polynomial; default for World).
    NaturalEarth,
    /// Albers equal-area conic projection (`25°N, 47°N`, central meridian `105°E`; default for China).
    AlbersChina,
    /// Plate Carrée equirectangular projection.
    Equirectangular,
    /// Spherical Web Mercator clamped to `[-82°, 82°]` latitude.
    Mercator,
}

impl MapProjection {
    /// Default cartographic projection for a built-in [`GeoRegionScope`].
    pub const fn default_for(scope: GeoRegionScope) -> Self {
        match scope {
            GeoRegionScope::World => Self::NaturalEarth,
            GeoRegionScope::China => Self::AlbersChina,
        }
    }

    /// Projects `(lon_deg, lat_deg)` into canonical Y-down coordinates (North is `-Y`).
    /// Guaranteed finite without `NaN` for any finite or out-of-range geographic coordinate.
    pub fn project(self, lon_deg: f32, lat_deg: f32) -> [f32; 2] {
        let lon_c = if lon_deg.is_finite() {
            lon_deg.clamp(-180.0, 180.0)
        } else {
            0.0
        };
        let lat_c = if lat_deg.is_finite() {
            lat_deg.clamp(-90.0, 90.0)
        } else {
            0.0
        };
        match self {
            Self::NaturalEarth => {
                let lon = lon_c.to_radians();
                let phi = lat_c.to_radians();
                let p2 = phi * phi;
                let p4 = p2 * p2;
                let l = 0.870_700
                    + p2 * (-0.131_979 + p2 * (-0.013_791 + p4 * (0.003_971 + p2 * -0.001_529)));
                let d = phi
                    * (1.007_226
                        + p2 * (0.015_085
                            + p2 * (-0.044_475 + p4 * (0.028_874 + p2 * -0.005_916))));
                [lon * l, -d]
            }
            Self::AlbersChina => {
                let phi1 = 25.0_f32.to_radians();
                let phi2 = 47.0_f32.to_radians();
                let phi0 = 35.0_f32.to_radians();
                let n = 0.5 * (phi1.sin() + phi2.sin());
                let c = phi1.cos().powi(2) + 2.0 * n * phi1.sin();
                let rho0 = (c - 2.0 * n * phi0.sin()).max(0.0).sqrt() / n;
                let theta = n * (lon_c - 105.0).to_radians();
                let phi = lat_c.clamp(-85.0, 85.0).to_radians();
                let rho = (c - 2.0 * n * phi.sin()).max(0.0).sqrt() / n;
                [rho * theta.sin(), -(rho0 - rho * theta.cos())]
            }
            Self::Equirectangular => [lon_c.to_radians(), -lat_c.to_radians()],
            Self::Mercator => {
                let lon = lon_c.to_radians();
                let phi = lat_c.clamp(-82.0, 82.0).to_radians();
                [lon, -((FRAC_PI_4 + phi * 0.5).tan().ln())]
            }
        }
    }
}

/// Ray-casting point-in-polygon hit test in 2D space.
pub fn point_in_polygon(pt: [f32; 2], poly: &[[f32; 2]]) -> bool {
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

/// Returns `true` if `pt` lies inside any outer ring of a `MultiPolygon`.
pub fn point_in_multi_polygon(pt: [f32; 2], rings: &[Vec<[f32; 2]>]) -> bool {
    rings.iter().any(|r| point_in_polygon(pt, r))
}

/// Pre-projected, pre-triangulated geometry for a single region feature.
#[derive(Clone, Debug)]
pub(crate) struct ProjectedFeatureCache {
    pub code: String,
    pub alt_code: String,
    pub name_en: String,
    pub name_zh: String,
    pub area: Area,
    pub rings: Vec<Vec<[f32; 2]>>,
    pub ring_aabbs: Vec<[f32; 4]>,
    pub aabb: [f32; 4],
    pub center: [f32; 2],
    /// `true` when any higher-indexed feature (drawn on top) has a ring AABB overlapping
    /// one of this feature's ring AABBs, so O(1) hint hits must fall back to the spatial grid.
    pub has_enclave_above: bool,
}

pub(crate) const SPATIAL_GRID_COLS: usize = 16;
pub(crate) const SPATIAL_GRID_ROWS: usize = 8;

/// Uniform `16x8` spatial grid storing candidate feature indices per cell in reverse draw order.
#[derive(Clone, Debug)]
pub(crate) struct SpatialGrid {
    bounds: [f32; 4],
    inv_cell_w: f32,
    inv_cell_h: f32,
    cells: Vec<Vec<usize>>,
}

impl SpatialGrid {
    pub(crate) fn build(features: &[ProjectedFeatureCache], bounds: [f32; 4]) -> Self {
        let [x0, x1, y0, y1] = bounds;
        let width = (x1 - x0).max(1e-5);
        let height = (y1 - y0).max(1e-5);
        let inv_cell_w = SPATIAL_GRID_COLS as f32 / width;
        let inv_cell_h = SPATIAL_GRID_ROWS as f32 / height;
        let cell_count = SPATIAL_GRID_COLS * SPATIAL_GRID_ROWS;
        let mut cells: Vec<Vec<usize>> = vec![Vec::new(); cell_count];

        // Iterate in reverse draw order so every cell holds descending indices (enclaves first).
        for (idx, feat) in features.iter().enumerate().rev() {
            for &[rx0, rx1, ry0, ry1] in &feat.ring_aabbs {
                let cx0 = (((rx0 - x0) * inv_cell_w).floor() as isize)
                    .clamp(0, (SPATIAL_GRID_COLS - 1) as isize) as usize;
                let cx1 = (((rx1 - x0) * inv_cell_w).floor() as isize)
                    .clamp(0, (SPATIAL_GRID_COLS - 1) as isize) as usize;
                let cy0 = (((ry0 - y0) * inv_cell_h).floor() as isize)
                    .clamp(0, (SPATIAL_GRID_ROWS - 1) as isize) as usize;
                let cy1 = (((ry1 - y0) * inv_cell_h).floor() as isize)
                    .clamp(0, (SPATIAL_GRID_ROWS - 1) as isize) as usize;
                for cy in cy0..=cy1 {
                    let row_off = cy * SPATIAL_GRID_COLS;
                    for cx in cx0..=cx1 {
                        let cell = &mut cells[row_off + cx];
                        if cell.last().copied() != Some(idx) {
                            cell.push(idx);
                        }
                    }
                }
            }
        }

        // Preserve strictly descending order per cell in case a feature's rings touch cells out of sequence.
        for cell in &mut cells {
            cell.sort_unstable_by(|a, b| b.cmp(a));
            cell.dedup();
        }

        Self {
            bounds,
            inv_cell_w,
            inv_cell_h,
            cells,
        }
    }

    #[inline]
    pub(crate) fn candidates(&self, pt: [f32; 2]) -> &[usize] {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return &[];
        }
        let [x0, x1, y0, y1] = self.bounds;
        if pt[0] < x0 - 1e-4 || pt[0] > x1 + 1e-4 || pt[1] < y0 - 1e-4 || pt[1] > y1 + 1e-4 {
            return &[];
        }
        let cx = (((pt[0] - x0) * self.inv_cell_w).floor() as isize)
            .clamp(0, (SPATIAL_GRID_COLS - 1) as isize) as usize;
        let cy = (((pt[1] - y0) * self.inv_cell_h).floor() as isize)
            .clamp(0, (SPATIAL_GRID_ROWS - 1) as isize) as usize;
        &self.cells[cy * SPATIAL_GRID_COLS + cx]
    }
}

/// Returns `true` when two `[x_min, x_max, y_min, y_max]` AABBs overlap (inclusive boundary).
#[inline]
pub(crate) fn aabb_intersects(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] <= b[1] && a[1] >= b[0] && a[2] <= b[3] && a[3] >= b[2]
}

/// Pre-projected South China Sea (`南海诸岛`) inset context rendered inside the bottom-right box.
#[derive(Clone, Debug)]
pub(crate) struct ScsInsetCache {
    pub proj_bounds: [f32; 4],
    pub coastal_indices: Vec<usize>,
    pub graticule: Vec<Vec<[f32; 2]>>,
    pub lines: Vec<Vec<[f32; 2]>>,
    pub islands: Vec<Vec<[f32; 2]>>,
    pub island_areas: Vec<Area>,
}

/// Pre-projected, pre-triangulated basemap cache for a `(GeoMapData, MapProjection)` pair.
#[derive(Clone, Debug)]
pub(crate) struct ProjectedMapCache {
    pub features: Vec<ProjectedFeatureCache>,
    pub spatial_grid: SpatialGrid,
    pub proj_bounds: [f32; 4],
    pub globe_outline: Option<Vec<[f32; 2]>>,
    pub globe_area: Option<Area>,
    pub graticule: Vec<Vec<[f32; 2]>>,
    pub scs_inset: Option<ScsInsetCache>,
}

impl ProjectedMapCache {
    /// Builds a projected cache from arbitrary [`GeoMapData`] and [`MapProjection`].
    pub(crate) fn build(data: &GeoMapData, proj: MapProjection, is_world_globe: bool) -> Self {
        let mut features = Vec::with_capacity(data.features.len());
        let mut feat_bounds = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];

        for feat in &data.features {
            let mut path = Path::new();
            let mut rings = Vec::with_capacity(feat.rings.len());
            let mut ring_aabbs = Vec::with_capacity(feat.rings.len());
            let mut aabb = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];

            for raw_ring in &feat.rings {
                if raw_ring.len() < 3 {
                    continue;
                }
                let mut proj_ring = Vec::with_capacity(raw_ring.len());
                let mut r_aabb = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];
                for &(lon, lat) in raw_ring {
                    let p = proj.project(lon, lat);
                    if p[0].is_finite() && p[1].is_finite() {
                        r_aabb[0] = r_aabb[0].min(p[0]);
                        r_aabb[1] = r_aabb[1].max(p[0]);
                        r_aabb[2] = r_aabb[2].min(p[1]);
                        r_aabb[3] = r_aabb[3].max(p[1]);
                        proj_ring.push(p);
                    }
                }
                if proj_ring.len() < 3 {
                    continue;
                }
                aabb[0] = aabb[0].min(r_aabb[0]);
                aabb[1] = aabb[1].max(r_aabb[1]);
                aabb[2] = aabb[2].min(r_aabb[2]);
                aabb[3] = aabb[3].max(r_aabb[3]);
                path = path.polygon(proj_ring.clone());
                rings.push(proj_ring);
                ring_aabbs.push(r_aabb);
            }

            if rings.is_empty() {
                continue;
            }
            feat_bounds[0] = feat_bounds[0].min(aabb[0]);
            feat_bounds[1] = feat_bounds[1].max(aabb[1]);
            feat_bounds[2] = feat_bounds[2].min(aabb[2]);
            feat_bounds[3] = feat_bounds[3].max(aabb[3]);

            features.push(ProjectedFeatureCache {
                code: feat.code.clone(),
                alt_code: feat.alt_code.clone(),
                name_en: feat.name_en.clone(),
                name_zh: feat.name_zh.clone(),
                area: Area::new(&path, FillRule::EvenOdd),
                rings,
                ring_aabbs,
                aabb,
                center: proj.project(feat.center.0, feat.center.1),
                has_enclave_above: false,
            });
        }

        // Precompute conservative enclave-above flags: true iff any feature drawn later (j > i)
        // has a ring AABB overlapping any ring AABB of feature i.
        let n_feat = features.len();
        for i in 0..n_feat {
            let mut has_above = false;
            let aabb_i = features[i].aabb;
            'outer: for j in (i + 1)..n_feat {
                if !aabb_intersects(aabb_i, features[j].aabb) {
                    continue;
                }
                for &ri in &features[i].ring_aabbs {
                    for &rj in &features[j].ring_aabbs {
                        if aabb_intersects(ri, rj) {
                            has_above = true;
                            break 'outer;
                        }
                    }
                }
            }
            features[i].has_enclave_above = has_above;
        }

        let (globe_outline, globe_area, graticule, proj_bounds) = if is_world_globe {
            let lat_min = -60.0_f32;
            let lat_max = if proj == MapProjection::Mercator {
                82.0_f32
            } else {
                85.0_f32
            };
            let outline = sample_globe_outline(proj, lat_min, lat_max);
            let mut g_bounds = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];
            for p in &outline {
                g_bounds[0] = g_bounds[0].min(p[0]);
                g_bounds[1] = g_bounds[1].max(p[0]);
                g_bounds[2] = g_bounds[2].min(p[1]);
                g_bounds[3] = g_bounds[3].max(p[1]);
            }
            let g_path = Path::new().polygon(outline.clone());
            let g_area = Area::new(&g_path, FillRule::NonZero);
            let grat = sample_world_graticule(proj, lat_min, lat_max);
            (Some(outline), Some(g_area), grat, g_bounds)
        } else {
            let grat = if !data.inset_lines.is_empty() {
                sample_rect_graticule(proj, [80, 90, 100, 110, 120, 130], [20, 30, 40, 50], [73.0, 136.0, 17.0, 54.0])
            } else {
                Vec::new()
            };
            let b = if feat_bounds[0].is_finite() {
                feat_bounds
            } else {
                [-1.0, 1.0, -1.0, 1.0]
            };
            (None, None, grat, b)
        };

        let scs_inset = if !data.inset_lines.is_empty() {
            const COASTAL_CODES: &[&str] = &[
                "440000", "450000", "460000", "350000", "710000", "810000", "820000",
            ];
            let coastal_indices: Vec<usize> = features
                .iter()
                .enumerate()
                .filter(|(_, f)| COASTAL_CODES.contains(&f.code.as_str()))
                .map(|(i, _)| i)
                .collect();
            let mut ib = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];
            let scs_lon_min = 105.5_f32;
            let scs_lon_max = 123.8_f32;
            let scs_lat_min = 2.2_f32;
            let scs_lat_max = 24.8_f32;
            for step in 0..=16 {
                let t = step as f32 / 16.0;
                let lon = scs_lon_min + (scs_lon_max - scs_lon_min) * t;
                let lat = scs_lat_min + (scs_lat_max - scs_lat_min) * t;
                for p in [
                    proj.project(lon, scs_lat_min),
                    proj.project(lon, scs_lat_max),
                    proj.project(scs_lon_min, lat),
                    proj.project(scs_lon_max, lat),
                ] {
                    ib[0] = ib[0].min(p[0]);
                    ib[1] = ib[1].max(p[0]);
                    ib[2] = ib[2].min(p[1]);
                    ib[3] = ib[3].max(p[1]);
                }
            }
            let lines: Vec<Vec<[f32; 2]>> = data
                .inset_lines
                .iter()
                .map(|line| line.iter().map(|&(lon, lat)| proj.project(lon, lat)).collect())
                .collect();
            let mut islands = Vec::with_capacity(data.inset_islands.len());
            let mut island_areas = Vec::with_capacity(data.inset_islands.len());
            for raw in &data.inset_islands {
                if raw.len() < 3 {
                    continue;
                }
                let pr: Vec<[f32; 2]> = raw.iter().map(|&(lon, lat)| proj.project(lon, lat)).collect();
                let path = Path::new().polygon(pr.clone());
                island_areas.push(Area::new(&path, FillRule::NonZero));
                islands.push(pr);
            }
            let grat = sample_rect_graticule(
                proj,
                [110, 115, 120],
                [5, 10, 15, 20],
                [scs_lon_min, scs_lon_max, scs_lat_min, scs_lat_max],
            );
            Some(ScsInsetCache {
                proj_bounds: ib,
                coastal_indices,
                graticule: grat,
                lines,
                islands,
                island_areas,
            })
        } else {
            None
        };

        let grid_bounds = if feat_bounds[0].is_finite() {
            [
                proj_bounds[0].min(feat_bounds[0]),
                proj_bounds[1].max(feat_bounds[1]),
                proj_bounds[2].min(feat_bounds[2]),
                proj_bounds[3].max(feat_bounds[3]),
            ]
        } else {
            proj_bounds
        };
        let spatial_grid = SpatialGrid::build(&features, grid_bounds);

        Self {
            features,
            spatial_grid,
            proj_bounds,
            globe_outline,
            globe_area,
            graticule,
            scs_inset,
        }
    }

    /// Returns the built-in cached projection using `OnceLock<Arc<...>>` (zero `thread_local!`, zero per-frame clone).
    pub(crate) fn builtin(scope: GeoRegionScope, proj: MapProjection) -> &'static Arc<Self> {
        static WORLD_NE: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();
        static WORLD_AL: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();
        static WORLD_EQ: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();
        static WORLD_ME: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();
        static CHINA_NE: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();
        static CHINA_AL: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();
        static CHINA_EQ: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();
        static CHINA_ME: OnceLock<Arc<ProjectedMapCache>> = OnceLock::new();

        let (slot, is_world) = match (scope, proj) {
            (GeoRegionScope::World, MapProjection::NaturalEarth) => (&WORLD_NE, true),
            (GeoRegionScope::World, MapProjection::AlbersChina) => (&WORLD_AL, false),
            (GeoRegionScope::World, MapProjection::Equirectangular) => (&WORLD_EQ, true),
            (GeoRegionScope::World, MapProjection::Mercator) => (&WORLD_ME, true),
            (GeoRegionScope::China, MapProjection::NaturalEarth) => (&CHINA_NE, false),
            (GeoRegionScope::China, MapProjection::AlbersChina) => (&CHINA_AL, false),
            (GeoRegionScope::China, MapProjection::Equirectangular) => (&CHINA_EQ, false),
            (GeoRegionScope::China, MapProjection::Mercator) => (&CHINA_ME, false),
        };
        slot.get_or_init(|| Arc::new(Self::build(GeoMapData::for_scope(scope), proj, is_world)))
    }

    /// Hits features in reverse draw order (enclaves first) using AABB rejection + full multi-ring ray cast.
    #[cfg(test)]
    pub(crate) fn hit_test_canonical(&self, pt: [f32; 2]) -> Option<usize> {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return None;
        }
        for (idx, feat) in self.features.iter().enumerate().rev() {
            if feature_contains_point(feat, pt) {
                return Some(idx);
            }
        }
        None
    }

    /// Accelerated canonical hit test combining an O(1) last-hovered enclave-safe fast path
    /// with the `16x8` reverse-draw-order [`SpatialGrid`]. Guaranteed identical to
    /// [`Self::hit_test_canonical`].
    pub(crate) fn hit_test_canonical_fast(
        &self,
        pt: [f32; 2],
        hint_idx: Option<usize>,
    ) -> Option<usize> {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return None;
        }
        if let Some(hi) = hint_idx
            && let Some(feat) = self.features.get(hi)
            && !feat.has_enclave_above
            && feature_contains_point(feat, pt)
        {
            return Some(hi);
        }
        self.spatial_grid
            .candidates(pt)
            .iter()
            .copied()
            .find(|&idx| feature_contains_point(&self.features[idx], pt))
    }
}

#[inline]
fn feature_contains_point(feat: &ProjectedFeatureCache, pt: [f32; 2]) -> bool {
    let [x0, x1, y0, y1] = feat.aabb;
    if pt[0] < x0 || pt[0] > x1 || pt[1] < y0 || pt[1] > y1 {
        return false;
    }
    for (ring, &[rx0, rx1, ry0, ry1]) in feat.rings.iter().zip(&feat.ring_aabbs) {
        if pt[0] < rx0 || pt[0] > rx1 || pt[1] < ry0 || pt[1] > ry1 {
            continue;
        }
        if point_in_polygon(pt, ring) {
            return true;
        }
    }
    false
}

fn sample_globe_outline(proj: MapProjection, lat_min: f32, lat_max: f32) -> Vec<[f32; 2]> {
    let mut pts = Vec::with_capacity(320);
    // Top edge: -180..=180 at lat_max
    let mut lon = -180.0_f32;
    while lon < 180.0 {
        pts.push(proj.project(lon, lat_max));
        lon += 4.0;
    }
    // Right meridian: lat_max..=lat_min at +180
    let mut lat = lat_max;
    while lat > lat_min {
        pts.push(proj.project(180.0, lat));
        lat -= 2.5;
    }
    // Bottom edge: 180..=-180 at lat_min
    let mut lon = 180.0_f32;
    while lon > -180.0 {
        pts.push(proj.project(lon, lat_min));
        lon -= 4.0;
    }
    // Left meridian: lat_min..=lat_max at -180
    let mut lat = lat_min;
    while lat < lat_max {
        pts.push(proj.project(-180.0, lat));
        lat += 2.5;
    }
    pts
}

fn sample_world_graticule(proj: MapProjection, lat_min: f32, lat_max: f32) -> Vec<Vec<[f32; 2]>> {
    let mut lines = Vec::new();
    for lon_i in [-150, -120, -90, -60, -30, 0, 30, 60, 90, 120, 150] {
        let lon = lon_i as f32;
        let mut line = Vec::new();
        let mut lat = lat_min;
        while lat < lat_max {
            line.push(proj.project(lon, lat));
            lat += 3.0;
        }
        line.push(proj.project(lon, lat_max));
        lines.push(line);
    }
    for lat_i in [-60, -30, 0, 30, 60] {
        let lat = lat_i as f32;
        if lat < lat_min || lat > lat_max {
            continue;
        }
        let mut line = Vec::new();
        let mut lon = -180.0_f32;
        while lon < 180.0 {
            line.push(proj.project(lon, lat));
            lon += 4.0;
        }
        line.push(proj.project(180.0, lat));
        lines.push(line);
    }
    lines
}

fn sample_rect_graticule<const ML: usize, const MP: usize>(
    proj: MapProjection,
    meridians: [i32; ML],
    parallels: [i32; MP],
    bounds: [f32; 4],
) -> Vec<Vec<[f32; 2]>> {
    let [lon_min, lon_max, lat_min, lat_max] = bounds;
    let mut lines = Vec::with_capacity(ML + MP);
    for lon_i in meridians {
        let lon = lon_i as f32;
        if lon <= lon_min || lon >= lon_max {
            continue;
        }
        let mut line = Vec::with_capacity(17);
        for s in 0..=16 {
            let lat = lat_min + (lat_max - lat_min) * (s as f32 / 16.0);
            line.push(proj.project(lon, lat));
        }
        lines.push(line);
    }
    for lat_i in parallels {
        let lat = lat_i as f32;
        if lat <= lat_min || lat >= lat_max {
            continue;
        }
        let mut line = Vec::with_capacity(17);
        for s in 0..=16 {
            let lon = lon_min + (lon_max - lon_min) * (s as f32 / 16.0);
            line.push(proj.project(lon, lat));
        }
        lines.push(line);
    }
    lines
}

/// Affine screen transform mapping canonical projected coordinates to viewport pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MapViewportTransform {
    pub scale: f32,
    pub tx: f32,
    pub ty: f32,
}

impl MapViewportTransform {
    /// Fits canonical `bounds = [x_min, x_max, y_min, y_max]` into `w × h` with padding, `zoom`, and `pan`.
    pub(crate) fn fit(
        bounds: [f32; 4],
        w: f32,
        h: f32,
        pad_x: f32,
        pad_y: f32,
        zoom: f32,
        pan: [f32; 2],
    ) -> Self {
        let [bx0, bx1, by0, by1] = bounds;
        let dw = (bx1 - bx0).max(1e-5);
        let dh = (by1 - by0).max(1e-5);
        let avail_w = (w - pad_x * 2.0).max(10.0);
        let avail_h = (h - pad_y * 2.0).max(10.0);
        let scale = (avail_w / dw).min(avail_h / dh) * zoom.clamp(0.8, 8.0);
        let mid_x = (bx0 + bx1) * 0.5;
        let mid_y = (by0 + by1) * 0.5;
        let tx = w * 0.5 + pan[0] - mid_x * scale;
        let ty = h * 0.5 + pan[1] - mid_y * scale;
        Self { scale, tx, ty }
    }

    #[inline]
    pub(crate) fn to_screen(self, p: [f32; 2]) -> [f32; 2] {
        [p[0] * self.scale + self.tx, p[1] * self.scale + self.ty]
    }

    #[inline]
    pub(crate) fn to_canonical(self, screen: [f32; 2]) -> [f32; 2] {
        let inv = if self.scale.abs() < 1e-6 {
            1.0
        } else {
            1.0 / self.scale
        };
        [(screen[0] - self.tx) * inv, (screen[1] - self.ty) * inv]
    }

    /// Returns the visible canonical bounding box `[x_min, x_max, y_min, y_max]` for a
    /// viewport of size `w × h`, expanded by `margin_frac` of the viewport dimensions on each side.
    pub(crate) fn visible_canonical_bounds(self, w: f32, h: f32, margin_frac: f32) -> [f32; 4] {
        let mx = w.max(0.0) * margin_frac.max(0.0);
        let my = h.max(0.0) * margin_frac.max(0.0);
        let p0 = self.to_canonical([-mx, -my]);
        let p1 = self.to_canonical([w + mx, h + my]);
        [p0[0].min(p1[0]), p0[0].max(p1[0]), p0[1].min(p1[1]), p0[1].max(p1[1])]
    }

    /// Column-major 2×3 affine matrix for `rune::Area::transformed`.
    #[inline]
    pub(crate) fn affine(self) -> [f32; 6] {
        [self.scale, 0.0, 0.0, self.scale, self.tx, self.ty]
    }

    /// Clamps pan offset so the map never drifts completely out of the viewport.
    pub(crate) fn clamp_pan(pan: [f32; 2], plot_w: f32, plot_h: f32, zoom: f32) -> [f32; 2] {
        let factor = if zoom <= 1.0 { 0.35 } else { 0.5 * zoom };
        let max_dx = (plot_w * factor).max(40.0);
        let max_dy = (plot_h * factor).max(40.0);
        [pan[0].clamp(-max_dx, max_dx), pan[1].clamp(-max_dy, max_dy)]
    }

    /// Zooms to `new_zoom` (clamped `0.8..=8.0`) keeping the canonical point under `cursor` fixed.
    pub(crate) fn zoom_around_cursor(
        old_zoom: f32,
        old_pan: [f32; 2],
        new_zoom: f32,
        cursor: [f32; 2],
        plot_w: f32,
        plot_h: f32,
    ) -> (f32, [f32; 2]) {
        let oz = old_zoom.clamp(0.8, 8.0);
        let nz = new_zoom.clamp(0.8, 8.0);
        let ratio = nz / oz;
        let cx = plot_w * 0.5;
        let cy = plot_h * 0.5;
        let next_pan = [
            old_pan[0] * ratio + (cursor[0] - cx) * (1.0 - ratio),
            old_pan[1] * ratio + (cursor[1] - cy) * (1.0 - ratio),
        ];
        (nz, Self::clamp_pan(next_pan, plot_w, plot_h, nz))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projections_finite_and_cities_land_in_regions() {
        for proj in [
            MapProjection::NaturalEarth,
            MapProjection::AlbersChina,
            MapProjection::Equirectangular,
            MapProjection::Mercator,
        ] {
            for lon in [-180.0, -120.0, -60.0, 0.0, 60.0, 120.0, 180.0] {
                for lat in [-85.0, -45.0, 0.0, 35.0, 70.0, 85.0] {
                    let p = proj.project(lon, lat);
                    assert!(p[0].is_finite() && p[1].is_finite(), "{proj:?} non-finite at ({lon}, {lat}): {p:?}");
                }
            }
        }

        let world = ProjectedMapCache::builtin(GeoRegionScope::World, MapProjection::NaturalEarth);
        let world_checks = [
            ("Beijing", 116.41, 39.90, "CN"),
            ("Shanghai", 121.47, 31.23, "CN"),
            ("Taipei", 121.56, 25.03, "CN"),
            ("Tokyo", 139.69, 35.69, "JP"),
            ("London", -0.13, 51.51, "GB"),
            ("New York", -74.01, 40.71, "US"),
            ("Sydney", 151.21, -33.87, "AU"),
        ];
        for (city, lon, lat, expect_code) in world_checks {
            let p = MapProjection::NaturalEarth.project(lon, lat);
            let feat = world
                .features
                .iter()
                .find(|f| f.code == expect_code)
                .unwrap_or_else(|| panic!("missing world feature {expect_code}"));
            let [x0, x1, y0, y1] = feat.aabb;
            assert!(
                p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1,
                "{city} projected {p:?} outside {expect_code} AABB {:?}",
                feat.aabb
            );
            let hit = world.hit_test_canonical(p).map(|i| world.features[i].code.as_str());
            assert_eq!(hit, Some(expect_code), "{city} expected hit {expect_code}, got {hit:?}");
        }

        let china = ProjectedMapCache::builtin(GeoRegionScope::China, MapProjection::AlbersChina);
        let china_checks = [
            ("Beijing", 116.41, 39.90, "110000"),
            ("Shanghai", 121.47, 31.23, "310000"),
            ("Taipei", 121.56, 25.03, "710000"),
            ("Haikou", 110.33, 20.03, "460000"),
        ];
        for (city, lon, lat, expect_code) in china_checks {
            let p = MapProjection::AlbersChina.project(lon, lat);
            let feat = china
                .features
                .iter()
                .find(|f| f.code == expect_code)
                .unwrap_or_else(|| panic!("missing china province {expect_code}"));
            let [x0, x1, y0, y1] = feat.aabb;
            assert!(
                p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1,
                "{city} projected {p:?} outside {expect_code} AABB {:?}",
                feat.aabb
            );
            let hit = china.hit_test_canonical(p).map(|i| china.features[i].code.as_str());
            assert_eq!(hit, Some(expect_code), "{city} expected hit {expect_code}, got {hit:?}");
        }
    }

    #[test]
    fn multi_polygon_hit_test_and_viewport_zoom_around_cursor() {
        let rings = vec![
            vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            vec![[20.0, 0.0], [30.0, 0.0], [30.0, 10.0], [20.0, 10.0]],
        ];
        assert!(point_in_multi_polygon([5.0, 5.0], &rings));
        assert!(point_in_multi_polygon([25.0, 5.0], &rings));
        assert!(!point_in_multi_polygon([15.0, 5.0], &rings));

        let bounds = [-3.0, 3.0, -1.5, 1.5];
        let cursor = [420.0, 180.0];
        let (w, h) = (720.0, 400.0);
        let t0 = MapViewportTransform::fit(bounds, w, h, 16.0, 16.0, 1.0, [0.0, 0.0]);
        let canon_before = t0.to_canonical(cursor);

        let (z1, p1) = MapViewportTransform::zoom_around_cursor(1.0, [0.0, 0.0], 2.5, cursor, w, h);
        let t1 = MapViewportTransform::fit(bounds, w, h, 16.0, 16.0, z1, p1);
        let canon_after_in = t1.to_canonical(cursor);
        assert!(
            (canon_before[0] - canon_after_in[0]).abs() < 1e-4
                && (canon_before[1] - canon_after_in[1]).abs() < 1e-4,
            "zoom-in shifted canonical cursor point: {canon_before:?} vs {canon_after_in:?}"
        );

        let (z2, p2) = MapViewportTransform::zoom_around_cursor(z1, p1, 0.8, cursor, w, h);
        let t2 = MapViewportTransform::fit(bounds, w, h, 16.0, 16.0, z2, p2);
        let canon_after_out = t2.to_canonical(cursor);
        assert!(
            (canon_before[0] - canon_after_out[0]).abs() < 1e-4
                && (canon_before[1] - canon_after_out[1]).abs() < 1e-4,
            "zoom-out shifted canonical cursor point: {canon_before:?} vs {canon_after_out:?}"
        );
    }

    #[test]
    fn spatial_grid_matches_linear_hit_test_and_enclave_fast_path() {
        for (scope, projs) in [
            (
                GeoRegionScope::World,
                &[
                    MapProjection::NaturalEarth,
                    MapProjection::Mercator,
                    MapProjection::Equirectangular,
                ][..],
            ),
            (
                GeoRegionScope::China,
                &[MapProjection::AlbersChina, MapProjection::Mercator][..],
            ),
        ] {
            for &proj in projs {
                let cache = ProjectedMapCache::builtin(scope, proj);
                let [bx0, bx1, by0, by1] = cache.proj_bounds;
                let mut prev: Option<usize> = None;
                for iy in 0..45 {
                    let py = by0 + (by1 - by0) * (iy as f32 / 44.0);
                    for ix in 0..80 {
                        let px = bx0 + (bx1 - bx0) * (ix as f32 / 79.0);
                        let pt = [px, py];
                        let linear = cache.hit_test_canonical(pt);
                        let fast_none = cache.hit_test_canonical_fast(pt, None);
                        let fast_prev = cache.hit_test_canonical_fast(pt, prev);
                        let fast_zero = cache.hit_test_canonical_fast(pt, Some(0));
                        assert_eq!(fast_none, linear, "{scope:?}/{proj:?} mismatch (no hint) at {pt:?}");
                        assert_eq!(fast_prev, linear, "{scope:?}/{proj:?} mismatch (prev hint) at {pt:?}");
                        assert_eq!(fast_zero, linear, "{scope:?}/{proj:?} mismatch (hint=0) at {pt:?}");
                        prev = linear;
                    }
                }
                assert_eq!(cache.hit_test_canonical_fast([f32::NAN, 0.0], None), None);
                assert_eq!(cache.hit_test_canonical_fast([0.0, f32::INFINITY], Some(0)), None);
            }
        }

        // Synthetic enclave test: small square drawn above large outer square.
        let enclave_json = r#"{
            "type": "FeatureCollection",
            "features": [
                {
                    "type": "Feature",
                    "properties": { "code": "OUT", "name": "Outer" },
                    "geometry": {
                        "type": "Polygon",
                        "coordinates": [[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0], [0.0, 0.0]]]
                    }
                },
                {
                    "type": "Feature",
                    "properties": { "code": "IN", "name": "Enclave" },
                    "geometry": {
                        "type": "Polygon",
                        "coordinates": [[[8.0, 8.0], [12.0, 8.0], [12.0, 12.0], [8.0, 12.0], [8.0, 8.0]]]
                    }
                }
            ]
        }"#;
        let data = GeoMapData::from_geojson(enclave_json).expect("valid enclave GeoJSON");
        let built = ProjectedMapCache::build(&data, MapProjection::Equirectangular, false);
        let out_idx = built.features.iter().position(|f| f.code == "OUT").unwrap();
        let in_idx = built.features.iter().position(|f| f.code == "IN").unwrap();
        assert!(out_idx < in_idx, "outer region must draw before enclave");
        assert!(built.features[out_idx].has_enclave_above, "outer region must flag enclave above");
        assert!(!built.features[in_idx].has_enclave_above, "top enclave must allow O(1) hint hit");
        let p_enclave = MapProjection::Equirectangular.project(10.0, 10.0);
        // Even with hint pointing to OUTER, fast hit test must still return ENCLAVE.
        assert_eq!(built.hit_test_canonical_fast(p_enclave, Some(out_idx)), Some(in_idx));
        assert_eq!(built.hit_test_canonical_fast(p_enclave, Some(in_idx)), Some(in_idx));
        let p_outer = MapProjection::Equirectangular.project(2.0, 2.0);
        assert_eq!(built.hit_test_canonical_fast(p_outer, Some(in_idx)), Some(out_idx));
    }
}
