use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::core::breadboard::{BreadboardId, BreadboardInstance, BreadboardKind, HoleId};
use crate::core::catalog::ComponentCatalog;
use crate::core::coord::{GridPos, Rotation};
use crate::core::datasheet::DEFAULT_AMBIENT_TEMP_C;
use crate::core::electrical::{clamp_size_scale, validate_param_value, ElectricalModelKind};
use crate::core::geometry::PinId;
use crate::core::topology::{
    BreadboardHoleRef, ComponentId, ComponentInstance, Endpoint, Junction, JunctionId,
    PersistedMcuProgram, TerminalRef, TopologyStore, WireColor, WireId, WireSegment,
};

pub const PROJECT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistenceError {
    pub message: String,
}

impl std::fmt::Display for PersistenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for PersistenceError {}

impl From<&str> for PersistenceError {
    fn from(s: &str) -> Self {
        Self {
            message: s.to_string(),
        }
    }
}

impl From<String> for PersistenceError {
    fn from(message: String) -> Self {
        Self { message }
    }
}

pub fn save_project_to_file(
    path: &Path,
    topo: &TopologyStore,
) -> Result<(), PersistenceError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let text = serialize_topology(topo);
    fs::write(path, text).map_err(|e| PersistenceError::from(e.to_string()))
}

pub fn load_project_from_file(
    path: &Path,
    catalog: &ComponentCatalog,
) -> Result<TopologyStore, PersistenceError> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    deserialize_topology(&text, catalog)
}

