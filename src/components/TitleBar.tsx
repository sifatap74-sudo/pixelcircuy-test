import React, { useRef } from 'react';
import { CIRCUIT_PRESETS } from '../sim/presets';

export interface TitleBarProps {
  projectTitle: string;
  dirty: boolean;
  activePresetId: string;
  panelsCollapsed: boolean;
  isFullscreen: boolean;
  canUndo: boolean;
  canRedo: boolean;
  onSelectPreset: (id: string) => void;
  onUndo: () => void;
  onRedo: () => void;
  onSaveProject: () => void;
  onLoadProjectText: (raw: string, filename: string) => void;
  onResetWorkspace: () => void;
  onTogglePanelsCollapsed: () => void;
  onToggleFullscreen: () => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({
  projectTitle,
  dirty,
  activePresetId,
  panelsCollapsed,
  isFullscreen,
  canUndo,
  canRedo,
  onSelectPreset,
  onUndo,
  onRedo,
  onSaveProject,
  onLoadProjectText,
  onResetWorkspace,
  onTogglePanelsCollapsed,
  onToggleFullscreen,
}) => {
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  return (
    <header className="h-10 px-3 bg-[#141820] border-b border-[#262e3d] flex items-center justify-between gap-4 shrink-0 select-none">
      {/* Brand & active project */}
      <div className="flex items-center gap-3 min-w-0">
        <div className="flex items-center gap-2 shrink-0">
          <svg
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            className="text-[#38bdf8] shrink-0"
            aria-hidden="true"
          >
            <rect x="3" y="5" width="18" height="14" rx="2" stroke="currentColor" strokeWidth="1.8" />
            <path d="M7 2v3M12 2v3M17 2v3M7 19v3M12 19v3M17 19v3" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
            <path d="M8 12h2l1.5-3 2 6 1.5-3H16" stroke="#22d3ee" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
          <span className="text-sm font-bold tracking-tight text-[#f1f5f9] whitespace-nowrap">
            PixelCircuit
          </span>
        </div>

        <span className="text-[#3a4559]" aria-hidden="true">/</span>

        <span className="text-xs text-[#cbd5e1] truncate max-w-[220px]" title={projectTitle}>
          {projectTitle}
          {dirty ? ' *' : ''}
        </span>
      </div>

      {/* Preset Loader + File Operations */}
      <div className="flex items-center gap-2 shrink-0">
        <label className="text-[11px] text-[#7c8ba1] whitespace-nowrap hidden md:inline">
          Preset
        </label>
        <select
          value={activePresetId}
          onChange={(e) => onSelectPreset(e.target.value)}
          className="h-7 px-2 text-xs bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0] focus:outline-none focus:border-[#38bdf8] max-w-[240px]"
        >
          {CIRCUIT_PRESETS.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>

        <div className="h-4 w-px bg-[#262e3d] mx-0.5" />

        <button
          type="button"
          onClick={onUndo}
          disabled={!canUndo}
          title="Undo (Ctrl+Z)"
          className="h-7 px-2 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white hover:border-[#3c4a63] disabled:opacity-35 disabled:pointer-events-none whitespace-nowrap shrink-0 cursor-pointer"
        >
          Undo
        </button>
        <button
          type="button"
          onClick={onRedo}
          disabled={!canRedo}
          title="Redo (Ctrl+Y)"
          className="h-7 px-2 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white hover:border-[#3c4a63] disabled:opacity-35 disabled:pointer-events-none whitespace-nowrap shrink-0 cursor-pointer"
        >
          Redo
        </button>

        <div className="h-4 w-px bg-[#262e3d] mx-0.5" />

        <button
          type="button"
          onClick={onResetWorkspace}
          title="New empty workbench"
          className="h-7 px-2.5 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white hover:border-[#3c4a63] whitespace-nowrap shrink-0 cursor-pointer"
        >
          New
        </button>

        <input
          ref={fileInputRef}
          type="file"
          accept=".pxc,.json"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (!f) return;
            f.text().then((raw) => {
              onLoadProjectText(raw, f.name);
            });
            e.target.value = '';
          }}
        />
        <button
          type="button"
          onClick={() => fileInputRef.current?.click()}
          title="Open .pxc circuit file"
          className="h-7 px-2.5 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white hover:border-[#3c4a63] whitespace-nowrap shrink-0 cursor-pointer"
        >
          Open
        </button>
        <button
          type="button"
          onClick={onSaveProject}
          title="Save .pxc project file"
          className="h-7 px-2.5 text-xs font-medium rounded border border-[#2563eb] bg-[#1d4ed8]/25 text-[#93c5fd] hover:bg-[#1d4ed8]/40 hover:text-white whitespace-nowrap shrink-0 cursor-pointer"
        >
          Save .pxc
        </button>

        <div className="h-4 w-px bg-[#262e3d] mx-0.5" />

        <button
          type="button"
          onClick={onTogglePanelsCollapsed}
          title={panelsCollapsed ? 'Show side panels' : 'Focus canvas'}
          className="h-7 px-2 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white hover:border-[#3c4a63] whitespace-nowrap shrink-0 cursor-pointer"
        >
          {panelsCollapsed ? 'Show Panels' : 'Hide Panels'}
        </button>
        <button
          type="button"
          onClick={onToggleFullscreen}
          title="Toggle fullscreen"
          className="h-7 px-2 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white hover:border-[#3c4a63] whitespace-nowrap shrink-0 cursor-pointer"
        >
          {isFullscreen ? 'Exit Fullscreen' : 'Fullscreen'}
        </button>
      </div>
    </header>
  );
};
