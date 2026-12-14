export enum SimErrorCode {
  MissingGround = 'MissingGround',
  EmptyCircuit = 'EmptyCircuit',
  SingularMatrix = 'SingularMatrix',
  UnsupportedModelForStage = 'UnsupportedModelForStage',
}

export class SimError extends Error {
  code: SimErrorCode;
  stage?: string;

  constructor(code: SimErrorCode, stage?: string) {
    let msg: string;
    switch (code) {
      case SimErrorCode.MissingGround:
        msg = 'Missing Ground (GND): add a Ground component to establish a 0V reference.';
        break;
      case SimErrorCode.EmptyCircuit:
        msg = 'Circuit has no active components to simulate.';
        break;
      case SimErrorCode.SingularMatrix:
        msg = 'Singular circuit matrix: check for floating nodes, open loops, or shorted voltage sources.';
        break;
      case SimErrorCode.UnsupportedModelForStage:
        msg = `Component model is unsupported for ${stage ?? 'this'} analysis.`;
        break;
    }
    super(msg);
    this.code = code;
    this.stage = stage;
  }
}

export class SolverWorkspace {
  private capacityN = 0;
  a: Float64Array = new Float64Array(0);
  z: Float64Array = new Float64Array(0);
  x: Float64Array = new Float64Array(0);

  prepare(n: number): void {
    if (n > this.capacityN) {
      this.capacityN = n;
      this.a = new Float64Array(n * n);
      this.z = new Float64Array(n);
      this.x = new Float64Array(n);
    } else {
      this.a.fill(0, 0, n * n);
      this.z.fill(0, 0, n);
      this.x.fill(0, 0, n);
    }
  }

  addA(n: number, row: number, col: number, delta: number): void {
    this.a[row * n + col] += delta;
  }

  addZ(row: number, delta: number): void {
    this.z[row] += delta;
  }
}

export function solveLinearSystem(n: number, ws: SolverWorkspace): void {
  if (n === 0) return;
  const a = ws.a;
  const z = ws.z;
  const x = ws.x;

  for (let k = 0; k < n; k++) {
    let pivotRow = k;
    let maxVal = Math.abs(a[k * n + k]);
    for (let r = k + 1; r < n; r++) {
      const v = Math.abs(a[r * n + k]);
      if (v > maxVal) {
        maxVal = v;
        pivotRow = r;
      }
    }

    if (maxVal < 1e-15 || !Number.isFinite(maxVal)) {
      throw new SimError(SimErrorCode.SingularMatrix);
    }

    if (pivotRow !== k) {
      const rowK = k * n;
      const rowP = pivotRow * n;
      for (let c = k; c < n; c++) {
        const tmp = a[rowK + c];
        a[rowK + c] = a[rowP + c];
        a[rowP + c] = tmp;
      }
      const tz = z[k];
      z[k] = z[pivotRow];
      z[pivotRow] = tz;
    }

    const pivot = a[k * n + k];
    const rowK = k * n;
    for (let r = k + 1; r < n; r++) {
      const rowR = r * n;
      const factor = a[rowR + k] / pivot;
      if (factor === 0) continue;
      a[rowR + k] = 0;
      for (let c = k + 1; c < n; c++) {
        a[rowR + c] -= factor * a[rowK + c];
      }
      z[r] -= factor * z[k];
    }
  }

  for (let r = n - 1; r >= 0; r--) {
    let sum = z[r];
    const rowR = r * n;
    for (let c = r + 1; c < n; c++) {
      sum -= a[rowR + c] * x[c];
    }
    const diag = a[rowR + r];
    if (Math.abs(diag) < 1e-15 || !Number.isFinite(diag)) {
      throw new SimError(SimErrorCode.SingularMatrix);
    }
    x[r] = sum / diag;
  }
}