pub fn serialize_topology(topo: &TopologyStore) -> String {
    let mut out = String::with_capacity(2048);
    out.push_str("{\n");
    out.push_str("  \"format\": \"pixelcircuit-project\",\n");
    out.push_str(&format!("  \"version\": {PROJECT_FORMAT_VERSION},\n"));
    out.push_str(&format!("  \"ambient_temp_c\": {:.2},\n", topo.ambient_temp_c()));

    // Breadboards
    out.push_str("  \"breadboards\": [\n");
    for (idx, bb) in topo.breadboards().iter().enumerate() {
        let kind_str = match bb.kind {
            BreadboardKind::Board400 => "400",
            BreadboardKind::Board830 => "830",
        };
        let comma = if idx + 1 < topo.breadboards().len() {
            ","
        } else {
            ""
        };
        out.push_str(&format!(
            "    {{\"id\": {}, \"kind\": \"{}\", \"designator\": \"{}\", \"x\": {}, \"y\": {}, \"rot\": {}, \"locked\": {}}}{}\n",
            bb.id.0,
            kind_str,
            escape_json(&bb.designator),
            bb.origin.x,
            bb.origin.y,
            bb.rotation.degrees(),
            bb.locked,
            comma
        ));
    }
    out.push_str("  ],\n");

    // Components
    out.push_str("  \"components\": [\n");
    for (idx, comp) in topo.components().iter().enumerate() {
        let comma = if idx + 1 < topo.components().len() {
            ","
        } else {
            ""
        };
        let lb_json = match comp.locked_board {
            Some(bid) => bid.0.to_string(),
            None => "null".to_string(),
        };
        out.push_str(&format!(
            "    {{\"id\": {}, \"def_id\": \"{}\", \"designator\": \"{}\", \"x\": {}, \"y\": {}, \"rot\": {}, \"size_scale\": {:.2}, \"locked\": {}, \"locked_board\": {}, \"damage\": {:.4}, \"damaged\": {}, \"temp_c\": {:.3}, \"params\": {{",
            comp.id.0,
            escape_json(comp.def_id),
            escape_json(&comp.designator),
            comp.origin.x,
            comp.origin.y,
            comp.rotation.degrees(),
            comp.size_scale,
            comp.locked,
            lb_json,
            comp.damage,
            comp.damaged,
            comp.temp_c
        ));
        for (p_idx, (k, v)) in comp.params.iter().enumerate() {
            let p_comma = if p_idx + 1 < comp.params.len() { ", " } else { "" };
            out.push_str(&format!("\"{}\": {}{}", escape_json(k), v, p_comma));
        }
        out.push_str(&format!("}}}}{comma}\n"));
    }
    out.push_str("  ],\n");

    // Junctions
    out.push_str("  \"junctions\": [\n");
    for (idx, j) in topo.junctions().iter().enumerate() {
        let comma = if idx + 1 < topo.junctions().len() {
            ","
        } else {
            ""
        };
        out.push_str(&format!(
            "    {{\"id\": {}, \"x\": {}, \"y\": {}}}{}\n",
            j.id.0, j.pos.x, j.pos.y, comma
        ));
    }
    out.push_str("  ],\n");

    // Wires
    out.push_str("  \"wires\": [\n");
    for (idx, w) in topo.wires().iter().enumerate() {
        let comma = if idx + 1 < topo.wires().len() {
            ","
        } else {
            ""
        };
        out.push_str(&format!(
            "    {{\"id\": {}, \"a\": {}, \"b\": {}, \"color\": \"{}\", \"waypoints\": [",
            w.id.0,
            serialize_endpoint(w.a),
            serialize_endpoint(w.b),
            w.color.as_str()
        ));
        for (wi, wp) in w.waypoints.iter().enumerate() {
            let wcomma = if wi + 1 < w.waypoints.len() { ", " } else { "" };
            out.push_str(&format!("[{}, {}]{}", wp.x, wp.y, wcomma));
        }
        out.push_str(&format!("]}}{comma}\n"));
    }
    let mcu_progs = topo.mcu_programs();
    if mcu_progs.is_empty() {
        out.push_str("  ]\n");
    } else {
        out.push_str("  ],\n");
        out.push_str("  \"mcu_programs\": [\n");
        for (idx, p) in mcu_progs.iter().enumerate() {
            let comma = if idx + 1 < mcu_progs.len() { "," } else { "" };
            let ex_json = match &p.example_id {
                Some(ex) => format!("\"{}\"", escape_json(ex)),
                None => "null".to_string(),
            };
            out.push_str(&format!(
                "    {{\"comp\": {}, \"example_id\": {}, \"sketch_source\": \"{}\", \"firmware_hex\": \"{}\"}}{}\n",
                p.component_id.0,
                ex_json,
                escape_json(&p.sketch_source),
                escape_json(&p.firmware_hex),
                comma
            ));
        }
        out.push_str("  ]\n");
    }
    out.push_str("}\n");
    out
}

