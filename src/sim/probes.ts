export interface ScopeSample {
  tSec: number;
  voltage: number;
}

export class OscilloscopeBuffer {
  samples: ScopeSample[] = [];
  capacity: number;
  timePerDivMs: number;
  voltsPerDiv: number;

  constructor(capacity = 400, timePerDivMs = 5.0, voltsPerDiv = 2.0) {
    this.capacity = capacity;
    this.timePerDivMs = timePerDivMs;
    this.voltsPerDiv = voltsPerDiv;
  }

  push(tSec: number, voltage: number): void {
    if (!Number.isFinite(tSec) || !Number.isFinite(voltage)) return;
    if (this.samples.length >= this.capacity) {
      this.samples.shift();
    }
    this.samples.push({ tSec, voltage });
  }

  clear(): void {
    this.samples = [];
  }

  rmsVoltage(): number | null {
    if (this.samples.length === 0) return null;
    let sumSq = 0;
    for (const s of this.samples) {
      sumSq += s.voltage * s.voltage;
    }
    return Math.sqrt(sumSq / this.samples.length);
  }

  minMax(): { min: number; max: number; vpp: number } | null {
    if (this.samples.length === 0) return null;
    let min = Infinity;
    let max = -Infinity;
    for (const s of this.samples) {
      if (s.voltage < min) min = s.voltage;
      if (s.voltage > max) max = s.voltage;
    }
    return { min, max, vpp: max - min };
  }
}
