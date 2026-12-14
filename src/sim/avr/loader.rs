use std::collections::BTreeMap;

/// Decoded ATmega328P firmware image ready to program into Flash/EEPROM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwareImage {
    /// 16-bit instruction words mapped from byte address 0x0000..0x7FFF (16384 words).
    pub flash_words: Vec<u16>,
    /// Initial EEPROM bytes (up to 1024 bytes).
    pub eeprom: Vec<u8>,
    /// Entry word PC (normally 0x0000).
    pub entry_pc: u16,
    /// Human-readable source label or file name.
    pub label: String,
    /// Non-zero instruction word count programmed.
    pub programmed_words: usize,
}

impl FirmwareImage {
    pub fn empty(label: impl Into<String>) -> Self {
        Self {
            flash_words: vec![0xFFFF; 16 * 1024],
            eeprom: vec![0xFF; 1024],
            entry_pc: 0,
            label: label.into(),
            programmed_words: 0,
        }
    }

    pub fn from_word_slice(words: &[u16], label: impl Into<String>) -> Self {
        let mut img = Self::empty(label);
        let copy_len = words.len().min(img.flash_words.len());
        img.flash_words[..copy_len].copy_from_slice(&words[..copy_len]);
        img.programmed_words = copy_len;
        img
    }

    /// Exports programmed Flash words (up to highest programmed address) as standard Intel HEX.
    pub fn to_intel_hex(&self) -> String {
        let mut highest = 0usize;
        for (i, &w) in self.flash_words.iter().enumerate() {
            if w != 0xFFFF {
                highest = i + 1;
            }
        }
        let mut bytes = Vec::with_capacity(highest * 2);
        for &w in &self.flash_words[..highest] {
            let le = w.to_le_bytes();
            bytes.push(le[0]);
            bytes.push(le[1]);
        }
        encode_intel_hex(&bytes)
    }
}

pub fn encode_intel_hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut addr = 0usize;
    while addr < bytes.len() {
        let chunk_len = (bytes.len() - addr).min(16);
        let addr_lo = (addr & 0xFFFF) as u16;
        let mut sum: u8 = (chunk_len as u8)
            .wrapping_add((addr_lo >> 8) as u8)
            .wrapping_add((addr_lo & 0xFF) as u8);
        out.push_str(&format!(":{:02X}{:04X}00", chunk_len, addr_lo));
        for &b in &bytes[addr..addr + chunk_len] {
            sum = sum.wrapping_add(b);
            out.push_str(&format!("{:02X}", b));
        }
        let cksum = (!sum).wrapping_add(1);
        out.push_str(&format!("{:02X}\n", cksum));
        addr += chunk_len;
    }
    out.push_str(":00000001FF\n");
    out
}

pub fn load_firmware_bytes(raw: &[u8], label: &str) -> Result<FirmwareImage, String> {
    if raw.len() >= 4 && &raw[..4] == b"\x7FELF" {
        parse_elf32_avr(raw, label)
    } else {
        let text = std::str::from_utf8(raw)
            .map_err(|_| "Firmware file is neither ELF32-AVR binary nor UTF-8 Intel HEX".to_string())?;
        parse_intel_hex(text, label)
    }
}

