import { McuGpioDriver } from '../core/datasheet';

export const UNO_BOD_VOLTS = 2.7;
export const ATMEGA328P_CLOCK_HZ = 16_000_000;
export const ATMEGA328P_R_OUT_OHMS = 28.0;
export const ATMEGA328P_R_PULLUP_OHMS = 35_000.0;
export const UNO_DIGITAL_PIN_COUNT = 20;

export const FLASH_WORDS = 16 * 1024;
export const SRAM_START = 0x0100;
export const SRAM_SIZE = 2048;
export const EEPROM_SIZE = 1024;

export type UnoRunMode = 'Running' | 'Paused' | 'Stopped';

export enum UnoPowerSource {
  Unpowered = 'Unpowered',
  Usb5V = 'Usb5V',
  VinRegulator = 'VinRegulator',
  External5V = 'External5V',
  Brownout = 'Brownout',
  FaultOvervoltage = 'FaultOvervoltage',
  FaultReversePolarity = 'FaultReversePolarity',
}

export function unoPowerSourceLabel(src: UnoPowerSource): string {
  switch (src) {
    case UnoPowerSource.Unpowered:
      return 'UNPOWERED';
    case UnoPowerSource.Usb5V:
      return 'USB 5V';
    case UnoPowerSource.VinRegulator:
      return 'VIN LDO';
    case UnoPowerSource.External5V:
      return 'EXT 5V';
    case UnoPowerSource.Brownout:
      return 'BROWNOUT';
    case UnoPowerSource.FaultOvervoltage:
      return 'OVERVOLT';
    case UnoPowerSource.FaultReversePolarity:
      return 'REV POL';
  }
}

export function isValidOperatingPower(src: UnoPowerSource): boolean {
  return (
    src === UnoPowerSource.Usb5V ||
    src === UnoPowerSource.VinRegulator ||
    src === UnoPowerSource.External5V
  );
}

export function isFaultPower(src: UnoPowerSource): boolean {
  return (
    src === UnoPowerSource.FaultOvervoltage ||
    src === UnoPowerSource.FaultReversePolarity
  );
}

export interface UnoPinSnapshot {
  driver: McuGpioDriver;
  pwmDuty: number | null;
  netVolts: number;
  currentMa: number;
  overcurrent: boolean;
  overvoltage: boolean;
}

export interface UnoElectricalSnapshot {
  powerSource: UnoPowerSource;
  drivers: McuGpioDriver[];
  pwmDuties: (number | null)[];
  activeFirmware: boolean;
  inReset: boolean;
}

export interface UnoFeedbackInput {
  vGnd: number;
  v5v: number;
  v3v3: number;
  vIn: number;
  vUsb: number;
  vAref: number;
  vReset: number;
  inReset: boolean;
  powerSource: UnoPowerSource;
  usbPolyfuseTripped: boolean;
  boardCurrentMa: number;
  lLedOn: boolean;
  pinVoltages: number[];
}

// -----------------------------------------------------------------------------
// Register map (ATmega328P data space 0x20..0xFF)
// -----------------------------------------------------------------------------
export const REG = {
  PINB: 0x23,
  DDRB: 0x24,
  PORTB: 0x25,
  PINC: 0x26,
  DDRC: 0x27,
  PORTC: 0x28,
  PIND: 0x29,
  DDRD: 0x2a,
  PORTD: 0x2b,
  TIFR0: 0x35,
  TIFR1: 0x36,
  TIFR2: 0x37,
  PCIFR: 0x3b,
  EIFR: 0x3c,
  EIMSK: 0x3d,
  GPIOR0: 0x3e,
  EECR: 0x3f,
  EEDR: 0x40,
  EEARL: 0x41,
  EEARH: 0x42,
  GTCCR: 0x43,
  TCCR0A: 0x44,
  TCCR0B: 0x45,
  TCNT0: 0x46,
  OCR0A: 0x47,
  OCR0B: 0x48,
  GPIOR1: 0x4a,
  GPIOR2: 0x4b,
  SMCR: 0x53,
  MCUSR: 0x54,
  MCUCR: 0x55,
  SPL: 0x5d,
  SPH: 0x5e,
  SREG: 0x5f,
  CLKPR: 0x61,
  PRR: 0x64,
  PCICR: 0x68,
  EICRA: 0x69,
  PCMSK0: 0x6b,
  PCMSK1: 0x6c,
  PCMSK2: 0x6d,
  TIMSK0: 0x6e,
  TIMSK1: 0x6f,
  TIMSK2: 0x70,
  ADCL: 0x78,
  ADCH: 0x79,
  ADCSRA: 0x7a,
  ADCSRB: 0x7b,
  ADMUX: 0x7c,
  DIDR0: 0x7e,
  DIDR1: 0x7f,
  TCCR1A: 0x80,
  TCCR1B: 0x81,
  TCCR1C: 0x82,
  TCNT1L: 0x84,
  TCNT1H: 0x85,
  ICR1L: 0x86,
  ICR1H: 0x87,
  OCR1AL: 0x88,
  OCR1AH: 0x89,
  OCR1BL: 0x8a,
  OCR1BH: 0x8b,
  TCCR2A: 0xb0,
  TCCR2B: 0xb1,
  TCNT2: 0xb2,
  OCR2A: 0xb3,
  OCR2B: 0xb4,
  UCSR0A: 0xc0,
  UCSR0B: 0xc1,
  UCSR0C: 0xc2,
  UBRR0L: 0xc4,
  UBRR0H: 0xc5,
  UDR0: 0xc6,
} as const;

const enum IrqVector {
  Int0 = 1,
  Int1 = 2,
  PcInt0 = 3,
  PcInt1 = 4,
  PcInt2 = 5,
  Timer2CompA = 7,
  Timer2CompB = 8,
  Timer2Ovf = 9,
  Timer1CompA = 11,
  Timer1CompB = 12,
  Timer1Ovf = 13,
  Timer0CompA = 14,
  Timer0CompB = 15,
  Timer0Ovf = 16,
  UsartRx = 18,
  UsartUdre = 19,
  UsartTx = 20,
  Adc = 21,
}

// -----------------------------------------------------------------------------
// Firmware image + Intel HEX + ELF32-AVR loaders
// -----------------------------------------------------------------------------
export class FirmwareImage {
  flashWords: Uint16Array;
  eeprom: Uint8Array;
  entryPc: number;
  label: string;
  programmedWords: number;

  constructor(label = 'Firmware') {
    this.flashWords = new Uint16Array(FLASH_WORDS);
    this.flashWords.fill(0xffff);
    this.eeprom = new Uint8Array(EEPROM_SIZE);
    this.eeprom.fill(0xff);
    this.entryPc = 0;
    this.label = label;
    this.programmedWords = 0;
  }

  static fromWordSlice(words: number[], label: string): FirmwareImage {
    const img = new FirmwareImage(label);
    const len = Math.min(words.length, FLASH_WORDS);
    for (let i = 0; i < len; i++) {
      img.flashWords[i] = words[i] & 0xffff;
    }
    img.programmedWords = len;
    return img;
  }

  toIntelHex(): string {
    let highest = 0;
    for (let i = 0; i < this.flashWords.length; i++) {
      if (this.flashWords[i] !== 0xffff) highest = i + 1;
    }
    const bytes = new Uint8Array(highest * 2);
    for (let i = 0; i < highest; i++) {
      const w = this.flashWords[i];
      bytes[i * 2] = w & 0xff;
      bytes[i * 2 + 1] = (w >> 8) & 0xff;
    }
    return encodeIntelHex(bytes);
  }
}

export function encodeIntelHex(bytes: Uint8Array): string {
  const lines: string[] = [];
  for (let addr = 0; addr < bytes.length; addr += 16) {
    const len = Math.min(16, bytes.length - addr);
    const hi = (addr >> 8) & 0xff;
    const lo = addr & 0xff;
    let sum = (len + hi + lo) & 0xff;
    let hex = `:${len.toString(16).padStart(2, '0').toUpperCase()}${addr.toString(16).padStart(4, '0').toUpperCase()}00`;
    for (let i = 0; i < len; i++) {
      const b = bytes[addr + i];
      sum = (sum + b) & 0xff;
      hex += b.toString(16).padStart(2, '0').toUpperCase();
    }
    const cksum = (-sum) & 0xff;
    hex += cksum.toString(16).padStart(2, '0').toUpperCase();
    lines.push(hex);
  }
  lines.push(':00000001FF');
  return `${lines.join('\n')}\n`;
}

export function parseIntelHex(src: string, label: string): FirmwareImage {
  const flashBytes = new Map<number, number>();
  const eepromBytes = new Map<number, number>();
  let upperAddr = 0;
  let sawEof = false;

  const lines = src.split(/\r?\n/);
  for (let lineIdx = 0; lineIdx < lines.length; lineIdx++) {
    const line = lines[lineIdx].trim();
    if (!line) continue;
    const lineNo = lineIdx + 1;
    if (!line.startsWith(':')) {
      throw new Error(`Intel HEX line ${lineNo}: missing ':' prefix`);
    }
    const body = line.slice(1);
    if (body.length < 10 || body.length % 2 !== 0) {
      throw new Error(`Intel HEX line ${lineNo}: invalid record length`);
    }
    const rawRec: number[] = [];
    for (let i = 0; i < body.length; i += 2) {
      const b = parseInt(body.slice(i, i + 2), 16);
      if (!Number.isFinite(b)) {
        throw new Error(`Intel HEX line ${lineNo}: invalid hex byte`);
      }
      rawRec.push(b);
    }
    const len = rawRec[0];
    if (rawRec.length !== len + 5) {
      throw new Error(`Intel HEX line ${lineNo}: declared byte count mismatch`);
    }
    let cksum = 0;
    for (const b of rawRec) cksum = (cksum + b) & 0xff;
    if (cksum !== 0) {
      throw new Error(`Intel HEX line ${lineNo}: checksum mismatch`);
    }
    const offset = (rawRec[1] << 8) | rawRec[2];
    const recType = rawRec[3];
    const data = rawRec.slice(4, 4 + len);

    if (recType === 0x00) {
      const base = upperAddr + offset;
      for (let i = 0; i < data.length; i++) {
        const addr = base + i;
        if (addr < 32 * 1024) {
          flashBytes.set(addr, data[i]);
        } else if (addr >= 0x810000 && addr < 0x810400) {
          eepromBytes.set(addr - 0x810000, data[i]);
        } else {
          throw new Error(`Intel HEX line ${lineNo}: address 0x${addr.toString(16)} exceeds 32 KB Flash`);
        }
      }
    } else if (recType === 0x01) {
      sawEof = true;
      break;
    } else if (recType === 0x02) {
      if (len !== 2) throw new Error(`Intel HEX line ${lineNo}: invalid type 02 length`);
      upperAddr = ((data[0] << 8) | data[1]) << 4;
    } else if (recType === 0x04) {
      if (len !== 2) throw new Error(`Intel HEX line ${lineNo}: invalid type 04 length`);
      upperAddr = (((data[0] << 8) | data[1]) << 16) >>> 0;
    } else if (recType === 0x03 || recType === 0x05) {
      // start address hint
    } else {
      throw new Error(`Intel HEX line ${lineNo}: unsupported record type 0x${recType.toString(16)}`);
    }
  }

  if (!sawEof && flashBytes.size === 0) {
    throw new Error('Intel HEX input contained no valid records');
  }

  const img = new FirmwareImage(label);
  let maxWord = 0;
  let touched = 0;
  for (let wIdx = 0; wIdx < FLASH_WORDS; wIdx++) {
    const lo = flashBytes.get(wIdx * 2);
    const hi = flashBytes.get(wIdx * 2 + 1);
    if (lo !== undefined || hi !== undefined) {
      img.flashWords[wIdx] = (lo ?? 0xff) | ((hi ?? 0xff) << 8);
      maxWord = Math.max(maxWord, wIdx + 1);
      touched++;
    }
  }
  if (touched === 0) {
    throw new Error('Intel HEX image contains zero Flash bytes');
  }
  for (const [addr, val] of eepromBytes) {
    if (addr < EEPROM_SIZE) img.eeprom[addr] = val;
  }
  img.programmedWords = maxWord;
  return img;
}

