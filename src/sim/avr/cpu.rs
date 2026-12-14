use crate::sim::avr::loader::FirmwareImage;
use crate::sim::avr::peripherals::{reg, AtmegaPeripherals};

pub const FLASH_WORDS: usize = 16 * 1024; // 32 KB
pub const SRAM_START: u16 = 0x0100;
pub const SRAM_SIZE: usize = 2048; // 2 KB (0x0100..=0x08FF)
pub const EEPROM_SIZE: usize = 1024; // 1 KB

/// ATmega328P CPU + memory + peripheral subsystem.
#[derive(Debug, Clone)]
pub struct Atmega328pCpu {
    pub r: [u8; 32],
    pub pc: u16,
    pub sp: u16,
    pub sreg: u8,
    pub flash: Vec<u16>,
    pub sram: Vec<u8>,
    pub eeprom: Vec<u8>,
    pub peripherals: AtmegaPeripherals,
    pub cycles: u64,
    pub sleeping: bool,
    pub stopped_on_erased: bool,
    pub firmware_label: String,
    pub firmware_words: usize,
}

impl Default for Atmega328pCpu {
    fn default() -> Self {
        Self {
            r: [0; 32],
            pc: 0,
            sp: 0x08FF,
            sreg: 0,
            flash: vec![0xFFFF; FLASH_WORDS],
            sram: vec![0; SRAM_SIZE],
            eeprom: vec![0xFF; EEPROM_SIZE],
            peripherals: AtmegaPeripherals::default(),
            cycles: 0,
            sleeping: false,
            stopped_on_erased: false,
            firmware_label: "Blank Flash".to_string(),
            firmware_words: 0,
        }
    }
}