/// Parses Intel HEX (.hex) into ATmega328P 32 KB Flash + optional EEPROM (`0x810000` range).
pub fn parse_intel_hex(src: &str, label: &str) -> Result<FirmwareImage, String> {
    let mut flash_bytes: BTreeMap<u32, u8> = BTreeMap::new();
    let mut eeprom_bytes: BTreeMap<u32, u8> = BTreeMap::new();
    let mut upper_addr: u32 = 0;
    let mut saw_eof = false;
    let mut line_no = 0usize;

    for raw_line in src.lines() {
        line_no += 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(':') {
            return Err(format!("Intel HEX line {line_no}: missing ':' prefix"));
        }
        let hex_body = &line[1..];
        if hex_body.len() < 10 || hex_body.len() % 2 != 0 {
            return Err(format!("Intel HEX line {line_no}: invalid record length"));
        }
        let mut raw_rec = Vec::with_capacity(hex_body.len() / 2);
        for i in (0..hex_body.len()).step_by(2) {
            let byte = u8::from_str_radix(&hex_body[i..i + 2], 16)
                .map_err(|_| format!("Intel HEX line {line_no}: invalid hex byte"))?;
            raw_rec.push(byte);
        }
        let len = raw_rec[0] as usize;
        if raw_rec.len() != len + 5 {
            return Err(format!(
                "Intel HEX line {line_no}: declared byte count {len} does not match record"
            ));
        }
        let cksum: u8 = raw_rec.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        if cksum != 0 {
            return Err(format!("Intel HEX line {line_no}: checksum mismatch"));
        }

        let offset = u16::from_be_bytes([raw_rec[1], raw_rec[2]]) as u32;
        let rec_type = raw_rec[3];
        let data = &raw_rec[4..4 + len];

        match rec_type {
            0x00 => {
                let base = upper_addr + offset;
                for (i, &b) in data.iter().enumerate() {
                    let addr = base + i as u32;
                    if addr < 32 * 1024 {
                        flash_bytes.insert(addr, b);
                    } else if (0x81_0000..0x81_0400).contains(&addr) {
                        eeprom_bytes.insert(addr - 0x81_0000, b);
                    } else {
                        return Err(format!(
                            "Intel HEX line {line_no}: address 0x{addr:X} exceeds ATmega328P 32 KB Flash"
                        ));
                    }
                }
            }
            0x01 => {
                saw_eof = true;
                break;
            }
            0x02 => {
                if len != 2 {
                    return Err(format!("Intel HEX line {line_no}: invalid type 02 length"));
                }
                let seg = u16::from_be_bytes([data[0], data[1]]) as u32;
                upper_addr = seg << 4;
            }
            0x04 => {
                if len != 2 {
                    return Err(format!("Intel HEX line {line_no}: invalid type 04 length"));
                }
                let hi = u16::from_be_bytes([data[0], data[1]]) as u32;
                upper_addr = hi << 16;
            }
            0x03 | 0x05 => {}
            other => {
                return Err(format!("Intel HEX line {line_no}: unsupported record type 0x{other:02X}"));
            }
        }
    }

    if !saw_eof && flash_bytes.is_empty() {
        return Err("Intel HEX input contained no valid records".to_string());
    }

    let mut img = FirmwareImage::empty(label);
    let mut max_word = 0usize;
    let mut touched_words = 0usize;

    for word_idx in 0..img.flash_words.len() {
        let lo_addr = (word_idx * 2) as u32;
        let hi_addr = lo_addr + 1;
        let lo = flash_bytes.get(&lo_addr).copied();
        let hi = flash_bytes.get(&hi_addr).copied();
        if lo.is_some() || hi.is_some() {
            let word = u16::from_le_bytes([lo.unwrap_or(0xFF), hi.unwrap_or(0xFF)]);
            img.flash_words[word_idx] = word;
            max_word = max_word.max(word_idx + 1);
            touched_words += 1;
        }
    }
    if touched_words == 0 {
        return Err("Intel HEX image contains zero bytes in ATmega328P Flash range".to_string());
    }
    for (addr, b) in eeprom_bytes {
        if (addr as usize) < img.eeprom.len() {
            img.eeprom[addr as usize] = b;
        }
    }
    img.programmed_words = max_word;
    Ok(img)
}

