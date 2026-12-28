//! Compact offline vector basemap storage (`AGMP` v1 little-endian `i16` fixed-point format),
//! lazy `OnceLock` decoding (zero `thread_local!`), and safe custom GeoJSON loading.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

const WORLD_BIN: &[u8] = include_bytes!("data/world_110m.bin");
const CHINA_BIN: &[u8] = include_bytes!("data/china_34.bin");

const AGMP_MAGIC: &[u8; 4] = b"AGMP";
const AGMP_VERSION: u16 = 1;

static WORLD_MAP: OnceLock<GeoMapData> = OnceLock::new();
static CHINA_MAP: OnceLock<GeoMapData> = OnceLock::new();

/// Built-in offline geographic scope supported by [`ChoroplethMap`](super::ChoroplethMap) and
/// [`GeoScatterMap`](super::GeoScatterMap).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GeoRegionScope {
    #[default]
    World,
    China,
}

/// One geographic region (country, province, or custom GeoJSON feature) with one or more outer
/// polygon rings in `(longitude, latitude)` degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoFeature {
    /// Primary identifier (ISO-2 for World e.g. `"CN"`, 6-digit adcode for China e.g. `"440000"`).
    pub code: String,
    /// Secondary identifier (ISO-3 for World e.g. `"CHN"`, 2-letter abbr for China e.g. `"GD"`).
    pub alt_code: String,
    /// English display name.
    pub name_en: String,
    /// Simplified Chinese display name (falls back to English when unavailable).
    pub name_zh: String,
    /// Representative centroid/label point in `(lon, lat)` degrees.
    pub center: (f32, f32),
    /// Outer polygon rings in `(lon, lat)` degrees (closing duplicate vertex stripped; `len >= 3`).
    pub rings: Vec<Vec<(f32, f32)>>,
}

/// Complete vector map dataset including main bounds and optional South China Sea inset geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoMapData {
    /// Regions sorted in draw order (largest area first so enclaves render on top and hit-test first).
    pub features: Vec<GeoFeature>,
    /// Main geographic bounding box `[lon_min, lon_max, lat_min, lat_max]` (excludes inset-only data).
    pub bounds: [f32; 4],
    /// Optional inset line segments (e.g. China `100000_JD` ten-dash line).
    pub inset_lines: Vec<Vec<(f32, f32)>>,
    /// Optional inset small-island polygon rings (e.g. South China Sea islands/reefs).
    pub inset_islands: Vec<Vec<(f32, f32)>>,
}