impl Atmega328pCpu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_firmware(&mut self, img: &FirmwareImage) {
        self.flash.fill(0xFFFF);
        let len = img.flash_words.len().min(FLASH_WORDS);
        self.flash[..len].copy_from_slice(&img.flash_words[..len]);
        let elen = img.eeprom.len().min(EEPROM_SIZE);
        self.eeprom[..elen].copy_from_slice(&img.eeprom[..elen]);
        self.firmware_label = img.label.clone();
        self.firmware_words = img.programmed_words;
        self.reset();
        self.pc = img.entry_pc & 0x3FFF;
    }

    pub fn clear_firmware(&mut self) {
        self.flash.fill(0xFFFF);
        self.firmware_label = "Blank Flash".to_string();
        self.firmware_words = 0;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.r = [0; 32];
        self.pc = 0;
        self.sp = 0x08FF;
        self.sreg = 0;
        self.sram.fill(0);
        self.cycles = 0;
        self.sleeping = false;
        self.stopped_on_erased = self.firmware_words == 0;
        self.peripherals.reset();
    }

    #[inline]
    pub fn flag_c(&self) -> bool {
        (self.sreg & 0x01) != 0
    }
    #[inline]
    pub fn flag_z(&self) -> bool {
        (self.sreg & 0x02) != 0
    }
    #[inline]
    pub fn flag_n(&self) -> bool {
        (self.sreg & 0x04) != 0
    }
    #[inline]
    pub fn flag_v(&self) -> bool {
        (self.sreg & 0x08) != 0
    }
    #[inline]
    pub fn flag_s(&self) -> bool {
        (self.sreg & 0x10) != 0
    }
    #[inline]
    pub fn flag_h(&self) -> bool {
        (self.sreg & 0x20) != 0
    }
    #[inline]
    pub fn flag_t(&self) -> bool {
        (self.sreg & 0x40) != 0
    }
    #[inline]
    pub fn flag_i(&self) -> bool {
        (self.sreg & 0x80) != 0
    }

    #[inline]
    fn set_sreg_bit(&mut self, bit: u8, val: bool) {
        if val {
            self.sreg |= 1 << bit;
        } else {
            self.sreg &= !(1 << bit);
        }
    }

    #[inline]
    fn read_pair(&self, lo_reg: usize) -> u16 {
        u16::from_le_bytes([self.r[lo_reg], self.r[lo_reg + 1]])
    }

    #[inline]
    fn write_pair(&mut self, lo_reg: usize, val: u16) {
        let [lo, hi] = val.to_le_bytes();
        self.r[lo_reg] = lo;
        self.r[lo_reg + 1] = hi;
    }

    pub fn read_data(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x001F => self.r[addr as usize],
            reg::SPL => (self.sp & 0xFF) as u8,
            reg::SPH => (self.sp >> 8) as u8,
            reg::SREG => self.sreg,
            0x0020..=0x00FF => self.peripherals.read_io(addr),
            SRAM_START..=0x08FF => self.sram[(addr - SRAM_START) as usize],
            _ => {
                // Mirror above 0x08FF safely
                let idx = ((addr.wrapping_sub(SRAM_START)) as usize) % SRAM_SIZE;
                self.sram[idx]
            }
        }
    }

    pub fn write_data(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x001F => self.r[addr as usize] = val,
            reg::SPL => self.sp = (self.sp & 0xFF00) | (val as u16),
            reg::SPH => self.sp = (self.sp & 0x00FF) | (((val as u16) & 0x0F) << 8),
            reg::SREG => self.sreg = val,
            0x0020..=0x00FF => self.peripherals.write_io(addr, val, &mut self.eeprom),
            SRAM_START..=0x08FF => self.sram[(addr - SRAM_START) as usize] = val,
            _ => {
                let idx = ((addr.wrapping_sub(SRAM_START)) as usize) % SRAM_SIZE;
                self.sram[idx] = val;
            }
        }
    }

    fn push_byte(&mut self, val: u8) {
        let addr = self.sp;
        self.write_data(addr, val);
        self.sp = self.sp.wrapping_sub(1);
    }

    fn pop_byte(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        let addr = self.sp;
        self.read_data(addr)
    }

    fn push_pc(&mut self, pc_val: u16) {
        let [lo, hi] = pc_val.to_le_bytes();
        self.push_byte(lo);
        self.push_byte(hi);
    }

    fn pop_pc(&mut self) -> u16 {
        let hi = self.pop_byte();
        let lo = self.pop_byte();
        u16::from_le_bytes([lo, hi]) & 0x3FFF
    }

    #[inline]
    fn fetch_word(&self, pc_word: u16) -> u16 {
        self.flash[(pc_word as usize) & 0x3FFF]
    }

    fn is_two_word_opcode(op: u16) -> bool {
        (op & 0xFE0F) == 0x9000 // LDS
            || (op & 0xFE0F) == 0x9200 // STS
            || (op & 0xFE0E) == 0x940C // JMP
            || (op & 0xFE0E) == 0x940E // CALL
    }

    fn skip_next_instruction(&mut self) -> u32 {
        let next_op = self.fetch_word(self.pc);
        if Self::is_two_word_opcode(next_op) {
            self.pc = (self.pc + 2) & 0x3FFF;
            3
        } else {
            self.pc = (self.pc + 1) & 0x3FFF;
            2
        }
    }

    /// Executes AVR instructions until at least `target_cycles` CPU clock cycles have elapsed.
    pub fn run_cycles(&mut self, target_cycles: u64) -> u64 {
        self.peripherals.begin_step_window();
        if self.firmware_words == 0 {
            self.peripherals.tick_cycles(target_cycles.min(u32::MAX as u64) as u32);
            self.cycles += target_cycles;
            self.peripherals.finish_step_window();
            return target_cycles;
        }

        let mut executed = 0u64;
        while executed < target_cycles {
            let cyc = self.step_instruction();
            executed += cyc as u64;
            if self.stopped_on_erased {
                let rem = target_cycles.saturating_sub(executed);
                if rem > 0 {
                    let tick = rem.min(u32::MAX as u64) as u32;
                    self.peripherals.tick_cycles(tick);
                    self.cycles += rem;
                    executed += rem;
                }
                break;
            }
        }
        self.peripherals.finish_step_window();
        executed
    }

    /// Executes one ATmega328P instruction (or handles a pending interrupt / sleep cycle).
    pub fn step_instruction(&mut self) -> u32 {
        if self.flag_i() {
            if let Some(vec) = self.peripherals.take_pending_irq() {
                self.sleeping = false;
                self.sreg &= !0x80; // CLI on IRQ dispatch
                self.push_pc(self.pc);
                self.pc = ((vec as u16) * 2) & 0x3FFF;
                self.cycles += 4;
                self.peripherals.tick_cycles(4);
                return 4;
            }
        } else if self.sleeping {
            // Wake check only if I enabled
        }

        if self.sleeping {
            self.cycles += 1;
            self.peripherals.tick_cycles(1);
            return 1;
        }

        let op = self.fetch_word(self.pc);
        if op == 0xFFFF {
            // Erased Flash reached
            self.stopped_on_erased = true;
            self.cycles += 1;
            self.peripherals.tick_cycles(1);
            return 1;
        }

        self.pc = (self.pc + 1) & 0x3FFF;
        let cyc = self.exec_opcode(op);
        self.cycles += cyc as u64;
        self.peripherals.tick_cycles(cyc);
        cyc
    }

    fn exec_opcode(&mut self, op: u16) -> u32 {
        let top4 = op & 0xF000;
        match top4 {
            0x0000 => match op & 0xFC00 {
                0x0000 => {
                    if op == 0x0000 {
                        return 1; // NOP
                    }
                    match op & 0xFF00 {
                        0x0100 => {
                            // MOVW Rd, Rr
                            let d = (((op >> 4) & 0x0F) * 2) as usize;
                            let r = ((op & 0x0F) * 2) as usize;
                            self.r[d] = self.r[r];
                            self.r[d + 1] = self.r[r + 1];
                            1
                        }
                        0x0200 => {
                            // MULS Rd, Rr (signed 16..31)
                            let d = 16 + ((op >> 4) & 0x0F) as usize;
                            let r = 16 + (op & 0x0F) as usize;
                            let res = (self.r[d] as i8 as i16) * (self.r[r] as i8 as i16);
                            let u = res as u16;
                            self.r[0] = (u & 0xFF) as u8;
                            self.r[1] = (u >> 8) as u8;
                            self.set_sreg_bit(0, (u & 0x8000) != 0);
                            self.set_sreg_bit(1, u == 0);
                            2
                        }
                        0x0300 => {
                            // MULSU / FMUL / FMULS / FMULSU
                            let d = 16 + ((op >> 4) & 0x07) as usize;
                            let r = 16 + (op & 0x07) as usize;
                            let op_sub = ((op >> 7) & 1, (op >> 3) & 1);
                            match op_sub {
                                (0, 0) => {
                                    // MULSU
                                    let res = (self.r[d] as i8 as i16) * (self.r[r] as i16);
                                    let u = res as u16;
                                    self.r[0] = (u & 0xFF) as u8;
                                    self.r[1] = (u >> 8) as u8;
                                    self.set_sreg_bit(0, (u & 0x8000) != 0);
                                    self.set_sreg_bit(1, u == 0);
                                }
                                (0, 1) => {
                                    // FMUL
                                    let p = (self.r[d] as u16) * (self.r[r] as u16);
                                    let u = p << 1;
                                    self.r[0] = (u & 0xFF) as u8;
                                    self.r[1] = (u >> 8) as u8;
                                    self.set_sreg_bit(0, (p & 0x8000) != 0);
                                    self.set_sreg_bit(1, u == 0);
                                }
                                (1, 0) => {
                                    // FMULS
                                    let p = ((self.r[d] as i8 as i16) * (self.r[r] as i8 as i16)) as u16;
                                    let u = p << 1;
                                    self.r[0] = (u & 0xFF) as u8;
                                    self.r[1] = (u >> 8) as u8;
                                    self.set_sreg_bit(0, (p & 0x8000) != 0);
                                    self.set_sreg_bit(1, u == 0);
                                }
                                _ => {
                                    // FMULSU
                                    let p = ((self.r[d] as i8 as i16) * (self.r[r] as i16)) as u16;
                                    let u = p << 1;
                                    self.r[0] = (u & 0xFF) as u8;
                                    self.r[1] = (u >> 8) as u8;
                                    self.set_sreg_bit(0, (p & 0x8000) != 0);
                                    self.set_sreg_bit(1, u == 0);
                                }
                            }
                            2
                        }
                        _ => 1,
                    }
                }
                0x0400 => {
                    // CPC Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let rd = self.r[d];
                    let rr = self.r[r];
                    self.alu_sub(rd, rr, self.flag_c(), false, true);
                    1
                }
                0x0800 => {
                    // SBC Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let rd = self.r[d];
                    let rr = self.r[r];
                    self.r[d] = self.alu_sub(rd, rr, self.flag_c(), true, true);
                    1
                }
                0x0C00 => {
                    // ADD Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let rd = self.r[d];
                    let rr = self.r[r];
                    self.r[d] = self.alu_add(rd, rr, false);
                    1
                }
                _ => 1,
            },
            0x1000 => match op & 0xFC00 {
                0x1000 => {
                    // CPSE Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    if self.r[d] == self.r[r] {
                        self.skip_next_instruction()
                    } else {
                        1
                    }
                }
                0x1400 => {
                    // CP Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let rd = self.r[d];
                    let rr = self.r[r];
                    self.alu_sub(rd, rr, false, true, false);
                    1
                }
                0x1800 => {
                    // SUB Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let rd = self.r[d];
                    let rr = self.r[r];
                    self.r[d] = self.alu_sub(rd, rr, false, true, false);
                    1
                }
                0x1C00 => {
                    // ADC Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let rd = self.r[d];
                    let rr = self.r[r];
                    self.r[d] = self.alu_add(rd, rr, self.flag_c());
                    1
                }
                _ => 1,
            },
            0x2000 => match op & 0xFC00 {
                0x2000 => {
                    // AND Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let res = self.r[d] & self.r[r];
                    self.r[d] = res;
                    self.update_logic_flags(res);
                    1
                }
                0x2400 => {
                    // EOR Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let res = self.r[d] ^ self.r[r];
                    self.r[d] = res;
                    self.update_logic_flags(res);
                    1
                }
                0x2800 => {
                    // OR Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    let res = self.r[d] | self.r[r];
                    self.r[d] = res;
                    self.update_logic_flags(res);
                    1
                }
                0x2C00 => {
                    // MOV Rd, Rr
                    let (d, r) = decode_rd_rr(op);
                    self.r[d] = self.r[r];
                    1
                }
                _ => 1,
            },
            0x3000 => {
                // CPI Rd, K
                let (d, k) = decode_rd_k(op);
                let rd = self.r[d];
                self.alu_sub(rd, k, false, true, false);
                1
            }
            0x4000 => {
                // SBCI Rd, K
                let (d, k) = decode_rd_k(op);
                let rd = self.r[d];
                self.r[d] = self.alu_sub(rd, k, self.flag_c(), true, true);
                1
            }
            0x5000 => {
                // SUBI Rd, K
                let (d, k) = decode_rd_k(op);
                let rd = self.r[d];
                self.r[d] = self.alu_sub(rd, k, false, true, false);
                1
            }
            0x6000 => {
                // ORI Rd, K
                let (d, k) = decode_rd_k(op);
                let res = self.r[d] | k;
                self.r[d] = res;
                self.update_logic_flags(res);
                1
            }
            0x7000 => {
                // ANDI Rd, K
                let (d, k) = decode_rd_k(op);
                let res = self.r[d] & k;
                self.r[d] = res;
                self.update_logic_flags(res);
                1
            }
            0x8000 | 0xA000 => {
                // LDD / STD (Y+q or Z+q; q=0 covers LD/ST)
                let q = (((op & 0x2000) >> 8) | ((op & 0x0C00) >> 7) | (op & 0x0007)) as u16;
                let d = ((op >> 4) & 0x1F) as usize;
                let base_reg = if (op & 0x0008) != 0 { 28 } else { 30 }; // Y or Z
                let addr = self.read_pair(base_reg).wrapping_add(q);
                if (op & 0x0200) != 0 {
                    let val = self.r[d];
                    self.write_data(addr, val);
                } else {
                    self.r[d] = self.read_data(addr);
                }
                2
            }
            0x9000 => {
                if (op & 0xFC00) == 0x9000 {
                    let d = ((op >> 4) & 0x1F) as usize;
                    let is_store = (op & 0x0200) != 0;
                    let sub = op & 0x000F;
                    if !is_store {
                        match sub {
                            0x0 => {
                                // LDS Rd, k
                                let addr = self.fetch_word(self.pc);
                                self.pc = (self.pc + 1) & 0x3FFF;
                                self.r[d] = self.read_data(addr);
                                return 2;
                            }
                            0x1 => {
                                // LD Rd, Z+
                                let z = self.read_pair(30);
                                self.r[d] = self.read_data(z);
                                self.write_pair(30, z.wrapping_add(1));
                                return 2;
                            }
                            0x2 => {
                                // LD Rd, -Z
                                let z = self.read_pair(30).wrapping_sub(1);
                                self.write_pair(30, z);
                                self.r[d] = self.read_data(z);
                                return 2;
                            }
                            0x4 | 0x6 => {
                                // LPM / ELPM Rd, Z
                                let z = self.read_pair(30);
                                self.r[d] = self.read_flash_byte(z);
                                return 3;
                            }
                            0x5 | 0x7 => {
                                // LPM / ELPM Rd, Z+
                                let z = self.read_pair(30);
                                self.r[d] = self.read_flash_byte(z);
                                self.write_pair(30, z.wrapping_add(1));
                                return 3;
                            }
                            0x9 => {
                                // LD Rd, Y+
                                let y = self.read_pair(28);
                                self.r[d] = self.read_data(y);
                                self.write_pair(28, y.wrapping_add(1));
                                return 2;
                            }
                            0xA => {
                                // LD Rd, -Y
                                let y = self.read_pair(28).wrapping_sub(1);
                                self.write_pair(28, y);
                                self.r[d] = self.read_data(y);
                                return 2;
                            }
                            0xC => {
                                // LD Rd, X
                                let x = self.read_pair(26);
                                self.r[d] = self.read_data(x);
                                return 2;
                            }
                            0xD => {
                                // LD Rd, X+
                                let x = self.read_pair(26);
                                self.r[d] = self.read_data(x);
                                self.write_pair(26, x.wrapping_add(1));
                                return 2;
                            }
                            0xE => {
                                // LD Rd, -X
                                let x = self.read_pair(26).wrapping_sub(1);
                                self.write_pair(26, x);
                                self.r[d] = self.read_data(x);
                                return 2;
                            }
                            0xF => {
                                // POP Rd
                                self.r[d] = self.pop_byte();
                                return 2;
                            }
                            _ => return 1,
                        }
                    } else {
                        match sub {
                            0x0 => {
                                // STS k, Rr
                                let addr = self.fetch_word(self.pc);
                                self.pc = (self.pc + 1) & 0x3FFF;
                                let val = self.r[d];
                                self.write_data(addr, val);
                                return 2;
                            }
                            0x1 => {
                                let z = self.read_pair(30);
                                let val = self.r[d];
                                self.write_data(z, val);
                                self.write_pair(30, z.wrapping_add(1));
                                return 2;
                            }
                            0x2 => {
                                let z = self.read_pair(30).wrapping_sub(1);
                                self.write_pair(30, z);
                                let val = self.r[d];
                                self.write_data(z, val);
                                return 2;
                            }
                            0x9 => {
                                let y = self.read_pair(28);
                                let val = self.r[d];
                                self.write_data(y, val);
                                self.write_pair(28, y.wrapping_add(1));
                                return 2;
                            }
                            0xA => {
                                let y = self.read_pair(28).wrapping_sub(1);
                                self.write_pair(28, y);
                                let val = self.r[d];
                                self.write_data(y, val);
                                return 2;
                            }
                            0xC => {
                                let x = self.read_pair(26);
                                let val = self.r[d];
                                self.write_data(x, val);
                                return 2;
                            }
                            0xD => {
                                let x = self.read_pair(26);
                                let val = self.r[d];
                                self.write_data(x, val);
                                self.write_pair(26, x.wrapping_add(1));
                                return 2;
                            }
                            0xE => {
                                let x = self.read_pair(26).wrapping_sub(1);
                                self.write_pair(26, x);
                                let val = self.r[d];
                                self.write_data(x, val);
                                return 2;
                            }
                            0xF => {
                                // PUSH Rr
                                let val = self.r[d];
                                self.push_byte(val);
                                return 2;
                            }
                            _ => return 1,
                        }
                    }
                } else if (op & 0xFE00) == 0x9400 {
                    // 0x94xx..0x95xx group
                    if (op & 0x000E) == 0x000C {
                        // JMP k
                        let lo = self.fetch_word(self.pc);
                        self.pc = lo & 0x3FFF;
                        return 3;
                    }
                    if (op & 0x000E) == 0x000E {
                        // CALL k
                        let target = self.fetch_word(self.pc);
                        let ret_pc = (self.pc + 1) & 0x3FFF;
                        self.push_pc(ret_pc);
                        self.pc = target & 0x3FFF;
                        return 4;
                    }
                    if op == 0x9409 {
                        // IJMP
                        self.pc = self.read_pair(30) & 0x3FFF;
                        return 2;
                    }
                    if op == 0x9509 {
                        // ICALL
                        let ret_pc = self.pc;
                        self.push_pc(ret_pc);
                        self.pc = self.read_pair(30) & 0x3FFF;
                        return 3;
                    }
                    if op == 0x9508 {
                        // RET
                        self.pc = self.pop_pc();
                        return 4;
                    }
                    if op == 0x9518 {
                        // RETI
                        self.pc = self.pop_pc();
                        self.sreg |= 0x80;
                        return 4;
                    }
                    if op == 0x9588 {
                        // SLEEP
                        if (self.peripherals.smcr & 0x01) != 0 {
                            self.sleeping = true;
                        }
                        return 1;
                    }
                    if op == 0x95A8 || op == 0x9598 || op == 0x95E8 {
                        return 1; // WDR / BREAK / SPM
                    }
                    if op == 0x95C8 {
                        // LPM (R0, Z)
                        let z = self.read_pair(30);
                        self.r[0] = self.read_flash_byte(z);
                        return 3;
                    }
                    if (op & 0xFF0F) == 0x9408 {
                        // BSET s / BCLR s
                        let bit = ((op >> 4) & 0x07) as u8;
                        self.set_sreg_bit(bit, (op & 0x0080) == 0);
                        return 1;
                    }

                    let d = ((op >> 4) & 0x1F) as usize;
                    let val = self.r[d];
                    match op & 0x000F {
                        0x0 => {
                            // COM Rd
                            let res = !val;
                            self.r[d] = res;
                            self.update_logic_flags(res);
                            self.set_sreg_bit(0, true);
                        }
                        0x1 => {
                            // NEG Rd
                            let res = self.alu_sub(0, val, false, true, false);
                            self.r[d] = res;
                        }
                        0x2 => {
                            // SWAP Rd
                            self.r[d] = val.rotate_left(4);
                        }
                        0x3 => {
                            // INC Rd
                            let res = val.wrapping_add(1);
                            self.r[d] = res;
                            let v = val == 0x7F;
                            let n = (res & 0x80) != 0;
                            self.set_sreg_bit(1, res == 0);
                            self.set_sreg_bit(2, n);
                            self.set_sreg_bit(3, v);
                            self.set_sreg_bit(4, n ^ v);
                        }
                        0x5 => {
                            // ASR Rd
                            let c = (val & 0x01) != 0;
                            let res = ((val as i8) >> 1) as u8;
                            self.r[d] = res;
                            let n = (res & 0x80) != 0;
                            let v = n ^ c;
                            self.set_sreg_bit(0, c);
                            self.set_sreg_bit(1, res == 0);
                            self.set_sreg_bit(2, n);
                            self.set_sreg_bit(3, v);
                            self.set_sreg_bit(4, n ^ v);
                        }
                        0x6 => {
                            // LSR Rd
                            let c = (val & 0x01) != 0;
                            let res = val >> 1;
                            self.r[d] = res;
                            let v = c;
                            self.set_sreg_bit(0, c);
                            self.set_sreg_bit(1, res == 0);
                            self.set_sreg_bit(2, false);
                            self.set_sreg_bit(3, v);
                            self.set_sreg_bit(4, v);
                        }
                        0x7 => {
                            // ROR Rd
                            let c_in = u8::from(self.flag_c()) << 7;
                            let c = (val & 0x01) != 0;
                            let res = (val >> 1) | c_in;
                            self.r[d] = res;
                            let n = (res & 0x80) != 0;
                            let v = n ^ c;
                            self.set_sreg_bit(0, c);
                            self.set_sreg_bit(1, res == 0);
                            self.set_sreg_bit(2, n);
                            self.set_sreg_bit(3, v);
                            self.set_sreg_bit(4, n ^ v);
                        }
                        0xA => {
                            // DEC Rd
                            let res = val.wrapping_sub(1);
                            self.r[d] = res;
                            let v = val == 0x80;
                            let n = (res & 0x80) != 0;
                            self.set_sreg_bit(1, res == 0);
                            self.set_sreg_bit(2, n);
                            self.set_sreg_bit(3, v);
                            self.set_sreg_bit(4, n ^ v);
                        }
                        _ => {}
                    }
                    return 1;
                } else if (op & 0xFF00) == 0x9600 || (op & 0xFF00) == 0x9700 {
                    // ADIW / SBIW Rd+1:Rd, K
                    let d = 24 + (((op >> 4) & 0x03) * 2) as usize;
                    let k = (((op >> 2) & 0x30) | (op & 0x0F)) as u16;
                    let old = self.read_pair(d);
                    if (op & 0xFF00) == 0x9600 {
                        let res = old.wrapping_add(k);
                        self.write_pair(d, res);
                        let v = (old & 0x8000) == 0 && (res & 0x8000) != 0;
                        let c = (res & 0x8000) == 0 && (old & 0x8000) != 0;
                        let n = (res & 0x8000) != 0;
                        self.set_sreg_bit(0, c);
                        self.set_sreg_bit(1, res == 0);
                        self.set_sreg_bit(2, n);
                        self.set_sreg_bit(3, v);
                        self.set_sreg_bit(4, n ^ v);
                    } else {
                        let res = old.wrapping_sub(k);
                        self.write_pair(d, res);
                        let v = (old & 0x8000) != 0 && (res & 0x8000) == 0;
                        let c = (res & 0x8000) != 0 && (old & 0x8000) == 0;
                        let n = (res & 0x8000) != 0;
                        self.set_sreg_bit(0, c);
                        self.set_sreg_bit(1, res == 0);
                        self.set_sreg_bit(2, n);
                        self.set_sreg_bit(3, v);
                        self.set_sreg_bit(4, n ^ v);
                    }
                    return 2;
                } else if (op & 0xFC00) == 0x9800 {
                    // CBI / SBIC / SBI / SBIS A, b (A in 0..31 -> data space 0x20..0x3F)
                    let addr = 0x20 + ((op >> 3) & 0x1F);
                    let bit = (op & 0x07) as u8;
                    let mask = 1u8 << bit;
                    match (op >> 8) & 0x03 {
                        0 => {
                            // CBI
                            let v = self.read_data(addr) & !mask;
                            self.write_data(addr, v);
                            return 2;
                        }
                        1 => {
                            // SBIC
                            if (self.read_data(addr) & mask) == 0 {
                                return self.skip_next_instruction();
                            }
                            return 1;
                        }
                        2 => {
                            // SBI
                            let v = self.read_data(addr) | mask;
                            self.write_data(addr, v);
                            return 2;
                        }
                        _ => {
                            // SBIS
                            if (self.read_data(addr) & mask) != 0 {
                                return self.skip_next_instruction();
                            }
                            return 1;
                        }
                    }
                } else if (op & 0xFC00) == 0x9C00 {
                    // MUL Rd, Rr (unsigned)
                    let (d, r) = decode_rd_rr(op);
                    let p = (self.r[d] as u16) * (self.r[r] as u16);
                    self.r[0] = (p & 0xFF) as u8;
                    self.r[1] = (p >> 8) as u8;
                    self.set_sreg_bit(0, (p & 0x8000) != 0);
                    self.set_sreg_bit(1, p == 0);
                    return 2;
                }
                1
            }
            0xB000 => {
                // IN / OUT
                let a = 0x20 + (((op >> 5) & 0x30) | (op & 0x0F));
                let reg_idx = ((op >> 4) & 0x1F) as usize;
                if (op & 0x0800) != 0 {
                    let val = self.r[reg_idx];
                    self.write_data(a, val);
                } else {
                    self.r[reg_idx] = self.read_data(a);
                }
                1
            }
            0xC000 => {
                // RJMP k
                let k = sign_extend_12(op & 0x0FFF);
                self.pc = ((self.pc as i32 + k) as u16) & 0x3FFF;
                2
            }
            0xD000 => {
                // RCALL k
                let k = sign_extend_12(op & 0x0FFF);
                let ret_pc = self.pc;
                self.push_pc(ret_pc);
                self.pc = ((self.pc as i32 + k) as u16) & 0x3FFF;
                3
            }
            0xE000 => {
                // LDI Rd, K
                let (d, k) = decode_rd_k(op);
                self.r[d] = k;
                1
            }
            0xF000 => {
                if (op & 0xF800) == 0xF000 {
                    // BRBS (0xF0xx) / BRBC (0xF4xx)
                    let bit = (op & 0x07) as u8;
                    let is_brbc = (op & 0x0400) != 0;
                    let bit_set = (self.sreg & (1 << bit)) != 0;
                    let take = if is_brbc { !bit_set } else { bit_set };
                    if take {
                        let k = sign_extend_7((op >> 3) & 0x7F);
                        self.pc = ((self.pc as i32 + k) as u16) & 0x3FFF;
                        return 2;
                    }
                    return 1;
                } else {
                    // BLD / BST / SBRC / SBRS
                    let reg_idx = ((op >> 4) & 0x1F) as usize;
                    let bit = (op & 0x07) as u8;
                    let mask = 1u8 << bit;
                    match (op >> 9) & 0x03 {
                        0 => {
                            // BLD
                            if self.flag_t() {
                                self.r[reg_idx] |= mask;
                            } else {
                                self.r[reg_idx] &= !mask;
                            }
                            return 1;
                        }
                        1 => {
                            // BST
                            self.set_sreg_bit(6, (self.r[reg_idx] & mask) != 0);
                            return 1;
                        }
                        2 => {
                            // SBRC
                            if (self.r[reg_idx] & mask) == 0 {
                                return self.skip_next_instruction();
                            }
                            return 1;
                        }
                        _ => {
                            // SBRS
                            if (self.r[reg_idx] & mask) != 0 {
                                return self.skip_next_instruction();
                            }
                            return 1;
                        }
                    }
                }
            }
            _ => 1,
        }
    }

    fn read_flash_byte(&self, byte_addr: u16) -> u8 {
        let word = self.flash[((byte_addr >> 1) as usize) & 0x3FFF];
        if (byte_addr & 1) == 0 {
            (word & 0xFF) as u8
        } else {
            (word >> 8) as u8
        }
    }

    fn alu_add(&mut self, rd: u8, rr: u8, carry_in: bool) -> u8 {
        let c_in = u16::from(carry_in);
        let sum = (rd as u16) + (rr as u16) + c_in;
        let res = (sum & 0xFF) as u8;
        let h = (((rd & 0x0F) + (rr & 0x0F) + (c_in as u8)) & 0x10) != 0;
        let v = (((rd ^ res) & (rr ^ res)) & 0x80) != 0;
        let n = (res & 0x80) != 0;
        let c = (sum & 0x100) != 0;
        self.set_sreg_bit(0, c);
        self.set_sreg_bit(1, res == 0);
        self.set_sreg_bit(2, n);
        self.set_sreg_bit(3, v);
        self.set_sreg_bit(4, n ^ v);
        self.set_sreg_bit(5, h);
        res
    }

    fn alu_sub(
        &mut self,
        rd: u8,
        rr: u8,
        carry_in: bool,
        clear_z_always: bool,
        keep_z_if_zero: bool,
    ) -> u8 {
        let c_in = u16::from(carry_in);
        let diff = (rd as i16) - (rr as i16) - (c_in as i16);
        let res = (diff & 0xFF) as u8;
        let c = diff < 0;
        let h = ((!(rd as i16) & (rr as i16)) | ((rr as i16) & (res as i16)) | ((res as i16) & !(rd as i16)))
            & 0x08
            != 0;
        let v = (((rd ^ rr) & (rd ^ res)) & 0x80) != 0;
        let n = (res & 0x80) != 0;
        let z = if res != 0 {
            false
        } else if keep_z_if_zero && !clear_z_always {
            self.flag_z()
        } else if keep_z_if_zero {
            self.flag_z()
        } else {
            true
        };
        self.set_sreg_bit(0, c);
        self.set_sreg_bit(1, z);
        self.set_sreg_bit(2, n);
        self.set_sreg_bit(3, v);
        self.set_sreg_bit(4, n ^ v);
        self.set_sreg_bit(5, h);
        res
    }

    fn update_logic_flags(&mut self, res: u8) {
        let n = (res & 0x80) != 0;
        self.set_sreg_bit(1, res == 0);
        self.set_sreg_bit(2, n);
        self.set_sreg_bit(3, false);
        self.set_sreg_bit(4, n);
    }
}

#[inline]
fn decode_rd_rr(op: u16) -> (usize, usize) {
    let d = ((op >> 4) & 0x1F) as usize;
    let r = (((op >> 5) & 0x10) | (op & 0x0F)) as usize;
    (d, r)
}

#[inline]
fn decode_rd_k(op: u16) -> (usize, u8) {
    let d = 16 + ((op >> 4) & 0x0F) as usize;
    let k = (((op >> 4) & 0xF0) | (op & 0x0F)) as u8;
    (d, k)
}

#[inline]
fn sign_extend_12(val: u16) -> i32 {
    if (val & 0x0800) != 0 {
        (val | 0xF000) as i16 as i32
    } else {
        val as i32
    }
}

#[inline]
fn sign_extend_7(val: u16) -> i32 {
    if (val & 0x0040) != 0 {
        (val | 0xFF80) as i16 as i32
    } else {
        val as i32
    }
}
