import React from 'react';
import { GridPos } from '../core/coord';
import { formatEngineering, ParamUnit } from '../core/electrical';
import { CompiledNetlist } from '../core/netlist';
import { DcSolution } from '../sim/dc';

export interface StatusBarProps {
  cursorGrid: GridPos | null;
  zoomPct: number;
  simTimeSec: number;
  simRunning: boolean;
  netlist: CompiledNetlist;
  solution: DcSolution | null;
  solverError: string | null;
}

export const StatusBar: React.FC<StatusBarProps> = ({
  cursorGrid,
  zoomPct,
  simTimeSec,
  simRunning,
  netlist,
  solution,
  solverError,
}) => {
  const timeDisplay =
    simTimeSec < 1
      ? `${(simTimeSec * 1000).toFixed(1)} ms`
      : `${simTimeSec.toFixed(3)} s`;

  return (
    <footer className="h-7 px-3 bg-[#11151d] border-t border-[#262e3d] flex items-center justify-between gap-4 text-[11px] font-mono-tech tabular-nums text-[#8b9ab0] shrink-0 select-none">
      <div className="flex items-center gap-4 min-w-0">
        <span className={simRunning ? 'text-emerald-400' : 'text-amber-300'}>
          {simRunning ? 'RUNNING' : 'PAUSED'}
        </span>
        <span>t = {timeDisplay}</span>
        <span>
          Grid: {cursorGrid ? `(${cursorGrid.x}, ${cursorGrid.y})` : '---'}
        </span>
        <span>Zoom: {zoomPct}%</span>
      </div>

      <div className="flex items-center gap-4 min-w-0">
        <span>Nets: {netlist.nets.length}</span>
        <span>Islands: {netlist.islands.length}</span>
        {solution && (
          <>
            <span>NR: {solution.iterations} it</span>
            <span>P_tot: {formatEngineering(solution.totalPowerWatts, ParamUnit.Watts)}</span>
            {!solution.converged && (
              <span className="text-amber-400">Convergence warning</span>
            )}
          </>
        )}
        {solverError && (
          <span className="text-rose-400 truncate max-w-[320px]" title={solverError}>
            Solver: {solverError}
          </span>
        )}
      </div>
    </footer>
  );
};