impl GeoMapData {
    /// Returns the lazily decoded Natural Earth 110m world basemap (175 countries, Taiwan merged into `CN`).
    pub fn builtin_world() -> &'static Self {
        WORLD_MAP.get_or_init(|| {
            Self::decode_binary(WORLD_BIN).expect("embedded world_110m.bin must be valid AGMP v1")
        })
    }

    /// Returns the lazily decoded China 34-province basemap (plus separate `100000_JD` inset data).
    pub fn builtin_china() -> &'static Self {
        CHINA_MAP.get_or_init(|| {
            Self::decode_binary(CHINA_BIN).expect("embedded china_34.bin must be valid AGMP v1")
        })
    }

    /// Returns the built-in basemap for the given [`GeoRegionScope`].
    pub fn for_scope(scope: GeoRegionScope) -> &'static Self {
        match scope {
            GeoRegionScope::World => Self::builtin_world(),
            GeoRegionScope::China => Self::builtin_china(),
        }
    }

    /// Decodes a little-endian `AGMP` v1 binary basemap payload without `unsafe`.
    pub fn decode_binary(bytes: &[u8]) -> Result<Self, String> {
        let mut c = Cursor::new(bytes);
        let magic = c.read_bytes(4)?;
        if magic != AGMP_MAGIC {
            return Err("invalid AGMP magic header".into());
        }
        let version = c.read_u16()?;
        if version != AGMP_VERSION {
            return Err(format!("unsupported AGMP version: {version}"));
        }
        let _flags = c.read_u16()?;
        let feature_count = c.read_u16()? as usize;
        let inset_line_count = c.read_u16()? as usize;
        let inset_island_count = c.read_u16()? as usize;
        let bounds = [
            f32::from(c.read_i16()?) * 0.01,
            f32::from(c.read_i16()?) * 0.01,
            f32::from(c.read_i16()?) * 0.01,
            f32::from(c.read_i16()?) * 0.01,
        ];

        let mut features = Vec::with_capacity(feature_count);
        for _ in 0..feature_count {
            let code = c.read_str()?;
            let alt_code = c.read_str()?;
            let name_en = c.read_str()?;
            let name_zh = c.read_str()?;
            let center = (
                f32::from(c.read_i16()?) * 0.01,
                f32::from(c.read_i16()?) * 0.01,
            );
            let ring_count = c.read_u16()? as usize;
            let mut rings = Vec::with_capacity(ring_count);
            for _ in 0..ring_count {
                let pt_count = c.read_u16()? as usize;
                if pt_count < 3 {
                    return Err(format!("ring in feature `{code}` has < 3 vertices ({pt_count})"));
                }
                let mut ring = Vec::with_capacity(pt_count);
                for _ in 0..pt_count {
                    let lon = f32::from(c.read_i16()?) * 0.01;
                    let lat = f32::from(c.read_i16()?) * 0.01;
                    ring.push((lon, lat));
                }
                rings.push(ring);
            }
            features.push(GeoFeature {
                code,
                alt_code,
                name_en,
                name_zh,
                center,
                rings,
            });
        }

        let mut inset_lines = Vec::with_capacity(inset_line_count);
        for _ in 0..inset_line_count {
            let pt_count = c.read_u16()? as usize;
            if pt_count < 2 {
                return Err(format!("inset line has < 2 vertices ({pt_count})"));
            }
            let mut line = Vec::with_capacity(pt_count);
            for _ in 0..pt_count {
                let lon = f32::from(c.read_i16()?) * 0.01;
                let lat = f32::from(c.read_i16()?) * 0.01;
                line.push((lon, lat));
            }
            inset_lines.push(line);
        }

        let mut inset_islands = Vec::with_capacity(inset_island_count);
        for _ in 0..inset_island_count {
            let pt_count = c.read_u16()? as usize;
            if pt_count < 3 {
                return Err(format!("inset island has < 3 vertices ({pt_count})"));
            }
            let mut ring = Vec::with_capacity(pt_count);
            for _ in 0..pt_count {
                let lon = f32::from(c.read_i16()?) * 0.01;
                let lat = f32::from(c.read_i16()?) * 0.01;
                ring.push((lon, lat));
            }
            inset_islands.push(ring);
        }

        if c.pos != bytes.len() {
            return Err(format!(
                "unexpected trailing bytes in AGMP payload: {} of {}",
                bytes.len() - c.pos,
                bytes.len()
            ));
        }

        Ok(Self {
            features,
            bounds,
            inset_lines,
            inset_islands,
        })
    }

    /// Parses a custom offline GeoJSON `FeatureCollection` (or single `Feature`) containing
    /// `Polygon` and/or `MultiPolygon` geometries.
    pub fn from_geojson(geojson: &str) -> Result<Self, String> {
        let root: Value =
            serde_json::from_str(geojson).map_err(|e| format!("invalid GeoJSON: {e}"))?;
        let raw_features: &[Value] = match root.get("type").and_then(Value::as_str) {
            Some("FeatureCollection") => root
                .get("features")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .ok_or_else(|| "FeatureCollection missing `features` array".to_owned())?,
            Some("Feature") => std::slice::from_ref(&root),
            Some(other) => {
                return Err(format!(
                    "unsupported GeoJSON root type `{other}` (expected FeatureCollection or Feature)"
                ));
            }
            None => return Err("GeoJSON missing `type` field".into()),
        };

        let mut features_with_area: Vec<(f64, GeoFeature)> = Vec::new();
        let mut bounds = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];

        for (idx, item) in raw_features.iter().enumerate() {
            let Some(geom) = item.get("geometry").filter(|g| !g.is_null()) else {
                continue;
            };
            let rings = extract_outer_rings(geom)?;
            if rings.is_empty() {
                continue;
            }

            let props = item.get("properties").and_then(Value::as_object);
            let fallback_code = format!("F{idx}");
            let code = props
                .and_then(|p| {
                    first_non_empty_prop(p, &["iso_a2", "ISO_A2", "ISO_A2_EH", "adcode", "code"])
                })
                .or_else(|| item.get("id").and_then(value_to_code))
                .unwrap_or(fallback_code);
            let alt_code = props
                .and_then(|p| first_non_empty_prop(p, &["ISO_A3", "ISO_A3_EH", "iso_a3", "short_code"]))
                .unwrap_or_default();
            let name_en = props
                .and_then(|p| first_non_empty_prop(p, &["name_en", "NAME", "name", "ADMIN"]))
                .unwrap_or_else(|| code.clone());
            let name_zh = props
                .and_then(|p| first_non_empty_prop(p, &["name_zh", "NAME_ZH", "name"]))
                .unwrap_or_else(|| name_en.clone());

            let total_area: f64 = rings.iter().map(|r| ring_abs_area(r)).sum();
            let center = props
                .and_then(|p| parse_center(p.get("center")))
                .unwrap_or_else(|| {
                    let largest = rings
                        .iter()
                        .max_by(|a, b| ring_abs_area(a).total_cmp(&ring_abs_area(b)))
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    ring_centroid(largest)
                });

            for r in &rings {
                for &(lon, lat) in r {
                    bounds[0] = bounds[0].min(lon);
                    bounds[1] = bounds[1].max(lon);
                    bounds[2] = bounds[2].min(lat);
                    bounds[3] = bounds[3].max(lat);
                }
            }

            features_with_area.push((
                total_area,
                GeoFeature {
                    code,
                    alt_code,
                    name_en,
                    name_zh,
                    center,
                    rings,
                },
            ));
        }

        if features_with_area.is_empty() {
            return Err("GeoJSON contained no valid Polygon or MultiPolygon features".into());
        }
        features_with_area.sort_by(|a, b| b.0.total_cmp(&a.0));
        let features = features_with_area.into_iter().map(|(_, f)| f).collect();

        Ok(Self {
            features,
            bounds,
            inset_lines: Vec::new(),
            inset_islands: Vec::new(),
        })
    }

    /// Finds a feature matching `query` by `code`, `alt_code`, `name_zh` (or short Chinese province
    /// name), or `name_en` (case-insensitive ASCII).
    pub fn find_feature(&self, query: &str) -> Option<&GeoFeature> {
        let q = normalize_lookup_key(query);
        let q_short = strip_cn_admin_suffix(&q);
        self.features.iter().find(|f| {
            let c = normalize_lookup_key(&f.code);
            let a = normalize_lookup_key(&f.alt_code);
            let zh = normalize_lookup_key(&f.name_zh);
            let en = normalize_lookup_key(&f.name_en);
            c == q
                || (!a.is_empty() && a == q)
                || zh == q
                || en == q
                || strip_cn_admin_suffix(&zh) == q_short
        })
    }
}

