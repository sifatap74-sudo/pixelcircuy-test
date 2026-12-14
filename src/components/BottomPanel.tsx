import React, { useEffect, useRef, useState } from 'react';
import { ComponentCatalog } from '../core/catalog';
import { ParamUnit, formatEngineering } from '../core/electrical';
import { ComponentId, ComponentInstance } from '../core/topology';
import { ARDUINO_EXAMPLES, UnoR3Runtime, unoPowerSourceLabel } from '../sim/avr';
import { DcSolution } from '../sim/dc';
import { TransientEngine } from '../sim/transient';

export type BottomTab = 'scope' | 'dmm' | 'arduino';

export interface BottomPanelProps {
  collapsed: boolean;
  activeTab: BottomTab;
  transient: TransientEngine;
  solution: DcSolution | null;
  unoComp?: ComponentInstance;
  unoRuntime?: UnoR3Runtime;
  dmmMode: 'vdc' | 'vac' | 'current';
  watchedComp?: ComponentInstance;
  renderTick: number;
  onToggleCollapsed: () => void;
  onChangeTab: (tab: BottomTab) => void;
  onChangeDmmMode: (mode: 'vdc' | 'vac' | 'current') => void;
  onClearScope: () => void;
  onChangeScopeScale: (vPerDiv: number, msPerDiv: number) => void;
  onUploadSketch: (
    cid: ComponentId,
    cppSource: string,
    exId: string | null
  ) => { ok: boolean; msg: string };
  onSendSerial: (cid: ComponentId, txt: string) => void;
}