export function parseElf32Avr(bytes: Uint8Array, label: string): FirmwareImage {
  if (bytes.length < 52 || bytes[0] !== 0x7f || bytes[1] !== 0x45 || bytes[2] !== 0x4c || bytes[3] !== 0x46) {
    throw new Error('Not an ELF binary');
  }
  if (bytes[4] !== 1 || bytes[5] !== 1) {
    throw new Error('Unsupported ELF format (expected 32-bit little-endian)');
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const eMachine = view.getUint16(18, true);
  if (eMachine !== 83) {
    throw new Error(`Unsupported ELF e_machine=${eMachine} (expected EM_AVR=83)`);
  }
  const eEntry = view.getUint32(24, true);
  const ePhoff = view.getUint32(28, true);
  const ePhentsize = view.getUint16(42, true);
  const ePhnum = view.getUint16(44, true);
  if (ePhentsize < 32 && ePhnum > 0) {
    throw new Error('Malformed ELF32 program header size');
  }

  const flashBytes = new Map<number, number>();
  const eepromBytes = new Map<number, number>();

  for (let idx = 0; idx < ePhnum; idx++) {
    const off = ePhoff + idx * ePhentsize;
    if (off + 32 > bytes.length) throw new Error('Truncated ELF32 program header table');
    const pType = view.getUint32(off, true);
    if (pType !== 1) continue;
    const pOffset = view.getUint32(off + 4, true);
    const pPaddr = view.getUint32(off + 12, true);
    const pFilesz = view.getUint32(off + 16, true);
    if (pFilesz === 0) continue;
    if (pOffset + pFilesz > bytes.length) throw new Error('ELF32 PT_LOAD extends past EOF');
    for (let i = 0; i < pFilesz; i++) {
      const addr = pPaddr + i;
      if (addr < 32 * 1024) flashBytes.set(addr, bytes[pOffset + i]);
      else if (addr >= 0x810000 && addr < 0x810400) eepromBytes.set(addr - 0x810000, bytes[pOffset + i]);
    }
  }

  if (flashBytes.size === 0) throw new Error('ELF32-AVR contained no Flash PT_LOAD bytes');

  const img = new FirmwareImage(label);
  let maxWord = 0;
  for (let wIdx = 0; wIdx < FLASH_WORDS; wIdx++) {
    const lo = flashBytes.get(wIdx * 2);
    const hi = flashBytes.get(wIdx * 2 + 1);
    if (lo !== undefined || hi !== undefined) {
      img.flashWords[wIdx] = (lo ?? 0xff) | ((hi ?? 0xff) << 8);
      maxWord = Math.max(maxWord, wIdx + 1);
    }
  }
  for (const [addr, val] of eepromBytes) {
    if (addr < EEPROM_SIZE) img.eeprom[addr] = val;
  }
  img.entryPc = ((eEntry >>> 1) & 0x3fff);
  img.programmedWords = maxWord;
  return img;
}

export function loadFirmwareBytes(raw: Uint8Array, label: string): FirmwareImage {
  if (raw.length >= 4 && raw[0] === 0x7f && raw[1] === 0x45 && raw[2] === 0x4c && raw[3] === 0x46) {
    return parseElf32Avr(raw, label);
  }
  const text = new TextDecoder('utf-8', { fatal: false }).decode(raw);
  return parseIntelHex(text, label);
}

// -----------------------------------------------------------------------------
// Clean AVR Assembler
// -----------------------------------------------------------------------------
type FixupKind =
  | { kind: 'rjmp' }
  | { kind: 'rcall' }
  | { kind: 'brbs'; bit: number }
  | { kind: 'brbc'; bit: number }
  | { kind: 'abs' };

export class AvrAsm {
  private words: number[] = [];
  private labels = new Map<string, number>();
  private fixups: Array<{ pos: number; target: string; spec: FixupKind }> = [];

  here(): number {
    return this.words.length;
  }

  label(name: string): void {
    this.labels.set(name, this.words.length);
  }

  emit(w: number): void {
    this.words.push(w & 0xffff);
  }

  nop(): void {
    this.emit(0x0000);
  }
  ret(): void {
    this.emit(0x9508);
  }
  reti(): void {
    this.emit(0x9518);
  }
  sei(): void {
    this.emit(0x9478);
  }
  cli(): void {
    this.emit(0x94f8);
  }

  ldi(rd: number, k: number): void {
    const d = (rd - 16) & 0x0f;
    const kb = k & 0xff;
    this.emit(0xe000 | ((kb >> 4) << 8) | (d << 4) | (kb & 0x0f));
  }

  out(ioAddr: number, rr: number): void {
    const a = ioAddr & 0x3f;
    this.emit(0xb800 | (((a >> 4) & 3) << 9) | ((rr & 0x1f) << 4) | (a & 0x0f));
  }

  in_(rd: number, ioAddr: number): void {
    const a = ioAddr & 0x3f;
    this.emit(0xb000 | (((a >> 4) & 3) << 9) | ((rd & 0x1f) << 4) | (a & 0x0f));
  }

  sbi(ioAddr: number, bit: number): void {
    this.emit(0x9a00 | ((ioAddr & 0x1f) << 3) | (bit & 7));
  }

  cbi(ioAddr: number, bit: number): void {
    this.emit(0x9800 | ((ioAddr & 0x1f) << 3) | (bit & 7));
  }

  sbis(ioAddr: number, bit: number): void {
    this.emit(0x9b00 | ((ioAddr & 0x1f) << 3) | (bit & 7));
  }

  sbic(ioAddr: number, bit: number): void {
    this.emit(0x9900 | ((ioAddr & 0x1f) << 3) | (bit & 7));
  }

  lds(rd: number, addr: number): void {
    this.emit(0x9000 | ((rd & 0x1f) << 4));
    this.emit(addr);
  }

  sts(addr: number, rr: number): void {
    this.emit(0x9200 | ((rr & 0x1f) << 4));
    this.emit(addr);
  }

  private emitRdRr(base: number, rd: number, rr: number): void {
    this.emit(base | (((rr >> 4) & 1) << 9) | ((rd & 0x1f) << 4) | (rr & 0x0f));
  }

  add(rd: number, rr: number): void {
    this.emitRdRr(0x0c00, rd, rr);
  }
  adc(rd: number, rr: number): void {
    this.emitRdRr(0x1c00, rd, rr);
  }
  sub(rd: number, rr: number): void {
    this.emitRdRr(0x1800, rd, rr);
  }
  sbc(rd: number, rr: number): void {
    this.emitRdRr(0x0800, rd, rr);
  }
  cp(rd: number, rr: number): void {
    this.emitRdRr(0x1400, rd, rr);
  }
  cpc(rd: number, rr: number): void {
    this.emitRdRr(0x0400, rd, rr);
  }
  eor(rd: number, rr: number): void {
    this.emitRdRr(0x2400, rd, rr);
  }
  or(rd: number, rr: number): void {
    this.emitRdRr(0x2800, rd, rr);
  }
  and(rd: number, rr: number): void {
    this.emitRdRr(0x2000, rd, rr);
  }
  mov(rd: number, rr: number): void {
    this.emitRdRr(0x2c00, rd, rr);
  }

  subi(rd: number, k: number): void {
    const d = (rd - 16) & 0x0f;
    const kb = k & 0xff;
    this.emit(0x5000 | ((kb >> 4) << 8) | (d << 4) | (kb & 0x0f));
  }

  sbci(rd: number, k: number): void {
    const d = (rd - 16) & 0x0f;
    const kb = k & 0xff;
    this.emit(0x4000 | ((kb >> 4) << 8) | (d << 4) | (kb & 0x0f));
  }

  ori(rd: number, k: number): void {
    const d = (rd - 16) & 0x0f;
    const kb = k & 0xff;
    this.emit(0x6000 | ((kb >> 4) << 8) | (d << 4) | (kb & 0x0f));
  }

  andi(rd: number, k: number): void {
    const d = (rd - 16) & 0x0f;
    const kb = k & 0xff;
    this.emit(0x7000 | ((kb >> 4) << 8) | (d << 4) | (kb & 0x0f));
  }

  cpi(rd: number, k: number): void {
    const d = (rd - 16) & 0x0f;
    const kb = k & 0xff;
    this.emit(0x3000 | ((kb >> 4) << 8) | (d << 4) | (kb & 0x0f));
  }

  inc(rd: number): void {
    this.emit(0x9403 | ((rd & 0x1f) << 4));
  }
  dec(rd: number): void {
    this.emit(0x940a | ((rd & 0x1f) << 4));
  }
  lsr(rd: number): void {
    this.emit(0x9406 | ((rd & 0x1f) << 4));
  }
  push(rd: number): void {
    this.emit(0x920f | ((rd & 0x1f) << 4));
  }
  pop(rd: number): void {
    this.emit(0x900f | ((rd & 0x1f) << 4));
  }
  sbrs(rr: number, bit: number): void {
    this.emit(0xfe00 | ((rr & 0x1f) << 4) | (bit & 7));
  }
  sbrc(rr: number, bit: number): void {
    this.emit(0xfc00 | ((rr & 0x1f) << 4) | (bit & 7));
  }

  rjmp(target: string): void {
    const pos = this.words.length;
    this.emit(0xc000);
    this.fixups.push({ pos, target, spec: { kind: 'rjmp' } });
  }

  rcall(target: string): void {
    const pos = this.words.length;
    this.emit(0xd000);
    this.fixups.push({ pos, target, spec: { kind: 'rcall' } });
  }

  jmp(target: string): void {
    this.emit(0x940c);
    const pos = this.words.length;
    this.emit(0x0000);
    this.fixups.push({ pos, target, spec: { kind: 'abs' } });
  }

  call(target: string): void {
    this.emit(0x940e);
    const pos = this.words.length;
    this.emit(0x0000);
    this.fixups.push({ pos, target, spec: { kind: 'abs' } });
  }

  breq(target: string): void {
    this.brbs(1, target);
  }
  brne(target: string): void {
    this.brbc(1, target);
  }
  brsh(target: string): void {
    this.brbc(0, target);
  }
  brlo(target: string): void {
    this.brbs(0, target);
  }
  brge(target: string): void {
    this.brbc(4, target);
  }
  brlt(target: string): void {
    this.brbs(4, target);
  }

  brbs(bit: number, target: string): void {
    const pos = this.words.length;
    this.emit(0xf000 | (bit & 7));
    this.fixups.push({ pos, target, spec: { kind: 'brbs', bit: bit & 7 } });
  }

  brbc(bit: number, target: string): void {
    const pos = this.words.length;
    this.emit(0xf400 | (bit & 7));
    this.fixups.push({ pos, target, spec: { kind: 'brbc', bit: bit & 7 } });
  }

  finish(label: string): FirmwareImage {
    const words = [...this.words];
    for (const f of this.fixups) {
      const targetPos = this.labels.get(f.target);
      if (targetPos === undefined) {
        throw new Error(`Undefined AVR label '${f.target}'`);
      }
      const rel = targetPos - (f.pos + 1);
      if (f.spec.kind === 'rjmp') {
        words[f.pos] = 0xc000 | (rel & 0x0fff);
      } else if (f.spec.kind === 'rcall') {
        words[f.pos] = 0xd000 | (rel & 0x0fff);
      } else if (f.spec.kind === 'brbs') {
        words[f.pos] = 0xf000 | ((rel & 0x7f) << 3) | f.spec.bit;
      } else if (f.spec.kind === 'brbc') {
        words[f.pos] = 0xf400 | ((rel & 0x7f) << 3) | f.spec.bit;
      } else {
        words[f.pos] = targetPos & 0x3fff;
      }
    }
    return FirmwareImage.fromWordSlice(words, label);
  }
}

// -----------------------------------------------------------------------------
// ATmega328P Peripherals (GPIO, Timer0/1/2 PWM, 10-bit ADC, USART0, ExtIRQ)
// -----------------------------------------------------------------------------
function applyNonPwmCom(cur: boolean, com: number): boolean {
  if (com === 1) return !cur;
  if (com === 2) return false;
  if (com === 3) return true;
  return cur;
}

function updatePhasePwm(cur: boolean, com: number, tcnt: number, ocr: number, up: boolean): boolean {
  if (tcnt !== ocr) return cur;
  if (com === 2) return !up;
  if (com === 3) return up;
  return cur;
}

export class AtmegaPeripherals {
  ddrb = 0;
  portb = 0;
  ddrc = 0;
  portc = 0;
  ddrd = 0;
  portd = 0;
  mcucr = 0;
  mcusr = 0x01;
  smcr = 0;
  clkpr = 0;
  prr = 0;
  gpior = new Uint8Array(3);

  sampledPinV = new Float64Array(UNO_DIGITAL_PIN_COUNT);
  sampledArefV = 5.0;
  vccVolts = 5.0;
  pinbIn = 0;
  pincIn = 0;
  pindIn = 0;

  eicra = 0;
  eimsk = 0;
  eifr = 0;
  pcicr = 0;
  pcifr = 0;
  pcmsk0 = 0;
  pcmsk1 = 0;
  pcmsk2 = 0;

  eecr = 0;
  eedr = 0;
  eear = 0;
  private eempCycles = 0;

  tccr0a = 0;
  tccr0b = 0;
  tcnt0 = 0;
  ocr0a = 0;
  ocr0b = 0;
  timsk0 = 0;
  tifr0 = 0;
  private t0DivAcc = 0;
  private t0Up = true;
  private oc0aLevel = false;
  private oc0bLevel = false;

  tccr1a = 0;
  tccr1b = 0;
  tccr1c = 0;
  tcnt1 = 0;
  icr1 = 0;
  ocr1a = 0;
  ocr1b = 0;
  timsk1 = 0;
  tifr1 = 0;
  private t1Temp = 0;
  private t1DivAcc = 0;
  private t1Up = true;
  private oc1aLevel = false;
  private oc1bLevel = false;

  tccr2a = 0;
  tccr2b = 0;
  tcnt2 = 0;
  ocr2a = 0;
  ocr2b = 0;
  timsk2 = 0;
  tifr2 = 0;
  private t2DivAcc = 0;
  private t2Up = true;
  private oc2aLevel = false;
  private oc2bLevel = false;

  admux = 0;
  adcsra = 0;
  adcsrb = 0;
  adcl = 0;
  adch = 0;
  didr0 = 0;
  didr1 = 0;
  private adcCyclesLeft = 0;

  ucsr0a = 0x20;
  ucsr0b = 0;
  ucsr0c = 0x06;
  ubrr0 = 0;
  udr0Rx = 0;
  private txActive = false;
  private txShiftByte = 0;
  private txCyclesLeft = 0;
  private rxFifo: number[] = [];
  private rxCyclesLeft = 0;
  txLog = '';

  private windowCycles = 0;
  private highCycles = new Float64Array(UNO_DIGITAL_PIN_COUNT);
  private lastDuty: (number | null)[] = new Array(UNO_DIGITAL_PIN_COUNT).fill(null);

  reset(): void {
    const savedV = new Float64Array(this.sampledPinV);
    const savedAref = this.sampledArefV;
    const savedVcc = this.vccVolts;

    this.ddrb = 0;
    this.portb = 0;
    this.ddrc = 0;
    this.portc = 0;
    this.ddrd = 0;
    this.portd = 0;
    this.mcucr = 0;
    this.mcusr = 0x01;
    this.smcr = 0;
    this.clkpr = 0;
    this.prr = 0;
    this.gpior.fill(0);
    this.pinbIn = 0;
    this.pincIn = 0;
    this.pindIn = 0;
    this.eicra = 0;
    this.eimsk = 0;
    this.eifr = 0;
    this.pcicr = 0;
    this.pcifr = 0;
    this.pcmsk0 = 0;
    this.pcmsk1 = 0;
    this.pcmsk2 = 0;
    this.eecr = 0;
    this.eedr = 0;
    this.eear = 0;
    this.eempCycles = 0;
    this.tccr0a = 0;
    this.tccr0b = 0;
    this.tcnt0 = 0;
    this.ocr0a = 0;
    this.ocr0b = 0;
    this.timsk0 = 0;
    this.tifr0 = 0;
    this.t0DivAcc = 0;
    this.t0Up = true;
    this.oc0aLevel = false;
    this.oc0bLevel = false;
    this.tccr1a = 0;
    this.tccr1b = 0;
    this.tccr1c = 0;
    this.tcnt1 = 0;
    this.icr1 = 0;
    this.ocr1a = 0;
    this.ocr1b = 0;
    this.timsk1 = 0;
    this.tifr1 = 0;
    this.t1Temp = 0;
    this.t1DivAcc = 0;
    this.t1Up = true;
    this.oc1aLevel = false;
    this.oc1bLevel = false;
    this.tccr2a = 0;
    this.tccr2b = 0;
    this.tcnt2 = 0;
    this.ocr2a = 0;
    this.ocr2b = 0;
    this.timsk2 = 0;
    this.tifr2 = 0;
    this.t2DivAcc = 0;
    this.t2Up = true;
    this.oc2aLevel = false;
    this.oc2bLevel = false;
    this.admux = 0;
    this.adcsra = 0;
    this.adcsrb = 0;
    this.adcl = 0;
    this.adch = 0;
    this.didr0 = 0;
    this.didr1 = 0;
    this.adcCyclesLeft = 0;
    this.ucsr0a = 0x20;
    this.ucsr0b = 0;
    this.ucsr0c = 0x06;
    this.ubrr0 = 0;
    this.udr0Rx = 0;
    this.txActive = false;
    this.txShiftByte = 0;
    this.txCyclesLeft = 0;
    this.rxFifo = [];
    this.rxCyclesLeft = 0;
    this.txLog = '';
    this.windowCycles = 0;
    this.highCycles.fill(0);
    this.lastDuty.fill(null);

    this.sampledPinV.set(savedV);
    this.sampledArefV = savedAref;
    this.vccVolts = savedVcc;
    this.refreshInputLatches();
    this.eifr = 0;
    this.pcifr = 0;
  }

  beginStepWindow(): void {
    this.windowCycles = 0;
    this.highCycles.fill(0);
  }

  finishStepWindow(): void {
    for (let pin = 0; pin < UNO_DIGITAL_PIN_COUNT; pin++) {
      if (this.isPinOutput(pin) && this.pinHasPwmOverride(pin) && this.windowCycles > 0) {
        this.lastDuty[pin] = Math.min(1, Math.max(0, this.highCycles[pin] / this.windowCycles));
      } else {
        this.lastDuty[pin] = null;
      }
    }
  }

  samplePinVoltage(pinIndex: number, volts: number): void {
    if (pinIndex >= 0 && pinIndex < UNO_DIGITAL_PIN_COUNT) {
      this.sampledPinV[pinIndex] = volts;
    }
  }

  refreshInputLatches(): void {
    let newB = 0;
    let newC = 0;
    let newD = 0;
    const vHi = Math.max(1.5, 0.6 * this.vccVolts);
    const vLo = Math.max(0.7, 0.3 * this.vccVolts);

    for (let pin = 0; pin < UNO_DIGITAL_PIN_COUNT; pin++) {
      const curBit =
        pin <= 7
          ? ((this.pindIn >> pin) & 1) !== 0
          : pin <= 13
          ? ((this.pinbIn >> (pin - 8)) & 1) !== 0
          : ((this.pincIn >> (pin - 14)) & 1) !== 0;

      let high = false;
      if (this.isPinOutput(pin)) {
        high = this.instantaneousOutputHigh(pin);
      } else {
        const v = this.sampledPinV[pin];
        high = curBit ? v > vLo : v >= vHi;
      }
      if (high) {
        if (pin <= 7) newD |= 1 << pin;
        else if (pin <= 13) newB |= 1 << (pin - 8);
        else newC |= 1 << (pin - 14);
      }
    }

    if (((newB ^ this.pinbIn) & this.pcmsk0) !== 0) this.pcifr |= 0x01;
    if (((newC ^ this.pincIn) & this.pcmsk1) !== 0) this.pcifr |= 0x02;
    if (((newD ^ this.pindIn) & this.pcmsk2) !== 0) this.pcifr |= 0x04;

    this.checkExtIrq(0, ((this.pindIn >> 2) & 1) !== 0, ((newD >> 2) & 1) !== 0);
    this.checkExtIrq(1, ((this.pindIn >> 3) & 1) !== 0, ((newD >> 3) & 1) !== 0);

    this.pinbIn = newB;
    this.pincIn = newC;
    this.pindIn = newD;
  }

  private checkExtIrq(idx: number, prev: boolean, cur: boolean): void {
    const isc = (this.eicra >> (idx * 2)) & 0x03;
    const trig =
      isc === 1 ? prev !== cur : isc === 2 ? prev && !cur : isc === 3 ? !prev && cur : false;
    if (trig) this.eifr |= 1 << idx;
  }

  isPinOutput(pin: number): boolean {
    if (pin <= 7) return ((this.ddrd >> pin) & 1) !== 0;
    if (pin <= 13) return ((this.ddrb >> (pin - 8)) & 1) !== 0;
    if (pin < UNO_DIGITAL_PIN_COUNT) return ((this.ddrc >> (pin - 14)) & 1) !== 0;
    return false;
  }

  isPinPullupEnabled(pin: number): boolean {
    if ((this.mcucr & 0x10) !== 0 || this.isPinOutput(pin)) return false;
    if (pin <= 7) return ((this.portd >> pin) & 1) !== 0;
    if (pin <= 13) return ((this.portb >> (pin - 8)) & 1) !== 0;
    if (pin < UNO_DIGITAL_PIN_COUNT) return ((this.portc >> (pin - 14)) & 1) !== 0;
    return false;
  }

  private pinHasPwmOverride(pin: number): boolean {
    switch (pin) {
      case 3:
        return (this.tccr2a & 0x30) !== 0 && (this.tccr2b & 0x07) !== 0;
      case 5:
        return (this.tccr0a & 0x30) !== 0 && (this.tccr0b & 0x07) !== 0;
      case 6:
        return (this.tccr0a & 0xc0) !== 0 && (this.tccr0b & 0x07) !== 0;
      case 9:
        return (this.tccr1a & 0xc0) !== 0 && (this.tccr1b & 0x07) !== 0;
      case 10:
        return (this.tccr1a & 0x30) !== 0 && (this.tccr1b & 0x07) !== 0;
      case 11:
        return (this.tccr2a & 0xc0) !== 0 && (this.tccr2b & 0x07) !== 0;
      default:
        return false;
    }
  }

  instantaneousOutputHigh(pin: number): boolean {
    if (pin === 3 && (this.tccr2a & 0x30) !== 0) return this.oc2bLevel;
    if (pin === 5 && (this.tccr0a & 0x30) !== 0) return this.oc0bLevel;
    if (pin === 6 && (this.tccr0a & 0xc0) !== 0) return this.oc0aLevel;
    if (pin === 9 && (this.tccr1a & 0xc0) !== 0) return this.oc1aLevel;
    if (pin === 10 && (this.tccr1a & 0x30) !== 0) return this.oc1bLevel;
    if (pin === 11 && (this.tccr2a & 0xc0) !== 0) return this.oc2aLevel;
    if (pin <= 7) return ((this.portd >> pin) & 1) !== 0;
    if (pin <= 13) return ((this.portb >> (pin - 8)) & 1) !== 0;
    if (pin < UNO_DIGITAL_PIN_COUNT) return ((this.portc >> (pin - 14)) & 1) !== 0;
    return false;
  }

  pinDriver(pinIndex: number): McuGpioDriver {
    if (pinIndex >= UNO_DIGITAL_PIN_COUNT || this.vccVolts < 1.8) {
      return { kind: 'HighZ' };
    }
    if (pinIndex === 1 && (this.ucsr0b & 0x08) !== 0) {
      return {
        kind: 'PushPull',
        targetVolts: !this.txActive ? this.vccVolts : 0,
        rOutOhms: ATMEGA328P_R_OUT_OHMS,
      };
    }
    if (this.isPinOutput(pinIndex)) {
      const duty = this.lastDuty[pinIndex];
      const targetVolts =
        duty !== null ? duty * this.vccVolts : this.instantaneousOutputHigh(pinIndex) ? this.vccVolts : 0;
      return { kind: 'PushPull', targetVolts, rOutOhms: ATMEGA328P_R_OUT_OHMS };
    }
    if (this.isPinPullupEnabled(pinIndex)) {
      return {
        kind: 'PullUp',
        targetVolts: this.vccVolts,
        rPullOhms: ATMEGA328P_R_PULLUP_OHMS,
      };
    }
    return { kind: 'HighZ' };
  }

  pwmDuty(pinIndex: number): number | null {
    if (pinIndex >= UNO_DIGITAL_PIN_COUNT || !this.isPinOutput(pinIndex)) return null;
    const d = this.lastDuty[pinIndex];
    if (d !== null) return d;
    if (this.pinHasPwmOverride(pinIndex)) {
      return this.instantaneousOutputHigh(pinIndex) ? 1.0 : 0.0;
    }
    return null;
  }

  readIo(addr: number): number {
    switch (addr) {
      case REG.PINB:
        return this.pinbIn;
      case REG.DDRB:
        return this.ddrb;
      case REG.PORTB:
        return this.portb;
      case REG.PINC:
        return this.pincIn & 0x7f;
      case REG.DDRC:
        return this.ddrc & 0x7f;
      case REG.PORTC:
        return this.portc & 0x7f;
      case REG.PIND:
        return this.pindIn;
      case REG.DDRD:
        return this.ddrd;
      case REG.PORTD:
        return this.portd;
      case REG.TIFR0:
        return this.tifr0;
      case REG.TIFR1:
        return this.tifr1;
      case REG.TIFR2:
        return this.tifr2;
      case REG.PCIFR:
        return this.pcifr;
      case REG.EIFR:
        return this.eifr;
      case REG.EIMSK:
        return this.eimsk;
      case REG.GPIOR0:
        return this.gpior[0];
      case REG.EECR:
        return this.eecr;
      case REG.EEDR:
        return this.eedr;
      case REG.EEARL:
        return this.eear & 0xff;
      case REG.EEARH:
        return (this.eear >> 8) & 0x03;
      case REG.TCCR0A:
        return this.tccr0a;
      case REG.TCCR0B:
        return this.tccr0b;
      case REG.TCNT0:
        return this.tcnt0;
      case REG.OCR0A:
        return this.ocr0a;
      case REG.OCR0B:
        return this.ocr0b;
      case REG.GPIOR1:
        return this.gpior[1];
      case REG.GPIOR2:
        return this.gpior[2];
      case REG.SMCR:
        return this.smcr;
      case REG.MCUSR:
        return this.mcusr;
      case REG.MCUCR:
        return this.mcucr;
      case REG.CLKPR:
        return this.clkpr;
      case REG.PRR:
        return this.prr;
      case REG.PCICR:
        return this.pcicr;
      case REG.EICRA:
        return this.eicra;
      case REG.PCMSK0:
        return this.pcmsk0;
      case REG.PCMSK1:
        return this.pcmsk1;
      case REG.PCMSK2:
        return this.pcmsk2;
      case REG.TIMSK0:
        return this.timsk0;
      case REG.TIMSK1:
        return this.timsk1;
      case REG.TIMSK2:
        return this.timsk2;
      case REG.ADCL:
        return this.adcl;
      case REG.ADCH:
        return this.adch;
      case REG.ADCSRA:
        return this.adcsra;
      case REG.ADCSRB:
        return this.adcsrb;
      case REG.ADMUX:
        return this.admux;
      case REG.DIDR0:
        return this.didr0;
      case REG.DIDR1:
        return this.didr1;
      case REG.TCCR1A:
        return this.tccr1a;
      case REG.TCCR1B:
        return this.tccr1b;
      case REG.TCCR1C:
        return this.tccr1c;
      case REG.TCNT1L:
        this.t1Temp = (this.tcnt1 >> 8) & 0xff;
        return this.tcnt1 & 0xff;
      case REG.TCNT1H:
        return this.t1Temp;
      case REG.ICR1L:
        this.t1Temp = (this.icr1 >> 8) & 0xff;
        return this.icr1 & 0xff;
      case REG.ICR1H:
        return this.t1Temp;
      case REG.OCR1AL:
        return this.ocr1a & 0xff;
      case REG.OCR1AH:
        return (this.ocr1a >> 8) & 0xff;
      case REG.OCR1BL:
        return this.ocr1b & 0xff;
      case REG.OCR1BH:
        return (this.ocr1b >> 8) & 0xff;
      case REG.TCCR2A:
        return this.tccr2a;
      case REG.TCCR2B:
        return this.tccr2b;
      case REG.TCNT2:
        return this.tcnt2;
      case REG.OCR2A:
        return this.ocr2a;
      case REG.OCR2B:
        return this.ocr2b;
      case REG.UCSR0A:
        return this.ucsr0a;
      case REG.UCSR0B:
        return this.ucsr0b;
      case REG.UCSR0C:
        return this.ucsr0c;
      case REG.UBRR0L:
        return this.ubrr0 & 0xff;
      case REG.UBRR0H:
        return (this.ubrr0 >> 8) & 0x0f;
      case REG.UDR0:
        this.ucsr0a &= ~0x80;
        return this.udr0Rx;
      default:
        return 0;
    }
  }

  writeIo(addr: number, val: number, eeprom: Uint8Array): void {
    const v = val & 0xff;
    switch (addr) {
      case REG.PINB:
        this.portb ^= v;
        this.refreshInputLatches();
        break;
      case REG.DDRB:
        this.ddrb = v;
        this.refreshInputLatches();
        break;
      case REG.PORTB:
        this.portb = v;
        this.refreshInputLatches();
        break;
      case REG.PINC:
        this.portc ^= v & 0x7f;
        this.refreshInputLatches();
        break;
      case REG.DDRC:
        this.ddrc = v & 0x7f;
        this.refreshInputLatches();
        break;
      case REG.PORTC:
        this.portc = v & 0x7f;
        this.refreshInputLatches();
        break;
      case REG.PIND:
        this.portd ^= v;
        this.refreshInputLatches();
        break;
      case REG.DDRD:
        this.ddrd = v;
        this.refreshInputLatches();
        break;
      case REG.PORTD:
        this.portd = v;
        this.refreshInputLatches();
        break;
      case REG.TIFR0:
        this.tifr0 &= ~v;
        break;
      case REG.TIFR1:
        this.tifr1 &= ~v;
        break;
      case REG.TIFR2:
        this.tifr2 &= ~v;
        break;
      case REG.PCIFR:
        this.pcifr &= ~v;
        break;
      case REG.EIFR:
        this.eifr &= ~v;
        break;
      case REG.EIMSK:
        this.eimsk = v & 0x03;
        break;
      case REG.GPIOR0:
        this.gpior[0] = v;
        break;
      case REG.EECR:
        if ((v & 0x04) !== 0) this.eempCycles = 4;
        if ((v & 0x02) !== 0 && this.eempCycles > 0) {
          eeprom[Math.min(this.eear, eeprom.length - 1)] = this.eedr;
        }
        if ((v & 0x01) !== 0) {
          this.eedr = eeprom[Math.min(this.eear, eeprom.length - 1)];
        }
        this.eecr = v & 0x30;
        break;
      case REG.EEDR:
        this.eedr = v;
        break;
      case REG.EEARL:
        this.eear = (this.eear & 0x0300) | v;
        break;
      case REG.EEARH:
        this.eear = (this.eear & 0x00ff) | ((v & 0x03) << 8);
        break;
      case REG.GTCCR:
        if ((v & 0x01) !== 0) {
          this.t0DivAcc = 0;
          this.t1DivAcc = 0;
        }
        if ((v & 0x02) !== 0) this.t2DivAcc = 0;
        break;
      case REG.TCCR0A:
        this.tccr0a = v;
        break;
      case REG.TCCR0B:
        this.tccr0b = v;
        break;
      case REG.TCNT0:
        this.tcnt0 = v;
        break;
      case REG.OCR0A:
        this.ocr0a = v;
        break;
      case REG.OCR0B:
        this.ocr0b = v;
        break;
      case REG.GPIOR1:
        this.gpior[1] = v;
        break;
      case REG.GPIOR2:
        this.gpior[2] = v;
        break;
      case REG.SMCR:
        this.smcr = v;
        break;
      case REG.MCUSR:
        this.mcusr = v;
        break;
      case REG.MCUCR:
        this.mcucr = v;
        break;
      case REG.CLKPR:
        this.clkpr = v;
        break;
      case REG.PRR:
        this.prr = v;
        break;
      case REG.PCICR:
        this.pcicr = v & 0x07;
        break;
      case REG.EICRA:
        this.eicra = v & 0x0f;
        break;
      case REG.PCMSK0:
        this.pcmsk0 = v;
        break;
      case REG.PCMSK1:
        this.pcmsk1 = v & 0x7f;
        break;
      case REG.PCMSK2:
        this.pcmsk2 = v;
        break;
      case REG.TIMSK0:
        this.timsk0 = v & 0x07;
        break;
      case REG.TIMSK1:
        this.timsk1 = v & 0x27;
        break;
      case REG.TIMSK2:
        this.timsk2 = v & 0x07;
        break;
      case REG.ADCSRA: {
        const clearAdif = (v & 0x10) !== 0;
        const prevAdsc = (this.adcsra & 0x40) !== 0;
        const prevAdif = (this.adcsra & 0x10) !== 0 && !clearAdif;
        this.adcsra = (v & ~0x10) | (prevAdif ? 0x10 : 0);
        if ((v & 0x80) !== 0 && (v & 0x40) !== 0 && !prevAdsc) {
          this.startAdcConversion();
        } else if ((v & 0x80) === 0) {
          this.adcCyclesLeft = 0;
          this.adcsra &= ~0x40;
        }
        break;
      }
      case REG.ADCSRB:
        this.adcsrb = v;
        break;
      case REG.ADMUX:
        this.admux = v;
        break;
      case REG.DIDR0:
        this.didr0 = v;
        break;
      case REG.DIDR1:
        this.didr1 = v;
        break;
      case REG.TCCR1A:
        this.tccr1a = v;
        break;
      case REG.TCCR1B:
        this.tccr1b = v;
        break;
      case REG.TCCR1C:
        if ((v & 0x80) !== 0) this.oc1aLevel = !this.oc1aLevel;
        if ((v & 0x40) !== 0) this.oc1bLevel = !this.oc1bLevel;
        break;
      case REG.TCNT1H:
      case REG.ICR1H:
      case REG.OCR1AH:
      case REG.OCR1BH:
        this.t1Temp = v;
        break;
      case REG.TCNT1L:
        this.tcnt1 = ((this.t1Temp << 8) | v) & 0xffff;
        break;
      case REG.ICR1L:
        this.icr1 = ((this.t1Temp << 8) | v) & 0xffff;
        break;
      case REG.OCR1AL:
        this.ocr1a = ((this.t1Temp << 8) | v) & 0xffff;
        break;
      case REG.OCR1BL:
        this.ocr1b = ((this.t1Temp << 8) | v) & 0xffff;
        break;
      case REG.TCCR2A:
        this.tccr2a = v;
        break;
      case REG.TCCR2B:
        this.tccr2b = v;
        break;
      case REG.TCNT2:
        this.tcnt2 = v;
        break;
      case REG.OCR2A:
        this.ocr2a = v;
        break;
      case REG.OCR2B:
        this.ocr2b = v;
        break;
      case REG.UCSR0A: {
        const txcNext = (v & 0x40) !== 0 ? 0 : this.ucsr0a & 0x40;
        this.ucsr0a = (this.ucsr0a & 0xa0) | txcNext | (v & 0x03);
        break;
      }
      case REG.UCSR0B:
        this.ucsr0b = v;
        break;
      case REG.UCSR0C:
        this.ucsr0c = v;
        break;
      case REG.UBRR0L:
        this.ubrr0 = (this.ubrr0 & 0x0f00) | v;
        break;
      case REG.UBRR0H:
        this.ubrr0 = (this.ubrr0 & 0x00ff) | ((v & 0x0f) << 8);
        break;
      case REG.UDR0:
        if ((this.ucsr0b & 0x08) !== 0) {
          this.txShiftByte = v;
          this.txActive = true;
          const div = (this.ucsr0a & 0x02) !== 0 ? 8 : 16;
          this.txCyclesLeft = Math.max(80, (this.ubrr0 + 1) * div * 10);
          this.ucsr0a &= ~0x60;
        }
        break;
    }
  }

  private startAdcConversion(): void {
    const ps = this.adcsra & 0x07;
    const pre = ps <= 1 ? 2 : ps === 2 ? 4 : ps === 3 ? 8 : ps === 4 ? 16 : ps === 5 ? 32 : ps === 6 ? 64 : 128;
    this.adcCyclesLeft = 13 * pre;
    this.adcsra |= 0x40;
  }

  private finishAdcConversion(): void {
    const mux = this.admux & 0x0f;
    const refs = (this.admux >> 6) & 0x03;
    const vRef = refs === 0 ? Math.max(0.1, this.sampledArefV) : refs === 3 ? 1.1 : Math.max(0.1, this.vccVolts);
    const vIn = mux <= 5 ? this.sampledPinV[14 + mux] : mux === 14 ? 1.1 : 0.0;
    const code = Math.min(1023, Math.max(0, Math.floor((vIn / vRef) * 1024)));
    if ((this.admux & 0x20) !== 0) {
      this.adcl = (code & 0x03) << 6;
      this.adch = (code >> 2) & 0xff;
    } else {
      this.adcl = code & 0xff;
      this.adch = (code >> 8) & 0x03;
    }
    this.adcsra &= ~0x40;
    this.adcsra |= 0x10;
    if ((this.adcsra & 0x20) !== 0 && (this.adcsrb & 0x07) === 0) {
      this.startAdcConversion();
    }
  }

  tickCycles(cpuCycles: number): void {
    if (this.eempCycles > 0) this.eempCycles = Math.max(0, this.eempCycles - cpuCycles);

    this.tickTimer0(cpuCycles);
    this.tickTimer1(cpuCycles);
    this.tickTimer2(cpuCycles);

    if (this.adcCyclesLeft > 0) {
      if (cpuCycles >= this.adcCyclesLeft) {
        this.adcCyclesLeft = 0;
        this.finishAdcConversion();
      } else {
        this.adcCyclesLeft -= cpuCycles;
      }
    }

    if (this.txActive) {
      if (cpuCycles >= this.txCyclesLeft) {
        this.txCyclesLeft = 0;
        this.txActive = false;
        this.txLog += String.fromCharCode(this.txShiftByte);
        this.ucsr0a |= 0x60;
      } else {
        this.txCyclesLeft -= cpuCycles;
      }
    }

    if (this.rxFifo.length > 0 && (this.ucsr0b & 0x10) !== 0 && (this.ucsr0a & 0x80) === 0) {
      if (this.rxCyclesLeft <= cpuCycles) {
        const b = this.rxFifo.shift();
        if (b !== undefined) {
          this.udr0Rx = b;
          this.ucsr0a |= 0x80;
          const div = (this.ucsr0a & 0x02) !== 0 ? 8 : 16;
          this.rxCyclesLeft = Math.max(80, (this.ubrr0 + 1) * div * 10);
        }
      } else {
        this.rxCyclesLeft -= cpuCycles;
      }
    }

    this.windowCycles += cpuCycles;
    for (let pin = 0; pin < UNO_DIGITAL_PIN_COUNT; pin++) {
      if (this.isPinOutput(pin) && this.instantaneousOutputHigh(pin)) {
        this.highCycles[pin] += cpuCycles;
      }
    }
  }

  pushSerialRxText(txt: string): void {
    for (let i = 0; i < txt.length; i++) {
      this.rxFifo.push(txt.charCodeAt(i) & 0xff);
    }
  }

  drainSerialTx(): string {
    const out = this.txLog;
    this.txLog = '';
    return out;
  }

  private tickTimer0(cpuCycles: number): void {
    const cs = this.tccr0b & 0x07;
    if (cs === 0 || cs > 5) return;
    const div = cs === 1 ? 1 : cs === 2 ? 8 : cs === 3 ? 64 : cs === 4 ? 256 : 1024;
    const total = this.t0DivAcc + cpuCycles;
    const ticks = Math.floor(total / div);
    this.t0DivAcc = total % div;
    if (ticks === 0) return;

    const wgm = ((this.tccr0b & 0x08) >> 1) | (this.tccr0a & 0x03);
    const comA = (this.tccr0a >> 6) & 0x03;
    const comB = (this.tccr0a >> 4) & 0x03;

    for (let i = 0; i < ticks; i++) {
      if (wgm === 0) {
        this.tcnt0 = (this.tcnt0 + 1) & 0xff;
        if (this.tcnt0 === this.ocr0a) {
          this.tifr0 |= 0x02;
          this.oc0aLevel = applyNonPwmCom(this.oc0aLevel, comA);
        }
        if (this.tcnt0 === this.ocr0b) {
          this.tifr0 |= 0x04;
          this.oc0bLevel = applyNonPwmCom(this.oc0bLevel, comB);
        }
        if (this.tcnt0 === 0) this.tifr0 |= 0x01;
      } else if (wgm === 2) {
        if (this.tcnt0 === this.ocr0a) {
          this.tcnt0 = 0;
          this.tifr0 |= 0x02;
          this.oc0aLevel = applyNonPwmCom(this.oc0aLevel, comA);
        } else {
          this.tcnt0 = (this.tcnt0 + 1) & 0xff;
          if (this.tcnt0 === this.ocr0a) {
            this.tifr0 |= 0x02;
            this.oc0aLevel = applyNonPwmCom(this.oc0aLevel, comA);
          }
        }
        if (this.tcnt0 === this.ocr0b) {
          this.tifr0 |= 0x04;
          this.oc0bLevel = applyNonPwmCom(this.oc0bLevel, comB);
        }
      } else if (wgm === 3 || wgm === 7) {
        const top = wgm === 7 ? this.ocr0a : 0xff;
        if (this.tcnt0 >= top) {
          this.tcnt0 = 0;
          this.tifr0 |= 0x01;
          if (comA === 2) this.oc0aLevel = this.ocr0a > 0;
          else if (comA === 3) this.oc0aLevel = this.ocr0a === 0;
          if (comB === 2) this.oc0bLevel = this.ocr0b > 0;
          else if (comB === 3) this.oc0bLevel = this.ocr0b === 0;
        } else {
          this.tcnt0 = (this.tcnt0 + 1) & 0xff;
          if (this.tcnt0 === this.ocr0a) {
            this.tifr0 |= 0x02;
            if (comA === 2) this.oc0aLevel = false;
            else if (comA === 3) this.oc0aLevel = true;
          }
          if (this.tcnt0 === this.ocr0b) {
            this.tifr0 |= 0x04;
            if (comB === 2) this.oc0bLevel = false;
            else if (comB === 3) this.oc0bLevel = true;
          }
        }
      } else {
        const top = wgm === 5 ? this.ocr0a : 0xff;
        if (this.t0Up) {
          if (this.tcnt0 >= top) {
            this.t0Up = false;
            if (top > 0) this.tcnt0 = Math.max(0, this.tcnt0 - 1);
          } else {
            this.tcnt0 = (this.tcnt0 + 1) & 0xff;
          }
        } else if (this.tcnt0 === 0) {
          this.t0Up = true;
          this.tifr0 |= 0x01;
          this.tcnt0 = Math.min(1, top);
        } else {
          this.tcnt0--;
        }
        this.oc0aLevel = updatePhasePwm(this.oc0aLevel, comA, this.tcnt0, this.ocr0a, this.t0Up);
        this.oc0bLevel = updatePhasePwm(this.oc0bLevel, comB, this.tcnt0, this.ocr0b, this.t0Up);
        if (this.tcnt0 === this.ocr0a) this.tifr0 |= 0x02;
        if (this.tcnt0 === this.ocr0b) this.tifr0 |= 0x04;
      }
    }
  }

  private tickTimer1(cpuCycles: number): void {
    const cs = this.tccr1b & 0x07;
    if (cs === 0 || cs > 5) return;
    const div = cs === 1 ? 1 : cs === 2 ? 8 : cs === 3 ? 64 : cs === 4 ? 256 : 1024;
    const total = this.t1DivAcc + cpuCycles;
    const ticks = Math.floor(total / div);
    this.t1DivAcc = total % div;
    if (ticks === 0) return;

    const wgm = ((this.tccr1b & 0x18) >> 1) | (this.tccr1a & 0x03);
    const comA = (this.tccr1a >> 6) & 0x03;
    const comB = (this.tccr1a >> 4) & 0x03;

    for (let i = 0; i < ticks; i++) {
      if (wgm === 5 || wgm === 6 || wgm === 7 || wgm === 14 || wgm === 15) {
        const top =
          wgm === 5 ? 0x00ff : wgm === 6 ? 0x01ff : wgm === 7 ? 0x03ff : wgm === 14 ? this.icr1 : this.ocr1a;
        if (this.tcnt1 >= top) {
          this.tcnt1 = 0;
          this.tifr1 |= 0x01;
          if (comA === 2) this.oc1aLevel = this.ocr1a > 0;
          else if (comA === 3) this.oc1aLevel = this.ocr1a === 0;
          if (comB === 2) this.oc1bLevel = this.ocr1b > 0;
          else if (comB === 3) this.oc1bLevel = this.ocr1b === 0;
        } else {
          this.tcnt1 = (this.tcnt1 + 1) & 0xffff;
          if (this.tcnt1 === this.ocr1a) {
            this.tifr1 |= 0x02;
            if (comA === 2) this.oc1aLevel = false;
            else if (comA === 3) this.oc1aLevel = true;
          }
          if (this.tcnt1 === this.ocr1b) {
            this.tifr1 |= 0x04;
            if (comB === 2) this.oc1bLevel = false;
            else if (comB === 3) this.oc1bLevel = true;
          }
        }
      } else if (wgm === 4 || wgm === 12) {
        const top = wgm === 12 ? this.icr1 : this.ocr1a;
        if (this.tcnt1 === top) {
          this.tcnt1 = 0;
          this.tifr1 |= 0x02;
          this.oc1aLevel = applyNonPwmCom(this.oc1aLevel, comA);
        } else {
          this.tcnt1 = (this.tcnt1 + 1) & 0xffff;
          if (this.tcnt1 === this.ocr1a) {
            this.tifr1 |= 0x02;
            this.oc1aLevel = applyNonPwmCom(this.oc1aLevel, comA);
          }
        }
        if (this.tcnt1 === this.ocr1b) {
          this.tifr1 |= 0x04;
          this.oc1bLevel = applyNonPwmCom(this.oc1bLevel, comB);
        }
      } else if (wgm === 1 || wgm === 2 || wgm === 3 || wgm === 10 || wgm === 11) {
        const top =
          wgm === 1 ? 0x00ff : wgm === 2 ? 0x01ff : wgm === 3 ? 0x03ff : wgm === 10 ? this.icr1 : this.ocr1a;
        if (this.t1Up) {
          if (this.tcnt1 >= top) {
            this.t1Up = false;
            if (top > 0) this.tcnt1 = Math.max(0, this.tcnt1 - 1);
          } else {
            this.tcnt1 = (this.tcnt1 + 1) & 0xffff;
          }
        } else if (this.tcnt1 === 0) {
          this.t1Up = true;
          this.tifr1 |= 0x01;
          this.tcnt1 = Math.min(1, top);
        } else {
          this.tcnt1--;
        }
        this.oc1aLevel = updatePhasePwm(this.oc1aLevel, comA, this.tcnt1, this.ocr1a, this.t1Up);
        this.oc1bLevel = updatePhasePwm(this.oc1bLevel, comB, this.tcnt1, this.ocr1b, this.t1Up);
        if (this.tcnt1 === this.ocr1a) this.tifr1 |= 0x02;
        if (this.tcnt1 === this.ocr1b) this.tifr1 |= 0x04;
      } else {
        this.tcnt1 = (this.tcnt1 + 1) & 0xffff;
        if (this.tcnt1 === this.ocr1a) {
          this.tifr1 |= 0x02;
          this.oc1aLevel = applyNonPwmCom(this.oc1aLevel, comA);
        }
        if (this.tcnt1 === this.ocr1b) {
          this.tifr1 |= 0x04;
          this.oc1bLevel = applyNonPwmCom(this.oc1bLevel, comB);
        }
        if (this.tcnt1 === 0) this.tifr1 |= 0x01;
      }
    }
  }

  private tickTimer2(cpuCycles: number): void {
    const cs = this.tccr2b & 0x07;
    if (cs === 0) return;
    const div = cs === 1 ? 1 : cs === 2 ? 8 : cs === 3 ? 32 : cs === 4 ? 64 : cs === 5 ? 128 : cs === 6 ? 256 : 1024;
    const total = this.t2DivAcc + cpuCycles;
    const ticks = Math.floor(total / div);
    this.t2DivAcc = total % div;
    if (ticks === 0) return;

    const wgm = ((this.tccr2b & 0x08) >> 1) | (this.tccr2a & 0x03);
    const comA = (this.tccr2a >> 6) & 0x03;
    const comB = (this.tccr2a >> 4) & 0x03;

    for (let i = 0; i < ticks; i++) {
      if (wgm === 3 || wgm === 7) {
        const top = wgm === 7 ? this.ocr2a : 0xff;
        if (this.tcnt2 >= top) {
          this.tcnt2 = 0;
          this.tifr2 |= 0x01;
          if (comA === 2) this.oc2aLevel = this.ocr2a > 0;
          else if (comA === 3) this.oc2aLevel = this.ocr2a === 0;
          if (comB === 2) this.oc2bLevel = this.ocr2b > 0;
          else if (comB === 3) this.oc2bLevel = this.ocr2b === 0;
        } else {
          this.tcnt2 = (this.tcnt2 + 1) & 0xff;
          if (this.tcnt2 === this.ocr2a) {
            this.tifr2 |= 0x02;
            if (comA === 2) this.oc2aLevel = false;
            else if (comA === 3) this.oc2aLevel = true;
          }
          if (this.tcnt2 === this.ocr2b) {
            this.tifr2 |= 0x04;
            if (comB === 2) this.oc2bLevel = false;
            else if (comB === 3) this.oc2bLevel = true;
          }
        }
      } else if (wgm === 2) {
        if (this.tcnt2 === this.ocr2a) {
          this.tcnt2 = 0;
          this.tifr2 |= 0x02;
          this.oc2aLevel = applyNonPwmCom(this.oc2aLevel, comA);
        } else {
          this.tcnt2 = (this.tcnt2 + 1) & 0xff;
          if (this.tcnt2 === this.ocr2a) {
            this.tifr2 |= 0x02;
            this.oc2aLevel = applyNonPwmCom(this.oc2aLevel, comA);
          }
        }
        if (this.tcnt2 === this.ocr2b) {
          this.tifr2 |= 0x04;
          this.oc2bLevel = applyNonPwmCom(this.oc2bLevel, comB);
        }
      } else {
        this.tcnt2 = (this.tcnt2 + 1) & 0xff;
        if (this.tcnt2 === this.ocr2a) {
          this.tifr2 |= 0x02;
          this.oc2aLevel = applyNonPwmCom(this.oc2aLevel, comA);
        }
        if (this.tcnt2 === this.ocr2b) {
          this.tifr2 |= 0x04;
          this.oc2bLevel = applyNonPwmCom(this.oc2bLevel, comB);
        }
        if (this.tcnt2 === 0) this.tifr2 |= 0x01;
      }
    }
  }

  takePendingIrq(): IrqVector | null {
    if ((this.eimsk & 0x01) !== 0) {
      const isc0 = this.eicra & 0x03;
      if (isc0 === 0 && (this.pindIn & 0x04) === 0) return IrqVector.Int0;
      if (isc0 !== 0 && (this.eifr & 0x01) !== 0) {
        this.eifr &= ~0x01;
        return IrqVector.Int0;
      }
    }
    if ((this.eimsk & 0x02) !== 0) {
      const isc1 = (this.eicra >> 2) & 0x03;
      if (isc1 === 0 && (this.pindIn & 0x08) === 0) return IrqVector.Int1;
      if (isc1 !== 0 && (this.eifr & 0x02) !== 0) {
        this.eifr &= ~0x02;
        return IrqVector.Int1;
      }
    }
    if ((this.pcicr & 0x01) !== 0 && (this.pcifr & 0x01) !== 0) {
      this.pcifr &= ~0x01;
      return IrqVector.PcInt0;
    }
    if ((this.pcicr & 0x02) !== 0 && (this.pcifr & 0x02) !== 0) {
      this.pcifr &= ~0x02;
      return IrqVector.PcInt1;
    }
    if ((this.pcicr & 0x04) !== 0 && (this.pcifr & 0x04) !== 0) {
      this.pcifr &= ~0x04;
      return IrqVector.PcInt2;
    }
    if ((this.timsk2 & 0x02) !== 0 && (this.tifr2 & 0x02) !== 0) {
      this.tifr2 &= ~0x02;
      return IrqVector.Timer2CompA;
    }
    if ((this.timsk2 & 0x04) !== 0 && (this.tifr2 & 0x04) !== 0) {
      this.tifr2 &= ~0x04;
      return IrqVector.Timer2CompB;
    }
    if ((this.timsk2 & 0x01) !== 0 && (this.tifr2 & 0x01) !== 0) {
      this.tifr2 &= ~0x01;
      return IrqVector.Timer2Ovf;
    }
    if ((this.timsk1 & 0x02) !== 0 && (this.tifr1 & 0x02) !== 0) {
      this.tifr1 &= ~0x02;
      return IrqVector.Timer1CompA;
    }
    if ((this.timsk1 & 0x04) !== 0 && (this.tifr1 & 0x04) !== 0) {
      this.tifr1 &= ~0x04;
      return IrqVector.Timer1CompB;
    }
    if ((this.timsk1 & 0x01) !== 0 && (this.tifr1 & 0x01) !== 0) {
      this.tifr1 &= ~0x01;
      return IrqVector.Timer1Ovf;
    }
    if ((this.timsk0 & 0x02) !== 0 && (this.tifr0 & 0x02) !== 0) {
      this.tifr0 &= ~0x02;
      return IrqVector.Timer0CompA;
    }
    if ((this.timsk0 & 0x04) !== 0 && (this.tifr0 & 0x04) !== 0) {
      this.tifr0 &= ~0x04;
      return IrqVector.Timer0CompB;
    }
    if ((this.timsk0 & 0x01) !== 0 && (this.tifr0 & 0x01) !== 0) {
      this.tifr0 &= ~0x01;
      return IrqVector.Timer0Ovf;
    }
    if ((this.ucsr0b & 0x80) !== 0 && (this.ucsr0a & 0x80) !== 0) return IrqVector.UsartRx;
    if ((this.ucsr0b & 0x20) !== 0 && (this.ucsr0a & 0x20) !== 0) return IrqVector.UsartUdre;
    if ((this.ucsr0b & 0x40) !== 0 && (this.ucsr0a & 0x40) !== 0) {
      this.ucsr0a &= ~0x40;
      return IrqVector.UsartTx;
    }
    if ((this.adcsra & 0x08) !== 0 && (this.adcsra & 0x10) !== 0) {
      this.adcsra &= ~0x10;
      return IrqVector.Adc;
    }
    return null;
  }
}

// -----------------------------------------------------------------------------
// ATmega328P CPU Core
// -----------------------------------------------------------------------------
export class Atmega328pCpu {
  r = new Uint8Array(32);
  pc = 0;
  sp = 0x08ff;
  sreg = 0;
  flash = new Uint16Array(FLASH_WORDS);
  sram = new Uint8Array(SRAM_SIZE);
  eeprom = new Uint8Array(EEPROM_SIZE);
  peripherals = new AtmegaPeripherals();
  cycles = 0;
  sleeping = false;
  stoppedOnErased = true;
  firmwareLabel = 'Blank Flash';
  firmwareWords = 0;

  constructor() {
    this.flash.fill(0xffff);
    this.eeprom.fill(0xff);
  }

  loadFirmware(img: FirmwareImage): void {
    this.flash.fill(0xffff);
    this.flash.set(img.flashWords.subarray(0, FLASH_WORDS));
    this.eeprom.set(img.eeprom.subarray(0, EEPROM_SIZE));
    this.firmwareLabel = img.label;
    this.firmwareWords = img.programmedWords;
    this.reset();
    this.pc = img.entryPc & 0x3fff;
  }

  reset(): void {
    this.r.fill(0);
    this.pc = 0;
    this.sp = 0x08ff;
    this.sreg = 0;
    this.sram.fill(0);
    this.cycles = 0;
    this.sleeping = false;
    this.stoppedOnErased = this.firmwareWords === 0;
    this.peripherals.reset();
  }

  private setSregBit(bit: number, val: boolean): void {
    if (val) this.sreg |= 1 << bit;
    else this.sreg &= ~(1 << bit);
  }

  readData(addr: number): number {
    const a = addr & 0xffff;
    if (a < 0x20) return this.r[a];
    if (a === REG.SPL) return this.sp & 0xff;
    if (a === REG.SPH) return (this.sp >> 8) & 0xff;
    if (a === REG.SREG) return this.sreg;
    if (a >= 0x20 && a <= 0xff) return this.peripherals.readIo(a);
    if (a >= SRAM_START && a <= 0x08ff) return this.sram[a - SRAM_START];
    return this.sram[((a - SRAM_START) & 0x7ff) % SRAM_SIZE];
  }

  writeData(addr: number, val: number): void {
    const a = addr & 0xffff;
    const v = val & 0xff;
    if (a < 0x20) {
      this.r[a] = v;
      return;
    }
    if (a === REG.SPL) {
      this.sp = (this.sp & 0xff00) | v;
      return;
    }
    if (a === REG.SPH) {
      this.sp = (this.sp & 0x00ff) | ((v & 0x0f) << 8);
      return;
    }
    if (a === REG.SREG) {
      this.sreg = v;
      return;
    }
    if (a >= 0x20 && a <= 0xff) {
      this.peripherals.writeIo(a, v, this.eeprom);
      return;
    }
    if (a >= SRAM_START && a <= 0x08ff) {
      this.sram[a - SRAM_START] = v;
      return;
    }
    this.sram[((a - SRAM_START) & 0x7ff) % SRAM_SIZE] = v;
  }

  private pushByte(val: number): void {
    this.writeData(this.sp, val);
    this.sp = (this.sp - 1) & 0xffff;
  }

  private popByte(): number {
    this.sp = (this.sp + 1) & 0xffff;
    return this.readData(this.sp);
  }

  private pushPc(pcVal: number): void {
    this.pushByte(pcVal & 0xff);
    this.pushByte((pcVal >> 8) & 0xff);
  }

  private popPc(): number {
    const hi = this.popByte();
    const lo = this.popByte();
    return ((hi << 8) | lo) & 0x3fff;
  }

  private isTwoWordOpcode(op: number): boolean {
    return (
      (op & 0xfe0f) === 0x9000 ||
      (op & 0xfe0f) === 0x9200 ||
      (op & 0xfe0e) === 0x940c ||
      (op & 0xfe0e) === 0x940e
    );
  }

  private skipNextInstruction(): number {
    const nextOp = this.flash[this.pc & 0x3fff];
    if (this.isTwoWordOpcode(nextOp)) {
      this.pc = (this.pc + 2) & 0x3fff;
      return 3;
    }
    this.pc = (this.pc + 1) & 0x3fff;
    return 2;
  }

  runCycles(targetCycles: number): number {
    this.peripherals.beginStepWindow();
    if (this.firmwareWords === 0) {
      this.peripherals.tickCycles(targetCycles);
      this.cycles += targetCycles;
      this.peripherals.finishStepWindow();
      return targetCycles;
    }

    let executed = 0;
    while (executed < targetCycles) {
      const cyc = this.stepInstruction();
      executed += cyc;
      if (this.stoppedOnErased) {
        const rem = targetCycles - executed;
        if (rem > 0) {
          this.peripherals.tickCycles(rem);
          this.cycles += rem;
          executed += rem;
        }
        break;
      }
    }
    this.peripherals.finishStepWindow();
    return executed;
  }

  stepInstruction(): number {
    if ((this.sreg & 0x80) !== 0) {
      const vec = this.peripherals.takePendingIrq();
      if (vec !== null) {
        this.sleeping = false;
        this.sreg &= ~0x80;
        this.pushPc(this.pc);
        this.pc = (vec * 2) & 0x3fff;
        this.cycles += 4;
        this.peripherals.tickCycles(4);
        return 4;
      }
    }
    if (this.sleeping) {
      this.cycles += 1;
      this.peripherals.tickCycles(1);
      return 1;
    }
    const op = this.flash[this.pc & 0x3fff];
    if (op === 0xffff) {
      this.stoppedOnErased = true;
      this.cycles += 1;
      this.peripherals.tickCycles(1);
      return 1;
    }
    this.pc = (this.pc + 1) & 0x3fff;
    const cyc = this.execOpcode(op);
    this.cycles += cyc;
    this.peripherals.tickCycles(cyc);
    return cyc;
  }

  private aluAdd(rd: number, rr: number, carryIn: boolean): number {
    const cIn = carryIn ? 1 : 0;
    const sum = rd + rr + cIn;
    const res = sum & 0xff;
    const h = (((rd & 0x0f) + (rr & 0x0f) + cIn) & 0x10) !== 0;
    const v = (((rd ^ res) & (rr ^ res)) & 0x80) !== 0;
    const n = (res & 0x80) !== 0;
    const c = (sum & 0x100) !== 0;
    this.setSregBit(0, c);
    this.setSregBit(1, res === 0);
    this.setSregBit(2, n);
    this.setSregBit(3, v);
    this.setSregBit(4, n !== v);
    this.setSregBit(5, h);
    return res;
  }

  private aluSub(rd: number, rr: number, carryIn: boolean, keepZIfZero: boolean): number {
    const cIn = carryIn ? 1 : 0;
    const diff = rd - rr - cIn;
    const res = diff & 0xff;
    const c = diff < 0;
    const h = (((~rd & rr) | (rr & res) | (res & ~rd)) & 0x08) !== 0;
    const v = (((rd ^ rr) & (rd ^ res)) & 0x80) !== 0;
    const n = (res & 0x80) !== 0;
    const prevZ = (this.sreg & 0x02) !== 0;
    const z = res !== 0 ? false : keepZIfZero ? prevZ : true;
    this.setSregBit(0, c);
    this.setSregBit(1, z);
    this.setSregBit(2, n);
    this.setSregBit(3, v);
    this.setSregBit(4, n !== v);
    this.setSregBit(5, h);
    return res;
  }

  private updateLogicFlags(res: number): void {
    const n = (res & 0x80) !== 0;
    this.setSregBit(1, res === 0);
    this.setSregBit(2, n);
    this.setSregBit(3, false);
    this.setSregBit(4, n);
  }

  private execOpcode(op: number): number {
    const top4 = op & 0xf000;
    if (top4 === 0x0000) {
      const grp = op & 0xfc00;
      if (grp === 0x0000) {
        if (op === 0x0000) return 1;
        if ((op & 0xff00) === 0x0100) {
          const d = ((op >> 4) & 0x0f) * 2;
          const r = (op & 0x0f) * 2;
          this.r[d] = this.r[r];
          this.r[d + 1] = this.r[r + 1];
          return 1;
        }
        return 1;
      }
      const d = (op >> 4) & 0x1f;
      const r = ((op >> 5) & 0x10) | (op & 0x0f);
      if (grp === 0x0400) {
        this.aluSub(this.r[d], this.r[r], (this.sreg & 1) !== 0, true);
        return 1;
      }
      if (grp === 0x0800) {
        this.r[d] = this.aluSub(this.r[d], this.r[r], (this.sreg & 1) !== 0, true);
        return 1;
      }
      this.r[d] = this.aluAdd(this.r[d], this.r[r], false);
      return 1;
    }
    if (top4 === 0x1000) {
      const grp = op & 0xfc00;
      const d = (op >> 4) & 0x1f;
      const r = ((op >> 5) & 0x10) | (op & 0x0f);
      if (grp === 0x1000) return this.r[d] === this.r[r] ? this.skipNextInstruction() : 1;
      if (grp === 0x1400) {
        this.aluSub(this.r[d], this.r[r], false, false);
        return 1;
      }
      if (grp === 0x1800) {
        this.r[d] = this.aluSub(this.r[d], this.r[r], false, false);
        return 1;
      }
      this.r[d] = this.aluAdd(this.r[d], this.r[r], (this.sreg & 1) !== 0);
      return 1;
    }
    if (top4 === 0x2000) {
      const grp = op & 0xfc00;
      const d = (op >> 4) & 0x1f;
      const r = ((op >> 5) & 0x10) | (op & 0x0f);
      if (grp === 0x2000) {
        const res = this.r[d] & this.r[r];
        this.r[d] = res;
        this.updateLogicFlags(res);
      } else if (grp === 0x2400) {
        const res = this.r[d] ^ this.r[r];
        this.r[d] = res;
        this.updateLogicFlags(res);
      } else if (grp === 0x2800) {
        const res = this.r[d] | this.r[r];
        this.r[d] = res;
        this.updateLogicFlags(res);
      } else {
        this.r[d] = this.r[r];
      }
      return 1;
    }
    if (top4 === 0x3000) {
      const d = 16 + ((op >> 4) & 0x0f);
      const k = ((op >> 4) & 0xf0) | (op & 0x0f);
      this.aluSub(this.r[d], k, false, false);
      return 1;
    }
    if (top4 === 0x4000) {
      const d = 16 + ((op >> 4) & 0x0f);
      const k = ((op >> 4) & 0xf0) | (op & 0x0f);
      this.r[d] = this.aluSub(this.r[d], k, (this.sreg & 1) !== 0, true);
      return 1;
    }
    if (top4 === 0x5000) {
      const d = 16 + ((op >> 4) & 0x0f);
      const k = ((op >> 4) & 0xf0) | (op & 0x0f);
      this.r[d] = this.aluSub(this.r[d], k, false, false);
      return 1;
    }
    if (top4 === 0x6000) {
      const d = 16 + ((op >> 4) & 0x0f);
      const k = ((op >> 4) & 0xf0) | (op & 0x0f);
      const res = this.r[d] | k;
      this.r[d] = res;
      this.updateLogicFlags(res);
      return 1;
    }
    if (top4 === 0x7000) {
      const d = 16 + ((op >> 4) & 0x0f);
      const k = ((op >> 4) & 0xf0) | (op & 0x0f);
      const res = this.r[d] & k;
      this.r[d] = res;
      this.updateLogicFlags(res);
      return 1;
    }
    if (top4 === 0x8000 || top4 === 0xa000) {
      const q = ((op & 0x2000) >> 8) | ((op & 0x0c00) >> 7) | (op & 0x0007);
      const d = (op >> 4) & 0x1f;
      const base = (op & 0x0008) !== 0 ? 28 : 30;
      const addr = ((this.r[base] | (this.r[base + 1] << 8)) + q) & 0xffff;
      if ((op & 0x0200) !== 0) this.writeData(addr, this.r[d]);
      else this.r[d] = this.readData(addr);
      return 2;
    }
    if (top4 === 0x9000) {
      if ((op & 0xfc00) === 0x9000) {
        const d = (op >> 4) & 0x1f;
        const isStore = (op & 0x0200) !== 0;
        const sub = op & 0x000f;
        if (sub === 0) {
          const addr = this.flash[this.pc & 0x3fff];
          this.pc = (this.pc + 1) & 0x3fff;
          if (isStore) this.writeData(addr, this.r[d]);
          else this.r[d] = this.readData(addr);
          return 2;
        }
        if (sub === 0x0f) {
          if (isStore) this.pushByte(this.r[d]);
          else this.r[d] = this.popByte();
          return 2;
        }
        const z = this.r[30] | (this.r[31] << 8);
        if (!isStore && (sub === 4 || sub === 5 || sub === 6 || sub === 7)) {
          const word = this.flash[(z >> 1) & 0x3fff];
          this.r[d] = (z & 1) === 0 ? word & 0xff : (word >> 8) & 0xff;
          if (sub === 5 || sub === 7) {
            const nz = (z + 1) & 0xffff;
            this.r[30] = nz & 0xff;
            this.r[31] = (nz >> 8) & 0xff;
          }
          return 3;
        }
        if (sub === 1 || sub === 2) {
          const nz = sub === 2 ? (z - 1) & 0xffff : z;
          if (sub === 2) {
            this.r[30] = nz & 0xff;
            this.r[31] = (nz >> 8) & 0xff;
          }
          if (isStore) this.writeData(nz, this.r[d]);
          else this.r[d] = this.readData(nz);
          if (sub === 1) {
            const nextZ = (z + 1) & 0xffff;
            this.r[30] = nextZ & 0xff;
            this.r[31] = (nextZ >> 8) & 0xff;
          }
          return 2;
        }
        return 2;
      }
      if ((op & 0xfe00) === 0x9400) {
        if ((op & 0x000e) === 0x000c) {
          this.pc = this.flash[this.pc & 0x3fff] & 0x3fff;
          return 3;
        }
        if ((op & 0x000e) === 0x000e) {
          const target = this.flash[this.pc & 0x3fff];
          this.pushPc((this.pc + 1) & 0x3fff);
          this.pc = target & 0x3fff;
          return 4;
        }
        if (op === 0x9409) {
          this.pc = (this.r[30] | (this.r[31] << 8)) & 0x3fff;
          return 2;
        }
        if (op === 0x9509) {
          this.pushPc(this.pc);
          this.pc = (this.r[30] | (this.r[31] << 8)) & 0x3fff;
          return 3;
        }
        if (op === 0x9508) {
          this.pc = this.popPc();
          return 4;
        }
        if (op === 0x9518) {
          this.pc = this.popPc();
          this.sreg |= 0x80;
          return 4;
        }
        if (op === 0x9588) {
          if ((this.peripherals.smcr & 0x01) !== 0) this.sleeping = true;
          return 1;
        }
        if ((op & 0xff0f) === 0x9408) {
          this.setSregBit((op >> 4) & 0x07, (op & 0x0080) === 0);
          return 1;
        }
        const d = (op >> 4) & 0x1f;
        const val = this.r[d];
        const low = op & 0x000f;
        if (low === 0x0) {
          const res = (~val) & 0xff;
          this.r[d] = res;
          this.updateLogicFlags(res);
          this.setSregBit(0, true);
        } else if (low === 0x1) {
          this.r[d] = this.aluSub(0, val, false, false);
        } else if (low === 0x2) {
          this.r[d] = ((val << 4) | (val >> 4)) & 0xff;
        } else if (low === 0x3) {
          const res = (val + 1) & 0xff;
          this.r[d] = res;
          const v = val === 0x7f;
          const n = (res & 0x80) !== 0;
          this.setSregBit(1, res === 0);
          this.setSregBit(2, n);
          this.setSregBit(3, v);
          this.setSregBit(4, n !== v);
        } else if (low === 0x6) {
          const c = (val & 1) !== 0;
          const res = val >> 1;
          this.r[d] = res;
          this.setSregBit(0, c);
          this.setSregBit(1, res === 0);
          this.setSregBit(2, false);
          this.setSregBit(3, c);
          this.setSregBit(4, c);
        } else if (low === 0xa) {
          const res = (val - 1) & 0xff;
          this.r[d] = res;
          const v = val === 0x80;
          const n = (res & 0x80) !== 0;
          this.setSregBit(1, res === 0);
          this.setSregBit(2, n);
          this.setSregBit(3, v);
          this.setSregBit(4, n !== v);
        }
        return 1;
      }
      if ((op & 0xfc00) === 0x9800) {
        const addr = 0x20 + ((op >> 3) & 0x1f);
        const mask = 1 << (op & 7);
        const mode = (op >> 8) & 3;
        if (mode === 0) {
          this.writeData(addr, this.readData(addr) & ~mask);
          return 2;
        }
        if (mode === 1) {
          return (this.readData(addr) & mask) === 0 ? this.skipNextInstruction() : 1;
        }
        if (mode === 2) {
          this.writeData(addr, this.readData(addr) | mask);
          return 2;
        }
        return (this.readData(addr) & mask) !== 0 ? this.skipNextInstruction() : 1;
      }
      if ((op & 0xfc00) === 0x9c00) {
        const d = (op >> 4) & 0x1f;
        const r = ((op >> 5) & 0x10) | (op & 0x0f);
        const p = this.r[d] * this.r[r];
        this.r[0] = p & 0xff;
        this.r[1] = (p >> 8) & 0xff;
        this.setSregBit(0, (p & 0x8000) !== 0);
        this.setSregBit(1, p === 0);
        return 2;
      }
      return 1;
    }
    if (top4 === 0xb000) {
      const a = 0x20 + (((op >> 5) & 0x30) | (op & 0x0f));
      const regIdx = (op >> 4) & 0x1f;
      if ((op & 0x0800) !== 0) this.writeData(a, this.r[regIdx]);
      else this.r[regIdx] = this.readData(a);
      return 1;
    }
    if (top4 === 0xc000) {
      let k = op & 0x0fff;
      if (k & 0x0800) k -= 0x1000;
      this.pc = (this.pc + k) & 0x3fff;
      return 2;
    }
    if (top4 === 0xd000) {
      let k = op & 0x0fff;
      if (k & 0x0800) k -= 0x1000;
      this.pushPc(this.pc);
      this.pc = (this.pc + k) & 0x3fff;
      return 3;
    }
    if (top4 === 0xe000) {
      const d = 16 + ((op >> 4) & 0x0f);
      const k = ((op >> 4) & 0xf0) | (op & 0x0f);
      this.r[d] = k;
      return 1;
    }
    if (top4 === 0xf000) {
      if ((op & 0xf800) === 0xf000) {
        const bit = op & 0x07;
        const isBrbc = (op & 0x0400) !== 0;
        const bitSet = (this.sreg & (1 << bit)) !== 0;
        if (isBrbc ? !bitSet : bitSet) {
          let k = (op >> 3) & 0x7f;
          if (k & 0x40) k -= 0x80;
          this.pc = (this.pc + k) & 0x3fff;
          return 2;
        }
        return 1;
      }
      const regIdx = (op >> 4) & 0x1f;
      const mask = 1 << (op & 0x07);
      const sub = (op >> 9) & 3;
      if (sub === 0) {
        if ((this.sreg & 0x40) !== 0) this.r[regIdx] |= mask;
        else this.r[regIdx] &= ~mask;
        return 1;
      }
      if (sub === 1) {
        this.setSregBit(6, (this.r[regIdx] & mask) !== 0);
        return 1;
      }
      if (sub === 2) {
        return (this.r[regIdx] & mask) === 0 ? this.skipNextInstruction() : 1;
      }
      return (this.r[regIdx] & mask) !== 0 ? this.skipNextInstruction() : 1;
    }
    return 1;
  }
}

// -----------------------------------------------------------------------------
// Official Built-in Examples (matching src/sim/avr/examples.rs)
// -----------------------------------------------------------------------------
export interface ArduinoExampleSketch {
  id: string;
  title: string;
  summary: string;
  cppSource: string;
  hexBuilder: () => FirmwareImage;
}

export function buildBlinkD13Firmware(): FirmwareImage {
  const a = new AvrAsm();
  a.ldi(16, 0xff);
  a.out(0x3d, 16);
  a.ldi(16, 0x08);
  a.out(0x3e, 16);
  a.sbi(0x04, 5); // DDRB bit 5
  a.sbi(0x05, 5); // PORTB bit 5 ON initially
  a.label('loop');
  a.rcall('delay_50ms');
  a.ldi(16, 0x20);
  a.out(0x03, 16); // PINB write toggles PORTB5
  a.rjmp('loop');
  a.label('delay_50ms');
  a.ldi(19, 65);
  a.label('d_outer');
  a.ldi(18, 16);
  a.label('d_mid');
  a.ldi(17, 255);
  a.label('d_inner');
  a.dec(17);
  a.brne('d_inner');
  a.dec(18);
  a.brne('d_mid');
  a.dec(19);
  a.brne('d_outer');
  a.ret();
  return a.finish('Blink D13 (ATmega328P)');
}

export function buildPwmFadeD9Firmware(): FirmwareImage {
  const a = new AvrAsm();
  a.ldi(16, 0xff);
  a.out(0x3d, 16);
  a.ldi(16, 0x08);
  a.out(0x3e, 16);
  a.sbi(0x04, 1); // D9 output
  a.ldi(16, 0x81);
  a.sts(REG.TCCR1A, 16);
  a.ldi(16, 0x0a);
  a.sts(REG.TCCR1B, 16);
  a.ldi(20, 0x40);
  a.label('fade_loop');
  a.ldi(16, 0x00);
  a.sts(REG.OCR1AH, 16);
  a.sts(REG.OCR1AL, 20);
  a.ldi(19, 13);
  a.label('d_out');
  a.ldi(18, 255);
  a.label('d_in');
  a.dec(18);
  a.brne('d_in');
  a.dec(19);
  a.brne('d_out');
  a.ldi(16, 16);
  a.add(20, 16);
  a.rjmp('fade_loop');
  return a.finish('PWM Fade D9 (Timer1 OC1A)');
}

export function buildAdcThresholdFirmware(): FirmwareImage {
  const a = new AvrAsm();
  a.ldi(16, 0xff);
  a.out(0x3d, 16);
  a.ldi(16, 0x08);
  a.out(0x3e, 16);
  a.sbi(0x04, 5);
  a.ldi(16, 103);
  a.sts(REG.UBRR0L, 16);
  a.ldi(16, 0x08);
  a.sts(REG.UCSR0B, 16);
  a.ldi(16, 0x40);
  a.sts(REG.ADMUX, 16);
  a.ldi(16, 0x87);
  a.sts(REG.ADCSRA, 16);
  a.label('sample_loop');
  a.ldi(16, 0xc7);
  a.sts(REG.ADCSRA, 16);
  a.label('wait_adc');
  a.lds(16, REG.ADCSRA);
  a.sbrc(16, 6);
  a.rjmp('wait_adc');
  a.lds(17, REG.ADCL);
  a.lds(18, REG.ADCH);
  a.cpi(18, 2);
  a.brlo('below_half');
  a.sbi(0x05, 5);
  a.ldi(19, 72); // 'H'
  a.rjmp('tx_char');
  a.label('below_half');
  a.cbi(0x05, 5);
  a.ldi(19, 76); // 'L'
  a.label('tx_char');
  a.lds(16, REG.UCSR0A);
  a.sbrs(16, 5);
  a.rjmp('tx_char');
  a.sts(REG.UDR0, 19);
  a.label('tx_nl');
  a.lds(16, REG.UCSR0A);
  a.sbrs(16, 5);
  a.rjmp('tx_nl');
  a.ldi(16, 10);
  a.sts(REG.UDR0, 16);
  a.ldi(20, 200);
  a.label('wait_10ms');
  a.ldi(21, 255);
  a.label('w_in');
  a.dec(21);
  a.brne('w_in');
  a.dec(20);
  a.brne('wait_10ms');
  a.rjmp('sample_loop');
  return a.finish('ADC0 Threshold (A0 -> D13 + UART)');
}

export function buildUartEchoFirmware(): FirmwareImage {
  const a = new AvrAsm();
  a.ldi(16, 0xff);
  a.out(0x3d, 16);
  a.ldi(16, 0x08);
  a.out(0x3e, 16);
  a.ldi(16, 103);
  a.sts(REG.UBRR0L, 16);
  a.ldi(16, 0x18);
  a.sts(REG.UCSR0B, 16);
  a.ldi(17, 79); // 'O'
  a.rcall('tx_byte');
  a.ldi(17, 75); // 'K'
  a.rcall('tx_byte');
  a.ldi(17, 10); // '\n'
  a.rcall('tx_byte');
  a.label('echo_loop');
  a.lds(16, REG.UCSR0A);
  a.sbrs(16, 7);
  a.rjmp('echo_loop');
  a.lds(17, REG.UDR0);
  a.rcall('tx_byte');
  a.rjmp('echo_loop');
  a.label('tx_byte');
  a.lds(16, REG.UCSR0A);
  a.sbrs(16, 5);
  a.rjmp('tx_byte');
  a.sts(REG.UDR0, 17);
  a.ret();
  return a.finish('UART Echo @ 9600 baud');
}

export const ARDUINO_EXAMPLES: ArduinoExampleSketch[] = [
  {
    id: 'blink_d13',
    title: 'Blink (D13 / Onboard LED)',
    summary: 'ATmega328P PB5 (D13) 10 Hz / 100 ms blink binary.',
    cppSource: `// Arduino Uno R3 Blink (ATmega328P PB5 / D13)
void setup() {
  pinMode(13, OUTPUT);
}

void loop() {
  digitalWrite(13, HIGH);
  delay(50);
  digitalWrite(13, LOW);
  delay(50);
}`,
    hexBuilder: buildBlinkD13Firmware,
  },
  {
    id: 'pwm_fade_d9',
    title: 'PWM Fade (D9 / OC1A)',
    summary: 'Hardware Timer1 Fast PWM 8-bit on D9 sweeping duty cycle via OCR1AL.',
    cppSource: `// Hardware Timer1 Fast PWM Sweep on D9 (PB1 / OC1A)
void setup() {
  pinMode(9, OUTPUT);
}

void loop() {
  for (int v = 0; v < 255; v += 8) {
    analogWrite(9, v);
    delay(20);
  }
}`,
    hexBuilder: buildPwmFadeD9Firmware,
  },
  {
    id: 'adc_threshold_serial',
    title: 'Analog Read (A0 -> D13 + Serial)',
    summary: '10-bit ADC channel 0 samples A0 vs AVCC; lights D13 above 2.5 V and writes USART0.',
    cppSource: `// ADC A0 Threshold -> D13 + USART0 9600 baud
void setup() {
  pinMode(13, OUTPUT);
  Serial.begin(9600);
}

void loop() {
  int val = analogRead(A0);
  digitalWrite(13, val >= 512 ? HIGH : LOW);
  Serial.println(val >= 512 ? "H" : "L");
  delay(50);
}`,
    hexBuilder: buildAdcThresholdFirmware,
  },
  {
    id: 'uart_echo',
    title: "UART Serial Hello & Echo",
    summary: "Initializes USART0 @ 9600 baud (UBRR0=103), sends 'OK\\n', and echoes RX bytes.",
    cppSource: `// USART0 9600 baud Hello + Echo
void setup() {
  Serial.begin(9600);
  Serial.println("OK");
}

void loop() {
  if (Serial.available()) {
    Serial.write(Serial.read());
  }
}`,
    hexBuilder: buildUartEchoFirmware,
  },
];

// -----------------------------------------------------------------------------
// Structured Arduino C++ Subset Compiler -> ATmega328P Machine Code
// Supports user sketches (pinMode, digitalWrite, digitalRead, analogWrite,
// analogRead, delay, Serial.begin/print/println/write/available/read, if/else, for)
// -----------------------------------------------------------------------------
function pinMapping(pin: number): { ddr: number; port: number; pinIn: number; bit: number } {
  if (pin >= 0 && pin <= 7) return { ddr: REG.DDRD, port: REG.PORTD, pinIn: REG.PIND, bit: pin };
  if (pin >= 8 && pin <= 13) return { ddr: REG.DDRB, port: REG.PORTB, pinIn: REG.PINB, bit: pin - 8 };
  return { ddr: REG.DDRC, port: REG.PORTC, pinIn: REG.PINC, bit: Math.max(0, Math.min(5, pin - 14)) };
}

function stripCppComments(src: string): string {
  return src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
}

function extractFunctionBody(src: string, fnName: string): string {
  const re = new RegExp(`void\\s+${fnName}\\s*\\([^)]*\\)\\s*\\{`);
  const m = re.exec(src);
  if (!m) return '';
  let idx = m.index + m[0].length;
  let depth = 1;
  const start = idx;
  while (idx < src.length && depth > 0) {
    if (src[idx] === '{') depth++;
    else if (src[idx] === '}') depth--;
    idx++;
  }
  return src.slice(start, idx - 1);
}

interface CompilerCtx {
  asm: AvrAsm;
  vars: Map<string, number>; // varName -> 16-bit SRAM address (0x0200+)
  nextSram: number;
  constants: Map<string, number>;
  labelSeq: number;
  needsDelay: boolean;
  needsTx: boolean;
  needsAdc: boolean;
}

function resolvePinExpr(raw: string, ctx: CompilerCtx): number | null {
  const s = raw.trim();
  if (/^A([0-5])$/i.test(s)) return 14 + Number(s.slice(1));
  if (/^\d+$/.test(s)) return Number(s);
  if (ctx.constants.has(s)) return ctx.constants.get(s)!;
  return null;
}

function emitLoadByteInto(asm: AvrAsm, ctx: CompilerCtx, exprRaw: string, reg: number): void {
  const e = exprRaw.trim();
  if (e === 'HIGH' || e === 'true') {
    asm.ldi(reg, 1);
    return;
  }
  if (e === 'LOW' || e === 'false') {
    asm.ldi(reg, 0);
    return;
  }
  if (/^'(.|\\n|\\r|\\t)'$/.test(e)) {
    const ch = e === "'\\n'" ? 10 : e === "'\\r'" ? 13 : e === "'\\t'" ? 9 : e.charCodeAt(1);
    asm.ldi(reg, ch);
    return;
  }
  if (/^\d+$/.test(e)) {
    asm.ldi(reg, Number(e) & 0xff);
    return;
  }
  if (e.startsWith('0x') || e.startsWith('0X')) {
    asm.ldi(reg, parseInt(e, 16) & 0xff);
    return;
  }
  if (ctx.constants.has(e)) {
    asm.ldi(reg, ctx.constants.get(e)! & 0xff);
    return;
  }
  if (ctx.vars.has(e)) {
    asm.lds(reg, ctx.vars.get(e)!);
    return;
  }
  const dg = /^digitalRead\(([^)]+)\)$/.exec(e);
  if (dg) {
    const p = resolvePinExpr(dg[1], ctx);
    if (p !== null) {
      const m = pinMapping(p);
      asm.in_(16, m.pinIn - 0x20);
      asm.ldi(reg, 0);
      asm.sbrc(16, m.bit);
      asm.ldi(reg, 1);
      return;
    }
  }
  const ar = /^analogRead\(([^)]+)\)$/.exec(e);
  if (ar) {
    ctx.needsAdc = true;
    const p = resolvePinExpr(ar[1], ctx);
    const ch = p !== null && p >= 14 ? p - 14 : 0;
    asm.ldi(16, 0x40 | (ch & 0x07));
    asm.sts(REG.ADMUX, 16);
    asm.rcall('__rt_adc_read'); // leaves ADCL in r24, ADCH in r25
    asm.mov(reg, 24);
    return;
  }
  if (e === 'Serial.read()') {
    const lbl = `__rx_ok_${ctx.labelSeq++}`;
    asm.lds(reg, REG.UDR0);
    asm.jmp(lbl);
    asm.label(lbl);
    return;
  }
  // Ternary cond ? a : b
  const qIdx = e.indexOf('?');
  const cIdx = e.indexOf(':');
  if (qIdx > 0 && cIdx > qIdx) {
    const condStr = e.slice(0, qIdx).trim();
    const tStr = e.slice(qIdx + 1, cIdx).trim();
    const fStr = e.slice(cIdx + 1).trim();
    const lblFalse = `__tern_f_${ctx.labelSeq++}`;
    const lblEnd = `__tern_e_${ctx.labelSeq++}`;
    emitBranchIfFalse(asm, ctx, condStr, lblFalse);
    emitLoadByteInto(asm, ctx, tStr, reg);
    asm.rjmp(lblEnd);
    asm.label(lblFalse);
    emitLoadByteInto(asm, ctx, fStr, reg);
    asm.label(lblEnd);
    return;
  }
  asm.ldi(reg, 0);
}