/// Normalizes a region code/name for tolerant case-insensitive lookup.
pub(crate) fn normalize_lookup_key(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

/// Strips standard Chinese provincial administrative suffixes so `"广东"` matches `"广东省"`, etc.
pub(crate) fn strip_cn_admin_suffix(name: &str) -> &str {
    const SUFFIXES: &[&str] = &[
        "维吾尔自治区",
        "壮族自治区",
        "回族自治区",
        "特别行政区",
        "自治区",
        "省",
        "市",
    ];
    for suf in SUFFIXES {
        if let Some(stem) = name.strip_suffix(suf)
            && !stem.is_empty()
        {
            return stem;
        }
    }
    name
}

/// Matches a [`GeoFeature`] against a normalized lookup map built from `GeoRegionDatum`.
pub(crate) fn match_datum<'a>(
    feat_code: &str,
    feat_alt: &str,
    feat_zh: &str,
    feat_en: &str,
    lookup: &HashMap<String, &'a super::geo_map::GeoRegionDatum>,
) -> Option<&'a super::geo_map::GeoRegionDatum> {
    let keys = [
        normalize_lookup_key(feat_code),
        normalize_lookup_key(feat_alt),
        normalize_lookup_key(feat_zh),
        normalize_lookup_key(strip_cn_admin_suffix(feat_zh)),
        normalize_lookup_key(feat_en),
    ];
    for k in &keys {
        if !k.is_empty()
            && let Some(hit) = lookup.get(k)
        {
            return Some(*hit);
        }
    }
    None
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| "AGMP offset overflow".to_owned())?;
        if end > self.bytes.len() {
            return Err("unexpected EOF while decoding AGMP binary".into());
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, String> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_i16(&mut self) -> Result<i16, String> {
        let b = self.read_bytes(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    fn read_str(&mut self) -> Result<String, String> {
        let len = self.read_u8()? as usize;
        let b = self.read_bytes(len)?;
        std::str::from_utf8(b)
            .map(str::to_owned)
            .map_err(|e| format!("invalid UTF-8 string in AGMP binary: {e}"))
    }
}

fn value_to_code(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty() && t != "-99").then(|| t.to_owned())
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn first_non_empty_prop(map: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for &k in keys {
        if let Some(val) = map.get(k).and_then(value_to_code) {
            return Some(val);
        }
    }
    None
}

fn parse_center(v: Option<&Value>) -> Option<(f32, f32)> {
    let arr = v?.as_array()?;
    if arr.len() < 2 {
        return None;
    }
    let lon = arr[0].as_f64()? as f32;
    let lat = arr[1].as_f64()? as f32;
    (lon.is_finite() && lat.is_finite()).then_some((lon, lat))
}

fn parse_ring(v: &Value) -> Option<Vec<(f32, f32)>> {
    let arr = v.as_array()?;
    let mut pts = Vec::with_capacity(arr.len());
    for coord in arr {
        let pair = coord.as_array()?;
        if pair.len() < 2 {
            continue;
        }
        let lon = pair[0].as_f64()? as f32;
        let lat = pair[1].as_f64()? as f32;
        if lon.is_finite() && lat.is_finite() {
            pts.push((lon, lat));
        }
    }
    while pts.len() >= 2 && pts.first() == pts.last() {
        pts.pop();
    }
    (pts.len() >= 3).then_some(pts)
}

fn extract_outer_rings(geom: &Value) -> Result<Vec<Vec<(f32, f32)>>, String> {
    let gtype = geom
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| "GeoJSON geometry missing `type`".to_owned())?;
    let coords = geom
        .get("coordinates")
        .and_then(Value::as_array)
        .ok_or_else(|| "GeoJSON geometry missing `coordinates`".to_owned())?;
    let mut out = Vec::new();
    match gtype {
        "Polygon" => {
            if let Some(outer) = coords.first().and_then(parse_ring) {
                out.push(outer);
            }
        }
        "MultiPolygon" => {
            for poly in coords {
                if let Some(outer) = poly.as_array().and_then(|p| p.first()).and_then(parse_ring) {
                    out.push(outer);
                }
            }
        }
        _ => {}
    }
    Ok(out)
}

fn ring_abs_area(ring: &[(f32, f32)]) -> f64 {
    let n = ring.len();
    if n < 3 {
        return 0.0;
    }
    let mut s = 0.0_f64;
    for i in 0..n {
        let (x0, y0) = (f64::from(ring[i].0), f64::from(ring[i].1));
        let (x1, y1) = (f64::from(ring[(i + 1) % n].0), f64::from(ring[(i + 1) % n].1));
        s += x0 * y1 - x1 * y0;
    }
    0.5 * s.abs()
}

fn ring_centroid(ring: &[(f32, f32)]) -> (f32, f32) {
    let n = ring.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let mut a2 = 0.0_f64;
    let mut cx = 0.0_f64;
    let mut cy = 0.0_f64;
    for i in 0..n {
        let (x0, y0) = (f64::from(ring[i].0), f64::from(ring[i].1));
        let (x1, y1) = (f64::from(ring[(i + 1) % n].0), f64::from(ring[(i + 1) % n].1));
        let cross = x0 * y1 - x1 * y0;
        a2 += cross;
        cx += (x0 + x1) * cross;
        cy += (y0 + y1) * cross;
    }
    if a2.abs() < 1e-9 {
        let sx: f64 = ring.iter().map(|p| f64::from(p.0)).sum();
        let sy: f64 = ring.iter().map(|p| f64::from(p.1)).sum();
        ((sx / n as f64) as f32, (sy / n as f64) as f32)
    } else {
        ((cx / (3.0 * a2)) as f32, (cy / (3.0 * a2)) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_binary_decodes_175_countries_with_merged_taiwan() {
        let world = GeoMapData::builtin_world();
        assert!(world.features.len() >= 170, "expected >= 170 world countries, got {}", world.features.len());
        assert_eq!(world.features.len(), 175);
        for req in ["CN", "US", "JP", "GB", "AU", "BR", "FR", "DE", "IN"] {
            assert!(world.find_feature(req).is_some(), "missing country {req}");
        }
        assert!(world.find_feature("ATA").is_none(), "Antarctica must be excluded");
        assert!(world.find_feature("TWN").is_none(), "Taiwan must be merged into CN");
        let cn = world.find_feature("CN").unwrap();
        assert!(cn.rings.len() >= 3, "expected CN to contain mainland + Hainan + Taiwan rings, got {}", cn.rings.len());
        assert_eq!(cn.name_zh, "中国");
    }

    #[test]
    fn china_binary_decodes_34_provinces_and_ten_dash_inset() {
        let china = GeoMapData::builtin_china();
        assert_eq!(china.features.len(), 34);
        assert_eq!(china.inset_lines.len(), 10);
        assert!(!china.inset_islands.is_empty());
        assert!(
            china.bounds[2] >= 17.5 && china.bounds[3] <= 54.0,
            "china main bounds polluted by South China Sea: {:?}",
            china.bounds
        );
        for adcode in ["110000", "310000", "440000", "460000", "710000", "810000", "820000"] {
            assert!(china.find_feature(adcode).is_some(), "missing province {adcode}");
        }
        assert!(china.find_feature("广东").is_some());
        assert!(china.find_feature("新疆").is_some());
    }

    #[test]
    fn geojson_parser_supports_polygon_and_multipolygon() {
        let sample = r#"{
            "type": "FeatureCollection",
            "features": [
                {
                    "type": "Feature",
                    "properties": { "code": "A1", "name": "Alpha", "name_zh": "阿尔法" },
                    "geometry": {
                        "type": "Polygon",
                        "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0], [0.0, 0.0]]]
                    }
                },
                {
                    "type": "Feature",
                    "properties": { "ISO_A2": "B2", "ISO_A3": "BB2", "NAME": "Beta Isles" },
                    "geometry": {
                        "type": "MultiPolygon",
                        "coordinates": [
                            [[[20.0, 2.0], [24.0, 2.0], [24.0, 6.0], [20.0, 6.0], [20.0, 2.0]]],
                            [[[26.0, 3.0], [29.0, 3.0], [29.0, 5.0], [26.0, 5.0], [26.0, 3.0]]]
                        ]
                    }
                }
            ]
        }"#;
        let parsed = GeoMapData::from_geojson(sample).expect("valid GeoJSON");
        assert_eq!(parsed.features.len(), 2);
        let a1 = parsed.find_feature("A1").expect("A1 present");
        assert_eq!(a1.rings.len(), 1);
        assert_eq!(a1.rings[0].len(), 4);
        assert_eq!(a1.name_zh, "阿尔法");
        let b2 = parsed.find_feature("BB2").expect("B2 reachable by ISO_A3");
        assert_eq!(b2.code, "B2");
        assert_eq!(b2.rings.len(), 2);
        assert!((parsed.bounds[0] - 0.0).abs() < 1e-4 && (parsed.bounds[1] - 29.0).abs() < 1e-4);
        assert!(GeoMapData::from_geojson("{not valid").is_err());
        assert!(GeoMapData::from_geojson(r#"{"type":"Point","coordinates":[0,0]}"#).is_err());
    }
}
