use sdl2::rect::Rect;

use crate::app::state::{
    BottomTab, InspectorTab, MultimeterMode, ProbePolarity, SplitterKind, ToolMode, TopMenu,
    UnoTextField, WidgetId,
};

#[derive(Debug, Clone, Copy)]
pub enum WidgetAction {
    StartWindowDrag,
    WindowMinimize,
    WindowMaximizeRestore,
    WindowClose,
    StartWindowResize,
    ToggleMenu(TopMenu),
    TriggerMenuItem(TopMenu, usize),
    ToggleDrawer,
    ToggleMovementLock,
    ToggleFloatingMultimeter,
    ToggleStressView,
    StartSizeSliderDrag(bool),
    StepPlacementSize(i32),
    ToggleSelectedLock,
    RepairSelectedComponent,
    RepairAllDamaged,
    StepSelectedSize(i32),
    SelectTool(ToolMode),
    SelectWireColor(usize),
    ToggleSimRun,
    StepSim,
    ResetSim,
    ToggleGrid,
    ResetZoom,
    FocusSearch,
    ClearSearch,
    ToggleCategory(usize),
    SelectCatalogItem(usize),
    StartCatalogDrag(usize),
    SelectInspectorTab(InspectorTab),
    RotateCcw,
    RotateCw,
    DuplicateSelected,
    DeleteSelected,
    OpenComponentExplanation,
    CloseComponentExplanation,
    StartParamEdit(usize),
    StepParam(usize, i32),
    ResetParam(usize),
    ToggleSwitchParam(usize),
    SetSelectedWireColor(usize),
    SelectBottomTab(BottomTab),
    SelectMultimeterMode(MultimeterMode),
    StartDmmDrag,
    CloseFloatingMultimeter,
    SetFloatingDmmMode(MultimeterMode),
    PickDmmProbe(ProbePolarity),
    SwapDmmProbes,
    ClearDmmProbes,
    ToggleBenchPsuPower,
    StepBenchPsuVoltage(i32),
    StepBenchPsuCurrent(i32),
    SelectBenchPsu,
    ScopeTimeStep(i32),
    ScopeVoltStep(i32),
    StepAmbientTemp(i32),
    ClearConsole,
    UnoLoadExample(usize),
    UnoRun,
    UnoPause,
    UnoReset,
    UnoStop,
    UnoCompileSketch,
    UnoLoadFirmwareFile,
    UnoFocusField(UnoTextField),
    UnoSendSerial,
    UnoClearSerial,
    StartSplitter(SplitterKind),
}

#[derive(Debug, Clone, Copy)]
pub struct HitTarget {
    pub rect: Rect,
    pub id: WidgetId,
    pub action: WidgetAction,
}

#[derive(Debug, Default)]
pub struct HitMap {
    targets: Vec<HitTarget>,
}

impl HitMap {
    pub fn new() -> Self {
        Self {
            targets: Vec::with_capacity(256),
        }
    }

    pub fn clear(&mut self) {
        self.targets.clear();
    }

    pub fn push(&mut self, rect: Rect, id: WidgetId, action: WidgetAction) {
        self.targets.push(HitTarget { rect, id, action });
    }

    pub fn hit_test(&self, x: i32, y: i32) -> Option<&HitTarget> {
        self.targets
            .iter()
            .rev()
            .find(|t| t.rect.contains_point((x, y)))
    }
}
