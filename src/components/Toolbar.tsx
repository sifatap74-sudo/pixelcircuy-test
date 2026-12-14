import React from 'react';
import {
  ALL_WIRE_COLORS,
  WireColor,
  wireColorHex,
  wireColorLabel,
} from '../core/topology';

export type WorkspaceTool = 'select' | 'wire' | 'probe' | 'pan';

export interface ToolbarProps {
  activeTool: WorkspaceTool;
  simRunning: boolean;
  simSpeed: number;
  ambientTempC: number;
  wireColor: WireColor;
  motionTargetActive: boolean;
  damagedCount: number;
  onSelectTool: (t: WorkspaceTool) => void;
  onToggleRun: () => void;
  onStepSim: () => void;
  onResetSim: () => void;
  onChangeSimSpeed: (v: number) => void;
  onChangeAmbientTemp: (t: number) => void;
  onChangeWireColor: (c: WireColor) => void;
  onToggleMotionTarget: () => void;
  onRepairAll: () => void;
  onOpenExplanations: () => void;
  onResetCamera: () => void;
}

const TOOL_ITEMS: Array<{ id: WorkspaceTool; label: string; keyHint: string }> = [
  { id: 'select', label: 'Select', keyHint: '1' },
  { id: 'wire', label: 'Wire', keyHint: '2' },
  { id: 'probe', label: 'Probe', keyHint: '3' },
  { id: 'pan', label: 'Pan', keyHint: '4' },
];

export const Toolbar: React.FC<ToolbarProps> = ({
  activeTool,
  simRunning,
  simSpeed,
  ambientTempC,
  wireColor,
  motionTargetActive,
  damagedCount,
  onSelectTool,
  onToggleRun,
  onStepSim,
  onResetSim,
  onChangeSimSpeed,
  onChangeAmbientTemp,
  onChangeWireColor,
  onToggleMotionTarget,
  onRepairAll,
  onOpenExplanations,
  onResetCamera,
}) => {
  return (
    <div className="h-10 px-3 bg-[#171c26] border-b border-[#262e3d] flex items-center justify-between gap-3 shrink-0 overflow-x-auto select-none">
      {/* Left: Tool Selection + Wire Color Palette */}
      <div className="flex items-center gap-2 shrink-0">
        <div className="flex items-center bg-[#0f131a] p-0.5 rounded border border-[#262e3d]">
          {TOOL_ITEMS.map((item) => {
            const active = activeTool === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onSelectTool(item.id)}
                title={`${item.label} (${item.keyHint})`}
                className={`h-7 px-2.5 text-xs font-medium rounded transition-colors whitespace-nowrap shrink-0 cursor-pointer flex items-center gap-1.5 ${
                  active
                    ? 'bg-[#0284c7] text-white'
                    : 'text-[#9aa8bd] hover:text-white hover:bg-[#1b2230]'
                }`}
              >
                <span>{item.label}</span>
                <span className="text-[10px] opacity-70 font-mono-tech">{item.keyHint}</span>
              </button>
            );
          })}
        </div>

        <div className="h-4 w-px bg-[#262e3d]" />

        <div className="flex items-center gap-1" title="Active wire insulation color">
          {ALL_WIRE_COLORS.map((c) => {
            const selected = wireColor === c;
            return (
              <button
                key={c}
                type="button"
                onClick={() => onChangeWireColor(c)}
                title={`Wire Color: ${wireColorLabel(c)}`}
                aria-label={`Wire Color: ${wireColorLabel(c)}`}
                className={`w-4 h-4 rounded-sm border transition-transform cursor-pointer ${
                  selected ? 'border-white scale-110' : 'border-[#334155] opacity-80 hover:opacity-100'
                }`}
                style={{ backgroundColor: wireColorHex(c) }}
              />
            );
          })}
        </div>
      </div>

      {/* Center: Solver Execution & Thermal Controls */}
      <div className="flex items-center gap-2 shrink-0">
        <button
          type="button"
          onClick={onToggleRun}
          title="Play / Pause Simulation (Space)"
          className={`h-7 px-3 text-xs font-semibold rounded border transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
            simRunning
              ? 'bg-[#b45309]/25 border-[#d97706] text-[#fcd34d] hover:bg-[#b45309]/40'
              : 'bg-[#15803d]/30 border-[#22c55e] text-[#86efac] hover:bg-[#15803d]/45'
          }`}
        >
          {simRunning ? 'Pause' : 'Run'}
        </button>

        <button
          type="button"
          onClick={onStepSim}
          title="Step 10 ms single transient increment"
          className="h-7 px-2.5 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white whitespace-nowrap shrink-0 cursor-pointer"
        >
          Step +10ms
        </button>

        <button
          type="button"
          onClick={onResetSim}
          title="Reset transient state & oscilloscope buffer"
          className="h-7 px-2.5 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white whitespace-nowrap shrink-0 cursor-pointer"
        >
          Reset Time
        </button>

        <div className="flex items-center gap-1.5 ml-1">
          <span className="text-[11px] text-[#8292a8] whitespace-nowrap">Speed</span>
          <select
            value={String(simSpeed)}
            onChange={(e) => onChangeSimSpeed(Number(e.target.value))}
            className="h-7 px-1.5 text-xs font-mono-tech tabular-nums bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0] focus:outline-none"
          >
            <option value="0.1">0.1x</option>
            <option value="0.25">0.25x</option>
            <option value="0.5">0.5x</option>
            <option value="1">1.0x</option>
            <option value="2">2.0x</option>
            <option value="4">4.0x</option>
          </select>
        </div>

        <div className="flex items-center gap-1.5 ml-1">
          <span className="text-[11px] text-[#8292a8] whitespace-nowrap">Ambient</span>
          <input
            type="number"
            min={-40}
            max={125}
            step={5}
            value={Math.round(ambientTempC)}
            onChange={(e) => onChangeAmbientTemp(Number(e.target.value))}
            className="w-14 h-7 px-1.5 text-xs text-right font-mono-tech tabular-nums bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0] focus:outline-none"
          />
          <span className="text-[11px] text-[#8292a8] font-mono-tech">°C</span>
        </div>
      </div>

      {/* Right: Motion Target, Fault Recovery, Docs, Camera */}
      <div className="flex items-center gap-2 shrink-0">
        <button
          type="button"
          onClick={onToggleMotionTarget}
          title="Toggle draggable PIR / optical motion target puck on the canvas"
          className={`h-7 px-2.5 text-xs rounded border transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
            motionTargetActive
              ? 'bg-[#c2410c]/30 border-[#f97316] text-[#fed7aa]'
              : 'bg-[#191f2a] border-[#2a3344] text-[#9aa8bd] hover:text-white'
          }`}
        >
          Motion Target {motionTargetActive ? 'On' : 'Off'}
        </button>

        {damagedCount > 0 && (
          <button
            type="button"
            onClick={onRepairAll}
            className="h-7 px-2.5 text-xs font-semibold rounded border border-rose-500/70 bg-rose-950/50 text-rose-200 hover:bg-rose-900/60 whitespace-nowrap shrink-0 cursor-pointer"
          >
            Repair Damaged ({damagedCount})
          </button>
        )}

        <button
          type="button"
          onClick={onOpenExplanations}
          className="h-7 px-2.5 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white whitespace-nowrap shrink-0 cursor-pointer"
        >
          Datasheets
        </button>

        <button
          type="button"
          onClick={onResetCamera}
          className="h-7 px-2.5 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white whitespace-nowrap shrink-0 cursor-pointer"
        >
          Center View
        </button>
      </div>
    </div>
  );
};
