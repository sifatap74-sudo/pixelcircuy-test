import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { BreadboardKind, breadboardFromDefId } from './core/breadboard';
import { GridPos, Rotation, rotateCW } from './core/coord';
import { CompiledNetlist, compileNetlist } from './core/netlist';
import { deserializeTopology, serializeTopology } from './core/persistence';
import { ComponentId, TopologyStore, WireColor } from './core/topology';
import { IsoCamera } from './render/iso';
import { SolverWorkspace } from './sim/linear';
import { DcSolution } from './sim/dc';
import { WorkspaceMotionTarget, createDefaultMotionTarget } from './sim/optics';
import { CIRCUIT_PRESETS } from './sim/presets';
import { TransientEngine } from './sim/transient';
import { BenchPsuDock } from './components/BenchPsuDock';
import { BottomPanel, BottomTab } from './components/BottomPanel';
import { ExplanationModal } from './components/ExplanationModal';
import { InspectorPanel } from './components/InspectorPanel';
import { LibraryPanel } from './components/LibraryPanel';
import { StatusBar } from './components/StatusBar';
import { TitleBar } from './components/TitleBar';
import { Toolbar, WorkspaceTool } from './components/Toolbar';
import { WorkspaceCanvas } from './components/WorkspaceCanvas';

function buildEmptyWorkspace(): TopologyStore {
  const t = new TopologyStore();
  t.ensureBenchPsu();
  t.addBreadboard(BreadboardKind.Board400, { x: -4, y: -6 });
  return t;
}