export const BottomPanel: React.FC<BottomPanelProps> = ({
  collapsed,
  activeTab,
  transient,
  solution,
  unoComp,
  unoRuntime,
  dmmMode,
  watchedComp,
  renderTick,
  onToggleCollapsed,
  onChangeTab,
  onChangeDmmMode,
  onClearScope,
  onChangeScopeScale,
  onUploadSketch,
  onSendSerial,
}) => {
  const scopeCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const firmwareInputRef = useRef<HTMLInputElement | null>(null);

  const [sketchDraft, setSketchDraft] = useState<string>(
    unoRuntime?.sketchSource ?? ARDUINO_EXAMPLES[0].cppSource
  );
  const [selectedExampleId, setSelectedExampleId] = useState<string>(
    unoRuntime?.selectedExampleId ?? ARDUINO_EXAMPLES[0].id
  );
  const [uploadStatus, setUploadStatus] = useState<{ ok: boolean; msg: string } | null>(null);
  const [serialTxDraft, setSerialTxDraft] = useState('');

  useEffect(() => {
    if (unoRuntime) {
      setSketchDraft(unoRuntime.sketchSource);
      setSelectedExampleId(unoRuntime.selectedExampleId);
    }
  }, [unoComp?.id]);

  // Draw live oscilloscope waveform
  useEffect(() => {
    if (collapsed || activeTab !== 'scope') return;
    const canvas = scopeCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(240, Math.round(rect.width));
    const h = Math.max(120, Math.round(rect.height));
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = '#090c11';
    ctx.fillRect(0, 0, w, h);

    // 10x6 division graticule
    const divsX = 10;
    const divsY = 6;
    ctx.strokeStyle = '#18202d';
    ctx.lineWidth = 1;
    for (let i = 1; i < divsX; i++) {
      const x = (i / divsX) * w;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, h);
      ctx.stroke();
    }
    for (let j = 1; j < divsY; j++) {
      const y = (j / divsY) * h;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    }

    // Center zero-volt baseline
    const midY = h * 0.5;
    ctx.strokeStyle = '#2b364a';
    ctx.beginPath();
    ctx.moveTo(0, midY);
    ctx.lineTo(w, midY);
    ctx.stroke();

    const samples = transient.scope.samples;
    if (samples.length < 2) {
      ctx.fillStyle = '#53627a';
      ctx.font = '11px "JetBrains Mono", monospace';
      ctx.textAlign = 'center';
      ctx.fillText(
        'Place an Oscilloscope Probe or select a component to capture transient waveforms',
        w * 0.5,
        midY - 8
      );
      return;
    }

    const totalWindowSec = (transient.scope.timePerDivMs * divsX) / 1000;
    const latestT = samples[samples.length - 1].tSec;
    const tStart = latestT - totalWindowSec;
    const pxPerVolt = h / (transient.scope.voltsPerDiv * divsY);

    ctx.strokeStyle = '#38bdf8';
    ctx.lineWidth = 1.8;
    ctx.lineJoin = 'round';
    ctx.beginPath();
    let started = false;
    for (let i = 0; i < samples.length; i++) {
      const s = samples[i];
      if (s.tSec < tStart) continue;
      const sx = ((s.tSec - tStart) / Math.max(1e-6, totalWindowSec)) * w;
      const sy = midY - s.voltage * pxPerVolt;
      if (!started) {
        ctx.moveTo(sx, sy);
        started = true;
      } else {
        ctx.lineTo(sx, sy);
      }
    }
    ctx.stroke();
  }, [activeTab, collapsed, renderTick, transient.scope]);

  const scopeStats = transient.scope.minMax();
  const scopeRms = transient.scope.rmsVoltage();

  const watchedReading =
    watchedComp && solution ? solution.componentReadings.get(watchedComp.id) : undefined;
  const watchedDef = watchedComp ? ComponentCatalog.byId(watchedComp.defId) : undefined;
  const dmmAcRms = transient.dmmAcRms();

  return (
    <section
      className={`bg-[#141820] border-t border-[#262e3d] flex flex-col shrink-0 select-none ${
        collapsed ? 'h-8' : 'h-[236px]'
      }`}
    >
      {/* Tab Bar */}
      <div className="h-8 px-3 bg-[#191e28] border-b border-[#262e3d] flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-1">
          {(
            [
              { id: 'scope', label: 'Oscilloscope' },
              { id: 'dmm', label: 'Bench DMM' },
              { id: 'arduino', label: unoComp ? `Arduino ${unoComp.designator}` : 'Arduino Uno IDE' },
            ] as Array<{ id: BottomTab; label: string }>
          ).map((tab) => {
            const active = activeTab === tab.id && !collapsed;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => {
                  onChangeTab(tab.id);
                  if (collapsed) onToggleCollapsed();
                }}
                className={`h-6 px-2.5 text-xs font-medium rounded transition-colors cursor-pointer whitespace-nowrap ${
                  active
                    ? 'bg-[#0284c7] text-white'
                    : 'text-[#9aa8bd] hover:text-white hover:bg-[#222938]'
                }`}
              >
                {tab.label}
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={onToggleCollapsed}
          className="h-6 px-2 text-[11px] font-mono-tech text-[#8fa0b8] hover:text-white cursor-pointer"
        >
          {collapsed ? 'Expand ▲' : 'Collapse ▼'}
        </button>
      </div>

      {!collapsed && activeTab === 'scope' && (
        <div className="flex-1 min-h-0 flex flex-col p-2 gap-2">
          <div className="flex items-center justify-between gap-3 text-xs shrink-0">
            <div className="flex items-center gap-3 font-mono-tech tabular-nums text-[11px]">
              <label className="flex items-center gap-1.5 text-[#8a9ab0]">
                <span>V/div</span>
                <select
                  value={String(transient.scope.voltsPerDiv)}
                  onChange={(e) =>
                    onChangeScopeScale(Number(e.target.value), transient.scope.timePerDivMs)
                  }
                  className="h-6 px-1.5 bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0]"
                >
                  {[0.5, 1, 2, 5, 10, 20].map((v) => (
                    <option key={v} value={v}>
                      {v} V
                    </option>
                  ))}
                </select>
              </label>

              <label className="flex items-center gap-1.5 text-[#8a9ab0]">
                <span>ms/div</span>
                <select
                  value={String(transient.scope.timePerDivMs)}
                  onChange={(e) =>
                    onChangeScopeScale(transient.scope.voltsPerDiv, Number(e.target.value))
                  }
                  className="h-6 px-1.5 bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0]"
                >
                  {[1, 2, 5, 10, 20, 50, 100].map((ms) => (
                    <option key={ms} value={ms}>
                      {ms} ms
                    </option>
                  ))}
                </select>
              </label>
            </div>

            <div className="flex items-center gap-4 font-mono-tech tabular-nums text-[11px] text-[#cbd5e1]">
              {scopeStats ? (
                <>
                  <span>
                    Min {scopeStats.min.toFixed(2)} V · Max {scopeStats.max.toFixed(2)} V
                  </span>
                  <span className="text-[#7dd3fc]">Vpp {scopeStats.vpp.toFixed(2)} V</span>
                  {scopeRms !== null && <span>RMS {scopeRms.toFixed(2)} V</span>}
                </>
              ) : (
                <span className="text-[#66748a]">No samples</span>
              )}
              <button
                type="button"
                onClick={onClearScope}
                className="h-6 px-2 text-[11px] rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white cursor-pointer"
              >
                Clear
              </button>
            </div>
          </div>

          <canvas
            ref={scopeCanvasRef}
            className="flex-1 min-h-0 w-full rounded border border-[#222a38]"
          />
        </div>
      )}

      {!collapsed && activeTab === 'dmm' && (
        <div className="flex-1 min-h-0 p-3 flex items-center justify-between gap-6">
          <div className="space-y-2.5">
            <div className="text-xs text-[#9fb0c7]">
              Active Target:{' '}
              <strong className="font-mono-tech text-[#e6edf3]">
                {watchedComp ? `${watchedComp.designator} (${watchedDef?.name ?? watchedComp.defId})` : 'None selected'}
              </strong>
            </div>
            <div className="flex items-center gap-1.5">
              {(
                [
                  { id: 'vdc', label: 'V DC' },
                  { id: 'vac', label: 'V AC RMS' },
                  { id: 'current', label: 'Current (A)' },
                ] as const
              ).map((m) => (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => onChangeDmmMode(m.id)}
                  className={`h-7 px-3 text-xs font-mono-tech rounded border cursor-pointer ${
                    dmmMode === m.id
                      ? 'bg-[#0284c7] border-[#38bdf8] text-white'
                      : 'bg-[#0f131a] border-[#262e3d] text-[#9fb0c7] hover:text-white'
                  }`}
                >
                  {m.label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex-1 max-w-md p-4 rounded bg-[#090c11] border border-[#242c3b] flex items-baseline justify-between font-mono-tech tabular-nums">
            <span className="text-xs uppercase text-[#66748a]">
              {dmmMode === 'vdc' ? 'DC Volts' : dmmMode === 'vac' ? 'AC RMS' : 'Branch Current'}
            </span>
            <span className="text-3xl font-semibold text-[#7dd3fc]">
              {!watchedReading
                ? '---'
                : dmmMode === 'vdc'
                ? formatEngineering(watchedReading.voltageDrop, ParamUnit.Volts)
                : dmmMode === 'vac'
                ? dmmAcRms !== null
                  ? formatEngineering(dmmAcRms, ParamUnit.Volts)
                  : formatEngineering(Math.abs(watchedReading.voltageDrop), ParamUnit.Volts)
                : formatEngineering(watchedReading.currentAmps, ParamUnit.Amps)}
            </span>
          </div>
        </div>
      )}

      {!collapsed && activeTab === 'arduino' && (
        <div className="flex-1 min-h-0 flex overflow-hidden">
          {!unoComp || !unoRuntime ? (
            <div className="flex-1 flex items-center justify-center text-xs text-[#64748b] p-4">
              Place an Arduino Uno R3 from the Parts Library or open an Arduino preset to program firmware and monitor GPIO / Serial I/O.
            </div>
          ) : (
            <>
              {/* Left: Sketch Editor & Upload */}
              <div className="w-[46%] min-w-[300px] h-full flex flex-col border-r border-[#262e3d] p-2 gap-1.5">
                <div className="flex items-center justify-between gap-2 shrink-0">
                  <select
                    value={selectedExampleId}
                    onChange={(e) => {
                      const nextId = e.target.value;
                      setSelectedExampleId(nextId);
                      const ex = ARDUINO_EXAMPLES.find((x) => x.id === nextId);
                      if (ex) setSketchDraft(ex.cppSource);
                    }}
                    className="h-6 px-1.5 text-[11px] bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0] max-w-[170px]"
                  >
                    {ARDUINO_EXAMPLES.map((ex) => (
                      <option key={ex.id} value={ex.id}>
                        {ex.title}
                      </option>
                    ))}
                  </select>

                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => {
                        const res = onUploadSketch(unoComp.id, sketchDraft, selectedExampleId);
                        setUploadStatus(res);
                      }}
                      className="h-6 px-2.5 text-[11px] font-semibold rounded bg-[#0284c7] hover:bg-[#0ea5e9] text-white cursor-pointer"
                    >
                      Upload Sketch
                    </button>

                    <button
                      type="button"
                      onClick={() => firmwareInputRef.current?.click()}
                      className="h-6 px-2 text-[11px] rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white cursor-pointer"
                    >
                      .hex/.elf
                    </button>
                    <input
                      ref={firmwareInputRef}
                      type="file"
                      accept=".hex,.elf"
                      className="hidden"
                      onChange={(e) => {
                        const f = e.target.files?.[0];
                        if (!f) return;
                        f.arrayBuffer().then((buf) => {
                          const res = unoRuntime.loadHexOrElfBytes(new Uint8Array(buf), f.name);
                          setUploadStatus(
                            res.ok
                              ? { ok: true, msg: `Loaded ${f.name} (${res.words} words)` }
                              : { ok: false, msg: res.error }
                          );
                        });
                        e.target.value = '';
                      }}
                    />

                    <button
                      type="button"
                      onClick={() => unoRuntime.resetCpuState()}
                      className="h-6 px-2 text-[11px] rounded border border-[#2a3344] bg-[#191f2a] text-[#cbd5e1] hover:text-white cursor-pointer"
                    >
                      Reset
                    </button>
                  </div>
                </div>

                <textarea
                  value={sketchDraft}
                  onChange={(e) => setSketchDraft(e.target.value)}
                  spellCheck={false}
                  className="flex-1 min-h-0 w-full p-2 text-[11px] leading-snug font-mono-tech bg-[#090c11] border border-[#242c3b] rounded text-[#dce6f2] resize-none focus:outline-none focus:border-[#38bdf8] select-text"
                />

                {uploadStatus && (
                  <div
                    className={`text-[10px] font-mono-tech truncate ${
                      uploadStatus.ok ? 'text-emerald-400' : 'text-rose-400'
                    }`}
                  >
                    {uploadStatus.msg}
                  </div>
                )}
              </div>

              {/* Middle: Power Rail & Pin Matrix */}
              <div className="flex-1 min-w-0 h-full flex flex-col border-r border-[#262e3d] p-2 gap-1.5 overflow-hidden">
                <div className="flex items-center justify-between gap-2 text-[10px] font-mono-tech tabular-nums text-[#9fb0c7] shrink-0">
                  <span>
                    PWR: <strong className="text-[#7dd3fc]">{unoPowerSourceLabel(unoRuntime.powerSource)}</strong>
                    {' · '}VCC {unoRuntime.vccVolts.toFixed(2)}V
                    {' · '}3V3 {unoRuntime.v3v3Volts.toFixed(2)}V
                    {' · '}L-LED {unoRuntime.lLedOn ? 'ON' : 'OFF'}
                  </span>
                  <span>{unoRuntime.boardCurrentMa.toFixed(1)} mA</span>
                </div>

                <div className="flex-1 min-h-0 overflow-y-auto grid grid-cols-2 gap-1 font-mono-tech tabular-nums text-[10px]">
                  {unoRuntime.pinSnapshots.map((snap, idx) => {
                    const stateStr =
                      snap.pwmDuty !== null
                        ? `PWM ${(snap.pwmDuty * 100).toFixed(0)}%`
                        : snap.driver.kind === 'PushPull'
                        ? snap.driver.targetVolts > 0.5
                          ? 'HIGH'
                          : 'LOW'
                        : snap.driver.kind === 'PullUp'
                        ? 'IN_PU'
                        : 'Hi-Z';
                    return (
                      <div
                        key={idx}
                        className={`px-1.5 py-0.5 rounded border flex items-center justify-between ${
                          snap.overcurrent || snap.overvoltage
                            ? 'bg-rose-950/50 border-rose-500/60 text-rose-200'
                            : 'bg-[#0d1015] border-[#212836] text-[#cbd5e1]'
                        }`}
                      >
                        <span className="text-[#7dd3fc]">{UnoR3Runtime.pinLabel(idx)}</span>
                        <span className="text-[#8a9ab0]">{stateStr}</span>
                        <span>{snap.netVolts.toFixed(1)}V</span>
                      </div>
                    );
                  })}
                </div>
              </div>

              {/* Right: Serial Monitor */}
              <div className="w-[260px] h-full flex flex-col p-2 gap-1.5 shrink-0">
                <div className="text-[11px] font-semibold text-[#9fb0c7] shrink-0">
                  USART0 Serial Monitor (9600 baud)
                </div>
                <pre className="flex-1 min-h-0 overflow-y-auto p-2 text-[10px] font-mono-tech bg-[#090c11] border border-[#242c3b] rounded text-[#a7f3d0] whitespace-pre-wrap break-all select-text">
                  {unoRuntime.serialConsole || '(No serial output yet)'}
                </pre>
                <div className="flex items-center gap-1 shrink-0">
                  <input
                    type="text"
                    value={serialTxDraft}
                    onChange={(e) => setSerialTxDraft(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' && serialTxDraft) {
                        onSendSerial(unoComp.id, serialTxDraft);
                        setSerialTxDraft('');
                      }
                    }}
                    placeholder="Send RX..."
                    className="flex-1 h-6 px-2 text-[11px] font-mono-tech bg-[#0d1015] border border-[#2a3344] rounded text-[#e2e8f0] focus:outline-none focus:border-[#38bdf8]"
                  />
                  <button
                    type="button"
                    onClick={() => {
                      if (!serialTxDraft) return;
                      onSendSerial(unoComp.id, serialTxDraft);
                      setSerialTxDraft('');
                    }}
                    className="h-6 px-2 text-[11px] rounded bg-[#191f2a] border border-[#2a3344] text-[#cbd5e1] hover:text-white cursor-pointer"
                  >
                    TX
                  </button>
                </div>
              </div>
            </>
          )}
        </div>
      )}
    </section>
  );
};