/// Parses ELF32 little-endian EM_AVR (e_machine = 83) PT_LOAD segments into Flash/EEPROM.
pub fn parse_elf32_avr(bytes: &[u8], label: &str) -> Result<FirmwareImage, String> {
    if bytes.len() < 52 || &bytes[0..4] != b"\x7FELF" {
        return Err("Not an ELF binary".to_string());
    }
    if bytes[4] != 1 {
        return Err("Unsupported ELF class (expected 32-bit ELF)".to_string());
    }
    if bytes[5] != 1 {
        return Err("Unsupported ELF endianness (expected little-endian AVR)".to_string());
    }
    let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    if e_machine != 83 {
        return Err(format!(
            "Unsupported ELF architecture e_machine={e_machine} (expected EM_AVR=83)"
        ));
    }
    let e_entry = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let e_phoff = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]) as usize;
    let e_phentsize = u16::from_le_bytes([bytes[42], bytes[43]]) as usize;
    let e_phnum = u16::from_le_bytes([bytes[44], bytes[45]]) as usize;

    if e_phentsize < 32 && e_phnum > 0 {
        return Err("Malformed ELF32 program header size".to_string());
    }

    let mut flash_bytes: BTreeMap<u32, u8> = BTreeMap::new();
    let mut eeprom_bytes: BTreeMap<u32, u8> = BTreeMap::new();

    for idx in 0..e_phnum {
        let off = e_phoff + idx * e_phentsize;
        if off + 32 > bytes.len() {
            return Err("Truncated ELF32 program header table".to_string());
        }
        let p_type = u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
        if p_type != 1 {
            continue; // PT_LOAD only
        }
        let p_offset = u32::from_le_bytes([bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7]]) as usize;
        let p_paddr = u32::from_le_bytes([bytes[off + 12], bytes[off + 13], bytes[off + 14], bytes[off + 15]]);
        let p_filesz = u32::from_le_bytes([bytes[off + 16], bytes[off + 17], bytes[off + 18], bytes[off + 19]]) as usize;
        if p_filesz == 0 {
            continue;
        }
        if p_offset + p_filesz > bytes.len() {
            return Err("ELF32 PT_LOAD segment extends past end of file".to_string());
        }
        let seg = &bytes[p_offset..p_offset + p_filesz];
        if p_paddr < 32 * 1024 {
            for (i, &b) in seg.iter().enumerate() {
                let addr = p_paddr + i as u32;
                if addr < 32 * 1024 {
                    flash_bytes.insert(addr, b);
                }
            }
        } else if (0x81_0000..0x81_0400).contains(&p_paddr) {
            for (i, &b) in seg.iter().enumerate() {
                let addr = p_paddr - 0x81_0000 + i as u32;
                if addr < 1024 {
                    eeprom_bytes.insert(addr, b);
                }
            }
        }
    }

    if flash_bytes.is_empty() {
        return Err("ELF32-AVR image contained no Flash PT_LOAD bytes".to_string());
    }

    let mut img = FirmwareImage::empty(label);
    let mut max_word = 0usize;
    for word_idx in 0..img.flash_words.len() {
        let lo_addr = (word_idx * 2) as u32;
        let hi_addr = lo_addr + 1;
        let lo = flash_bytes.get(&lo_addr).copied();
        let hi = flash_bytes.get(&hi_addr).copied();
        if lo.is_some() || hi.is_some() {
            let word = u16::from_le_bytes([lo.unwrap_or(0xFF), hi.unwrap_or(0xFF)]);
            img.flash_words[word_idx] = word;
            max_word = max_word.max(word_idx + 1);
        }
    }
    for (addr, b) in eeprom_bytes {
        if (addr as usize) < img.eeprom.len() {
            img.eeprom[addr as usize] = b;
        }
    }
    img.entry_pc = ((e_entry / 2) & 0x3FFF) as u16;
    img.programmed_words = max_word;
    Ok(img)
}

/// Minimal clean AVR assembler for constructing valid ATmega328P instruction binaries & ELF/HEX artifacts.
#[derive(Debug, Default)]
pub struct AvrAsm {
    words: Vec<u16>,
    labels: BTreeMap<String, usize>,
    fixups: Vec<(usize, String, FixupKind)>,
}

#[derive(Debug, Clone, Copy)]
enum FixupKind {
    Rjmp,
    Rcall,
    Brbs(u8),
    Brbc(u8),
    AbsWord,
}

