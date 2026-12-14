import React from 'react';
import { ComponentCatalog } from '../core/catalog';
import { regulatorModeLabel } from '../core/datasheet';
import {
  ParamUnit,
  StressLevel,
  computeComponentStressThermal,
  formatEngineering,
} from '../core/electrical';
import {
  ALL_WIRE_COLORS,
  ComponentId,
  ComponentInstance,
  WireColor,
  WireSegment,
  wireColorHex,
  wireColorLabel,
} from '../core/topology';
import { applyVariantThermal, getComponentVariant, variantsForDef } from '../core/variants';
import { ComponentDcReading, TransformerSolveInfo } from '../sim/dc';
import { OpticalEnvironmentSnapshot } from '../sim/optics';
import { NumericParamControl } from './NumericParamControl';

export interface InspectorPanelProps {
  component?: ComponentInstance;
  selectedWire?: WireSegment;
  wireEndpointLabels: [string, string] | null;
  wireNetVoltage?: number;
  ambientTempC: number;
  reading?: ComponentDcReading;
  xfmrInfo?: TransformerSolveInfo;
  optical: OpticalEnvironmentSnapshot;
  onUpdateParam: (cid: ComponentId, key: string, val: number) => void;
  onSelectVariant: (cid: ComponentId, idx: number) => void;
  onRotate: (cid: ComponentId) => void;
  onDelete: (cid: ComponentId) => void;
  onRepair: (cid: ComponentId) => void;
  onOpenDocs: (defId: string) => void;
  onChangeWireColor: (wid: number, color: WireColor) => void;
  onDeleteWire: (wid: number) => void;
}

