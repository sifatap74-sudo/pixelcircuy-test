import React, { useEffect, useState } from 'react';
import {
  ParamSpec,
  ParamUnit,
  formatEngineering,
  parseEngineering,
  validateParamValue,
} from '../core/electrical';

export interface NumericParamControlProps {
  spec: ParamSpec;
  value: number;
  onChange: (val: number) => void;
  compact?: boolean;
}

const LOG_UNITS = new Set<ParamUnit>([
  ParamUnit.Ohms,
  ParamUnit.Farads,
  ParamUnit.Henries,
  ParamUnit.Hertz,
  ParamUnit.Watts,
]);

export const NumericParamControl: React.FC<NumericParamControlProps> = ({
  spec,
  value,
  onChange,
  compact = false,
}) => {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState('');
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!editing) {
      setDraft(formatEngineering(value, spec.unit));
      setErrorMsg(null);
    }
  }, [editing, spec.unit, value]);

  if (spec.unit === ParamUnit.Boolean) {
    const isOn = value >= 0.5;
    return (
      <div className="flex items-center justify-between gap-2 py-1">
        <span className="text-xs text-[#a5b3c8] truncate">{spec.label}</span>
        <button
          type="button"
          onClick={() => onChange(isOn ? 0 : 1)}
          className={`px-2.5 py-1 text-[11px] font-mono-tech font-semibold rounded border transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
            isOn
              ? 'bg-[#0e4429] border-[#2ea043] text-[#7ee787]'
              : 'bg-[#1b2230] border-[#2e384b] text-[#9aa8bd] hover:text-white'
          }`}
        >
          {isOn ? 'CLOSED / ON' : 'OPEN / OFF'}
        </button>
      </div>
    );
  }

  const useLog =
    LOG_UNITS.has(spec.unit) && spec.minValue > 0 && spec.maxValue / spec.minValue >= 20;

  const toSlider = (v: number): number => {
    const clamped = Math.min(spec.maxValue, Math.max(spec.minValue, v));
    if (useLog) {
      const lMin = Math.log10(spec.minValue);
      const lMax = Math.log10(spec.maxValue);
      return ((Math.log10(clamped) - lMin) / Math.max(1e-9, lMax - lMin)) * 1000;
    }
    return ((clamped - spec.minValue) / Math.max(1e-9, spec.maxValue - spec.minValue)) * 1000;
  };

  const fromSlider = (pos: number): number => {
    const t = Math.min(1, Math.max(0, pos / 1000));
    if (useLog) {
      const lMin = Math.log10(spec.minValue);
      const lMax = Math.log10(spec.maxValue);
      return Math.pow(10, lMin + t * (lMax - lMin));
    }
    return spec.minValue + t * (spec.maxValue - spec.minValue);
  };

  const commitDraft = () => {
    const parsed = parseEngineering(draft, spec.unit);
    if (parsed === null) {
      setErrorMsg('Invalid engineering value');
      setDraft(formatEngineering(value, spec.unit));
      setEditing(false);
      return;
    }
    const err = validateParamValue(spec, parsed);
    if (err) {
      const clamped = Math.min(spec.maxValue, Math.max(spec.minValue, parsed));
      onChange(clamped);
      setErrorMsg(null);
      setEditing(false);
      return;
    }
    onChange(parsed);
    setErrorMsg(null);
    setEditing(false);
  };

  return (
    <div className={compact ? 'space-y-1' : 'space-y-1.5'}>
      <div className="flex items-center justify-between gap-2">
        <label className="text-[11px] text-[#9fb0c7] truncate">{spec.label}</label>
        {editing ? (
          <input
            type="text"
            autoFocus
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={commitDraft}
            onKeyDown={(e) => {
              if (e.key === 'Enter') commitDraft();
              else if (e.key === 'Escape') {
                setEditing(false);
                setDraft(formatEngineering(value, spec.unit));
              }
            }}
            className="w-28 px-1.5 py-0.5 text-right text-[11px] font-mono-tech tabular-nums bg-[#0d1015] border border-[#38bdf8] rounded text-[#f1f5f9] focus:outline-none"
          />
        ) : (
          <button
            type="button"
            onClick={() => {
              setDraft(formatEngineering(value, spec.unit));
              setEditing(true);
            }}
            title="Click to enter exact engineering value (e.g. 4.7k, 100u, 10m)"
            className="px-1.5 py-0.5 text-right text-[11px] font-mono-tech tabular-nums bg-[#10151e] hover:bg-[#192130] border border-[#283244] rounded text-[#e2e8f0] transition-colors whitespace-nowrap shrink-0 cursor-text"
          >
            {formatEngineering(value, spec.unit)}
          </button>
        )}
      </div>

      <input
        type="range"
        min={0}
        max={1000}
        step={1}
        value={Math.round(toSlider(value))}
        onChange={(e) => onChange(fromSlider(Number(e.target.value)))}
        className="w-full h-1.5 accent-[#38bdf8] bg-[#222a38] rounded-lg cursor-pointer"
      />
      {errorMsg && <div className="text-[10px] text-rose-400">{errorMsg}</div>}
    </div>
  );
};
