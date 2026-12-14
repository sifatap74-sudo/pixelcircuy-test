use std::collections::{BTreeMap, HashMap, HashSet};

use crate::core::catalog::ComponentCatalog;
use crate::core::coord::GridPos;
use crate::core::electrical::ElectricalModelKind;
use crate::core::geometry::PinId;
use crate::core::topology::{
    BreadboardHoleRef, Endpoint, JunctionId, TerminalRef, TopologyStore,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetInfo {
    pub id: NetId,
    /// True only when at least one explicit `GroundRef` symbol is connected to this net.
    pub is_ground: bool,
    /// True when the solver automatically selected this net as the 0 V mathematical datum for a floating island.
    pub is_auto_ref: bool,
    /// Circuit island index this net belongs to (if part of an electrical subcircuit).
    pub island_id: Option<u32>,
    pub terminals: Vec<TerminalRef>,
    pub junctions: Vec<JunctionId>,
    pub breadboard_holes: Vec<BreadboardHoleRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitIsland {
    pub id: u32,
    pub nets: Vec<NetId>,
    pub reference_net: NetId,
    pub has_explicit_ground: bool,
    pub has_bench_psu_ref: bool,
    pub has_other_components: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetDiagnostic {
    MissingGroundReference,
    FloatingCircuitIsland(u32),
    FloatingTerminal(TerminalRef),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledNetlist {
    pub topology_version: u64,
    pub nets: Vec<NetInfo>,
    pub terminal_to_net: HashMap<TerminalRef, NetId>,
    pub hole_to_net: HashMap<BreadboardHoleRef, NetId>,
    pub inserted_into: HashMap<TerminalRef, BreadboardHoleRef>,
    pub ground_net: Option<NetId>,
    pub islands: Vec<CircuitIsland>,
    pub net_to_island: HashMap<NetId, u32>,
    pub floating_terminals: Vec<TerminalRef>,
    pub diagnostics: Vec<NetDiagnostic>,
}

impl CompiledNetlist {
    pub fn net_of(&self, term: TerminalRef) -> Option<NetId> {
        self.terminal_to_net.get(&term).copied()
    }

    pub fn net_of_hole(&self, hole: BreadboardHoleRef) -> Option<NetId> {
        self.hole_to_net.get(&hole).copied()
    }

    pub fn net_of_endpoint(&self, ep: Endpoint) -> Option<NetId> {
        match ep {
            Endpoint::Terminal(t) => self.net_of(t),
            Endpoint::BreadboardHole(h) => self.net_of_hole(h),
            Endpoint::Junction(jid) => self
                .nets
                .iter()
                .find(|n| n.junctions.contains(&jid))
                .map(|n| n.id),
        }
    }

    pub fn net(&self, net: NetId) -> Option<&NetInfo> {
        self.nets.iter().find(|n| n.id == net)
    }

    pub fn island_id_of(&self, net: NetId) -> Option<u32> {
        self.net_to_island.get(&net).copied()
    }

    pub fn island_of(&self, net: NetId) -> Option<&CircuitIsland> {
        let id = self.island_id_of(net)?;
        self.islands.iter().find(|isl| isl.id == id)
    }

    pub fn reference_net_for(&self, net: NetId) -> Option<NetId> {
        self.island_of(net)
            .map(|isl| isl.reference_net)
            .or(self.ground_net)
    }

    pub fn is_reference_net(&self, net: NetId) -> bool {
        self.ground_net == Some(net)
            || self.islands.iter().any(|isl| isl.reference_net == net)
    }

    pub fn is_explicit_ground_net(&self, net: NetId) -> bool {
        self.net(net).is_some_and(|n| n.is_ground)
    }
}

struct DisjointSet {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl DisjointSet {
    fn new(len: usize) -> Self {
        Self {
            parent: (0..len).collect(),
            rank: vec![0; len],
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return;
        }
        if self.rank[ra] < self.rank[rb] {
            self.parent[ra] = rb;
        } else if self.rank[ra] > self.rank[rb] {
            self.parent[rb] = ra;
        } else {
            self.parent[rb] = ra;
            self.rank[ra] += 1;
        }
    }
}

pub fn compile_netlist(topology: &TopologyStore, catalog: &ComponentCatalog) -> CompiledNetlist {
    let mut ep_to_idx: HashMap<Endpoint, usize> = HashMap::new();
    let mut idx_to_ep: Vec<Endpoint> = Vec::new();
    let mut ground_endpoints: Vec<Endpoint> = Vec::new();
    let mut bench_neg_endpoints: Vec<Endpoint> = Vec::new();
    let mut term_world_positions: Vec<(TerminalRef, GridPos)> = Vec::new();

    // 1. Register all component terminals.
    for comp in topology.components() {
        if let Some(def) = catalog.by_id(comp.def_id) {
            let is_ground_comp = matches!(def.electrical.model, ElectricalModelKind::GroundRef);
            let is_bench_psu = matches!(def.electrical.model, ElectricalModelKind::BenchPowerSupply);
            for pin in def.footprint.pins {
                let term = TerminalRef::new(comp.id, pin.id);
                let ep = Endpoint::Terminal(term);
                let idx = idx_to_ep.len();
                idx_to_ep.push(ep);
                ep_to_idx.insert(ep, idx);
                if is_ground_comp {
                    ground_endpoints.push(ep);
                } else if is_bench_psu && pin.id.0 == 1 {
                    bench_neg_endpoints.push(ep);
                }
                if let Some(wpos) = def.footprint.world_pin_pos_scaled(
                    comp.origin,
                    comp.rotation,
                    comp.size_scale,
                    pin.id,
                ) {
                    term_world_positions.push((term, wpos));
                }
            }
        }
    }

    // 2. Register all junctions.
    for junc in topology.junctions() {
        let ep = Endpoint::Junction(junc.id);
        let idx = idx_to_ep.len();
        idx_to_ep.push(ep);
        ep_to_idx.insert(ep, idx);
    }

    // 3. Register all breadboard holes and track internal strip/rail groups.
    let mut bb_groups: HashMap<(u32, u16), usize> = HashMap::new();
    for bb in topology.breadboards() {
        for hole in bb.holes() {
            let href = BreadboardHoleRef::new(bb.id, hole.id);
            let ep = Endpoint::BreadboardHole(href);
            let idx = idx_to_ep.len();
            idx_to_ep.push(ep);
            ep_to_idx.insert(ep, idx);
        }
    }

    let mut dsu = DisjointSet::new(idx_to_ep.len());
    let mut direct_wire_degree: Vec<usize> = vec![0; idx_to_ep.len()];

    // 4. Union internal breadboard strips and power rails.
    for bb in topology.breadboards() {
        for hole in bb.holes() {
            let href = BreadboardHoleRef::new(bb.id, hole.id);
            let idx = ep_to_idx[&Endpoint::BreadboardHole(href)];
            let key = (bb.id.0, hole.internal_net_group);
            if let Some(&rep_idx) = bb_groups.get(&key) {
                dsu.union(rep_idx, idx);
            } else {
                bb_groups.insert(key, idx);
            }
        }
    }

    // 5. Auto-insert component leads whose world GridPos lands directly in a breadboard hole.
    let mut inserted_into: HashMap<TerminalRef, BreadboardHoleRef> = HashMap::new();
    for (term, wpos) in term_world_positions {
        if let Some(href) = topology.find_breadboard_hole_at(wpos) {
            let t_idx = ep_to_idx[&Endpoint::Terminal(term)];
            let h_idx = ep_to_idx[&Endpoint::BreadboardHole(href)];
            dsu.union(t_idx, h_idx);
            inserted_into.insert(term, href);
        }
    }

    // 6. Union wire segments.
    for wire in topology.wires() {
        if let (Some(&ia), Some(&ib)) = (ep_to_idx.get(&wire.a), ep_to_idx.get(&wire.b)) {
            dsu.union(ia, ib);
            direct_wire_degree[ia] += 1;
            direct_wire_degree[ib] += 1;
        }
    }

    // 7. Multiple ground references share the global 0V net.
    if ground_endpoints.len() > 1 {
        let first_idx = ep_to_idx[&ground_endpoints[0]];
        for ep in &ground_endpoints[1..] {
            if let Some(&idx) = ep_to_idx.get(ep) {
                dsu.union(first_idx, idx);
            }
        }
    }

    let explicit_ground_root = ground_endpoints
        .first()
        .and_then(|ep| ep_to_idx.get(ep))
        .map(|&idx| dsu.find(idx));
    let wired_bench_neg_root = bench_neg_endpoints
        .first()
        .and_then(|ep| ep_to_idx.get(ep))
        .and_then(|&idx| {
            if direct_wire_degree[idx] > 0 {
                Some(dsu.find(idx))
            } else {
                None
            }
        });

    // Legacy compatibility field: explicit GroundRef net if present, else wired BenchPowerSupply (-) net.
    let ground_root = explicit_ground_root.or(wired_bench_neg_root);

    // Group terminals, junctions, and breadboard holes by DSU root.
    let mut groups: BTreeMap<usize, (Vec<TerminalRef>, Vec<JunctionId>, Vec<BreadboardHoleRef>)> =
        BTreeMap::new();
    for (idx, ep) in idx_to_ep.iter().enumerate() {
        let root = dsu.find(idx);
        let entry = groups.entry(root).or_default();
        match ep {
            Endpoint::Terminal(t) => entry.0.push(*t),
            Endpoint::Junction(j) => entry.1.push(*j),
            Endpoint::BreadboardHole(h) => entry.2.push(*h),
        }
    }

    let mut nets = Vec::with_capacity(groups.len());
    let mut terminal_to_net = HashMap::new();
    let mut hole_to_net = HashMap::new();
    let mut next_net_id: u32 = if ground_root.is_some() { 1 } else { 0 };
    let mut ground_net = None;
    let mut explicit_ground_net = None;

    if let Some(g_root) = ground_root {
        if let Some((mut terms, mut juncs, mut holes)) = groups.remove(&g_root) {
            terms.sort();
            juncs.sort();
            holes.sort();
            let nid = NetId(0);
            for t in &terms {
                terminal_to_net.insert(*t, nid);
            }
            for h in &holes {
                hole_to_net.insert(*h, nid);
            }
            ground_net = Some(nid);
            let has_explicit_gnd = explicit_ground_root == Some(g_root);
            if has_explicit_gnd {
                explicit_ground_net = Some(nid);
            }
            nets.push(NetInfo {
                id: nid,
                is_ground: has_explicit_gnd,
                is_auto_ref: false,
                island_id: None,
                terminals: terms,
                junctions: juncs,
                breadboard_holes: holes,
            });
        }
    }

    for (_root, (mut terms, mut juncs, mut holes)) in groups {
        terms.sort();
        juncs.sort();
        holes.sort();
        let nid = NetId(next_net_id);
        next_net_id += 1;
        for t in &terms {
            terminal_to_net.insert(*t, nid);
        }
        for h in &holes {
            hole_to_net.insert(*h, nid);
        }
        nets.push(NetInfo {
            id: nid,
            is_ground: false,
            is_auto_ref: false,
            island_id: None,
            terminals: terms,
            junctions: juncs,
            breadboard_holes: holes,
        });
    }

    // 8. Build electrically disconnected circuit islands across modeled component branches.
    //    Crucially, never bridge galvanic isolation boundaries (e.g., Transformer primary vs secondary).
    let mut net_to_vec_idx: HashMap<NetId, usize> = HashMap::with_capacity(nets.len());
    for (idx, net) in nets.iter().enumerate() {
        net_to_vec_idx.insert(net.id, idx);
    }
    let mut island_dsu = DisjointSet::new(nets.len());
    let mut active_nets: HashSet<usize> = HashSet::new();
    let bench_id = topology.bench_supply_id();
    let mut bench_neg_net: Option<NetId> = None;

    for comp in topology.components() {
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        if matches!(
            def.electrical.model,
            ElectricalModelKind::BreadboardPlaceholder
                | ElectricalModelKind::Microcontroller
        ) {
            continue;
        }

        if matches!(def.electrical.model, ElectricalModelKind::BenchPowerSupply) {
            bench_neg_net = terminal_to_net
                .get(&TerminalRef::new(comp.id, PinId(1)))
                .copied();
        }

        let union_pin_group =
            |pins: &[PinId], dsu_ref: &mut DisjointSet, active: &mut HashSet<usize>| {
                let mut first: Option<usize> = None;
                for &pid in pins {
                    if let Some(nid) = terminal_to_net.get(&TerminalRef::new(comp.id, pid)) {
                        if let Some(&nidx) = net_to_vec_idx.get(nid) {
                            active.insert(nidx);
                            if let Some(f) = first {
                                dsu_ref.union(f, nidx);
                            } else {
                                first = Some(nidx);
                            }
                        }
                    }
                }
            };

        match def.electrical.model {
            ElectricalModelKind::Transformer => {
                // Primary and secondary windings belong to independent islands unless externally bridged.
                union_pin_group(&[PinId(1), PinId(2)], &mut island_dsu, &mut active_nets);
                union_pin_group(&[PinId(3), PinId(4)], &mut island_dsu, &mut active_nets);
            }
            ElectricalModelKind::DipSwitch4 => {
                union_pin_group(&[PinId(1), PinId(5)], &mut island_dsu, &mut active_nets);
                union_pin_group(&[PinId(2), PinId(6)], &mut island_dsu, &mut active_nets);
                union_pin_group(&[PinId(3), PinId(7)], &mut island_dsu, &mut active_nets);
                union_pin_group(&[PinId(4), PinId(8)], &mut island_dsu, &mut active_nets);
            }
            _ => {
                let all_pins: Vec<PinId> = def.footprint.pins.iter().map(|p| p.id).collect();
                union_pin_group(&all_pins, &mut island_dsu, &mut active_nets);
            }
        }
    }

    // Group active nets into islands ordered deterministically by their lowest NetId.
    let mut island_groups: BTreeMap<usize, Vec<NetId>> = BTreeMap::new();
    for &nidx in &active_nets {
        let root = island_dsu.find(nidx);
        island_groups.entry(root).or_default().push(nets[nidx].id);
    }

    let mut raw_islands: Vec<Vec<NetId>> = island_groups
        .into_values()
        .map(|mut group| {
            group.sort();
            group.dedup();
            group
        })
        .collect();
    raw_islands.sort_by_key(|group| group[0]);

    let net_term_lens: Vec<usize> = nets.iter().map(|n| n.terminals.len()).collect();
    let is_term_wired = |term: TerminalRef| -> bool {
        let Some(&ep_idx) = ep_to_idx.get(&Endpoint::Terminal(term)) else {
            return false;
        };
        if direct_wire_degree[ep_idx] > 0 || inserted_into.contains_key(&term) {
            return true;
        }
        terminal_to_net
            .get(&term)
            .and_then(|nid| net_to_vec_idx.get(nid))
            .is_some_and(|&nidx| net_term_lens[nidx] > 1)
    };

    let mut islands = Vec::with_capacity(raw_islands.len());
    let mut net_to_island = HashMap::new();
    let mut auto_ref_nets: HashSet<NetId> = HashSet::new();

    for (isl_idx, group_nets) in raw_islands.into_iter().enumerate() {
        let island_id = isl_idx as u32;
        let group_set: HashSet<NetId> = group_nets.iter().copied().collect();

        let has_explicit_ground =
            explicit_ground_net.is_some_and(|g| group_set.contains(&g));
        let has_other_components = group_nets.iter().any(|nid| {
            let nidx = net_to_vec_idx[nid];
            nets[nidx]
                .terminals
                .iter()
                .any(|t| Some(t.component) != bench_id)
        });
        let has_bench_psu_ref = bench_neg_net.is_some_and(|bn| group_set.contains(&bn));

        // Deterministic intra-island mathematical reference priority:
        // 1. Explicit GroundRef net (if present in this island)
        // 2. BenchPowerSupply (-) terminal (wired or standalone)
        // 3. Voltage source / battery / AC source (-) terminal (wired preferred)
        // 4. IC ground/reference pin (Regulator GND/ADJ, 555 GND, OpAmp V-)
        // 5. Lowest NetId in the island
        let mut ref_net = None;
        if let Some(g) = explicit_ground_net {
            if group_set.contains(&g) {
                ref_net = Some(g);
            }
        }
        if ref_net.is_none() {
            if let Some(bn) = bench_neg_net {
                if group_set.contains(&bn) {
                    ref_net = Some(bn);
                }
            }
        }
        if ref_net.is_none() {
            let mut wired_source_neg: Option<(u32, NetId)> = None;
            let mut any_source_neg: Option<(u32, NetId)> = None;
            let mut ic_ref_net: Option<(u32, NetId)> = None;
            for comp in topology.components() {
                let Some(def) = catalog.by_id(comp.def_id) else {
                    continue;
                };
                match def.electrical.model {
                    ElectricalModelKind::DcVoltageSource
                    | ElectricalModelKind::Battery
                    | ElectricalModelKind::AcVoltageSource => {
                        let term = TerminalRef::new(comp.id, PinId(1));
                        if let Some(&nid) = terminal_to_net.get(&term) {
                            if group_set.contains(&nid) {
                                if is_term_wired(term)
                                    && wired_source_neg
                                        .is_none_or(|(cid, _)| comp.id.0 < cid)
                                {
                                    wired_source_neg = Some((comp.id.0, nid));
                                }
                                if any_source_neg.is_none_or(|(cid, _)| comp.id.0 < cid) {
                                    any_source_neg = Some((comp.id.0, nid));
                                }
                            }
                        }
                    }
                    ElectricalModelKind::VoltageRegulator(_)
                    | ElectricalModelKind::SwitchingRegulator(_)
                    | ElectricalModelKind::Timer555
                    | ElectricalModelKind::OpAmp
                    | ElectricalModelKind::ArduinoUnoR3 => {
                        let ref_pin = match def.electrical.model {
                            ElectricalModelKind::VoltageRegulator(m) => match m {
                                crate::core::electrical::LinearRegulatorModel::Lm7805 => PinId(2),
                                crate::core::electrical::LinearRegulatorModel::Lm317
                                | crate::core::electrical::LinearRegulatorModel::Ams1117_3v3 => {
                                    PinId(1)
                                }
                            },
                            ElectricalModelKind::SwitchingRegulator(_) => PinId(3),
                            ElectricalModelKind::Timer555 => PinId(1),
                            ElectricalModelKind::OpAmp => PinId(4),
                            ElectricalModelKind::ArduinoUnoR3 => PinId(20),
                            _ => PinId(1),
                        };
                        let term = TerminalRef::new(comp.id, ref_pin);
                        if let Some(&nid) = terminal_to_net.get(&term) {
                            if group_set.contains(&nid)
                                && ic_ref_net.is_none_or(|(cid, _)| comp.id.0 < cid)
                            {
                                ic_ref_net = Some((comp.id.0, nid));
                            }
                        }
                    }
                    _ => {}
                }
            }
            ref_net = wired_source_neg
                .or(any_source_neg)
                .or(ic_ref_net)
                .map(|(_, nid)| nid);
        }
        let reference_net = ref_net.unwrap_or(group_nets[0]);

        if !has_explicit_ground {
            auto_ref_nets.insert(reference_net);
        }

        for &nid in &group_nets {
            net_to_island.insert(nid, island_id);
            if let Some(&nidx) = net_to_vec_idx.get(&nid) {
                nets[nidx].island_id = Some(island_id);
            }
        }

        islands.push(CircuitIsland {
            id: island_id,
            nets: group_nets,
            reference_net,
            has_explicit_ground,
            has_bench_psu_ref,
            has_other_components,
        });
    }

    for net in &mut nets {
        if auto_ref_nets.contains(&net.id) && !net.is_ground {
            net.is_auto_ref = true;
        }
    }

    // Count how many electrical terminals/wires touch each net to detect genuinely floating pins.
    let mut net_terminal_counts: HashMap<NetId, usize> = HashMap::new();
    let mut net_wire_counts: HashMap<NetId, usize> = HashMap::new();
    for net in &nets {
        net_terminal_counts.insert(net.id, net.terminals.len());
        net_wire_counts.insert(net.id, 0);
    }
    for wire in topology.wires() {
        match wire.a {
            Endpoint::Terminal(t) => {
                if let Some(&nid) = terminal_to_net.get(&t) {
                    *net_wire_counts.entry(nid).or_default() += 1;
                }
            }
            Endpoint::BreadboardHole(h) => {
                if let Some(&nid) = hole_to_net.get(&h) {
                    *net_wire_counts.entry(nid).or_default() += 1;
                }
            }
            Endpoint::Junction(_) => {}
        }
    }

    let mut floating_terminals = Vec::new();
    let mut diagnostics = Vec::new();
    for island in &islands {
        if island.has_other_components && !island.has_explicit_ground {
            diagnostics.push(NetDiagnostic::FloatingCircuitIsland(island.id));
        }
    }

    for (idx, ep) in idx_to_ep.iter().enumerate() {
        if let Endpoint::Terminal(term) = ep {
            if Some(term.component) == bench_id {
                continue;
            }
            let nid = terminal_to_net.get(term).copied();
            let shared_count = nid
                .and_then(|id| net_terminal_counts.get(&id).copied())
                .unwrap_or(0);
            let wire_count = nid
                .and_then(|id| net_wire_counts.get(&id).copied())
                .unwrap_or(0);
            let inserted = inserted_into.contains_key(term);
            if direct_wire_degree[idx] == 0 && (!inserted || (shared_count < 2 && wire_count == 0))
            {
                floating_terminals.push(*term);
                diagnostics.push(NetDiagnostic::FloatingTerminal(*term));
            }
        }
    }
    floating_terminals.sort();

    CompiledNetlist {
        topology_version: topology.topology_version(),
        nets,
        terminal_to_net,
        hole_to_net,
        inserted_into,
        ground_net,
        islands,
        net_to_island,
        floating_terminals,
        diagnostics,
    }
}