function stressBarColor(level: StressLevel): string {
  switch (level) {
    case StressLevel.Safe:
      return 'bg-emerald-500';
    case StressLevel.HighStress:
      return 'bg-amber-400';
    case StressLevel.Overloaded:
      return 'bg-orange-500';
    case StressLevel.Damaged:
      return 'bg-rose-500';
  }
}

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  component,
  selectedWire,
  wireEndpointLabels,
  wireNetVoltage,
  ambientTempC,
  reading,
  xfmrInfo,
  optical,
  onUpdateParam,
  onSelectVariant,
  onRotate,
  onDelete,
  onRepair,
  onOpenDocs,
  onChangeWireColor,
  onDeleteWire,
}) => {
  if (selectedWire && !component) {
    return (
      <div className="flex-1 min-h-0 overflow-y-auto p-3 space-y-4">
        <div className="space-y-1">
          <div className="text-xs font-semibold text-[#e6edf3]">
            Jumper Wire #{selectedWire.id}
          </div>
          <div className="text-[11px] font-mono-tech text-[#8a9ab0]">
            {wireEndpointLabels
              ? `${wireEndpointLabels[0]} ↔ ${wireEndpointLabels[1]}`
              : 'Connected Segment'}
          </div>
        </div>

        <div className="p-2.5 rounded bg-[#0d1015] border border-[#242c3b] flex items-center justify-between">
          <span className="text-[11px] text-[#8a9ab0]">Net Potential</span>
          <span className="text-xs font-mono-tech tabular-nums text-[#7dd3fc]">
            {wireNetVoltage !== undefined && Number.isFinite(wireNetVoltage)
              ? formatEngineering(wireNetVoltage, ParamUnit.Volts)
              : 'Floating'}
          </span>
        </div>

        <div className="space-y-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
            Insulation Color
          </div>
          <div className="flex flex-wrap gap-1.5">
            {ALL_WIRE_COLORS.map((c) => {
              const active = selectedWire.color === c;
              return (
                <button
                  key={c}
                  type="button"
                  onClick={() => onChangeWireColor(selectedWire.id, c)}
                  title={wireColorLabel(c)}
                  className={`h-7 px-2 rounded border text-[11px] flex items-center gap-1.5 transition-colors cursor-pointer ${
                    active
                      ? 'bg-[#1b2434] border-[#38bdf8] text-white'
                      : 'bg-[#0f131a] border-[#262e3d] text-[#9fb0c7] hover:text-white'
                  }`}
                >
                  <span
                    className="w-2.5 h-2.5 rounded-sm border border-black/40 shrink-0"
                    style={{ backgroundColor: wireColorHex(c) }}
                  />
                  <span>{wireColorLabel(c)}</span>
                </button>
              );
            })}
          </div>
        </div>

        <div className="pt-2 border-t border-[#232b3a] flex items-center justify-between gap-2">
          <span className="text-[11px] text-[#66748a] font-mono-tech">
            Waypoints: {selectedWire.waypoints.length}
          </span>
          <button
            type="button"
            onClick={() => onDeleteWire(selectedWire.id)}
            className="h-7 px-3 text-xs font-medium rounded border border-rose-500/50 bg-rose-950/40 text-rose-200 hover:bg-rose-900/60 cursor-pointer"
          >
            Delete Wire
          </button>
        </div>
      </div>
    );
  }

  if (!component) {
    return (
      <div className="flex-1 min-h-0 flex flex-col items-center justify-center p-5 text-center space-y-2 text-[#64748b]">
        <div className="text-xs font-medium text-[#94a3b8]">No Selection</div>
        <p className="text-[11px] leading-relaxed">
          Click a component or wire to inspect electrical telemetry, adjust parameters, or rotate/remove parts.
        </p>
      </div>
    );
  }

  const def = ComponentCatalog.byId(component.defId);
  if (!def) {
    return (
      <div className="p-4 text-xs text-rose-400">
        Unknown catalog definition: {component.defId}
      </div>
    );
  }

  const variants = variantsForDef(component.defId);
  const activeVariant = getComponentVariant(component.defId, component.variantIndex);
  const effThermal = applyVariantThermal(def.datasheet.thermal, activeVariant);
  const vgsVolts =
    def.electrical.model.kind === 'Mosfet' ? (reading?.transistorState?.vbeOrVgs ?? null) : null;
  const stress =
    reading !== undefined
      ? computeComponentStressThermal(
          def.electrical.model,
          component.params,
          def.electrical.maxPowerWatts,
          reading.voltageDrop,
          reading.currentAmps,
          reading.powerWatts,
          component.damage,
          component.damaged,
          component.tempC,
          ambientTempC,
          effThermal,
          activeVariant?.ratingOverrides ?? null,
          vgsVolts
        )
      : null;

  const isBenchPsu = component.defId === 'bench_power_supply';
  const ldrOpt = optical.ldrEffectivePct.get(component.id);
  const pirState = optical.pirStates.get(component.id);
  const optMotion = optical.opticalMotionStates.get(component.id);

  return (
    <div className="flex-1 min-h-0 overflow-y-auto p-3 space-y-3.5">
      {/* Component Title & Actions */}
      <div className="space-y-2">
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              <span className="text-xs font-mono-tech font-bold text-[#38bdf8]">
                {component.designator}
              </span>
              <span className="text-xs font-semibold text-[#e6edf3] truncate">
                {def.name}
              </span>
            </div>
            <div className="text-[10px] font-mono-tech text-[#7c8ba1] truncate">
              {activeVariant ? activeVariant.partNumber : def.datasheet.identity.partNumber}
              {' · '}
              {component.rotation}°
              {component.lockedBoard !== null ? ` · BB#${component.lockedBoard}` : ''}
            </div>
          </div>

          <button
            type="button"
            onClick={() => onOpenDocs(component.defId)}
            className="h-6 px-2 text-[11px] rounded border border-[#2a3344] bg-[#10151e] text-[#9fb0c7] hover:text-white hover:border-[#38bdf8] shrink-0 cursor-pointer"
          >
            Docs
          </button>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => onRotate(component.id)}
            className="flex-1 h-7 text-xs rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white cursor-pointer"
          >
            Rotate 90° (R)
          </button>
          {!isBenchPsu && (
            <button
              type="button"
              onClick={() => onDelete(component.id)}
              className="h-7 px-3 text-xs rounded border border-rose-500/45 bg-rose-950/35 text-rose-200 hover:bg-rose-900/60 cursor-pointer"
            >
              Delete
            </button>
          )}
        </div>
      </div>

      {/* Fault / Thermal Recovery */}
      {(component.damaged || component.damage > 0.05) && (
        <div className="p-2.5 rounded border border-rose-500/60 bg-rose-950/40 space-y-2">
          <div className="flex items-center justify-between text-xs">
            <span className="font-semibold text-rose-200">
              {component.damaged ? 'COMPONENT FAILED (OPEN)' : 'Thermal Damage'}
            </span>
            <span className="font-mono-tech tabular-nums text-rose-300">
              {(component.damage * 100).toFixed(0)}%
            </span>
          </div>
          <button
            type="button"
            onClick={() => onRepair(component.id)}
            className="w-full h-7 text-xs font-semibold rounded bg-rose-600/80 hover:bg-rose-600 text-white cursor-pointer"
          >
            Replace / Repair Component
          </button>
        </div>
      )}

      {/* Package / Rating Variant */}
      {variants.length > 1 && (
        <div className="space-y-1.5 pt-2 border-t border-[#232b3a]">
          <label className="block text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
            Package / Rating Variant
          </label>
          <select
            value={component.variantIndex}
            onChange={(e) => onSelectVariant(component.id, Number(e.target.value))}
            className="w-full h-7 px-2 text-xs bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0] focus:outline-none focus:border-[#38bdf8]"
          >
            {variants.map((v, idx) => (
              <option key={v.id} value={idx}>
                {v.name}
              </option>
            ))}
          </select>
          {activeVariant && (
            <div className="text-[10px] text-[#7c8ba1] leading-snug">
              {activeVariant.packageCode} — {activeVariant.summary}
            </div>
          )}
        </div>
      )}

      {/* Semiconductor Identity, Pinout & Ratings (BJT / MOSFET) */}
      {(activeVariant?.transistorSpec || activeVariant?.mosfetSpec) && (
        <div className="space-y-2 pt-2 border-t border-[#232b3a]">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
            Device Identity &amp; Pinout
          </div>
          <div className="p-2 rounded bg-[#0d1015] border border-[#222938] text-[10px] font-mono-tech space-y-1">
            <div className="flex justify-between gap-2">
              <span className="text-[#7c8ba1]">Mfr / Part</span>
              <span className="text-[#e2e8f0] text-right truncate">
                {activeVariant.manufacturer} · {activeVariant.partNumber}
              </span>
            </div>
            <div className="flex justify-between gap-2">
              <span className="text-[#7c8ba1]">Family</span>
              <span className="text-[#7dd3fc] text-right">
                {activeVariant.transistorSpec
                  ? `${activeVariant.transistorSpec.polarity}${activeVariant.transistorSpec.isDarlington ? ' Darlington BJT' : ' BJT'}`
                  : `${activeVariant.mosfetSpec!.polarity} ${activeVariant.mosfetSpec!.mode} MOSFET${activeVariant.mosfetSpec!.logicLevel ? ' (Logic-Level)' : ''}`}
              </span>
            </div>
            <div className="flex justify-between gap-2">
              <span className="text-[#7c8ba1]">Package</span>
              <span className="text-[#cbd5e1] text-right">{activeVariant.packageCode}</span>
            </div>
            <div className="flex justify-between gap-2">
              <span className="text-[#7c8ba1]">Pinout</span>
              <span className="text-[#fcd34d] text-right">
                {activeVariant.transistorSpec?.pinOrderLabel ?? activeVariant.mosfetSpec!.pinOrderLabel}
              </span>
            </div>
          </div>

          {activeVariant.transistorSpec && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] text-[10px] font-mono-tech space-y-1">
              <div className="text-[#94a3b8] uppercase tracking-wider text-[9px]">
                Absolute Maximum Ratings
              </div>
              <div className="text-[#cbd5e1] leading-relaxed">
                {activeVariant.transistorSpec.absMaxNotes.join(' · ')}
              </div>
              <div className="text-[#94a3b8] uppercase tracking-wider text-[9px] pt-1">
                Typical / Test Conditions
              </div>
              <div className="text-[#8a9ab0] leading-relaxed">
                {activeVariant.transistorSpec.typNotes.join(' · ')}
              </div>
              <div className="text-[#94a3b8] uppercase tracking-wider text-[9px] pt-1">
                Model Scope &amp; Limitations
              </div>
              <div className="text-[#7c8ba1] leading-relaxed">
                {activeVariant.transistorSpec.limitations.join(' ')}
              </div>
            </div>
          )}

          {activeVariant.mosfetSpec && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] text-[10px] font-mono-tech space-y-1">
              <div className="text-[#94a3b8] uppercase tracking-wider text-[9px]">
                Absolute Maximum Ratings
              </div>
              <div className="text-[#cbd5e1] leading-relaxed">
                {activeVariant.mosfetSpec.absMaxNotes.join(' · ')}
              </div>
              <div className="text-[#94a3b8] uppercase tracking-wider text-[9px] pt-1">
                Typical / Gate-Drive Specs
              </div>
              <div className="text-[#8a9ab0] leading-relaxed">
                {activeVariant.mosfetSpec.typNotes.join(' · ')}
              </div>
              <div className="text-[#94a3b8] uppercase tracking-wider text-[9px] pt-1">
                Model Scope &amp; Limitations
              </div>
              <div className="text-[#7c8ba1] leading-relaxed">
                {activeVariant.mosfetSpec.limitations.join(' ')}
              </div>
            </div>
          )}
        </div>
      )}

      {/* Live Electrical & Thermal Telemetry */}
      {reading && (
        <div className="space-y-2 pt-2 border-t border-[#232b3a]">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
            Live Telemetry
          </div>
          <div className="grid grid-cols-2 gap-1.5 font-mono-tech tabular-nums">
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938]">
              <div className="text-[10px] text-[#66748a]">Voltage Drop</div>
              <div className="text-xs text-[#e2e8f0] mt-0.5">
                {formatEngineering(reading.voltageDrop, ParamUnit.Volts)}
              </div>
            </div>
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938]">
              <div className="text-[10px] text-[#66748a]">Current</div>
              <div className="text-xs text-[#7dd3fc] mt-0.5">
                {formatEngineering(reading.currentAmps, ParamUnit.Amps)}
              </div>
            </div>
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938]">
              <div className="text-[10px] text-[#66748a]">Dissipation</div>
              <div className="text-xs text-[#fcd34d] mt-0.5">
                {formatEngineering(reading.powerWatts, ParamUnit.Watts)}
              </div>
            </div>
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938]">
              <div className="text-[10px] text-[#66748a]">Junction Temp</div>
              <div className="text-xs text-[#e2e8f0] mt-0.5">
                {component.tempC.toFixed(1)} °C
              </div>
            </div>
          </div>

          {stress && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] space-y-1.5">
              <div className="flex items-center justify-between text-[11px] font-mono-tech tabular-nums">
                <span className="text-[#8a9ab0] truncate">{stress.summaryLabel}</span>
                <span
                  className={
                    stress.level === StressLevel.Damaged || stress.level === StressLevel.Overloaded
                      ? 'text-rose-400 font-semibold'
                      : stress.level === StressLevel.HighStress
                      ? 'text-amber-300'
                      : 'text-emerald-400'
                  }
                >
                  {stress.percentLabel}
                </span>
              </div>
              <div className="h-1.5 w-full rounded bg-[#1b2230] overflow-hidden">
                <div
                  className={`h-full transition-all ${stressBarColor(stress.level)}`}
                  style={{ width: `${Math.min(100, Math.max(2, stress.utilization * 100))}%` }}
                />
              </div>
            </div>
          )}

          {reading.regStatus && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] text-[11px] font-mono-tech space-y-1">
              <div className="flex justify-between">
                <span className="text-[#7c8ba1]">Regulator Mode</span>
                <span className="text-[#7dd3fc]">{regulatorModeLabel(reading.regStatus.mode)}</span>
              </div>
              <div className="flex justify-between tabular-nums">
                <span className="text-[#7c8ba1]">Vout / Vin</span>
                <span className="text-[#e2e8f0]">
                  {reading.regStatus.vOut.toFixed(2)} V / {reading.regStatus.vIn.toFixed(2)} V
                </span>
              </div>
              {reading.regStatus.rippleVPpV !== null && (
                <div className="flex justify-between tabular-nums">
                  <span className="text-[#7c8ba1]">Ripple / Eff</span>
                  <span className="text-[#cbd5e1]">
                    {(reading.regStatus.rippleVPpV * 1000).toFixed(1)} mVpp
                    {reading.regStatus.efficiency !== null
                      ? ` · ${(reading.regStatus.efficiency * 100).toFixed(0)}%`
                      : ''}
                  </span>
                </div>
              )}
            </div>
          )}

          {xfmrInfo && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] text-[11px] font-mono-tech tabular-nums space-y-1">
              <div className="flex justify-between">
                <span className="text-[#7c8ba1]">Primary / Sec</span>
                <span className="text-[#e2e8f0]">
                  {xfmrInfo.vPriCoil.toFixed(2)} V → {xfmrInfo.vSec.toFixed(2)} V
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#7c8ba1]">Apparent Load</span>
                <span className={xfmrInfo.coreSaturated ? 'text-amber-400' : 'text-[#cbd5e1]'}>
                  {xfmrInfo.apparentVa.toFixed(2)} VA
                  {xfmrInfo.coreSaturated ? ' (SAT)' : ''}
                </span>
              </div>
            </div>
          )}

          {reading.motorRpm !== 0 && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] flex justify-between text-[11px] font-mono-tech tabular-nums">
              <span className="text-[#7c8ba1]">Shaft Speed</span>
              <span className="text-[#7dd3fc]">{reading.motorRpm.toFixed(0)} RPM</span>
            </div>
          )}

          {ldrOpt !== undefined && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] flex justify-between text-[11px] font-mono-tech tabular-nums">
              <span className="text-[#7c8ba1]">Effective Light</span>
              <span className="text-amber-300">{ldrOpt.toFixed(0)}%</span>
            </div>
          )}

          {pirState && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] flex justify-between text-[11px] font-mono-tech">
              <span className="text-[#7c8ba1]">PIR State</span>
              <span className={pirState.triggered ? 'text-amber-300' : 'text-[#94a3b8]'}>
                {pirState.triggered
                  ? `TRIGGERED (${pirState.holdTimerSec.toFixed(1)}s)`
                  : 'Idle'}
              </span>
            </div>
          )}

          {optMotion && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] flex justify-between text-[11px] font-mono-tech tabular-nums">
              <span className="text-[#7c8ba1]">IR Reflectance</span>
              <span className={optMotion.doHigh ? 'text-[#22d3ee]' : 'text-[#94a3b8]'}>
                {optMotion.reflectancePct.toFixed(0)}% {optMotion.doHigh ? 'DETECTED' : ''}
              </span>
            </div>
          )}

          {reading.transistorState && (
            <div className="p-2 rounded bg-[#0d1015] border border-[#222938] text-[10px] font-mono-tech tabular-nums space-y-1">
              <div className="flex justify-between">
                <span className="text-[#7c8ba1]">Operating Region</span>
                <span
                  className={
                    reading.transistorState.vgsFault
                      ? 'text-rose-400 font-semibold'
                      : reading.transistorState.region === 'Cutoff'
                      ? 'text-[#94a3b8]'
                      : 'text-[#7dd3fc]'
                  }
                >
                  {reading.transistorState.region}
                  {reading.transistorState.vgsFault ? ' (VGS LIMIT!)' : ''}
                </span>
              </div>
              {def.electrical.model.kind === 'Bjt' ? (
                <>
                  <div className="flex justify-between">
                    <span className="text-[#7c8ba1]">VBE / VCE</span>
                    <span className="text-[#e2e8f0]">
                      {reading.transistorState.vbeOrVgs.toFixed(3)} V · {reading.transistorState.vceOrVds.toFixed(3)} V
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[#7c8ba1]">IB / IC</span>
                    <span className="text-[#cbd5e1]">
                      {formatEngineering(reading.transistorState.ibOrIg, ParamUnit.Amps)} ·{' '}
                      {formatEngineering(reading.transistorState.icOrId, ParamUnit.Amps)}
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[#7c8ba1]">Effective hFE</span>
                    <span className="text-[#fcd34d]">
                      {reading.transistorState.effectiveBetaOrRds.toFixed(1)}
                    </span>
                  </div>
                </>
              ) : (
                <>
                  <div className="flex justify-between">
                    <span className="text-[#7c8ba1]">VGS / VDS</span>
                    <span className={reading.transistorState.vgsFault ? 'text-rose-400 font-semibold' : 'text-[#e2e8f0]'}>
                      {reading.transistorState.vbeOrVgs.toFixed(2)} V · {reading.transistorState.vceOrVds.toFixed(3)} V
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[#7c8ba1]">ID / Eff. Rds</span>
                    <span className="text-[#cbd5e1]">
                      {formatEngineering(reading.transistorState.icOrId, ParamUnit.Amps)} ·{' '}
                      {reading.transistorState.effectiveBetaOrRds < 1e5
                        ? formatEngineering(reading.transistorState.effectiveBetaOrRds, ParamUnit.Ohms)
                        : 'OFF'}
                    </span>
                  </div>
                </>
              )}
            </div>
          )}

          {reading.extraMeta && (
            <div className="text-[11px] font-mono-tech text-[#8fa0b8]">{reading.extraMeta}</div>
          )}
        </div>
      )}

      {/* Editable Parameters */}
      {def.electrical.params.length > 0 && (
        <div className="space-y-2.5 pt-2 border-t border-[#232b3a]">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[#66748a]">
            Parameters
          </div>
          {def.electrical.params.map((spec) => {
            const val = component.params[spec.key] ?? spec.defaultValue;
            return (
              <NumericParamControl
                key={spec.key}
                spec={spec}
                value={val}
                onChange={(nextVal) => onUpdateParam(component.id, spec.key, nextVal)}
              />
            );
          })}
        </div>
      )}
    </div>
  );
};