function emitBranchIfFalse(asm: AvrAsm, ctx: CompilerCtx, condRaw: string, falseLbl: string): void {
  const c = condRaw.trim();
  if (c === 'Serial.available()') {
    asm.lds(16, REG.UCSR0A);
    asm.sbrs(16, 7);
    asm.jmp(falseLbl);
    return;
  }
  const cmpMatch = /^(.+?)\s*(>=|<=|==|!=|>|<)\s*(.+)$/.exec(c);
  if (cmpMatch) {
    const lhs = cmpMatch[1].trim();
    const op = cmpMatch[2];
    const rhs = cmpMatch[3].trim();
    const varAddr = ctx.vars.get(lhs);
    if (varAddr !== undefined && /^\d+$/.test(rhs)) {
      const target = Number(rhs);
      asm.lds(16, varAddr); // lo
      asm.lds(17, varAddr + 1); // hi
      asm.ldi(18, target & 0xff);
      asm.ldi(19, (target >> 8) & 0xff);
      asm.cp(16, 18);
      asm.cpc(17, 19);
      const okLbl = `__cmp_ok_${ctx.labelSeq++}`;
      if (op === '>=') asm.brge(okLbl);
      else if (op === '<') asm.brlt(okLbl);
      else if (op === '==') asm.breq(okLbl);
      else if (op === '!=') asm.brne(okLbl);
      else if (op === '>') {
        asm.breq(falseLbl);
        asm.brge(okLbl);
      } else {
        asm.brlt(okLbl);
        asm.breq(okLbl);
      }
      asm.jmp(falseLbl);
      asm.label(okLbl);
      return;
    }
  }
  emitLoadByteInto(asm, ctx, c, 16);
  asm.cpi(16, 0);
  const nzLbl = `__nz_${ctx.labelSeq++}`;
  asm.brne(nzLbl);
  asm.jmp(falseLbl);
  asm.label(nzLbl);
}