export const App: React.FC = () => {
  const initialPreset = CIRCUIT_PRESETS[0];
  const topoRef = useRef<TopologyStore>(initialPreset.build());
  const transientRef = useRef<TransientEngine>(new TransientEngine());
  const solverWsRef = useRef<SolverWorkspace>(new SolverWorkspace());
  const netlistRef = useRef<CompiledNetlist>(compileNetlist(topoRef.current));
  const netlistVerRef = useRef<number>(-1);
  const cameraRef = useRef<IsoCamera>(new IsoCamera());
  const motionTargetRef = useRef<WorkspaceMotionTarget>(createDefaultMotionTarget());

  const undoStackRef = useRef<TopologyStore[]>([]);
  const redoStackRef = useRef<TopologyStore[]>([]);

  const [renderTick, setRenderTick] = useState(0);
  const [activePresetId, setActivePresetId] = useState(initialPreset.id);
  const [projectTitle, setProjectTitle] = useState(initialPreset.name);
  const [dirty, setDirty] = useState(false);

  const [activeTool, setActiveTool] = useState<WorkspaceTool>('select');
  const [wireColor, setWireColor] = useState<WireColor>(WireColor.Red);
  const [placingDefId, setPlacingDefId] = useState<string | null>(null);
  const [placingRotation, setPlacingRotation] = useState<Rotation>(Rotation.Deg0);

  const [selectedCompId, setSelectedCompId] = useState<ComponentId | null>(null);
  const [selectedBreadboardId, setSelectedBreadboardId] = useState<number | null>(null);
  const [selectedWireId, setSelectedWireId] = useState<number | null>(null);

  const [simRunning, setSimRunning] = useState(true);
  const [simSpeed, setSimSpeed] = useState(1.0);
  const [solverError, setSolverError] = useState<string | null>(null);

  const [panelsCollapsed, setPanelsCollapsed] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [bottomCollapsed, setBottomCollapsed] = useState(false);
  const [bottomTab, setBottomTab] = useState<BottomTab>('scope');
  const [dmmMode, setDmmMode] = useState<'vdc' | 'vac' | 'current'>('vdc');
  const [docsDefId, setDocsDefId] = useState<string | null>(null);

  const [cursorGrid, setCursorGrid] = useState<GridPos | null>(null);
  const [zoomPct, setZoomPct] = useState(cameraRef.current.zoomPercent());
  const [motionActive, setMotionActive] = useState(false);

  const bump = useCallback(() => setRenderTick((t) => (t + 1) % 1_000_000), []);

  const ensureNetlistFresh = useCallback((): CompiledNetlist => {
    if (netlistVerRef.current !== topoRef.current.version) {
      netlistRef.current = compileNetlist(topoRef.current);
      netlistVerRef.current = topoRef.current.version;
    }
    return netlistRef.current;
  }, []);

  const findWatchedId = useCallback((): ComponentId | null => {
    const scopeProbe = topoRef.current.components.find((c) => c.defId === 'oscilloscope_probe');
    if (scopeProbe) return scopeProbe.id;
    return selectedCompId;
  }, [selectedCompId]);

  const stepSimulationOnce = useCallback(
    (dtSec: number) => {
      try {
        const nl = ensureNetlistFresh();
        transientRef.current.step(
          dtSec,
          topoRef.current,
          nl,
          solverWsRef.current,
          findWatchedId(),
          null,
          motionTargetRef.current
        );
        setSolverError(null);
      } catch (e) {
        setSolverError((e as Error).message);
      }
    },
    [ensureNetlistFresh, findWatchedId]
  );

  // Initial solve on mount
  useEffect(() => {
    stepSimulationOnce(0.002);
    bump();
  }, [bump, stepSimulationOnce]);

  // Real-time simulation animation loop
  useEffect(() => {
    if (!simRunning) return;
    let raf = 0;
    let lastTs = performance.now();
    const tick = (now: number) => {
      const rawDt = Math.min(0.033, Math.max(0.002, (now - lastTs) / 1000));
      lastTs = now;
      // Decay motion puck speed smoothly when stationary
      if (motionTargetRef.current.active) {
        motionTargetRef.current.speedGridPerSec *= 0.85;
      }
      stepSimulationOnce(rawDt * simSpeed);
      setRenderTick((n) => (n + 1) % 1_000_000);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [simRunning, simSpeed, stepSimulationOnce]);

  const pushUndoSnapshot = useCallback(() => {
    undoStackRef.current.push(topoRef.current.clone());
    if (undoStackRef.current.length > 50) undoStackRef.current.shift();
    redoStackRef.current = [];
  }, []);

  const mutateTopology = useCallback(
    (fn: (t: TopologyStore) => void, recordUndo = true) => {
      if (recordUndo) pushUndoSnapshot();
      fn(topoRef.current);
      setDirty(true);
      if (!simRunning) {
        stepSimulationOnce(1e-4);
      }
      bump();
    },
    [bump, pushUndoSnapshot, simRunning, stepSimulationOnce]
  );

  const handleUndo = useCallback(() => {
    const prev = undoStackRef.current.pop();
    if (!prev) return;
    redoStackRef.current.push(topoRef.current.clone());
    topoRef.current = prev;
    netlistVerRef.current = -1;
    setSelectedCompId(null);
    setSelectedBreadboardId(null);
    setSelectedWireId(null);
    stepSimulationOnce(1e-4);
    bump();
  }, [bump, stepSimulationOnce]);

  const handleRedo = useCallback(() => {
    const next = redoStackRef.current.pop();
    if (!next) return;
    undoStackRef.current.push(topoRef.current.clone());
    topoRef.current = next;
    netlistVerRef.current = -1;
    setSelectedCompId(null);
    setSelectedBreadboardId(null);
    setSelectedWireId(null);
    stepSimulationOnce(1e-4);
    bump();
  }, [bump, stepSimulationOnce]);

  const handleLoadPreset = useCallback(
    (presetId: string) => {
      const preset = CIRCUIT_PRESETS.find((p) => p.id === presetId);
      if (!preset) return;
      undoStackRef.current = [];
      redoStackRef.current = [];
      topoRef.current = preset.build();
      transientRef.current.reset();
      netlistVerRef.current = -1;
      cameraRef.current.reset();
      setActivePresetId(preset.id);
      setProjectTitle(preset.name);
      setDirty(false);
      setSelectedCompId(null);
      setSelectedBreadboardId(null);
      setSelectedWireId(null);
      setPlacingDefId(null);
      setSolverError(null);
      stepSimulationOnce(0.002);
      bump();
    },
    [bump, stepSimulationOnce]
  );

  const handleResetWorkspace = useCallback(() => {
    pushUndoSnapshot();
    topoRef.current = buildEmptyWorkspace();
    transientRef.current.reset();
    netlistVerRef.current = -1;
    cameraRef.current.reset();
    setProjectTitle('Untitled Circuit');
    setDirty(true);
    setSelectedCompId(null);
    setSelectedBreadboardId(null);
    setSelectedWireId(null);
    setPlacingDefId(null);
    stepSimulationOnce(0.001);
    bump();
  }, [bump, pushUndoSnapshot, stepSimulationOnce]);

  const handleSaveProject = useCallback(() => {
    const raw = serializeTopology(topoRef.current);
    const blob = new Blob([raw], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    const slug = projectTitle.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'circuit';
    a.href = url;
    a.download = `${slug}.pxc`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
    setDirty(false);
  }, [projectTitle]);

  const handleLoadProjectText = useCallback(
    (raw: string, filename: string) => {
      try {
        const parsed = deserializeTopology(raw);
        pushUndoSnapshot();
        topoRef.current = parsed;
        transientRef.current.reset();
        netlistVerRef.current = -1;
        setProjectTitle(filename.replace(/\.(pxc|json)$/i, ''));
        setDirty(false);
        setSelectedCompId(null);
        setSelectedBreadboardId(null);
        setSelectedWireId(null);
        stepSimulationOnce(0.001);
        bump();
      } catch (e) {
        setSolverError((e as Error).message);
      }
    },
    [bump, pushUndoSnapshot, stepSimulationOnce]
  );

  const handlePlaceComponent = useCallback(
    (defId: string, gridPos: GridPos, rot: Rotation) => {
      const bbKind = breadboardFromDefId(defId);
      mutateTopology((t) => {
        if (bbKind) {
          const bid = t.addBreadboard(bbKind, gridPos, rot);
          setSelectedBreadboardId(bid);
          setSelectedCompId(null);
          setSelectedWireId(null);
        } else {
          const cid = t.addComponent(defId, gridPos, rot);
          setSelectedCompId(cid);
          setSelectedBreadboardId(null);
          setSelectedWireId(null);
        }
      });
    },
    [mutateTopology]
  );

  const handleLiveParamAdjust = useCallback(
    (compId: ComponentId, key: string, val: number) => {
      topoRef.current.setComponentParam(compId, key, val);
      setDirty(true);
      if (!simRunning) {
        stepSimulationOnce(1e-4);
      }
      bump();
    },
    [bump, simRunning, stepSimulationOnce]
  );

  // Fullscreen listener sync
  useEffect(() => {
    const onFs = () => setIsFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener('fullscreenchange', onFs);
    return () => document.removeEventListener('fullscreenchange', onFs);
  }, []);

  // Global keyboard shortcuts (R, Delete, Space, 1-4, Arrows, Ctrl+Z/Y)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName ?? '';
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        if (e.shiftKey) handleRedo();
        else handleUndo();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') {
        e.preventDefault();
        handleRedo();
        return;
      }
      if (e.key === ' ') {
        e.preventDefault();
        setSimRunning((r) => !r);
        return;
      }
      if (e.key === '1') setActiveTool('select');
      else if (e.key === '2') setActiveTool('wire');
      else if (e.key === '3') setActiveTool('probe');
      else if (e.key === '4') setActiveTool('pan');
      else if (e.key.toLowerCase() === 'r') {
        if (placingDefId) {
          setPlacingRotation((r) => rotateCW(r));
        } else if (selectedCompId !== null) {
          mutateTopology((t) => {
            t.rotateComponent(selectedCompId);
          });
        } else if (selectedBreadboardId !== null) {
          mutateTopology((t) => {
            t.rotateBreadboard(selectedBreadboardId);
          });
        }
      } else if (e.key === 'Delete' || e.key === 'Backspace') {
        if (selectedCompId !== null) {
          const cid = selectedCompId;
          setSelectedCompId(null);
          mutateTopology((t) => {
            t.removeComponent(cid);
          });
        } else if (selectedBreadboardId !== null) {
          const bid = selectedBreadboardId;
          setSelectedBreadboardId(null);
          mutateTopology((t) => {
            t.removeBreadboard(bid);
          });
        } else if (selectedWireId !== null) {
          const wid = selectedWireId;
          setSelectedWireId(null);
          mutateTopology((t) => {
            t.removeWire(wid);
          });
        }
      } else if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && selectedCompId !== null) {
        const comp = topoRef.current.getComponent(selectedCompId);
        if (!comp) return;
        const dir = e.key === 'ArrowRight' ? 1 : -1;
        if (comp.defId === 'potentiometer') {
          const cur = comp.params['wiper'] ?? 0.5;
          handleLiveParamAdjust(comp.id, 'wiper', Math.min(0.99, Math.max(0.01, cur + dir * 0.05)));
        } else if (comp.defId === 'bench_power_supply' || comp.defId === 'dc_source') {
          const cur = comp.params['voltage'] ?? 5;
          handleLiveParamAdjust(comp.id, 'voltage', Math.min(200, Math.max(0, cur + dir * 0.5)));
        } else if (comp.defId === 'ldr_sensor') {
          const cur = comp.params['illumination'] ?? 50;
          handleLiveParamAdjust(comp.id, 'illumination', Math.min(100, Math.max(0, cur + dir * 5)));
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    handleLiveParamAdjust,
    handleRedo,
    handleUndo,
    mutateTopology,
    placingDefId,
    selectedBreadboardId,
    selectedCompId,
    selectedWireId,
  ]);

  const topo = topoRef.current;
  const netlist = netlistRef.current;
  const solution: DcSolution | null = transientRef.current.lastSolution;
  const optical = transientRef.current.lastOptical;
  const psu = topo.findBenchPsu();
  const selectedComp = selectedCompId !== null ? topo.getComponent(selectedCompId) : undefined;
  const watchedComp =
    selectedComp ??
    topo.components.find((c) => c.defId === 'multimeter' || c.defId === 'voltmeter' || c.defId === 'ammeter');
  const unoComp = useMemo(
    () =>
      (selectedComp?.defId === 'arduino_uno_r3' ? selectedComp : undefined) ??
      topo.components.find((c) => c.defId === 'arduino_uno_r3'),
    [selectedComp, topo.components, renderTick]
  );
  const unoRuntime = unoComp ? transientRef.current.unoRuntimes.get(unoComp.id) : undefined;
  const damagedCount = topo.components.filter((c) => c.damaged).length;

  return (
    <div className="w-screen h-screen flex flex-col bg-[#0d1015] text-[#ebeef5] overflow-hidden">
      <TitleBar
        projectTitle={projectTitle}
        dirty={dirty}
        activePresetId={activePresetId}
        panelsCollapsed={panelsCollapsed}
        isFullscreen={isFullscreen}
        canUndo={undoStackRef.current.length > 0}
        canRedo={redoStackRef.current.length > 0}
        onSelectPreset={handleLoadPreset}
        onUndo={handleUndo}
        onRedo={handleRedo}
        onSaveProject={handleSaveProject}
        onLoadProjectText={handleLoadProjectText}
        onResetWorkspace={handleResetWorkspace}
        onTogglePanelsCollapsed={() => setPanelsCollapsed((p) => !p)}
        onToggleFullscreen={() => {
          if (!document.fullscreenElement) {
            document.documentElement.requestFullscreen().catch(() => {});
          } else {
            document.exitFullscreen().catch(() => {});
          }
        }}
      />

      <Toolbar
        activeTool={activeTool}
        simRunning={simRunning}
        simSpeed={simSpeed}
        ambientTempC={topo.ambientTempC}
        wireColor={wireColor}
        motionTargetActive={motionActive}
        damagedCount={damagedCount}
        onSelectTool={(t) => {
          setActiveTool(t);
          if (t !== 'select') setPlacingDefId(null);
        }}
        onToggleRun={() => setSimRunning((r) => !r)}
        onStepSim={() => {
          setSimRunning(false);
          stepSimulationOnce(0.01);
          bump();
        }}
        onResetSim={() => {
          transientRef.current.reset();
          stepSimulationOnce(0.001);
          bump();
        }}
        onChangeSimSpeed={setSimSpeed}
        onChangeAmbientTemp={(temp) => {
          topo.setAmbientTempC(temp);
          if (!simRunning) stepSimulationOnce(1e-4);
          bump();
        }}
        onChangeWireColor={setWireColor}
        onToggleMotionTarget={() => {
          const next = !motionTargetRef.current.active;
          motionTargetRef.current.active = next;
          setMotionActive(next);
          if (!simRunning) stepSimulationOnce(1e-4);
          bump();
        }}
        onRepairAll={() => {
          mutateTopology((t) => {
            t.repairAllComponents();
          });
        }}
        onOpenExplanations={() => {
          setDocsDefId(selectedComp?.defId ?? 'resistor');
        }}
        onResetCamera={() => {
          cameraRef.current.reset();
          setZoomPct(cameraRef.current.zoomPercent());
          bump();
        }}
      />

      {/* Main Workbench Area */}
      <div className="flex-1 min-h-0 flex overflow-hidden">
        {!panelsCollapsed && (
          <LibraryPanel
            placingDefId={placingDefId}
            onStartPlace={(defId) => {
              setPlacingDefId(defId);
              if (defId) setActiveTool('select');
            }}
            onQuickInspectDocs={(defId) => setDocsDefId(defId)}
          />
        )}

        {/* Center Canvas + Bottom Instrumentation */}
        <div className="flex-1 min-w-0 min-h-0 flex flex-col overflow-hidden">
          <WorkspaceCanvas
            topology={topo}
            netlist={netlist}
            solution={solution}
            transient={transientRef.current}
            optical={optical}
            motionTarget={motionTargetRef.current}
            activeTool={activeTool}
            wireColor={wireColor}
            placingDefId={placingDefId}
            placingRotation={placingRotation}
            selectedCompId={selectedCompId}
            selectedBreadboardId={selectedBreadboardId}
            selectedWireId={selectedWireId}
            cameraRef={cameraRef}
            renderTick={renderTick}
            onSelectComp={setSelectedCompId}
            onSelectBreadboard={setSelectedBreadboardId}
            onSelectWire={setSelectedWireId}
            onCommitTopologyMutation={(fn) => mutateTopology(fn)}
            onLiveParamAdjust={handleLiveParamAdjust}
            onPlaceComponent={handlePlaceComponent}
            onCancelPlace={() => setPlacingDefId(null)}
            onMotionTargetMove={(pos, vx, vy) => {
              motionTargetRef.current.pos = pos;
              motionTargetRef.current.vx = vx;
              motionTargetRef.current.vy = vy;
              motionTargetRef.current.speedGridPerSec = Math.hypot(vx, vy);
              if (!simRunning) stepSimulationOnce(0.01);
              bump();
            }}
            onProbeClick={(cid) => {
              if (cid !== null) {
                setSelectedCompId(cid);
                setBottomCollapsed(false);
                setBottomTab('dmm');
              }
            }}
            onCursorGridChange={(pos, z) => {
              setCursorGrid(pos);
              setZoomPct(z);
            }}
          />

          <BottomPanel
            collapsed={bottomCollapsed}
            activeTab={bottomTab}
            transient={transientRef.current}
            solution={solution}
            unoComp={unoComp}
            unoRuntime={unoRuntime}
            dmmMode={dmmMode}
            watchedComp={watchedComp}
            renderTick={renderTick}
            onToggleCollapsed={() => setBottomCollapsed((c) => !c)}
            onChangeTab={setBottomTab}
            onChangeDmmMode={setDmmMode}
            onClearScope={() => {
              transientRef.current.scope.clear();
              bump();
            }}
            onChangeScopeScale={(vPerDiv, msPerDiv) => {
              transientRef.current.scope.voltsPerDiv = vPerDiv;
              transientRef.current.scope.timePerDivMs = msPerDiv;
              bump();
            }}
            onUploadSketch={(cid, cppSource, exId) => {
              const rt = transientRef.current.unoRuntimes.get(cid);
              topo.setMcuProgram(cid, cppSource, '', exId);
              if (!rt) {
                stepSimulationOnce(0.001);
              }
              const activeRt = transientRef.current.unoRuntimes.get(cid);
              if (!activeRt) return { ok: false, msg: 'Runtime initialized; click Upload again' };
              const res = activeRt.compileAndUploadSketch(cppSource);
              bump();
              return res.ok
                ? { ok: true, msg: `Uploaded (${res.words} words)` }
                : { ok: false, msg: res.error };
            }}
            onSendSerial={(cid, txt) => {
              const rt = transientRef.current.unoRuntimes.get(cid);
              if (rt) {
                rt.pushSerialRx(`${txt}\n`);
                bump();
              }
            }}
          />
        </div>

        {/* Right Dock: Bench PSU + Inspector */}
        {!panelsCollapsed && (
          <aside className="w-[300px] h-full min-h-0 flex flex-col bg-[#141820] border-l border-[#262e3d] shrink-0 overflow-hidden">
            <BenchPsuDock
              psu={psu}
              reading={psu ? solution?.componentReadings.get(psu.id) : undefined}
              onUpdateParam={(key, val) => {
                if (psu) handleLiveParamAdjust(psu.id, key, val);
              }}
              onSelectPsu={() => {
                if (psu) {
                  setSelectedCompId(psu.id);
                  setSelectedBreadboardId(null);
                  setSelectedWireId(null);
                }
              }}
            />

            <div className="h-8 px-3 bg-[#191e28] border-b border-[#262e3d] flex items-center justify-between shrink-0 select-none">
              <span className="text-xs font-semibold text-[#e6edf3]">Inspector</span>
              <span className="text-[11px] font-mono-tech text-[#66748a]">
                {selectedComp
                  ? selectedComp.designator
                  : selectedWireId !== null
                  ? `Wire #${selectedWireId}`
                  : 'None'}
              </span>
            </div>

            {(() => {
              const selectedWire = selectedWireId !== null ? topo.getWire(selectedWireId) : undefined;
              const describeEp = (ep: NonNullable<typeof selectedWire>['a']): string => {
                if (ep.kind === 'Terminal') {
                  const c = topo.getComponent(ep.terminal.component);
                  return c ? `${c.designator}.Pin${ep.terminal.pin}` : `Comp#${ep.terminal.component}`;
                }
                if (ep.kind === 'BreadboardHole') {
                  const bb = topo.getBreadboard(ep.hole.board);
                  const h = bb?.layout.holes[ep.hole.hole];
                  return bb && h ? `${bb.designator} ${h.label}` : `BB#${ep.hole.board}:${ep.hole.hole}`;
                }
                return `Junction J${ep.id}`;
              };
              const wireNet = selectedWire ? netlist.netOfEndpoint(selectedWire.a) : null;
              const wireNetVoltage = wireNet !== null ? solution?.nodeVoltages.get(wireNet) : undefined;
              return (
                <InspectorPanel
                  component={selectedComp}
                  selectedWire={selectedWire}
                  wireEndpointLabels={selectedWire ? [describeEp(selectedWire.a), describeEp(selectedWire.b)] : null}
                  wireNetVoltage={wireNetVoltage}
                  ambientTempC={topo.ambientTempC}
                  reading={selectedComp ? solution?.componentReadings.get(selectedComp.id) : undefined}
                  xfmrInfo={selectedComp ? solution?.transformerTelemetry.get(selectedComp.id) : undefined}
                  optical={optical}
                  onUpdateParam={handleLiveParamAdjust}
                  onSelectVariant={(cid, idx) => {
                    mutateTopology((t) => {
                      t.setComponentVariant(cid, idx);
                    });
                  }}
                  onRotate={(cid) => {
                    mutateTopology((t) => {
                      t.rotateComponent(cid);
                    });
                  }}
                  onDelete={(cid) => {
                    setSelectedCompId(null);
                    mutateTopology((t) => {
                      t.removeComponent(cid);
                    });
                  }}
                  onRepair={(cid) => {
                    mutateTopology((t) => {
                      t.repairComponent(cid);
                    });
                  }}
                  onOpenDocs={(defId) => setDocsDefId(defId)}
                  onChangeWireColor={(wid, color) => {
                    mutateTopology((t) => {
                      t.setWireColor(wid, color);
                    });
                  }}
                  onDeleteWire={(wid) => {
                    setSelectedWireId(null);
                    mutateTopology((t) => {
                      t.removeWire(wid);
                    });
                  }}
                />
              );
            })()}
          </aside>
        )}
      </div>

      <StatusBar
        cursorGrid={cursorGrid}
        zoomPct={zoomPct}
        simTimeSec={transientRef.current.timeSec}
        simRunning={simRunning}
        netlist={netlist}
        solution={solution}
        solverError={solverError}
      />

      <ExplanationModal defId={docsDefId} onClose={() => setDocsDefId(null)} />
    </div>
  );
};

export default App;
