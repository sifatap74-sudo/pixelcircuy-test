use std::collections::HashMap;

use crate::core::breadboard::{BreadboardId, BreadboardInstance, BreadboardKind, HoleId};
use crate::core::catalog::ComponentCatalog;
use crate::core::coord::{GridPos, Rotation};
use crate::core::datasheet::DEFAULT_AMBIENT_TEMP_C;
use crate::core::electrical::{clamp_size_scale, validate_param_value, ElectricalModelKind};
use crate::core::geometry::PinId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ComponentId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WireId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JunctionId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TerminalRef {
    pub component: ComponentId,
    pub pin: PinId,
}

impl TerminalRef {
    pub const fn new(component: ComponentId, pin: PinId) -> Self {
        Self { component, pin }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BreadboardHoleRef {
    pub board: BreadboardId,
    pub hole: HoleId,
}

impl BreadboardHoleRef {
    pub const fn new(board: BreadboardId, hole: HoleId) -> Self {
        Self { board, hole }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Endpoint {
    Terminal(TerminalRef),
    Junction(JunctionId),
    BreadboardHole(BreadboardHoleRef),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WireColor {
    Signal,
    Red,
    Black,
    Yellow,
    Green,
    Blue,
    Orange,
}

impl WireColor {
    pub const ALL: [Self; 7] = [
        Self::Signal,
        Self::Red,
        Self::Black,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Orange,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Signal => "Signal",
            Self::Red => "Red (+V)",
            Self::Black => "Black (GND)",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Orange => "Orange",
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Signal => "signal",
            Self::Red => "red",
            Self::Black => "black",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Orange => "orange",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "red" => Self::Red,
            "black" => Self::Black,
            "yellow" => Self::Yellow,
            "green" => Self::Green,
            "blue" => Self::Blue,
            "orange" => Self::Orange,
            _ => Self::Signal,
        }
    }

    pub const fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Signal => (56, 189, 248),
            Self::Red => (239, 68, 68),
            Self::Black => (100, 116, 139),
            Self::Yellow => (250, 204, 21),
            Self::Green => (34, 197, 94),
            Self::Blue => (59, 130, 246),
            Self::Orange => (249, 115, 22),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComponentInstance {
    pub id: ComponentId,
    pub def_id: &'static str,
    pub designator: String,
    pub origin: GridPos,
    pub rotation: Rotation,
    pub params: Vec<(&'static str, f64)>,
    pub size_scale: f32,
    pub locked: bool,
    pub locked_board: Option<BreadboardId>,
    pub damage: f64,
    pub damaged: bool,
    pub temp_c: f64,
}

impl ComponentInstance {
    pub fn param(&self, key: &str) -> Option<f64> {
        self.params
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, val)| *val)
    }

    pub fn set_param(&mut self, key: &str, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match key {
            "esr" if !(0.0..=1_000.0).contains(&value) => return false,
            "capacitance" if !(1e-12..=10.0).contains(&value) => return false,
            "v_rating" if !(1.0..=1_000.0).contains(&value) => return false,
            _ => {}
        }
        if let Some((_, slot)) = self.params.iter_mut().find(|(k, _)| *k == key) {
            *slot = value;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireSegment {
    pub id: WireId,
    pub a: Endpoint,
    pub b: Endpoint,
    pub waypoints: Vec<GridPos>,
    pub color: WireColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Junction {
    pub id: JunctionId,
    pub pos: GridPos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedMcuProgram {
    pub component_id: ComponentId,
    pub sketch_source: String,
    pub firmware_hex: String,
    pub example_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TopologyStore {
    next_component_id: u32,
    next_breadboard_id: u32,
    next_wire_id: u32,
    next_junction_id: u32,
    topology_version: u64,
    ambient_temp_c: f64,
    components: Vec<ComponentInstance>,
    breadboards: Vec<BreadboardInstance>,
    wires: Vec<WireSegment>,
    junctions: Vec<Junction>,
    designator_counters: HashMap<&'static str, u32>,
    mcu_programs: HashMap<ComponentId, PersistedMcuProgram>,
}

impl Default for TopologyStore {
    fn default() -> Self {
        Self {
            next_component_id: 0,
            next_breadboard_id: 0,
            next_wire_id: 0,
            next_junction_id: 0,
            topology_version: 0,
            ambient_temp_c: DEFAULT_AMBIENT_TEMP_C,
            components: Vec::new(),
            breadboards: Vec::new(),
            wires: Vec::new(),
            junctions: Vec::new(),
            designator_counters: HashMap::new(),
            mcu_programs: HashMap::new(),
        }
    }
}

impl TopologyStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn topology_version(&self) -> u64 {
        self.topology_version
    }

    pub fn bump_version(&mut self) {
        self.topology_version += 1;
    }

    pub fn ambient_temp_c(&self) -> f64 {
        self.ambient_temp_c
    }

    pub fn set_ambient_temp_c(&mut self, temp_c: f64) -> bool {
        if !temp_c.is_finite() {
            return false;
        }
        let clamped = temp_c.clamp(-55.0, 150.0);
        if (self.ambient_temp_c - clamped).abs() > 1e-9 {
            self.ambient_temp_c = clamped;
            self.topology_version += 1;
            true
        } else {
            false
        }
    }

    pub fn set_ambient_temp_validated(&mut self, temp_c: f64) -> Result<(), String> {
        if !temp_c.is_finite() || !(-55.0..=150.0).contains(&temp_c) {
            return Err(format!(
                "Invalid ambient temperature {temp_c} C: must be within [-55.0 .. 150.0] C."
            ));
        }
        self.set_ambient_temp_c(temp_c);
        Ok(())
    }

    pub fn reset_thermal_state(&mut self) -> bool {
        let amb = self.ambient_temp_c;
        let mut changed = false;
        for comp in &mut self.components {
            if (comp.temp_c - amb).abs() > 1e-6 {
                comp.temp_c = amb;
                changed = true;
            }
        }
        if changed {
            self.topology_version += 1;
        }
        changed
    }

    pub fn components(&self) -> &[ComponentInstance] {
        &self.components
    }

    pub fn breadboards(&self) -> &[BreadboardInstance] {
        &self.breadboards
    }

    pub fn wires(&self) -> &[WireSegment] {
        &self.wires
    }

    pub fn junctions(&self) -> &[Junction] {
        &self.junctions
    }

    pub fn mcu_program(&self, id: ComponentId) -> Option<&PersistedMcuProgram> {
        self.mcu_programs.get(&id)
    }

    pub fn mcu_programs(&self) -> Vec<&PersistedMcuProgram> {
        let mut list: Vec<&PersistedMcuProgram> = self.mcu_programs.values().collect();
        list.sort_by_key(|p| p.component_id.0);
        list
    }

    pub fn set_mcu_program(&mut self, prog: PersistedMcuProgram) {
        self.mcu_programs.insert(prog.component_id, prog);
        self.topology_version += 1;
    }

    pub fn insert_loaded_mcu_program(&mut self, prog: PersistedMcuProgram) {
        self.mcu_programs.insert(prog.component_id, prog);
    }

    pub fn component(&self, id: ComponentId) -> Option<&ComponentInstance> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn component_mut(&mut self, id: ComponentId) -> Option<&mut ComponentInstance> {
        self.components.iter_mut().find(|c| c.id == id)
    }

    pub fn breadboard(&self, id: BreadboardId) -> Option<&BreadboardInstance> {
        self.breadboards.iter().find(|b| b.id == id)
    }

    pub fn breadboard_mut(&mut self, id: BreadboardId) -> Option<&mut BreadboardInstance> {
        self.breadboards.iter_mut().find(|b| b.id == id)
    }

    pub fn wire(&self, id: WireId) -> Option<&WireSegment> {
        self.wires.iter().find(|w| w.id == id)
    }

    pub fn wire_mut(&mut self, id: WireId) -> Option<&mut WireSegment> {
        self.wires.iter_mut().find(|w| w.id == id)
    }

    pub fn junction(&self, id: JunctionId) -> Option<&Junction> {
        self.junctions.iter().find(|j| j.id == id)
    }

    pub fn add_component(
        &mut self,
        def_id: &'static str,
        origin: GridPos,
        rotation: Rotation,
        catalog: &ComponentCatalog,
    ) -> Option<ComponentId> {
        self.add_component_scaled(def_id, origin, rotation, 1.0, catalog)
    }

    pub fn add_component_scaled(
        &mut self,
        def_id: &'static str,
        origin: GridPos,
        rotation: Rotation,
        size_scale: f32,
        catalog: &ComponentCatalog,
    ) -> Option<ComponentId> {
        let def = catalog.by_id(def_id)?;
        self.next_component_id += 1;
        let id = ComponentId(self.next_component_id);

        let count = self.designator_counters.entry(def.short_code).or_insert(0);
        *count += 1;
        let designator = format!("{}{}", def.short_code, *count);

        let params = def
            .electrical
            .params
            .iter()
            .map(|p| (p.key, p.default_value))
            .collect();

        let clamped_scale =
            clamp_size_scale(def.electrical.model, def.footprint.pins.len(), size_scale);

        self.components.push(ComponentInstance {
            id,
            def_id,
            designator,
            origin,
            rotation,
            params,
            size_scale: clamped_scale,
            locked: false,
            locked_board: None,
            damage: 0.0,
            damaged: false,
            temp_c: self.ambient_temp_c,
        });
        self.topology_version += 1;
        Some(id)
    }

    pub fn bench_supply(&self) -> Option<&ComponentInstance> {
        self.components
            .iter()
            .find(|c| c.def_id == "bench_power_supply")
    }

    pub fn bench_supply_id(&self) -> Option<ComponentId> {
        self.bench_supply().map(|c| c.id)
    }

    pub fn ensure_bench_supply(&mut self, catalog: &ComponentCatalog) -> ComponentId {
        if let Some(id) = self.bench_supply_id() {
            return id;
        }
        let id = self
            .add_component(
                "bench_power_supply",
                GridPos::new(-9, 1),
                Rotation::Deg0,
                catalog,
            )
            .expect("bench_power_supply definition exists in catalog");
        if let Some(c) = self.component_mut(id) {
            c.designator = "PSU".to_string();
        }
        id
    }

    pub fn add_breadboard(
        &mut self,
        kind: BreadboardKind,
        origin: GridPos,
        rotation: Rotation,
    ) -> BreadboardId {
        self.next_breadboard_id += 1;
        let id = BreadboardId(self.next_breadboard_id);
        let count = self.designator_counters.entry("BB").or_insert(0);
        *count += 1;
        let designator = format!("BB{}", *count);
        self.breadboards
            .push(BreadboardInstance::new(id, kind, designator, origin, rotation));
        self.topology_version += 1;
        id
    }

    pub fn move_breadboard(&mut self, id: BreadboardId, new_origin: GridPos) -> bool {
        let Some(bb) = self.breadboard(id) else {
            return false;
        };
        if bb.locked {
            return false;
        }
        let dx = new_origin.x - bb.origin.x;
        let dy = new_origin.y - bb.origin.y;
        if dx == 0 && dy == 0 {
            return true;
        }
        if let Some(bb_mut) = self.breadboard_mut(id) {
            bb_mut.origin = new_origin;
        }
        for comp in &mut self.components {
            if comp.locked && comp.locked_board == Some(id) {
                comp.origin = comp.origin.offset(dx, dy);
            }
        }
        self.topology_version += 1;
        true
    }

    pub fn rotate_breadboard(&mut self, id: BreadboardId, rotation: Rotation) -> bool {
        if let Some(bb) = self.breadboard_mut(id) {
            if bb.locked {
                return false;
            }
            if bb.rotation != rotation {
                bb.rotation = rotation;
                self.topology_version += 1;
            }
            true
        } else {
            false
        }
    }

    pub fn set_breadboard_locked(&mut self, id: BreadboardId, locked: bool) -> bool {
        if let Some(bb) = self.breadboard_mut(id) {
            if bb.locked != locked {
                bb.locked = locked;
                self.topology_version += 1;
            }
            true
        } else {
            false
        }
    }

    pub fn component_host_breadboard(
        &self,
        comp_id: ComponentId,
        catalog: &ComponentCatalog,
    ) -> Option<BreadboardId> {
        let comp = self.component(comp_id)?;
        let def = catalog.by_id(comp.def_id)?;
        if matches!(
            def.electrical.model,
            ElectricalModelKind::BreadboardPlaceholder | ElectricalModelKind::BenchPowerSupply
        ) {
            return None;
        }
        // First priority: any component pin seated in a breadboard hole
        for pin in def.footprint.pins {
            if let Some(wpos) = def.footprint.world_pin_pos_scaled(
                comp.origin,
                comp.rotation,
                comp.size_scale,
                pin.id,
            ) {
                if let Some(href) = self.find_breadboard_hole_at(wpos) {
                    return Some(href.board);
                }
            }
        }
        // Fallback: footprint bounds overlapping a breadboard
        let comp_bounds =
            def.footprint
                .world_bounds_scaled(comp.origin, comp.rotation, comp.size_scale);
        for bb in self.breadboards.iter().rev() {
            if bb.world_bounds().overlaps(comp_bounds) {
                return Some(bb.id);
            }
        }
        None
    }

    pub fn set_component_locked(
        &mut self,
        id: ComponentId,
        locked: bool,
        catalog: &ComponentCatalog,
    ) -> bool {
        if self.component(id).is_none() {
            return false;
        }
        let host = if locked {
            self.component_host_breadboard(id, catalog)
        } else {
            None
        };
        if let Some(comp) = self.component_mut(id) {
            if comp.locked != locked || comp.locked_board != host {
                comp.locked = locked;
                comp.locked_board = host;
                self.topology_version += 1;
            }
            true
        } else {
            false
        }
    }

    pub fn set_component_size_scale(
        &mut self,
        id: ComponentId,
        scale: f32,
        catalog: &ComponentCatalog,
    ) -> bool {
        let Some(def_id) = self.component(id).map(|c| c.def_id) else {
            return false;
        };
        let Some(def) = catalog.by_id(def_id) else {
            return false;
        };
        let clamped = clamp_size_scale(def.electrical.model, def.footprint.pins.len(), scale);
        if let Some(comp) = self.component_mut(id) {
            if (comp.size_scale - clamped).abs() > 1e-4 {
                comp.size_scale = clamped;
                self.topology_version += 1;
                return true;
            }
        }
        false
    }

    pub fn repair_component(&mut self, id: ComponentId) -> bool {
        let amb = self.ambient_temp_c;
        if let Some(comp) = self.component_mut(id) {
            if comp.damage > 0.0 || comp.damaged || (comp.temp_c - amb).abs() > 1e-6 {
                comp.damage = 0.0;
                comp.damaged = false;
                comp.temp_c = amb;
                self.topology_version += 1;
                return true;
            }
        }
        false
    }

    pub fn repair_all_components(&mut self) -> usize {
        let amb = self.ambient_temp_c;
        let mut count = 0usize;
        for comp in &mut self.components {
            if comp.damage > 0.0 || comp.damaged {
                comp.damage = 0.0;
                comp.damaged = false;
                comp.temp_c = amb;
                count += 1;
            }
        }
        if count > 0 {
            self.topology_version += 1;
        }
        count
    }

    pub fn remove_breadboard(&mut self, id: BreadboardId) -> bool {
        let before = self.breadboards.len();
        self.breadboards.retain(|b| b.id != id);
        if self.breadboards.len() == before {
            return false;
        }
        self.wires.retain(|w| {
            !matches!(w.a, Endpoint::BreadboardHole(h) if h.board == id)
                && !matches!(w.b, Endpoint::BreadboardHole(h) if h.board == id)
        });
        for comp in &mut self.components {
            if comp.locked_board == Some(id) {
                comp.locked_board = None;
                comp.locked = false;
            }
        }
        self.heal_junctions();
        self.topology_version += 1;
        true
    }

    pub fn move_component(&mut self, id: ComponentId, new_origin: GridPos) -> bool {
        if let Some(comp) = self.component_mut(id) {
            if comp.locked {
                return false;
            }
            if comp.origin != new_origin {
                comp.origin = new_origin;
                self.topology_version += 1;
            }
            true
        } else {
            false
        }
    }

    pub fn rotate_component(&mut self, id: ComponentId, rotation: Rotation) -> bool {
        if let Some(comp) = self.component_mut(id) {
            if comp.locked {
                return false;
            }
            if comp.rotation != rotation {
                comp.rotation = rotation;
                self.topology_version += 1;
            }
            true
        } else {
            false
        }
    }

    pub fn set_component_param(&mut self, id: ComponentId, key: &str, value: f64) -> bool {
        if let Some(comp) = self.component_mut(id) {
            if comp.set_param(key, value) {
                self.topology_version += 1;
                return true;
            }
        }
        false
    }

    pub fn set_component_param_validated(
        &mut self,
        id: ComponentId,
        key: &str,
        value: f64,
        catalog: &ComponentCatalog,
    ) -> Result<(), String> {
        let def_id = self
            .component(id)
            .ok_or_else(|| format!("Component {id:?} not found"))?
            .def_id;
        let def = catalog
            .by_id(def_id)
            .ok_or_else(|| format!("Unknown component definition: {def_id}"))?;
        let spec = def
            .electrical
            .params
            .iter()
            .find(|p| p.key == key)
            .ok_or_else(|| format!("Parameter '{key}' is not defined for {}", def.name))?;
        let validated = validate_param_value(spec, value)?;
        if self.set_component_param(id, key, validated) {
            Ok(())
        } else {
            Err(format!("Failed to update parameter '{key}' on {}", def.name))
        }
    }

    pub fn duplicate_component(
        &mut self,
        source_id: ComponentId,
        offset: GridPos,
        catalog: &ComponentCatalog,
    ) -> Option<ComponentId> {
        let src = self.component(source_id)?.clone();
        if src.def_id == "bench_power_supply" {
            return None;
        }
        let new_id = self.add_component_scaled(
            src.def_id,
            src.origin.offset(offset.x, offset.y),
            src.rotation,
            src.size_scale,
            catalog,
        )?;
        if let Some(dst) = self.component_mut(new_id) {
            dst.params = src.params;
        }
        if let Some(mut prog) = self.mcu_programs.get(&source_id).cloned() {
            prog.component_id = new_id;
            self.mcu_programs.insert(new_id, prog);
        }
        self.topology_version += 1;
        Some(new_id)
    }

    pub fn remove_component(&mut self, id: ComponentId) -> bool {
        if self
            .component(id)
            .is_some_and(|c| c.def_id == "bench_power_supply")
        {
            return false;
        }
        let before = self.components.len();
        self.components.retain(|c| c.id != id);
        if self.components.len() == before {
            return false;
        }
        self.mcu_programs.remove(&id);
        self.wires.retain(|w| {
            !matches!(w.a, Endpoint::Terminal(t) if t.component == id)
                && !matches!(w.b, Endpoint::Terminal(t) if t.component == id)
        });
        self.heal_junctions();
        self.topology_version += 1;
        true
    }

    pub fn add_wire(
        &mut self,
        a: Endpoint,
        b: Endpoint,
        waypoints: Vec<GridPos>,
    ) -> Option<WireId> {
        self.add_wire_colored(a, b, waypoints, WireColor::Signal)
    }

    pub fn add_wire_colored(
        &mut self,
        a: Endpoint,
        b: Endpoint,
        waypoints: Vec<GridPos>,
        color: WireColor,
    ) -> Option<WireId> {
        if a == b || !self.endpoint_exists(a) || !self.endpoint_exists(b) {
            return None;
        }
        if self
            .wires
            .iter()
            .any(|w| (w.a == a && w.b == b) || (w.a == b && w.b == a))
        {
            return None;
        }
        self.next_wire_id += 1;
        let id = WireId(self.next_wire_id);
        self.wires.push(WireSegment {
            id,
            a,
            b,
            waypoints,
            color,
        });
        self.topology_version += 1;
        Some(id)
    }

    pub fn set_wire_color(&mut self, id: WireId, color: WireColor) -> bool {
        if let Some(w) = self.wire_mut(id) {
            w.color = color;
            self.topology_version += 1;
            true
        } else {
            false
        }
    }

    pub fn split_wire_at_junction(
        &mut self,
        wire_id: WireId,
        junction_pos: GridPos,
    ) -> Option<JunctionId> {
        let idx = self.wires.iter().position(|w| w.id == wire_id)?;
        let old = self.wires.remove(idx);

        self.next_junction_id += 1;
        let jid = JunctionId(self.next_junction_id);
        self.junctions.push(Junction {
            id: jid,
            pos: junction_pos,
        });

        let (wp_first, wp_second) = split_waypoints_near(&old.waypoints, junction_pos);

        self.next_wire_id += 1;
        let w1 = WireId(self.next_wire_id);
        self.next_wire_id += 1;
        let w2 = WireId(self.next_wire_id);

        self.wires.push(WireSegment {
            id: w1,
            a: old.a,
            b: Endpoint::Junction(jid),
            waypoints: wp_first,
            color: old.color,
        });
        self.wires.push(WireSegment {
            id: w2,
            a: Endpoint::Junction(jid),
            b: old.b,
            waypoints: wp_second,
            color: old.color,
        });

        self.topology_version += 1;
        Some(jid)
    }

    pub fn connect_to_wire(
        &mut self,
        from: Endpoint,
        target_wire_id: WireId,
        junction_pos: GridPos,
        branch_waypoints: Vec<GridPos>,
    ) -> Option<(JunctionId, WireId)> {
        self.connect_to_wire_colored(
            from,
            target_wire_id,
            junction_pos,
            branch_waypoints,
            WireColor::Signal,
        )
    }

    pub fn connect_to_wire_colored(
        &mut self,
        from: Endpoint,
        target_wire_id: WireId,
        junction_pos: GridPos,
        branch_waypoints: Vec<GridPos>,
        color: WireColor,
    ) -> Option<(JunctionId, WireId)> {
        if !self.endpoint_exists(from) {
            return None;
        }
        let jid = self.split_wire_at_junction(target_wire_id, junction_pos)?;
        let branch_id =
            self.add_wire_colored(from, Endpoint::Junction(jid), branch_waypoints, color)?;
        Some((jid, branch_id))
    }

    pub fn remove_wire(&mut self, wire_id: WireId) -> bool {
        let before = self.wires.len();
        self.wires.retain(|w| w.id != wire_id);
        if self.wires.len() == before {
            return false;
        }
        self.heal_junctions();
        self.topology_version += 1;
        true
    }

    pub fn terminal_world_pos(
        &self,
        term: TerminalRef,
        catalog: &ComponentCatalog,
    ) -> Option<GridPos> {
        let comp = self.component(term.component)?;
        let def = catalog.by_id(comp.def_id)?;
        def.footprint.world_pin_pos_scaled(
            comp.origin,
            comp.rotation,
            comp.size_scale,
            term.pin,
        )
    }

    pub fn endpoint_world_pos(
        &self,
        ep: Endpoint,
        catalog: &ComponentCatalog,
    ) -> Option<GridPos> {
        match ep {
            Endpoint::Terminal(t) => self.terminal_world_pos(t, catalog),
            Endpoint::Junction(jid) => self.junction(jid).map(|j| j.pos),
            Endpoint::BreadboardHole(href) => self
                .breadboard(href.board)
                .and_then(|bb| bb.hole_world_pos(href.hole)),
        }
    }

    pub fn find_breadboard_hole_at(&self, pos: GridPos) -> Option<BreadboardHoleRef> {
        for bb in self.breadboards.iter().rev() {
            if let Some(hole) = bb.hole_at_world_pos(pos) {
                return Some(BreadboardHoleRef::new(bb.id, hole.id));
            }
        }
        None
    }

    pub fn find_terminal_at(
        &self,
        pos: GridPos,
        catalog: &ComponentCatalog,
    ) -> Option<TerminalRef> {
        for comp in self.components.iter().rev() {
            if let Some(def) = catalog.by_id(comp.def_id) {
                for pin in def.footprint.pins {
                    if let Some(p) = def.footprint.world_pin_pos_scaled(
                        comp.origin,
                        comp.rotation,
                        comp.size_scale,
                        pin.id,
                    ) {
                        if p == pos {
                            return Some(TerminalRef::new(comp.id, pin.id));
                        }
                    }
                }
            }
        }
        None
    }

    pub fn wire_polyline(
        &self,
        wire_id: WireId,
        catalog: &ComponentCatalog,
    ) -> Option<Vec<GridPos>> {
        let wire = self.wire(wire_id)?;
        let start = self.endpoint_world_pos(wire.a, catalog)?;
        let end = self.endpoint_world_pos(wire.b, catalog)?;
        let mut pts = Vec::with_capacity(wire.waypoints.len() + 2);
        pts.push(start);
        pts.extend_from_slice(&wire.waypoints);
        pts.push(end);
        Some(pts)
    }

    pub fn insert_loaded_component(&mut self, comp: ComponentInstance) {
        self.next_component_id = self.next_component_id.max(comp.id.0);
        self.components.push(comp);
        self.topology_version += 1;
    }

    pub fn insert_loaded_breadboard(&mut self, bb: BreadboardInstance) {
        self.next_breadboard_id = self.next_breadboard_id.max(bb.id.0);
        self.breadboards.push(bb);
        self.topology_version += 1;
    }

    pub fn insert_loaded_junction(&mut self, junc: Junction) {
        self.next_junction_id = self.next_junction_id.max(junc.id.0);
        self.junctions.push(junc);
        self.topology_version += 1;
    }

    pub fn insert_loaded_wire(&mut self, wire: WireSegment) {
        self.next_wire_id = self.next_wire_id.max(wire.id.0);
        self.wires.push(wire);
        self.topology_version += 1;
    }

    fn endpoint_exists(&self, ep: Endpoint) -> bool {
        match ep {
            Endpoint::Terminal(t) => self.component(t.component).is_some(),
            Endpoint::Junction(j) => self.junction(j).is_some(),
            Endpoint::BreadboardHole(h) => self
                .breadboard(h.board)
                .and_then(|bb| bb.hole(h.hole))
                .is_some(),
        }
    }

    fn heal_junctions(&mut self) {
        loop {
            let mut changed = false;
            let junction_ids: Vec<JunctionId> = self.junctions.iter().map(|j| j.id).collect();
            for jid in junction_ids {
                let ep = Endpoint::Junction(jid);
                let connected_indices: Vec<usize> = self
                    .wires
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| w.a == ep || w.b == ep)
                    .map(|(idx, _)| idx)
                    .collect();

                if connected_indices.len() <= 1 {
                    if let Some(&idx) = connected_indices.first() {
                        self.wires.remove(idx);
                    }
                    self.junctions.retain(|j| j.id != jid);
                    changed = true;
                    break;
                } else if connected_indices.len() == 2 {
                    let jpos = match self.junction(jid) {
                        Some(j) => j.pos,
                        None => continue,
                    };
                    let i_hi = connected_indices[1];
                    let i_lo = connected_indices[0];
                    let w2 = self.wires.remove(i_hi);
                    let w1 = self.wires.remove(i_lo);

                    let (other_a, mut wp_a) = if w1.b == ep {
                        (w1.a, w1.waypoints)
                    } else {
                        let mut rev = w1.waypoints;
                        rev.reverse();
                        (w1.b, rev)
                    };

                    let (other_b, wp_b) = if w2.a == ep {
                        (w2.b, w2.waypoints)
                    } else {
                        let mut rev = w2.waypoints;
                        rev.reverse();
                        (w2.a, rev)
                    };

                    if other_a != other_b {
                        wp_a.push(jpos);
                        wp_a.extend(wp_b);
                        self.next_wire_id += 1;
                        let merged_id = WireId(self.next_wire_id);
                        self.wires.push(WireSegment {
                            id: merged_id,
                            a: other_a,
                            b: other_b,
                            waypoints: wp_a,
                            color: w1.color,
                        });
                    }
                    self.junctions.retain(|j| j.id != jid);
                    changed = true;
                    break;
                }
            }
            if !changed {
                break;
            }
        }
    }
}

fn split_waypoints_near(
    waypoints: &[GridPos],
    junction_pos: GridPos,
) -> (Vec<GridPos>, Vec<GridPos>) {
    if waypoints.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut best_idx = 0;
    let mut best_dist = u32::MAX;
    for (idx, wp) in waypoints.iter().enumerate() {
        let d = wp.manhattan_distance(junction_pos);
        if d < best_dist {
            best_dist = d;
            best_idx = idx;
        }
    }
    let left = waypoints[..best_idx].to_vec();
    let right_start = if waypoints[best_idx] == junction_pos {
        best_idx + 1
    } else {
        best_idx
    };
    let right = waypoints[right_start..].to_vec();
    (left, right)
}
