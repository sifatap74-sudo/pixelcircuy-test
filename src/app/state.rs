use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::Receiver;

use pixelcircuit::core::breadboard::BreadboardId;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::electrical::ComponentCategory;
use pixelcircuit::core::netlist::{compile_netlist, CompiledNetlist};
use pixelcircuit::core::topology::{
    BreadboardHoleRef, ComponentId, ComponentInstance, Endpoint, TerminalRef, TopologyStore,
    WireColor, WireId,
};
use pixelcircuit::sim::dc::ResistanceMeasureResult;
use pixelcircuit::sim::mcu_toolchain::{detect_avr_toolchain, CompileOutcome};
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

use crate::app::commands::{CommandHistory, Selectable};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolMode {
    Select,
    Pan,
    Wire,
    Probe,
}

impl ToolMode {
    pub const ALL: [Self; 4] = [Self::Select, Self::Pan, Self::Wire, Self::Probe];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Pan => "Pan",
            Self::Wire => "Wire",
            Self::Probe => "Probe",
        }
    }

    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::Select => "V",
            Self::Pan => "H",
            Self::Wire => "W",
            Self::Probe => "P",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimStatus {
    Ready,
    Running,
    Paused,
}

impl SimStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ready => "Idle (DC Ready)",
            Self::Running => "Running",
            Self::Paused => "Paused",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TopMenu {
    File,
    Edit,
    View,
    Simulation,
}

impl TopMenu {
    pub const ALL: [Self; 4] = [Self::File, Self::Edit, Self::View, Self::Simulation];