fn serialize_endpoint(ep: Endpoint) -> String {
    match ep {
        Endpoint::Terminal(t) => format!(
            "{{\"kind\": \"term\", \"comp\": {}, \"pin\": {}}}",
            t.component.0, t.pin.0
        ),
        Endpoint::Junction(j) => format!("{{\"kind\": \"junc\", \"id\": {}}}", j.0),
        Endpoint::BreadboardHole(h) => format!(
            "{{\"kind\": \"hole\", \"board\": {}, \"hole\": {}}}",
            h.board.0, h.hole.0
        ),
    }
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

pub fn deserialize_topology(
    raw: &str,
    catalog: &ComponentCatalog,
) -> Result<TopologyStore, PersistenceError> {
    let val = parse_json(raw)?;
    let obj = val.as_object()?;

    let version_num = obj
        .get("version")
        .and_then(|v| v.as_f64())
        .ok_or("Missing project version")?;
    if !version_num.is_finite()
        || version_num.fract() != 0.0
        || version_num < 0.0
        || version_num > u32::MAX as f64
    {
        return Err(format!("Unsupported project version: {version_num}").into());
    }
    let version = version_num as u32;

    let is_legacy_v1 = match obj.get("format") {
        Some(fmt_val) => {
            let format = fmt_val
                .as_str()
                .ok_or("Invalid project format header")?;
            if format != "pixelcircuit-project" {
                return Err(format!("Unsupported project format: {format}").into());
            }
            if version != PROJECT_FORMAT_VERSION {
                return Err(format!("Unsupported project version: {version}").into());
            }
            false
        }
        None => {
            if version != 1 {
                return Err(format!("Unsupported project version: {version}").into());
            }
            true
        }
    };

    let mut topo = TopologyStore::new();

    if let Some(amb_val) = obj.get("ambient_temp_c") {
        let amb = amb_val
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or("Invalid ambient_temp_c in project file")?;
        topo.set_ambient_temp_validated(amb)
            .map_err(PersistenceError::from)?;
    } else {
        topo.set_ambient_temp_c(DEFAULT_AMBIENT_TEMP_C);
    }

    if let Some(bbs) = obj.get("breadboards").and_then(|v| v.as_array()) {
        for item in bbs {
            let m = item.as_object()?;
            let id = m.get("id").and_then(|v| v.as_i64()).ok_or("bb id")? as u32;
            let kind = match m.get("kind").and_then(|v| v.as_str()).unwrap_or("400") {
                "830" => BreadboardKind::Board830,
                _ => BreadboardKind::Board400,
            };
            let designator = m
                .get("designator")
                .and_then(|v| v.as_str())
                .unwrap_or("BB1")
                .to_string();
            let (x, y, rot) = parse_entity_transform(m, is_legacy_v1, "bb")?;
            let locked = m.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut bb = BreadboardInstance::new(
                BreadboardId(id),
                kind,
                designator,
                GridPos::new(x, y),
                rot,
            );
            bb.locked = locked;
            topo.insert_loaded_breadboard(bb);
        }
    }

    if let Some(comps) = obj.get("components").and_then(|v| v.as_array()) {
        for item in comps {
            let m = item.as_object()?;
            let id = m.get("id").and_then(|v| v.as_i64()).ok_or("comp id")? as u32;
            let def_id_raw = m
                .get("def_id")
                .and_then(|v| v.as_str())
                .ok_or("comp def_id")?;
            let def = catalog
                .by_id(def_id_raw)
                .ok_or_else(|| format!("Unknown component definition: {def_id_raw}"))?;
            let designator = m
                .get("designator")
                .and_then(|v| v.as_str())
                .unwrap_or(def.short_code)
                .to_string();
            let (x, y, rot) = parse_entity_transform(m, is_legacy_v1, "comp")?;
            let raw_scale = m
                .get("size_scale")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0) as f32;
            let size_scale =
                clamp_size_scale(def.electrical.model, def.footprint.pins.len(), raw_scale);
            let locked = m.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
            let locked_board = m
                .get("locked_board")
                .and_then(|v| v.as_i64())
                .map(|bid| BreadboardId(bid as u32));
            let damage = m
                .get("damage")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let damaged = m.get("damaged").and_then(|v| v.as_bool()).unwrap_or(false) || damage >= 1.0;
            let temp_c = if let Some(raw_temp) = m.get("temp_c") {
                let t = raw_temp
                    .as_f64()
                    .filter(|v| v.is_finite() && (-100.0..=600.0).contains(v))
                    .ok_or_else(|| {
                        format!("Invalid temperature 'temp_c' on component '{}'", def.id)
                    })?;
                t
            } else {
                topo.ambient_temp_c()
            };

            let mut params: Vec<(&'static str, f64)> = def
                .electrical
                .params
                .iter()
                .map(|p| (p.key, p.default_value))
                .collect();

            if let Some(p_obj) = m.get("params").and_then(|v| v.as_object().ok()) {
                let is_cap = matches!(def.electrical.model, ElectricalModelKind::Capacitor { .. });
                for ((k_static, slot), spec) in params.iter_mut().zip(def.electrical.params.iter()) {
                    if let Some(raw_val) = p_obj.get(*k_static) {
                        let val = raw_val
                            .as_f64()
                            .filter(|v| v.is_finite())
                            .ok_or_else(|| {
                                format!(
                                    "Invalid numeric parameter '{k_static}' on component '{}'",
                                    def.id
                                )
                            })?;
                        if is_cap {
                            validate_param_value(spec, val)?;
                        }
                        *slot = val;
                    }
                }
            }

            topo.insert_loaded_component(ComponentInstance {
                id: ComponentId(id),
                def_id: def.id,
                designator,
                origin: GridPos::new(x, y),
                rotation: rot,
                params,
                size_scale,
                locked,
                locked_board,
                damage,
                damaged,
                temp_c,
            });
        }
    }

    if let Some(juncs) = obj.get("junctions").and_then(|v| v.as_array()) {
        for item in juncs {
            let m = item.as_object()?;
            let id = m.get("id").and_then(|v| v.as_i64()).ok_or("junc id")? as u32;
            let (x, y) = if is_legacy_v1 && !m.contains_key("x") {
                let arr = m
                    .get("pos")
                    .or_else(|| m.get("origin"))
                    .and_then(|v| v.as_array())
                    .ok_or("junc pos")?;
                if arr.len() != 2 {
                    return Err("junc pos must have 2 elements".into());
                }
                (
                    arr[0].as_i64().ok_or("junc x")? as i32,
                    arr[1].as_i64().ok_or("junc y")? as i32,
                )
            } else {
                let x = m.get("x").and_then(|v| v.as_i64()).ok_or("junc x")? as i32;
                let y = m.get("y").and_then(|v| v.as_i64()).ok_or("junc y")? as i32;
                (x, y)
            };
            topo.insert_loaded_junction(Junction {
                id: JunctionId(id),
                pos: GridPos::new(x, y),
            });
        }
    }

    if let Some(wires) = obj.get("wires").and_then(|v| v.as_array()) {
        for item in wires {
            let m = item.as_object()?;
            let id = m.get("id").and_then(|v| v.as_i64()).ok_or("wire id")? as u32;
            let a = parse_endpoint(m.get("a").ok_or("wire a")?)?;
            let b = parse_endpoint(m.get("b").ok_or("wire b")?)?;
            let color = WireColor::from_str(
                m.get("color").and_then(|v| v.as_str()).unwrap_or("signal"),
            );
            let mut waypoints = Vec::new();
            if let Some(wps) = m.get("waypoints").and_then(|v| v.as_array()) {
                for wp in wps {
                    let arr = wp.as_array().ok_or("waypoint pair")?;
                    if arr.len() >= 2 {
                        let x = arr[0].as_i64().ok_or("wp x")? as i32;
                        let y = arr[1].as_i64().ok_or("wp y")? as i32;
                        waypoints.push(GridPos::new(x, y));
                    }
                }
            }
            topo.insert_loaded_wire(WireSegment {
                id: WireId(id),
                a,
                b,
                waypoints,
                color,
            });
        }
    }

    if let Some(progs) = obj.get("mcu_programs").and_then(|v| v.as_array()) {
        for item in progs {
            let m = item.as_object()?;
            let comp = m.get("comp").and_then(|v| v.as_i64()).ok_or("mcu comp")? as u32;
            let sketch_source = m
                .get("sketch_source")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let firmware_hex = m
                .get("firmware_hex")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let example_id = m
                .get("example_id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            topo.insert_loaded_mcu_program(PersistedMcuProgram {
                component_id: ComponentId(comp),
                sketch_source,
                firmware_hex,
                example_id,
            });
        }
    }

    Ok(topo)
}