impl AvrAsm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn here(&self) -> usize {
        self.words.len()
    }

    pub fn org(&mut self, word_addr: usize) {
        while self.words.len() < word_addr {
            self.words.push(0xFFFF);
        }
    }

    pub fn label(&mut self, name: &str) {
        self.labels.insert(name.to_string(), self.words.len());
    }

    pub fn emit(&mut self, w: u16) {
        self.words.push(w);
    }

    pub fn nop(&mut self) {
        self.emit(0x0000);
    }

    pub fn ret(&mut self) {
        self.emit(0x9508);
    }

    pub fn reti(&mut self) {
        self.emit(0x9518);
    }

    pub fn sei(&mut self) {
        self.emit(0x9478);
    }

    pub fn cli(&mut self) {
        self.emit(0x94F8);
    }

    pub fn sleep(&mut self) {
        self.emit(0x9588);
    }

    pub fn ldi(&mut self, rd: u8, k: u8) {
        assert!((16..=31).contains(&rd));
        let d = (rd - 16) as u16;
        let k_lo = (k & 0x0F) as u16;
        let k_hi = ((k >> 4) & 0x0F) as u16;
        self.emit(0xE000 | (k_hi << 8) | (d << 4) | k_lo);
    }

    pub fn out(&mut self, io_addr: u8, rr: u8) {
        assert!(io_addr < 64 && rr < 32);
        let a_lo = (io_addr & 0x0F) as u16;
        let a_hi = ((io_addr >> 4) & 0x03) as u16;
        self.emit(0xB800 | (a_hi << 9) | ((rr as u16) << 4) | a_lo);
    }

    pub fn in_(&mut self, rd: u8, io_addr: u8) {
        assert!(io_addr < 64 && rd < 32);
        let a_lo = (io_addr & 0x0F) as u16;
        let a_hi = ((io_addr >> 4) & 0x03) as u16;
        self.emit(0xB000 | (a_hi << 9) | ((rd as u16) << 4) | a_lo);
    }

    pub fn sbi(&mut self, io_addr: u8, bit: u8) {
        assert!(io_addr < 32 && bit < 8);
        self.emit(0x9A00 | ((io_addr as u16) << 3) | (bit as u16));
    }

    pub fn cbi(&mut self, io_addr: u8, bit: u8) {
        assert!(io_addr < 32 && bit < 8);
        self.emit(0x9800 | ((io_addr as u16) << 3) | (bit as u16));
    }

    pub fn sbis(&mut self, io_addr: u8, bit: u8) {
        assert!(io_addr < 32 && bit < 8);
        self.emit(0x9B00 | ((io_addr as u16) << 3) | (bit as u16));
    }

    pub fn sbic(&mut self, io_addr: u8, bit: u8) {
        assert!(io_addr < 32 && bit < 8);
        self.emit(0x9900 | ((io_addr as u16) << 3) | (bit as u16));
    }

    pub fn lds(&mut self, rd: u8, addr: u16) {
        assert!(rd < 32);
        self.emit(0x9000 | ((rd as u16) << 4));
        self.emit(addr);
    }

    pub fn sts(&mut self, addr: u16, rr: u8) {
        assert!(rr < 32);
        self.emit(0x9200 | ((rr as u16) << 4));
        self.emit(addr);
    }

    pub fn add(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x0C00, rd, rr);
    }

    pub fn adc(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x1C00, rd, rr);
    }

    pub fn sub(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x1800, rd, rr);
    }

    pub fn cp(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x1400, rd, rr);
    }

    pub fn cpc(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x0400, rd, rr);
    }

    pub fn eor(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x2400, rd, rr);
    }

    pub fn or(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x2800, rd, rr);
    }

    pub fn and(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x2000, rd, rr);
    }

    pub fn mov(&mut self, rd: u8, rr: u8) {
        self.emit_rd_rr(0x2C00, rd, rr);
    }

    pub fn subi(&mut self, rd: u8, k: u8) {
        assert!((16..=31).contains(&rd));
        let d = (rd - 16) as u16;
        self.emit(0x5000 | (((k >> 4) as u16) << 8) | (d << 4) | ((k & 0x0F) as u16));
    }

    pub fn sbci(&mut self, rd: u8, k: u8) {
        assert!((16..=31).contains(&rd));
        let d = (rd - 16) as u16;
        self.emit(0x4000 | (((k >> 4) as u16) << 8) | (d << 4) | ((k & 0x0F) as u16));
    }

    pub fn ori(&mut self, rd: u8, k: u8) {
        assert!((16..=31).contains(&rd));
        let d = (rd - 16) as u16;
        self.emit(0x6000 | (((k >> 4) as u16) << 8) | (d << 4) | ((k & 0x0F) as u16));
    }

    pub fn andi(&mut self, rd: u8, k: u8) {
        assert!((16..=31).contains(&rd));
        let d = (rd - 16) as u16;
        self.emit(0x7000 | (((k >> 4) as u16) << 8) | (d << 4) | ((k & 0x0F) as u16));
    }

    pub fn cpi(&mut self, rd: u8, k: u8) {
        assert!((16..=31).contains(&rd));
        let d = (rd - 16) as u16;
        self.emit(0x3000 | (((k >> 4) as u16) << 8) | (d << 4) | ((k & 0x0F) as u16));
    }

    pub fn inc(&mut self, rd: u8) {
        assert!(rd < 32);
        self.emit(0x9403 | ((rd as u16) << 4));
    }

    pub fn dec(&mut self, rd: u8) {
        assert!(rd < 32);
        self.emit(0x940A | ((rd as u16) << 4));
    }

    pub fn lsr(&mut self, rd: u8) {
        assert!(rd < 32);
        self.emit(0x9406 | ((rd as u16) << 4));
    }

    pub fn push(&mut self, rd: u8) {
        assert!(rd < 32);
        self.emit(0x920F | ((rd as u16) << 4));
    }

    pub fn pop(&mut self, rd: u8) {
        assert!(rd < 32);
        self.emit(0x900F | ((rd as u16) << 4));
    }

    pub fn sbrs(&mut self, rr: u8, bit: u8) {
        assert!(rr < 32 && bit < 8);
        self.emit(0xFE00 | ((rr as u16) << 4) | (bit as u16));
    }

    pub fn sbrc(&mut self, rr: u8, bit: u8) {
        assert!(rr < 32 && bit < 8);
        self.emit(0xFC00 | ((rr as u16) << 4) | (bit as u16));
    }

    pub fn rjmp(&mut self, label: &str) {
        let pos = self.words.len();
        self.emit(0xC000);
        self.fixups.push((pos, label.to_string(), FixupKind::Rjmp));
    }

    pub fn rcall(&mut self, label: &str) {
        let pos = self.words.len();
        self.emit(0xD000);
        self.fixups.push((pos, label.to_string(), FixupKind::Rcall));
    }

    pub fn jmp(&mut self, label: &str) {
        self.emit(0x940C);
        let pos = self.words.len();
        self.emit(0x0000);
        self.fixups.push((pos, label.to_string(), FixupKind::AbsWord));
    }

    pub fn breq(&mut self, label: &str) {
        self.brbs(1, label);
    }

    pub fn brne(&mut self, label: &str) {
        self.brbc(1, label);
    }

    pub fn brsh(&mut self, label: &str) {
        self.brbc(0, label);
    }

    pub fn brlo(&mut self, label: &str) {
        self.brbs(0, label);
    }

    pub fn brge(&mut self, label: &str) {
        self.brbc(4, label);
    }

    pub fn brlt(&mut self, label: &str) {
        self.brbs(4, label);
    }

    pub fn brbs(&mut self, sreg_bit: u8, label: &str) {
        let pos = self.words.len();
        self.emit(0xF000 | (sreg_bit as u16 & 7));
        self.fixups
            .push((pos, label.to_string(), FixupKind::Brbs(sreg_bit & 7)));
    }

    pub fn brbc(&mut self, sreg_bit: u8, label: &str) {
        let pos = self.words.len();
        self.emit(0xF400 | (sreg_bit as u16 & 7));
        self.fixups
            .push((pos, label.to_string(), FixupKind::Brbc(sreg_bit & 7)));
    }

    fn emit_rd_rr(&mut self, base: u16, rd: u8, rr: u8) {
        assert!(rd < 32 && rr < 32);
        let r_lo = (rr & 0x0F) as u16;
        let r_hi = ((rr >> 4) & 1) as u16;
        self.emit(base | (r_hi << 9) | ((rd as u16) << 4) | r_lo);
    }

    pub fn finish(&mut self, label: &str) -> Result<FirmwareImage, String> {
        let mut words = self.words.clone();
        for (pos, target_name, kind) in &self.fixups {
            let target = *self
                .labels
                .get(target_name)
                .ok_or_else(|| format!("Undefined AVR label '{target_name}'"))?;
            let rel = target as isize - (*pos as isize + 1);
            match kind {
                FixupKind::Rjmp => {
                    words[*pos] = 0xC000 | ((rel as i16 as u16) & 0x0FFF);
                }
                FixupKind::Rcall => {
                    words[*pos] = 0xD000 | ((rel as i16 as u16) & 0x0FFF);
                }
                FixupKind::Brbs(bit) => {
                    let k = ((rel as i8 as u8) & 0x7F) as u16;
                    words[*pos] = 0xF000 | (k << 3) | (*bit as u16);
                }
                FixupKind::Brbc(bit) => {
                    let k = ((rel as i8 as u8) & 0x7F) as u16;
                    words[*pos] = 0xF400 | (k << 3) | (*bit as u16);
                }
                FixupKind::AbsWord => {
                    words[*pos] = target as u16;
                }
            }
        }
        Ok(FirmwareImage::from_word_slice(&words, label))
    }

    /// Packs assembled Flash words into a genuine little-endian ELF32 EM_AVR binary for loader verification.
    pub fn finish_elf32(&mut self, label: &str) -> Result<Vec<u8>, String> {
        let img = self.finish(label)?;
        let n_bytes = img.programmed_words * 2;
        let mut elf = vec![0u8; 52 + 32 + n_bytes];
        // ELF header
        elf[0..4].copy_from_slice(b"\x7FELF");
        elf[4] = 1; // ELF32
        elf[5] = 1; // Little endian
        elf[6] = 1; // EV_CURRENT
        elf[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
        elf[18..20].copy_from_slice(&83u16.to_le_bytes()); // EM_AVR
        elf[20..24].copy_from_slice(&1u32.to_le_bytes()); // version
        elf[28..32].copy_from_slice(&52u32.to_le_bytes()); // e_phoff
        elf[40..42].copy_from_slice(&52u16.to_le_bytes()); // e_ehsize
        elf[42..44].copy_from_slice(&32u16.to_le_bytes()); // e_phentsize
        elf[44..46].copy_from_slice(&1u16.to_le_bytes()); // e_phnum

        // PT_LOAD program header
        let ph = 52usize;
        elf[ph..ph + 4].copy_from_slice(&1u32.to_le_bytes()); // PT_LOAD
        elf[ph + 4..ph + 8].copy_from_slice(&84u32.to_le_bytes()); // p_offset
        elf[ph + 16..ph + 20].copy_from_slice(&(n_bytes as u32).to_le_bytes()); // p_filesz
        elf[ph + 20..ph + 24].copy_from_slice(&(n_bytes as u32).to_le_bytes()); // p_memsz
        elf[ph + 24..ph + 28].copy_from_slice(&5u32.to_le_bytes()); // PF_R | PF_X
        elf[ph + 28..ph + 32].copy_from_slice(&2u32.to_le_bytes()); // p_align

        for i in 0..img.programmed_words {
            let le = img.flash_words[i].to_le_bytes();
            elf[84 + i * 2] = le[0];
            elf[84 + i * 2 + 1] = le[1];
        }
        Ok(elf)
    }
}
