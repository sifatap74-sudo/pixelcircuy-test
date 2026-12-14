import React from 'react';
import { BENCH_POWER_SUPPLY_DEF } from '../core/catalog';
import { formatEngineering, ParamUnit } from '../core/electrical';
import { ComponentInstance } from '../core/topology';
import { ComponentDcReading } from '../sim/dc';
import { NumericParamControl } from './NumericParamControl';

export interface BenchPsuDockProps {
  psu?: ComponentInstance;
  reading?: ComponentDcReading;
  onUpdateParam: (key: string, val: number) => void;
  onSelectPsu: () => void;
}

export const BenchPsuDock: React.FC<BenchPsuDockProps> = ({
  psu,
  reading,
  onUpdateParam,
  onSelectPsu,
}) => {
  if (!psu) return null;

  const enabled = (psu.params['enabled'] ?? 1) >= 0.5;
  const vSet = psu.params['voltage'] ?? 5.0;
  const iLimit = psu.params['i_limit'] ?? 2.0;

  const vOut = reading ? Math.abs(reading.voltageDrop) : enabled ? vSet : 0;
  const iOut = reading ? Math.abs(reading.currentAmps) : 0;
  const pOut = reading ? Math.abs(reading.powerWatts) : 0;
  const inCc = Boolean(reading?.currentLimited);

  const specV = BENCH_POWER_SUPPLY_DEF.electrical.params.find((p) => p.key === 'voltage')!;
  const specI = BENCH_POWER_SUPPLY_DEF.electrical.params.find((p) => p.key === 'i_limit')!;

  return (
    <section className="border-b border-[#262e3d] bg-[#141820] shrink-0">
      <div className="h-8 px-3 bg-[#191e28] border-b border-[#262e3d] flex items-center justify-between gap-2 select-none">
        <button
          type="button"
          onClick={onSelectPsu}
          className="text-xs font-semibold text-[#e6edf3] hover:text-[#38bdf8] transition-colors cursor-pointer truncate"
        >
          Bench PSU ({psu.designator})
        </button>

        <div className="flex items-center gap-2 shrink-0">
          <span
            className={`text-[10px] font-mono-tech font-semibold ${
              !enabled ? 'text-[#7c8ba1]' : inCc ? 'text-amber-400' : 'text-emerald-400'
            }`}
          >
            {!enabled ? 'STANDBY' : inCc ? 'CC LIMIT' : 'CV READY'}
          </span>
          <button
            type="button"
            onClick={() => onUpdateParam('enabled', enabled ? 0 : 1)}
            className={`px-2 py-0.5 text-[10px] font-mono-tech font-semibold rounded border cursor-pointer ${
              enabled
                ? 'bg-[#0e4429] border-[#2ea043] text-[#7ee787]'
                : 'bg-[#1f2633] border-[#334155] text-[#94a3b8]'
            }`}
          >
            {enabled ? 'ON' : 'OFF'}
          </button>
        </div>
      </div>

      <div className="p-3 space-y-2.5">
        <div className="grid grid-cols-3 gap-2 bg-[#0d1015] border border-[#242c3b] rounded p-2">
          <div>
            <div className="text-[10px] text-[#7c8ba1]">Out V</div>
            <div className="text-xs font-mono-tech font-semibold tabular-nums text-[#38bdf8]">
              {vOut.toFixed(2)} V
            </div>
          </div>
          <div>
            <div className="text-[10px] text-[#7c8ba1]">Current</div>
            <div className="text-xs font-mono-tech font-semibold tabular-nums text-[#f59e0b]">
              {formatEngineering(iOut, ParamUnit.Amps)}
            </div>
          </div>
          <div>
            <div className="text-[10px] text-[#7c8ba1]">Power</div>
            <div className="text-xs font-mono-tech font-semibold tabular-nums text-[#cbd5e1]">
              {formatEngineering(pOut, ParamUnit.Watts)}
            </div>
          </div>
        </div>

        <NumericParamControl
          spec={specV}
          value={vSet}
          onChange={(v) => onUpdateParam('voltage', v)}
          compact
        />
        <NumericParamControl
          spec={specI}
          value={iLimit}
          onChange={(v) => onUpdateParam('i_limit', v)}
          compact
        />
      </div>
    </section>
  );
};