fn parse_entity_transform(
    m: &BTreeMap<String, JsonVal>,
    is_legacy_v1: bool,
    entity: &str,
) -> Result<(i32, i32, Rotation), PersistenceError> {
    if is_legacy_v1 {
        let origin = m
            .get("origin")
            .and_then(|v| v.as_array())
            .ok_or_else(|| format!("{entity} origin"))?;
        if origin.len() != 2 {
            return Err(format!("{entity} origin must have 2 elements").into());
        }
        let x = origin[0]
            .as_i64()
            .ok_or_else(|| format!("{entity} origin x"))? as i32;
        let y = origin[1]
            .as_i64()
            .ok_or_else(|| format!("{entity} origin y"))? as i32;
        let rot_deg = m.get("rotation").and_then(|v| v.as_i64()).unwrap_or(0);
        Ok((x, y, rot_from_deg(rot_deg)))
    } else {
        let x = m
            .get("x")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| format!("{entity} x"))? as i32;
        let y = m
            .get("y")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| format!("{entity} y"))? as i32;
        let rot_deg = m.get("rot").and_then(|v| v.as_i64()).unwrap_or(0);
        Ok((x, y, rot_from_deg(rot_deg)))
    }
}

fn parse_endpoint(val: &JsonVal) -> Result<Endpoint, PersistenceError> {
    let m = val.as_object()?;
    let kind = m.get("kind").and_then(|v| v.as_str()).ok_or("ep kind")?;
    match kind {
        "term" => {
            let comp = m.get("comp").and_then(|v| v.as_i64()).ok_or("ep comp")? as u32;
            let pin = m.get("pin").and_then(|v| v.as_i64()).ok_or("ep pin")? as u16;
            Ok(Endpoint::Terminal(TerminalRef::new(
                ComponentId(comp),
                PinId(pin),
            )))
        }
        "junc" => {
            let id = m.get("id").and_then(|v| v.as_i64()).ok_or("ep junc")? as u32;
            Ok(Endpoint::Junction(JunctionId(id)))
        }
        "hole" => {
            let board = m.get("board").and_then(|v| v.as_i64()).ok_or("ep board")? as u32;
            let hole = m.get("hole").and_then(|v| v.as_i64()).ok_or("ep hole")? as u16;
            Ok(Endpoint::BreadboardHole(BreadboardHoleRef::new(
                BreadboardId(board),
                HoleId(hole),
            )))
        }
        _ => Err(format!("Unknown endpoint kind: {kind}").into()),
    }
}