function splitStatements(block: string): string[] {
  const out: string[] = [];
  let cur = '';
  let depth = 0;
  let inStr = false;
  for (let i = 0; i < block.length; i++) {
    const ch = block[i];
    if (ch === '"' && block[i - 1] !== '\\') inStr = !inStr;
    if (!inStr) {
      if (ch === '{' || ch === '(') depth++;
      else if (ch === '}' || ch === ')') depth = Math.max(0, depth - 1);
      if (ch === ';' && depth === 0) {
        const t = cur.trim();
        if (t) out.push(t);
        cur = '';
        continue;
      }
      if (ch === '}' && depth === 0) {
        cur += ch;
        const t = cur.trim();
        if (t) out.push(t);
        cur = '';
        continue;
      }
    }
    cur += ch;
  }
  if (cur.trim()) out.push(cur.trim());
  return out;
}

function emitStatements(asm: AvrAsm, ctx: CompilerCtx, block: string): void {
  const stmts = splitStatements(block);
  for (const s of stmts) {
    const stmt = s.trim();
    if (!stmt) continue;

    // Variable declaration: int x = expr;
    const varDecl = /^(?:int|uint8_t|byte|bool|long)\s+([a-zA-Z_]\w*)\s*=\s*([\s\S]+)$/.exec(stmt);
    if (varDecl) {
      const name = varDecl[1];
      const rhs = varDecl[2].trim();
      let addr = ctx.vars.get(name);
      if (addr === undefined) {
        addr = ctx.nextSram;
        ctx.nextSram += 2;
        ctx.vars.set(name, addr);
      }
      const ar = /^analogRead\(([^)]+)\)$/.exec(rhs);
      if (ar) {
        ctx.needsAdc = true;
        const p = resolvePinExpr(ar[1], ctx);
        const ch = p !== null && p >= 14 ? p - 14 : 0;
        asm.ldi(16, 0x40 | (ch & 0x07));
        asm.sts(REG.ADMUX, 16);
        asm.rcall('__rt_adc_read');
        asm.sts(addr, 24);
        asm.sts(addr + 1, 25);
      } else {
        emitLoadByteInto(asm, ctx, rhs, 16);
        asm.sts(addr, 16);
        asm.ldi(17, 0);
        asm.sts(addr + 1, 17);
      }
      continue;
    }

    // pinMode(pin, mode)
    const pm = /^pinMode\(([^,]+),\s*([^)]+)\)$/.exec(stmt);
    if (pm) {
      const p = resolvePinExpr(pm[1], ctx);
      const mode = pm[2].trim();
      if (p !== null) {
        const m = pinMapping(p);
        if (mode === 'OUTPUT') {
          asm.sbi(m.ddr - 0x20, m.bit);
        } else if (mode === 'INPUT_PULLUP') {
          asm.cbi(m.ddr - 0x20, m.bit);
          asm.sbi(m.port - 0x20, m.bit);
        } else {
          asm.cbi(m.ddr - 0x20, m.bit);
          asm.cbi(m.port - 0x20, m.bit);
        }
      }
      continue;
    }

    // digitalWrite(pin, val)
    const dw = /^digitalWrite\(([^,]+),\s*([\s\S]+)\)$/.exec(stmt);
    if (dw) {
      const p = resolvePinExpr(dw[1], ctx);
      const val = dw[2].trim();
      if (p !== null) {
        const m = pinMapping(p);
        if (val === 'HIGH') {
          asm.sbi(m.port - 0x20, m.bit);
        } else if (val === 'LOW') {
          asm.cbi(m.port - 0x20, m.bit);
        } else {
          emitLoadByteInto(asm, ctx, val, 16);
          const lLow = `__dw_lo_${ctx.labelSeq++}`;
          const lEnd = `__dw_end_${ctx.labelSeq++}`;
          asm.cpi(16, 0);
          asm.breq(lLow);
          asm.sbi(m.port - 0x20, m.bit);
          asm.rjmp(lEnd);
          asm.label(lLow);
          asm.cbi(m.port - 0x20, m.bit);
          asm.label(lEnd);
        }
      }
      continue;
    }

    // analogWrite(pin, duty)
    const aw = /^analogWrite\(([^,]+),\s*([\s\S]+)\)$/.exec(stmt);
    if (aw) {
      const p = resolvePinExpr(aw[1], ctx);
      if (p !== null) {
        const m = pinMapping(p);
        asm.sbi(m.ddr - 0x20, m.bit);
        emitLoadByteInto(asm, ctx, aw[2], 20);
        if (p === 9 || p === 10) {
          asm.ldi(16, p === 9 ? 0x81 : 0x21);
          asm.sts(REG.TCCR1A, 16);
          asm.ldi(16, 0x0a);
          asm.sts(REG.TCCR1B, 16);
          asm.ldi(16, 0);
          asm.sts(p === 9 ? REG.OCR1AH : REG.OCR1BH, 16);
          asm.sts(p === 9 ? REG.OCR1AL : REG.OCR1BL, 20);
        } else if (p === 5 || p === 6) {
          asm.ldi(16, p === 6 ? 0x83 : 0x23);
          asm.sts(REG.TCCR0A, 16);
          asm.ldi(16, 0x03);
          asm.sts(REG.TCCR0B, 16);
          asm.sts(p === 6 ? REG.OCR0A : REG.OCR0B, 20);
        } else if (p === 3 || p === 11) {
          asm.ldi(16, p === 11 ? 0x83 : 0x23);
          asm.sts(REG.TCCR2A, 16);
          asm.ldi(16, 0x04);
          asm.sts(REG.TCCR2B, 16);
          asm.sts(p === 11 ? REG.OCR2A : REG.OCR2B, 20);
        }
      }
      continue;
    }

    // delay(ms)
    const dly = /^delay\(([^)]+)\)$/.exec(stmt);
    if (dly) {
      ctx.needsDelay = true;
      const ms = Math.max(1, Math.min(5000, Number(dly[1].trim()) || 10));
      asm.ldi(22, ms & 0xff);
      asm.ldi(23, (ms >> 8) & 0xff);
      asm.rcall('__rt_delay_ms');
      continue;
    }

    // Serial.begin(baud)
    const sb = /^Serial\.begin\(([^)]+)\)$/.exec(stmt);
    if (sb) {
      const baud = Math.max(300, Number(sb[1].trim()) || 9600);
      const ubrr = Math.max(1, Math.round(ATMEGA328P_CLOCK_HZ / (16 * baud) - 1));
      asm.ldi(16, ubrr & 0xff);
      asm.sts(REG.UBRR0L, 16);
      asm.ldi(16, (ubrr >> 8) & 0x0f);
      asm.sts(REG.UBRR0H, 16);
      asm.ldi(16, 0x18);
      asm.sts(REG.UCSR0B, 16);
      continue;
    }

    // Serial.print / println / write
    const sp = /^Serial\.(print|println|write)\(([\s\S]+)\)$/.exec(stmt);
    if (sp) {
      ctx.needsTx = true;
      const method = sp[1];
      const arg = sp[2].trim();
      const strLit = /^"([^"]*)"$/.exec(arg);
      if (strLit) {
        for (let i = 0; i < strLit[1].length; i++) {
          asm.ldi(17, strLit[1].charCodeAt(i));
          asm.rcall('__rt_tx_byte');
        }
      } else {
        // Check ternary of string literals
        const ternStr = /^(.+?)\s*\?\s*"([^"]*)"\s*:\s*"([^"]*)"$/.exec(arg);
        if (ternStr) {
          const lFalse = `__sp_f_${ctx.labelSeq++}`;
          const lEnd = `__sp_e_${ctx.labelSeq++}`;
          emitBranchIfFalse(asm, ctx, ternStr[1], lFalse);
          for (let i = 0; i < ternStr[2].length; i++) {
            asm.ldi(17, ternStr[2].charCodeAt(i));
            asm.rcall('__rt_tx_byte');
          }
          asm.rjmp(lEnd);
          asm.label(lFalse);
          for (let i = 0; i < ternStr[3].length; i++) {
            asm.ldi(17, ternStr[3].charCodeAt(i));
            asm.rcall('__rt_tx_byte');
          }
          asm.label(lEnd);
        } else {
          emitLoadByteInto(asm, ctx, arg, 17);
          asm.rcall('__rt_tx_byte');
        }
      }
      if (method === 'println') {
        asm.ldi(17, 10);
        asm.rcall('__rt_tx_byte');
      }
      continue;
    }

    // for (int v = A; v < B; v += S) { ... }
    const forM = /^for\s*\(\s*(?:int\s+)?([a-zA-Z_]\w*)\s*=\s*(\d+)\s*;\s*[a-zA-Z_]\w*\s*(<|<=)\s*(\d+)\s*;\s*[a-zA-Z_]\w*\s*(?:\+=\s*(\d+)|\+\+)\s*\)\s*\{([\s\S]*)\}$/.exec(
      stmt
    );
    if (forM) {
      const vName = forM[1];
      const startV = Number(forM[2]);
      const op = forM[3];
      const limitV = Number(forM[4]);
      const stepV = forM[5] ? Number(forM[5]) : 1;
      const body = forM[6];
      let addr = ctx.vars.get(vName);
      if (addr === undefined) {
        addr = ctx.nextSram;
        ctx.nextSram += 2;
        ctx.vars.set(vName, addr);
      }
      const lTop = `__for_t_${ctx.labelSeq++}`;
      const lDone = `__for_d_${ctx.labelSeq++}`;
      asm.ldi(16, startV & 0xff);
      asm.sts(addr, 16);
      asm.label(lTop);
      asm.lds(16, addr);
      asm.cpi(16, limitV & 0xff);
      if (op === '<') {
        asm.brlo(`__for_body_${ctx.labelSeq}`);
      } else {
        asm.breq(`__for_body_${ctx.labelSeq}`);
        asm.brlo(`__for_body_${ctx.labelSeq}`);
      }
      asm.jmp(lDone);
      asm.label(`__for_body_${ctx.labelSeq++}`);
      emitStatements(asm, ctx, body);
      asm.lds(16, addr);
      asm.ldi(17, stepV & 0xff);
      asm.add(16, 17);
      asm.sts(addr, 16);
      asm.jmp(lTop);
      asm.label(lDone);
      continue;
    }

    // if (cond) { ... }
    const ifM = /^if\s*\(([^)]+)\)\s*\{([\s\S]*)\}$/.exec(stmt);
    if (ifM) {
      const lSkip = `__if_s_${ctx.labelSeq++}`;
      emitBranchIfFalse(asm, ctx, ifM[1], lSkip);
      emitStatements(asm, ctx, ifM[2]);
      asm.label(lSkip);
      continue;
    }
  }
}

