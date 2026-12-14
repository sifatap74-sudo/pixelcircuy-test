import React, { useEffect, useMemo, useRef, useState } from 'react';
import { ComponentCatalog, ComponentDef } from '../core/catalog';
import {
  ALL_CATEGORIES,
  ComponentCategory,
  SimSupportLevel,
  categoryLabel,
  modelSupportLevel,
  simSupportLabel,
} from '../core/electrical';
import { defaultVariantIndex } from '../core/variants';
import { renderComponentPreview } from '../render/sprites';

export interface LibraryPanelProps {
  placingDefId: string | null;
  onStartPlace: (defId: string | null) => void;
  onQuickInspectDocs: (defId: string) => void;
}

const ComponentPreviewCanvas: React.FC<{ defId: string }> = ({ defId }) => {
  const ref = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    renderComponentPreview(canvas, defId, defaultVariantIndex(defId));
  }, [defId]);

  return (
    <canvas
      ref={ref}
      width={68}
      height={44}
      className="w-[68px] h-[44px] rounded bg-[#0c1016] border border-[#232b3a] shrink-0"
    />
  );
};

export const LibraryPanel: React.FC<LibraryPanelProps> = ({
  placingDefId,
  onStartPlace,
  onQuickInspectDocs,
}) => {
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<ComponentCategory | 'ALL'>('ALL');

  const items = useMemo<ComponentDef[]>(() => {
    const cat = category === 'ALL' ? null : category;
    return ComponentCatalog.search(query, cat);
  }, [category, query]);

  return (
    <aside className="w-[264px] h-full min-h-0 flex flex-col bg-[#141820] border-r border-[#262e3d] shrink-0 overflow-hidden select-none">
      {/* Header */}
      <div className="h-8 px-3 bg-[#191e28] border-b border-[#262e3d] flex items-center justify-between shrink-0">
        <span className="text-xs font-semibold text-[#e6edf3]">Parts Library</span>
        <span className="text-[11px] font-mono-tech tabular-nums text-[#66748a]">
          {items.length} parts
        </span>
      </div>

      {/* Filter controls */}
      <div className="p-2.5 space-y-2 border-b border-[#262e3d] bg-[#12161f] shrink-0">
        <div className="relative">
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter parts, IC, value..."
            className="w-full h-7 pl-2.5 pr-7 text-xs bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0] placeholder-[#5a677d] focus:outline-none focus:border-[#38bdf8]"
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery('')}
              aria-label="Clear part search"
              className="absolute right-1.5 top-1 text-[11px] text-[#7c8ba1] hover:text-white px-1 cursor-pointer"
            >
              ×
            </button>
          )}
        </div>

        <select
          value={category}
          onChange={(e) => setCategory(e.target.value as ComponentCategory | 'ALL')}
          className="w-full h-7 px-2 text-xs bg-[#0d1015] border border-[#2a3344] rounded text-[#cbd5e1] focus:outline-none focus:border-[#38bdf8]"
        >
          <option value="ALL">All Categories</option>
          {ALL_CATEGORIES.map((c) => (
            <option key={c} value={c}>
              {categoryLabel(c)}
            </option>
          ))}
        </select>

        {placingDefId && (
          <div className="flex items-center justify-between gap-2 px-2 py-1 rounded bg-[#0c2d48]/70 border border-[#38bdf8]/60 text-[11px] text-[#bae6fd]">
            <span className="truncate">
              Placing <strong className="font-mono-tech">{ComponentCatalog.byId(placingDefId)?.shortCode ?? placingDefId}</strong> (R rotate)
            </span>
            <button
              type="button"
              onClick={() => onStartPlace(null)}
              className="text-[10px] font-mono-tech uppercase px-1.5 py-0.5 rounded bg-[#082032] border border-[#38bdf8]/50 text-white hover:bg-[#0284c7] cursor-pointer shrink-0"
            >
              Esc
            </button>
          </div>
        )}
      </div>

      {/* Scrollable Component Cards */}
      <div className="flex-1 min-h-0 overflow-y-auto p-2 space-y-1.5">
        {items.length === 0 ? (
          <div className="py-10 text-center text-xs text-[#64748b]">
            No matching parts in catalog.
          </div>
        ) : (
          items.map((def) => {
            const active = placingDefId === def.id;
            const support = modelSupportLevel(def.electrical.model);
            const supportText =
              support === SimSupportLevel.Full
                ? null
                : support === SimSupportLevel.Simplified
                ? 'Simplified'
                : 'Preview Only';

            return (
              <div
                key={def.id}
                className={`group rounded border transition-colors p-2 flex items-center gap-2.5 ${
                  active
                    ? 'bg-[#0c2d48]/60 border-[#38bdf8]'
                    : 'bg-[#171c26]/80 border-[#242c3b] hover:border-[#3b4963] hover:bg-[#1a202c]'
                }`}
              >
                <button
                  type="button"
                  onClick={() => onStartPlace(active ? null : def.id)}
                  className="flex-1 min-w-0 flex items-center gap-2.5 text-left cursor-pointer"
                >
                  <ComponentPreviewCanvas defId={def.id} />
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[10px] font-mono-tech font-semibold text-[#38bdf8] shrink-0">
                        {def.shortCode}
                      </span>
                      <span className="text-xs font-medium text-[#e6edf3] truncate">
                        {def.name}
                      </span>
                    </div>
                    <div className="mt-0.5 flex items-center justify-between gap-1 text-[10px] text-[#7c8ba1]">
                      <span className="truncate">{categoryLabel(def.category)}</span>
                      {supportText && (
                        <span
                          title={simSupportLabel(support)}
                          className={`font-mono-tech shrink-0 ${
                            support === SimSupportLevel.Unsupported
                              ? 'text-amber-400'
                              : 'text-[#8ba0be]'
                          }`}
                        >
                          {supportText}
                        </span>
                      )}
                    </div>
                  </div>
                </button>

                <button
                  type="button"
                  onClick={() => onQuickInspectDocs(def.id)}
                  title={`Open datasheet & engineering guide for ${def.name}`}
                  aria-label={`Datasheet for ${def.name}`}
                  className="w-6 h-6 rounded border border-[#2a3344] bg-[#10151e] text-[#8fa0b8] hover:text-white hover:border-[#38bdf8] text-[11px] font-mono-tech flex items-center justify-center shrink-0 cursor-pointer"
                >
                  ?
                </button>
              </div>
            );
          })
        )}
      </div>
    </aside>
  );
};