fn rot_from_deg(deg: i64) -> Rotation {
    match deg.rem_euclid(360) {
        90 => Rotation::Deg90,
        180 => Rotation::Deg180,
        270 => Rotation::Deg270,
        _ => Rotation::Deg0,
    }
}

// Lightweight dependency-free JSON parser for .pxc project files.
#[derive(Debug)]
enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(BTreeMap<String, JsonVal>),
}

impl JsonVal {
    fn as_object(&self) -> Result<&BTreeMap<String, JsonVal>, PersistenceError> {
        match self {
            Self::Obj(m) => Ok(m),
            _ => Err("Expected JSON object".into()),
        }
    }

    fn as_array(&self) -> Option<&Vec<JsonVal>> {
        match self {
            Self::Arr(a) => Some(a),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Num(n) => Some(*n),
            _ => None,
        }
    }

    fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Num(n) => Some(*n as i64),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

fn parse_json(input: &str) -> Result<JsonVal, PersistenceError> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let val = parse_value(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err("Trailing characters after JSON".into());
    }
    Ok(val)
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && b[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_value(b: &[u8], pos: &mut usize) -> Result<JsonVal, PersistenceError> {
    skip_ws(b, pos);
    if *pos >= b.len() {
        return Err("Unexpected end of JSON".into());
    }
    match b[*pos] {
        b'{' => parse_object(b, pos),
        b'[' => parse_array(b, pos),
        b'"' => parse_string(b, pos).map(JsonVal::Str),
        b't' => {
            if b[*pos..].starts_with(b"true") {
                *pos += 4;
                Ok(JsonVal::Bool(true))
            } else {
                Err("Invalid boolean".into())
            }
        }
        b'f' => {
            if b[*pos..].starts_with(b"false") {
                *pos += 5;
                Ok(JsonVal::Bool(false))
            } else {
                Err("Invalid boolean".into())
            }
        }
        b'n' => {
            if b[*pos..].starts_with(b"null") {
                *pos += 4;
                Ok(JsonVal::Null)
            } else {
                Err("Invalid null".into())
            }
        }
        b'-' | b'0'..=b'9' => parse_number(b, pos),
        other => Err(format!("Unexpected token byte {}", other as char).into()),
    }
}

fn parse_object(b: &[u8], pos: &mut usize) -> Result<JsonVal, PersistenceError> {
    *pos += 1; // '{'
    let mut map = BTreeMap::new();
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b'}' {
        *pos += 1;
        return Ok(JsonVal::Obj(map));
    }
    loop {
        skip_ws(b, pos);
        let key = parse_string(b, pos)?;
        skip_ws(b, pos);
        if *pos >= b.len() || b[*pos] != b':' {
            return Err("Expected ':' in JSON object".into());
        }
        *pos += 1;
        let val = parse_value(b, pos)?;
        map.insert(key, val);
        skip_ws(b, pos);
        if *pos >= b.len() {
            return Err("Unterminated JSON object".into());
        }
        if b[*pos] == b'}' {
            *pos += 1;
            break;
        }
        if b[*pos] != b',' {
            return Err("Expected ',' or '}' in JSON object".into());
        }
        *pos += 1;
    }
    Ok(JsonVal::Obj(map))
}

fn parse_array(b: &[u8], pos: &mut usize) -> Result<JsonVal, PersistenceError> {
    *pos += 1; // '['
    let mut arr = Vec::new();
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b']' {
        *pos += 1;
        return Ok(JsonVal::Arr(arr));
    }
    loop {
        arr.push(parse_value(b, pos)?);
        skip_ws(b, pos);
        if *pos >= b.len() {
            return Err("Unterminated JSON array".into());
        }
        if b[*pos] == b']' {
            *pos += 1;
            break;
        }
        if b[*pos] != b',' {
            return Err("Expected ',' or ']' in JSON array".into());
        }
        *pos += 1;
    }
    Ok(JsonVal::Arr(arr))
}

fn parse_string(b: &[u8], pos: &mut usize) -> Result<String, PersistenceError> {
    if *pos >= b.len() || b[*pos] != b'"' {
        return Err("Expected '\"'".into());
    }
    *pos += 1;
    let start = *pos;
    let mut out = String::new();
    let mut chunk_start = start;
    while *pos < b.len() {
        match b[*pos] {
            b'"' => {
                let s = std::str::from_utf8(&b[chunk_start..*pos]).map_err(|e| e.to_string())?;
                out.push_str(s);
                *pos += 1;
                return Ok(out);
            }
            b'\\' => {
                let s = std::str::from_utf8(&b[chunk_start..*pos]).map_err(|e| e.to_string())?;
                out.push_str(s);
                *pos += 1;
                if *pos >= b.len() {
                    return Err("Invalid escape".into());
                }
                match b[*pos] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    c => out.push(c as char),
                }
                *pos += 1;
                chunk_start = *pos;
            }
            _ => *pos += 1,
        }
    }
    Err("Unterminated string".into())
}

fn parse_number(b: &[u8], pos: &mut usize) -> Result<JsonVal, PersistenceError> {
    let start = *pos;
    while *pos < b.len() {
        let ch = b[*pos];
        if ch.is_ascii_digit() || matches!(ch, b'-' | b'+' | b'.' | b'e' | b'E') {
            *pos += 1;
        } else {
            break;
        }
    }
    let s = std::str::from_utf8(&b[start..*pos]).map_err(|e| e.to_string())?;
    let n: f64 = s.parse().map_err(|_| format!("Invalid number: {s}"))?;
    Ok(JsonVal::Num(n))
}