export function compileArduinoCppSketch(cppSource: string): FirmwareImage {
  const norm = cppSource.replace(/\r\n/g, '\n').trim();
  for (const ex of ARDUINO_EXAMPLES) {
    if (norm === ex.cppSource.replace(/\r\n/g, '\n').trim()) {
      return ex.hexBuilder();
    }
  }

  const stripped = stripCppComments(norm);
  const setupBody = extractFunctionBody(stripped, 'setup');
  const loopBody = extractFunctionBody(stripped, 'loop');
  if (!setupBody && !loopBody) {
    throw new Error('Sketch must define void setup() { ... } and/or void loop() { ... }');
  }

  const constants = new Map<string, number>();
  for (const m of stripped.matchAll(/(?:const\s+int|#define)\s+([a-zA-Z_]\w*)\s*(?:=\s*)?(\d+|A[0-5])/g)) {
    const val = /^A([0-5])$/i.test(m[2]) ? 14 + Number(m[2].slice(1)) : Number(m[2]);
    constants.set(m[1], val);
  }

  const asm = new AvrAsm();
  const ctx: CompilerCtx = {
    asm,
    vars: new Map(),
    nextSram: 0x0200,
    constants,
    labelSeq: 1,
    needsDelay: false,
    needsTx: false,
    needsAdc: false,
  };

  // Init SP
  asm.ldi(16, 0xff);
  asm.out(0x3d, 16);
  asm.ldi(16, 0x08);
  asm.out(0x3e, 16);

  if (setupBody) emitStatements(asm, ctx, setupBody);
  asm.label('__sketch_loop');
  if (loopBody) emitStatements(asm, ctx, loopBody);
  asm.jmp('__sketch_loop');

  if (ctx.needsDelay) {
    // 1 ms @ 16 MHz = 16,000 cycles. Inner 4 cycles * 250 * 16 = 16,000
    asm.label('__rt_delay_ms');
    asm.label('__d_outer');
    asm.ldi(18, 16);
    asm.label('__d_mid');
    asm.ldi(17, 250);
    asm.label('__d_inner');
    asm.nop();
    asm.dec(17);
    asm.brne('__d_inner');
    asm.dec(18);
    asm.brne('__d_mid');
    asm.subi(22, 1);
    asm.sbci(23, 0);
    asm.brne('__d_outer');
    asm.ret();
  }

  if (ctx.needsTx) {
    asm.label('__rt_tx_byte');
    asm.lds(16, REG.UCSR0A);
    asm.sbrs(16, 5);
    asm.rjmp('__rt_tx_byte');
    asm.sts(REG.UDR0, 17);
    asm.ret();
  }

  if (ctx.needsAdc) {
    asm.label('__rt_adc_read');
    asm.ldi(16, 0xc7);
    asm.sts(REG.ADCSRA, 16);
    asm.label('__adc_wait');
    asm.lds(16, REG.ADCSRA);
    asm.sbrc(16, 6);
    asm.rjmp('__adc_wait');
    asm.lds(24, REG.ADCL);
    asm.lds(25, REG.ADCH);
    asm.ret();
  }

  return asm.finish('Compiled Arduino Sketch');
}

// -----------------------------------------------------------------------------
// Complete Arduino Uno R3 Runtime per placed component instance
// -----------------------------------------------------------------------------
export class UnoR3Runtime {
  cpu = new Atmega328pCpu();
  runMode: UnoRunMode = 'Running';
  vccVolts = 0;
  v3v3Volts = 0;
  vInVolts = 0;
  vUsbVolts = 0;
  powerSource: UnoPowerSource = UnoPowerSource.Unpowered;
  usbPolyfuseTripped = false;
  boardCurrentMa = 0;
  inHardwareReset = true;
  lLedOn = false;
  totalPinCurrentMa = 0;
  pinSnapshots: UnoPinSnapshot[] = Array.from({ length: UNO_DIGITAL_PIN_COUNT }, () => ({
    driver: { kind: 'HighZ' },
    pwmDuty: null,
    netVolts: 0,
    currentMa: 0,
    overcurrent: false,
    overvoltage: false,
  }));
  serialConsole = '';
  sketchSource = ARDUINO_EXAMPLES[0].cppSource;
  firmwareHex = '';
  selectedExampleId = ARDUINO_EXAMPLES[0].id;
  private fracCycles = 0;

  static withDefaultBlink(): UnoR3Runtime {
    const rt = new UnoR3Runtime();
    const img = buildBlinkD13Firmware();
    rt.firmwareHex = img.toIntelHex();
    rt.cpu.loadFirmware(img);
    return rt;
  }

  resetCpuState(): void {
    this.cpu.reset();
    this.fracCycles = 0;
    this.serialConsole = '';
  }

  loadExample(exampleId: string): boolean {
    const ex = ARDUINO_EXAMPLES.find((e) => e.id === exampleId);
    if (!ex) return false;
    const img = ex.hexBuilder();
    this.selectedExampleId = ex.id;
    this.sketchSource = ex.cppSource;
    this.firmwareHex = img.toIntelHex();
    this.cpu.loadFirmware(img);
    this.serialConsole = '';
    this.fracCycles = 0;
    this.runMode = 'Running';
    return true;
  }

  loadFirmware(img: FirmwareImage, cppSource?: string): void {
    this.firmwareHex = img.toIntelHex();
    if (cppSource !== undefined) this.sketchSource = cppSource;
    this.cpu.loadFirmware(img);
    this.serialConsole = '';
    this.fracCycles = 0;
    this.runMode = 'Running';
  }

  loadHexString(hex: string, label: string): { ok: true; words: number } | { ok: false; error: string } {
    try {
      const img = parseIntelHex(hex, label);
      this.loadFirmware(img);
      return { ok: true, words: img.programmedWords };
    } catch (e) {
      return { ok: false, error: (e as Error).message };
    }
  }

  loadHexOrElfBytes(bytes: Uint8Array, label: string): { ok: true; words: number } | { ok: false; error: string } {
    try {
      const img = loadFirmwareBytes(bytes, label);
      this.loadFirmware(img);
      return { ok: true, words: img.programmedWords };
    } catch (e) {
      return { ok: false, error: (e as Error).message };
    }
  }

  compileAndUploadSketch(cppSource: string): { ok: true; words: number } | { ok: false; error: string } {
    try {
      const img = compileArduinoCppSketch(cppSource);
      this.loadFirmware(img, cppSource);
      return { ok: true, words: img.programmedWords };
    } catch (e) {
      return { ok: false, error: (e as Error).message };
    }
  }

  electricalSnapshot(): UnoElectricalSnapshot {
    const drivers: McuGpioDriver[] = Array.from({ length: UNO_DIGITAL_PIN_COUNT }, () => ({ kind: 'HighZ' }));
    const pwmDuties: (number | null)[] = new Array(UNO_DIGITAL_PIN_COUNT).fill(null);
    const active =
      this.cpu.firmwareWords > 0 &&
      this.runMode !== 'Stopped' &&
      !this.inHardwareReset &&
      this.vccVolts >= UNO_BOD_VOLTS &&
      this.vccVolts <= 6.0 &&
      isValidOperatingPower(this.powerSource);

    if (active) {
      for (let pin = 0; pin < UNO_DIGITAL_PIN_COUNT; pin++) {
        drivers[pin] = this.cpu.peripherals.pinDriver(pin);
        pwmDuties[pin] = this.cpu.peripherals.pwmDuty(pin);
      }
    }

    return {
      powerSource: this.powerSource,
      drivers,
      pwmDuties,
      activeFirmware: active,
      inReset: this.inHardwareReset,
    };
  }

  stepFirmware(dtSec: number, vccVolts: number, inReset: boolean, powerSource: UnoPowerSource): void {
    this.vccVolts = vccVolts;
    this.powerSource = powerSource;
    this.cpu.peripherals.vccVolts = vccVolts;
    this.inHardwareReset =
      inReset || isFaultPower(powerSource) || !isValidOperatingPower(powerSource) || vccVolts < UNO_BOD_VOLTS;

    if (this.runMode === 'Stopped' || this.inHardwareReset) {
      this.cpu.reset();
      this.fracCycles = 0;
      return;
    }
    if (this.runMode === 'Paused') return;

    this.cpu.peripherals.refreshInputLatches();
    const exactCycles = Math.max(0, dtSec) * ATMEGA328P_CLOCK_HZ + this.fracCycles;
    const wholeCycles = Math.floor(exactCycles);
    this.fracCycles = exactCycles - wholeCycles;

    if (wholeCycles > 0) {
      this.cpu.runCycles(wholeCycles);
    }
    const tx = this.cpu.peripherals.drainSerialTx();
    if (tx) {
      this.serialConsole += tx;
      if (this.serialConsole.length > 8192) {
        this.serialConsole = this.serialConsole.slice(-6000);
      }
    }
  }

  recordElectricalFeedback(info: UnoFeedbackInput): void {
    this.vccVolts = info.v5v - info.vGnd;
    this.v3v3Volts = Math.max(0, info.v3v3 - info.vGnd);
    this.vInVolts = info.vIn - info.vGnd;
    this.vUsbVolts = info.vUsb - info.vGnd;
    this.powerSource = info.powerSource;
    this.usbPolyfuseTripped = info.usbPolyfuseTripped;
    this.boardCurrentMa = info.boardCurrentMa;
    this.inHardwareReset = info.inReset;
    this.cpu.peripherals.vccVolts = Math.max(0, this.vccVolts);
    this.cpu.peripherals.sampledArefV = Math.max(0, info.vAref - info.vGnd);

    if (info.inReset) {
      this.cpu.reset();
      this.fracCycles = 0;
    }

    const mcuActive =
      !info.inReset &&
      this.runMode !== 'Stopped' &&
      this.vccVolts >= UNO_BOD_VOLTS &&
      isValidOperatingPower(info.powerSource);

    let totalMa = 0;
    for (let pin = 0; pin < UNO_DIGITAL_PIN_COUNT; pin++) {
      const vRel = (info.pinVoltages[pin] ?? info.vGnd) - info.vGnd;
      this.cpu.peripherals.samplePinVoltage(pin, vRel);
      const drv: McuGpioDriver = mcuActive ? this.cpu.peripherals.pinDriver(pin) : { kind: 'HighZ' };
      let currentMa = 0;
      if (drv.kind === 'PushPull') {
        const tgt = drv.targetVolts > 0.1 ? Math.max(0, this.vccVolts) : 0;
        currentMa = ((tgt - vRel) / Math.max(1, drv.rOutOhms)) * 1000;
      } else if (drv.kind === 'PullUp') {
        currentMa = ((Math.max(0, this.vccVolts) - vRel) / Math.max(1, drv.rPullOhms)) * 1000;
      } else if (drv.kind === 'PullDown') {
        currentMa = (-vRel / Math.max(1, drv.rPullOhms)) * 1000;
      }
      totalMa += Math.abs(currentMa);
      const overcurrent = Math.abs(currentMa) > 40.0;
      const overvoltage =
        this.vccVolts >= 0.5 ? vRel > this.vccVolts + 0.5 || vRel < -0.5 : vRel > 0.5 || vRel < -0.5;

      this.pinSnapshots[pin] = {
        driver: drv,
        pwmDuty: mcuActive ? this.cpu.peripherals.pwmDuty(pin) : null,
        netVolts: vRel,
        currentMa,
        overcurrent,
        overvoltage,
      };
    }

    const d13V = (info.pinVoltages[13] ?? info.vGnd) - info.vGnd;
    this.lLedOn = !isFaultPower(info.powerSource) && this.vccVolts >= 1.8 && d13V >= 2.2;
    this.totalPinCurrentMa = totalMa;
    this.cpu.peripherals.refreshInputLatches();
  }

  pushSerialRx(txt: string): void {
    this.cpu.peripherals.pushSerialRxText(txt);
  }

  static pinLabel(pinIndex: number): string {
    if (pinIndex >= 0 && pinIndex <= 13) {
      if (pinIndex === 0) return 'D0/RX';
      if (pinIndex === 1) return 'D1/TX';
      if ([3, 5, 6, 9, 10, 11].includes(pinIndex)) return `D${pinIndex}~`;
      return `D${pinIndex}`;
    }
    if (pinIndex >= 14 && pinIndex <= 19) return `A${pinIndex - 14}`;
    return '?';
  }
}
