import React, { useEffect } from 'react';
import { ComponentCatalog } from '../core/catalog';
import { explainComponent } from '../core/explanations';

export interface ExplanationModalProps {
  defId: string | null;
  onClose: () => void;
}

export const ExplanationModal: React.FC<ExplanationModalProps> = ({ defId, onClose }) => {
  useEffect(() => {
    if (!defId) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [defId, onClose]);

  if (!defId) return null;
  const def = ComponentCatalog.byId(defId);
  if (!def) return null;

  const info = explainComponent(def);

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-2xl max-h-[85vh] flex flex-col bg-[#141820] border border-[#2d3748] rounded-md shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-4 py-3 bg-[#191e28] border-b border-[#262e3d] flex items-start justify-between gap-4 shrink-0">
          <div>
            <div className="flex items-center gap-2">
              <h2 className="text-sm font-semibold text-[#f1f5f9]">{info.title}</h2>
              <span className="text-[11px] font-mono-tech text-[#38bdf8]">{info.category}</span>
            </div>
            <div className="mt-1 text-[11px] font-mono-tech text-[#8a9ab0]">
              {info.partIdentity}
            </div>
            <div className="mt-1 text-[11px] text-[#9fb0c7]">
              {info.supportBadge} · {info.fidelityBadge}
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="h-7 px-2.5 text-xs rounded border border-[#2a3344] bg-[#0f131a] text-[#cbd5e1] hover:text-white cursor-pointer shrink-0"
          >
            Close
          </button>
        </div>

        <div className="flex-1 min-h-0 overflow-y-auto p-4 space-y-4 text-xs leading-relaxed text-[#cbd5e1]">
          <section className="space-y-1">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
              What It Is
            </h3>
            <p>{info.whatItIs}</p>
          </section>

          <section className="space-y-1">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
              What It Does
            </h3>
            <p>{info.whatItDoes}</p>
          </section>

          <section className="space-y-1">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
              Electrical Physics & Behavior
            </h3>
            <p>{info.howItWorks}</p>
          </section>

          <section className="space-y-1">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
              Typical Applications
            </h3>
            <p>{info.applications}</p>
          </section>

          <section className="space-y-1.5">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
              Terminal Pinout
            </h3>
            <ul className="space-y-1 font-mono-tech text-[11px] bg-[#0d1015] border border-[#232b3a] rounded p-2.5">
              {info.terminals.map((t, i) => (
                <li key={i}>{t}</li>
              ))}
            </ul>
          </section>

          <section className="space-y-1.5">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
              Ratings & Thermal Envelope
            </h3>
            <ul className="space-y-1 text-[11px] text-[#9fb0c7] list-disc pl-4">
              {info.characteristics.map((c, i) => (
                <li key={i}>{c}</li>
              ))}
            </ul>
          </section>

          <section className="space-y-1.5">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
              Solver Fidelity & Limitations
            </h3>
            <ul className="space-y-1 text-[11px] text-[#9fb0c7] list-disc pl-4">
              {info.fidelityNotes.map((n, i) => (
                <li key={i}>{n}</li>
              ))}
            </ul>
          </section>
        </div>
      </div>
    </div>
  );
};