    pub const fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Simulation => "Simulation",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BottomTab {
    Measurements,
    Oscilloscope,
    Arduino,
    Console,
}

impl BottomTab {
    pub const ALL: [Self; 4] = [
        Self::Measurements,
        Self::Oscilloscope,
        Self::Arduino,
        Self::Console,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Measurements => "Measurements",
            Self::Oscilloscope => "Oscilloscope",
            Self::Arduino => "Arduino / MCU",
            Self::Console => "Console",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnoTextField {
    SketchSource,
    HexPath,
    SerialRx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InspectorTab {
    Parameters,
    Pinout,
}

impl InspectorTab {
    pub const ALL: [Self; 2] = [Self::Parameters, Self::Pinout];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Parameters => "Parameters",
            Self::Pinout => "Pinout",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MultimeterMode {
    Voltage,
    AcVoltage,
    Current,
    Resistance,
}

impl MultimeterMode {
    pub const ALL: [Self; 4] = [
        Self::Voltage,
        Self::AcVoltage,
        Self::Current,
        Self::Resistance,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Voltage => "V DC",
            Self::AcVoltage => "V AC",
            Self::Current => "A",
            Self::Resistance => "Ohm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProbePolarity {
    Red,
    Black,
}

#[derive(Debug, Clone)]
pub struct FloatingMultimeterState {
    pub open: bool,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub mode: MultimeterMode,
    pub red_probe: Option<Endpoint>,
    pub black_probe: Option<Endpoint>,
    pub picking_probe: Option<ProbePolarity>,
    pub drag_offset: Option<(i32, i32)>,
    pub last_ohm_result: Option<ResistanceMeasureResult>,
}

impl Default for FloatingMultimeterState {
    fn default() -> Self {
        Self {
            open: false,
            x: 320,
            y: 120,
            w: 256,
            h: 242,
            mode: MultimeterMode::Voltage,
            red_probe: None,
            black_probe: None,
            picking_probe: None,
            drag_offset: None,
            last_ohm_result: None,
        }
    }
}

impl FloatingMultimeterState {
    pub fn clamp_to_bounds(&mut self, max_w: i32, max_h: i32) {
        let max_x = (max_w - self.w as i32 - 8).max(8);
        let max_y = (max_h - self.h as i32 - 28).max(74);
        self.x = self.x.clamp(8, max_x);
        self.y = self.y.clamp(74, max_y);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitterKind {
    Left,
    Right,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetId {
    TitleBarDrag,
    WinMin,
    WinMax,
    WinClose,
    WindowResizeGrip,
    Menu(TopMenu),
    MenuItem(TopMenu, usize),
    DrawerToggle,
    LockMovementToggle,
    MultimeterWindowToggle,
    StressViewToggle,
    PlacementSizeSlider,
    PlacementSizeStep(i32),
    SelectedLockToggle,
    RepairSelectedComponent,
    RepairAllDamaged,
    SelectedSizeSlider,
    SelectedSizeStep(i32),
    Tool(ToolMode),
    WireColorBtn(usize),
    SimRunToggle,
    SimStep,
    SimReset,
    GridToggle,
    ZoomReset,
    SearchBox,
    SearchClear,
    CategoryHeader(usize),
    CatalogItem(usize),
    InspectorTabBtn(InspectorTab),
    RotateCcw,
    RotateCw,
    DuplicateSelected,
    DeleteSelected,
    ExplainComponentBtn,
    ExplainClose,
    ExplainBackdrop,
    ParamEditBox(usize),
    ParamMinus(usize),
    ParamPlus(usize),
    ParamReset(usize),
    SwitchToggle(usize),
    AmbientTempMinus,
    AmbientTempPlus,
    BottomTabBtn(BottomTab),
    MultimeterModeBtn(MultimeterMode),
    MultimeterDragBar,
    MultimeterClose,
    MultimeterModeWin(MultimeterMode),
    MultimeterPickRed,
    MultimeterPickBlack,
    MultimeterSwap,
    MultimeterClear,
    PsuPowerToggle,
    PsuVoltMinus,
    PsuVoltPlus,
    PsuCurrMinus,
    PsuCurrPlus,
    PsuSelectBtn,
    ScopeTimeMinus,
    ScopeTimePlus,
    ScopeVoltMinus,
    ScopeVoltPlus,
    ConsoleClear,
    UnoExampleBtn(usize),
    UnoRunBtn,
    UnoPauseBtn,
    UnoResetBtn,
    UnoStopBtn,
    UnoCompileBtn,
    UnoLoadFileBtn,
    UnoTextInput(UnoTextField),
    UnoSendSerialBtn,
    UnoClearSerialBtn,
    Splitter(SplitterKind),
}

#[derive(Debug, Clone)]
pub struct ConsoleEntry {
    pub level: LogLevel,
    pub tag: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warn,
}

#[derive(Debug, Clone)]
pub struct WireDraft {
    pub start: Endpoint,
    pub waypoints: Vec<GridPos>,
    pub color: WireColor,
}

#[derive(Debug, Clone)]
pub struct MoveDragState {
    pub start_grid: GridPos,
    pub last_grid: GridPos,
    pub snapshot_before: TopologyStore,
    pub moved: bool,
}

#[derive(Debug, Clone)]
pub struct ParamTextEdit {
    pub component_id: ComponentId,
    pub param_idx: usize,
    pub buffer: String,
}

#[derive(Debug, Clone)]
pub struct SizeSliderDragState {
    pub is_selected: bool,
    pub track_x: i32,
    pub track_w: i32,
    pub snapshot_before: Option<TopologyStore>,
    pub changed: bool,
}

pub struct AppState {
    pub left_width: i32,
    pub right_width: i32,
    pub bottom_height: i32,
    pub drawer_open: bool,
    pub movement_locked: bool,
    pub stress_view: bool,
    pub window_maximized: bool,
    pub dirty_project: bool,
    pub dragging_splitter: Option<SplitterKind>,
    pub dragging_size_slider: Option<SizeSliderDragState>,
    pub window_drag_start: Option<(i32, i32)>,
    pub window_resize_start: Option<(i32, i32, u32, u32)>,

    pub active_menu: Option<TopMenu>,
    pub active_tool: ToolMode,
    pub active_wire_color: WireColor,
    pub sim_status: SimStatus,
    pub show_grid: bool,
    pub snap_to_grid: bool,

    pub search_query: String,
    pub search_focused: bool,
    pub collapsed_categories: HashSet<ComponentCategory>,
    pub selected_catalog_id: &'static str,
    pub placement_def_id: Option<&'static str>,
    pub catalog_drag: Option<&'static str>,
    pub catalog_drag_origin: (i32, i32),
    pub placement_rotation: Rotation,
    pub placement_size_scale: f32,
    pub library_scroll: i32,

    pub topology: TopologyStore,
    pub netlist: CompiledNetlist,
    pub compiled_version: u64,
    pub solver_ws: SolverWorkspace,
    pub transient: TransientEngine,
    pub last_sim_error: Option<String>,
    pub history: CommandHistory,

    pub selection: Vec<Selectable>,
    pub clipboard: Vec<ComponentInstance>,
    pub wire_draft: Option<WireDraft>,
    pub move_drag: Option<MoveDragState>,
    pub marquee_drag: Option<((i32, i32), (i32, i32))>,

    pub floating_dmm: FloatingMultimeterState,

    pub hovered_terminal: Option<TerminalRef>,
    pub hovered_hole: Option<BreadboardHoleRef>,
    pub hovered_wire: Option<WireId>,
    pub inspected_hole: Option<BreadboardHoleRef>,

    pub inspector_tab: InspectorTab,
    pub param_edit: Option<ParamTextEdit>,
    pub explain_def_id: Option<&'static str>,
    pub explain_scroll: i32,

    pub bottom_tab: BottomTab,
    pub multimeter_mode: MultimeterMode,
    pub console_logs: Vec<ConsoleEntry>,
    pub project_path: String,

    pub uno_focused_field: Option<UnoTextField>,
    pub uno_hex_path_buf: String,
    pub uno_serial_rx_buf: String,
    pub uno_compile_status: String,
    pub uno_compile_rx: Option<Receiver<Result<CompileOutcome, String>>>,
    pub uno_compiling_target: Option<ComponentId>,
    pub uno_sketch_scroll: usize,
    pub uno_sketch_cursor: usize,
    pub uno_sketch_sel_anchor: Option<usize>,
    pub uno_sketch_preferred_col: Option<usize>,
    pub uno_source_dirty: bool,
    pub uno_editor_char_w: f32,

    pub hovered_widget: Option<WidgetId>,
    pub active_widget: Option<WidgetId>,

    pub cursor_pos: (i32, i32),
    pub cursor_grid: GridPos,
    pub panning_canvas: bool,
    pub last_pan_cursor: (i32, i32),
    pub should_quit: bool,
}

impl AppState {
    pub fn new(catalog: &ComponentCatalog) -> Self {
        let mut collapsed = HashSet::new();
        collapsed.insert(ComponentCategory::AcTransformers);
        collapsed.insert(ComponentCategory::DigitalLogic);
        collapsed.insert(ComponentCategory::Microcontrollers);

        let mut topology = TopologyStore::new();
        topology.ensure_bench_supply(catalog);
        let netlist = compile_netlist(&topology, catalog);
        let compiled_version = topology.topology_version();

        let logs = vec![
            ConsoleEntry {
                level: LogLevel::Success,
                tag: "BOOT",
                message: "PixelCircuit Electronics Laboratory initialized.".to_string(),
            },
            ConsoleEntry {
                level: LogLevel::Info,
                tag: "CORE",
                message: format!(
                    "Loaded {} library parts + Built-in Bench Power Supply (PSU).",
                    catalog.all().len()
                ),
            },
            ConsoleEntry {
                level: LogLevel::Info,
                tag: "HELP",
                message: "Drag or click parts to place; [W] Wire; [X]/[R] Rotate; [Space] Run.".to_string(),
            },
        ];

        Self {
            left_width: 268,
            right_width: 304,
            bottom_height: 184,
            drawer_open: true,
            movement_locked: false,
            stress_view: false,
            window_maximized: false,
            dirty_project: false,
            dragging_splitter: None,
            dragging_size_slider: None,
            window_drag_start: None,
            window_resize_start: None,

            active_menu: None,
            active_tool: ToolMode::Select,
            active_wire_color: WireColor::Signal,
            sim_status: SimStatus::Ready,
            show_grid: true,
            snap_to_grid: true,

            search_query: String::new(),
            search_focused: false,
            collapsed_categories: collapsed,
            selected_catalog_id: "breadboard_400",
            placement_def_id: None,
            catalog_drag: None,
            catalog_drag_origin: (0, 0),
            placement_rotation: Rotation::Deg0,
            placement_size_scale: 1.0,
            library_scroll: 0,

            topology,
            netlist,
            compiled_version,
            solver_ws: SolverWorkspace::new(),
            transient: TransientEngine::new(),
            last_sim_error: None,
            history: CommandHistory::new(100),

            selection: Vec::new(),
            clipboard: Vec::new(),
            wire_draft: None,
            move_drag: None,
            marquee_drag: None,

            floating_dmm: FloatingMultimeterState::default(),

            hovered_terminal: None,
            hovered_hole: None,
            hovered_wire: None,
            inspected_hole: None,

            inspector_tab: InspectorTab::Parameters,
            param_edit: None,
            explain_def_id: None,
            explain_scroll: 0,

            bottom_tab: BottomTab::Measurements,
            multimeter_mode: MultimeterMode::Voltage,
            console_logs: logs,
            project_path: "circuits/circuit_v1.pxc".to_string(),

            uno_focused_field: None,
            uno_hex_path_buf: String::new(),
            uno_serial_rx_buf: String::new(),
            uno_compile_status: detect_avr_toolchain().summary(),
            uno_compile_rx: None,
            uno_compiling_target: None,
            uno_sketch_scroll: 0,
            uno_sketch_cursor: 0,
            uno_sketch_sel_anchor: None,
            uno_sketch_preferred_col: None,
            uno_source_dirty: false,
            uno_editor_char_w: 6.0,

            hovered_widget: None,
            active_widget: None,

            cursor_pos: (0, 0),
            cursor_grid: GridPos::ZERO,
            panning_canvas: false,
            last_pan_cursor: (0, 0),
            should_quit: false,
        }
    }

    pub fn project_display_name(&self) -> String {
        let name = Path::new(&self.project_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.project_path);
        if self.dirty_project {
            format!("{name} *")
        } else {
            name.to_string()
        }
    }

    pub fn push_log(&mut self, level: LogLevel, tag: &'static str, msg: impl Into<String>) {
        self.console_logs.push(ConsoleEntry {
            level,
            tag,
            message: msg.into(),
        });
        if self.console_logs.len() > 250 {
            self.console_logs.remove(0);
        }
    }

    pub fn sync_netlist(&mut self, catalog: &ComponentCatalog) {
        let v = self.topology.topology_version();
        if v != self.compiled_version {
            self.netlist = compile_netlist(&self.topology, catalog);
            self.compiled_version = v;
            self.dirty_project = true;
            self.floating_dmm.last_ohm_result = None;
        }
    }

    pub fn primary_selected_component(&self) -> Option<ComponentId> {
        self.selection.iter().find_map(|s| match s {
            Selectable::Component(id) => Some(*id),
            _ => None,
        })
    }

    pub fn primary_selected_breadboard(&self) -> Option<BreadboardId> {
        self.selection.iter().find_map(|s| match s {
            Selectable::Breadboard(id) => Some(*id),
            _ => None,
        })
    }

    pub fn is_selected(&self, item: Selectable) -> bool {
        self.selection.contains(&item)
    }

    pub fn prune_stale_selection(&mut self) {
        let topo = &self.topology;
        self.selection.retain(|s| match s {
            Selectable::Component(id) => topo.component(*id).is_some(),
            Selectable::Breadboard(id) => topo.breadboard(*id).is_some(),
            Selectable::Wire(id) => topo.wire(*id).is_some(),
        });
    }

    pub fn target_uno_id(&self) -> Option<ComponentId> {
        if let Some(cid) = self.primary_selected_component() {
            if self
                .topology
                .component(cid)
                .is_some_and(|c| c.def_id == "arduino_uno_r3")
            {
                return Some(cid);
            }
        }
        self.topology
            .components()
            .iter()
            .find(|c| c.def_id == "arduino_uno_r3")
            .map(|c| c.id)
    }
}
