use std::collections::VecDeque;

use crate::core::datasheet::McuGpioDriver;

/// Hardware ATmega328P constants (DS40002061).
pub const ATMEGA328P_CLOCK_HZ: u64 = 16_000_000;
pub const ATMEGA328P_R_OUT_OHMS: f64 = 28.0;
pub const ATMEGA328P_R_PULLUP_OHMS: f64 = 35_000.0;

/// Exact ATmega328P memory-mapped I/O register addresses (data-space offsets 0x20..0xFF).
pub mod reg {
    pub const PINB: u16 = 0x23;
    pub const DDRB: u16 = 0x24;
    pub const PORTB: u16 = 0x25;
    pub const PINC: u16 = 0x26;
    pub const DDRC: u16 = 0x27;
    pub const PORTC: u16 = 0x28;
    pub const PIND: u16 = 0x29;
    pub const DDRD: u16 = 0x2A;
    pub const PORTD: u16 = 0x2B;

    pub const TIFR0: u16 = 0x35;
    pub const TIFR1: u16 = 0x36;
    pub const TIFR2: u16 = 0x37;
    pub const PCIFR: u16 = 0x3B;
    pub const EIFR: u16 = 0x3C;
    pub const EIMSK: u16 = 0x3D;
    pub const GPIOR0: u16 = 0x3E;
    pub const EECR: u16 = 0x3F;
    pub const EEDR: u16 = 0x40;
    pub const EEARL: u16 = 0x41;
    pub const EEARH: u16 = 0x42;
    pub const GTCCR: u16 = 0x43;
    pub const TCCR0A: u16 = 0x44;
    pub const TCCR0B: u16 = 0x45;
    pub const TCNT0: u16 = 0x46;
    pub const OCR0A: u16 = 0x47;
    pub const OCR0B: u16 = 0x48;
    pub const GPIOR1: u16 = 0x4A;
    pub const GPIOR2: u16 = 0x4B;
    pub const SPCR: u16 = 0x4C;
    pub const SPSR: u16 = 0x4D;
    pub const SPDR: u16 = 0x4E;
    pub const ACSR: u16 = 0x50;
    pub const SMCR: u16 = 0x53;
    pub const MCUSR: u16 = 0x54;
    pub const MCUCR: u16 = 0x55;
    pub const SPMCSR: u16 = 0x57;
    pub const SPL: u16 = 0x5D;
    pub const SPH: u16 = 0x5E;
    pub const SREG: u16 = 0x5F;

    pub const WDTCSR: u16 = 0x60;
    pub const CLKPR: u16 = 0x61;
    pub const PRR: u16 = 0x64;
    pub const OSCCAL: u16 = 0x66;
    pub const PCICR: u16 = 0x68;
    pub const EICRA: u16 = 0x69;
    pub const PCMSK0: u16 = 0x6B;
    pub const PCMSK1: u16 = 0x6C;
    pub const PCMSK2: u16 = 0x6D;
    pub const TIMSK0: u16 = 0x6E;
    pub const TIMSK1: u16 = 0x6F;
    pub const TIMSK2: u16 = 0x70;
    pub const ADCL: u16 = 0x78;
    pub const ADCH: u16 = 0x79;
    pub const ADCSRA: u16 = 0x7A;
    pub const ADCSRB: u16 = 0x7B;
    pub const ADMUX: u16 = 0x7C;
    pub const DIDR0: u16 = 0x7E;
    pub const DIDR1: u16 = 0x7F;
    pub const TCCR1A: u16 = 0x80;
    pub const TCCR1B: u16 = 0x81;
    pub const TCCR1C: u16 = 0x82;
    pub const TCNT1L: u16 = 0x84;
    pub const TCNT1H: u16 = 0x85;
    pub const ICR1L: u16 = 0x86;
    pub const ICR1H: u16 = 0x87;
    pub const OCR1AL: u16 = 0x88;
    pub const OCR1AH: u16 = 0x89;
    pub const OCR1BL: u16 = 0x8A;
    pub const OCR1BH: u16 = 0x8B;
    pub const TCCR2A: u16 = 0xB0;
    pub const TCCR2B: u16 = 0xB1;
    pub const TCNT2: u16 = 0xB2;
    pub const OCR2A: u16 = 0xB3;
    pub const OCR2B: u16 = 0xB4;
    pub const ASSR: u16 = 0xB6;
    pub const TWBR: u16 = 0xB8;
    pub const TWSR: u16 = 0xB9;
    pub const TWAR: u16 = 0xBA;
    pub const TWDR: u16 = 0xBB;
    pub const TWCR: u16 = 0xBC;
    pub const UCSR0A: u16 = 0xC0;
    pub const UCSR0B: u16 = 0xC1;
    pub const UCSR0C: u16 = 0xC2;
    pub const UBRR0L: u16 = 0xC4;
    pub const UBRR0H: u16 = 0xC5;
    pub const UDR0: u16 = 0xC6;
}

/// Arduino Uno R3 logical GPIO/Analog pin index:
/// 0..13 = D0..D13 (`PD0..PD7`, `PB0..PB5`), 14..19 = A0..A5 (`PC0..PC5`).
pub const UNO_DIGITAL_PIN_COUNT: usize = 20;

/// Interrupt vector numbers (word address = vector * 2 on ATmega328P).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum IrqVector {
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

#[derive(Debug, Clone)]
pub struct AtmegaPeripherals {
    // GPIO Ports
    pub ddrb: u8,
    pub portb: u8,
    pub ddrc: u8,
    pub portc: u8,
    pub ddrd: u8,
    pub portd: u8,
    pub mcucr: u8,
    pub mcusr: u8,
    pub smcr: u8,
    pub clkpr: u8,
    pub prr: u8,
    pub gpior: [u8; 3],

    // Electrical net voltages sampled from MNA solver for D0..D13 (0..13), A0..A5 (14..19), and AREF
    pub sampled_pin_v: [f64; UNO_DIGITAL_PIN_COUNT],
    pub sampled_aref_v: f64,
    pub vcc_volts: f64,
    /// Schmitt-digitized input levels for Ports B, C, D.
    pub pinb_in: u8,
    pub pinc_in: u8,
    pub pind_in: u8,
    prev_pinb_in: u8,
    prev_pinc_in: u8,
    prev_pind_in: u8,

    // External & Pin Change Interrupts
    pub eicra: u8,
    pub eimsk: u8,
    pub eifr: u8,
    pub pcicr: u8,
    pub pcifr: u8,
    pub pcmsk0: u8,
    pub pcmsk1: u8,
    pub pcmsk2: u8,

    // EEPROM
    pub eecr: u8,
    pub eedr: u8,
    pub eear: u16,
    eemp_cycles: u8,

    // Timer 0 (8-bit)
    pub tccr0a: u8,
    pub tccr0b: u8,
    pub tcnt0: u8,
    pub ocr0a: u8,
    pub ocr0b: u8,
    pub timsk0: u8,
    pub tifr0: u8,
    t0_div_acc: u16,
    t0_up: bool,
    oc0a_level: bool,
    oc0b_level: bool,

    // Timer 1 (16-bit)
    pub tccr1a: u8,
    pub tccr1b: u8,
    pub tccr1c: u8,
    pub tcnt1: u16,
    pub icr1: u16,
    pub ocr1a: u16,
    pub ocr1b: u16,
    pub timsk1: u8,
    pub tifr1: u8,
    t1_temp: u8,
    t1_div_acc: u16,
    t1_up: bool,
    oc1a_level: bool,
    oc1b_level: bool,

    // Timer 2 (8-bit)
    pub tccr2a: u8,
    pub tccr2b: u8,
    pub tcnt2: u8,
    pub ocr2a: u8,
    pub ocr2b: u8,
    pub timsk2: u8,
    pub tifr2: u8,
    t2_div_acc: u16,
    t2_up: bool,
    oc2a_level: bool,
    oc2b_level: bool,

    // 10-bit ADC
    pub admux: u8,
    pub adcsra: u8,
    pub adcsrb: u8,
    pub adcl: u8,
    pub adch: u8,
    pub didr0: u8,
    pub didr1: u8,
    adc_cycles_left: u32,
    adc_latched_lo_read: bool,

    // USART0
    pub ucsr0a: u8,
    pub ucsr0b: u8,
    pub ucsr0c: u8,
    pub ubrr0: u16,
    pub udr0_rx: u8,
    tx_active: bool,
    tx_shift_byte: u8,
    tx_cycles_left: u32,
    rx_fifo: VecDeque<u8>,
    rx_cycles_left: u32,
    pub tx_log: String,

    // Step window duty tracking (for MNA output averaging over dt)
    window_cycles: u64,
    high_cycles: [u64; UNO_DIGITAL_PIN_COUNT],
    last_duty: [Option<f64>; UNO_DIGITAL_PIN_COUNT],
}

impl Default for AtmegaPeripherals {
    fn default() -> Self {
        let mut p = Self {
            ddrb: 0,
            portb: 0,
            ddrc: 0,
            portc: 0,
            ddrd: 0,
            portd: 0,
            mcucr: 0,
            mcusr: 0x01, // PORF
            smcr: 0,
            clkpr: 0,
            prr: 0,
            gpior: [0; 3],
            sampled_pin_v: [0.0; UNO_DIGITAL_PIN_COUNT],
            sampled_aref_v: 5.0,
            vcc_volts: 5.0,
            pinb_in: 0,
            pinc_in: 0,
            pind_in: 0,
            prev_pinb_in: 0,
            prev_pinc_in: 0,
            prev_pind_in: 0,
            eicra: 0,
            eimsk: 0,
            eifr: 0,
            pcicr: 0,
            pcifr: 0,
            pcmsk0: 0,
            pcmsk1: 0,
            pcmsk2: 0,
            eecr: 0,
            eedr: 0,
            eear: 0,
            eemp_cycles: 0,
            tccr0a: 0,
            tccr0b: 0,
            tcnt0: 0,
            ocr0a: 0,
            ocr0b: 0,
            timsk0: 0,
            tifr0: 0,
            t0_div_acc: 0,
            t0_up: true,
            oc0a_level: false,
            oc0b_level: false,
            tccr1a: 0,
            tccr1b: 0,
            tccr1c: 0,
            tcnt1: 0,
            icr1: 0,
            ocr1a: 0,
            ocr1b: 0,
            timsk1: 0,
            tifr1: 0,
            t1_temp: 0,
            t1_div_acc: 0,
            t1_up: true,
            oc1a_level: false,
            oc1b_level: false,
            tccr2a: 0,
            tccr2b: 0,
            tcnt2: 0,
            ocr2a: 0,
            ocr2b: 0,
            timsk2: 0,
            tifr2: 0,
            t2_div_acc: 0,
            t2_up: true,
            oc2a_level: false,
            oc2b_level: false,
            admux: 0,
            adcsra: 0,
            adcsrb: 0,
            adcl: 0,
            adch: 0,
            didr0: 0,
            didr1: 0,
            adc_cycles_left: 0,
            adc_latched_lo_read: false,
            ucsr0a: 0x20, // UDRE0 = 1
            ucsr0b: 0,
            ucsr0c: 0x06, // 8N1
            ubrr0: 0,
            udr0_rx: 0,
            tx_active: false,
            tx_shift_byte: 0,
            tx_cycles_left: 0,
            rx_fifo: VecDeque::new(),
            rx_cycles_left: 0,
            tx_log: String::new(),
            window_cycles: 0,
            high_cycles: [0; UNO_DIGITAL_PIN_COUNT],
            last_duty: [None; UNO_DIGITAL_PIN_COUNT],
        };
        p.refresh_input_latches();
        p.eifr = 0;
        p.pcifr = 0;
        p
    }
}

impl AtmegaPeripherals {
    pub fn reset(&mut self) {
        let sampled_v = self.sampled_pin_v;
        let aref = self.sampled_aref_v;
        let vcc = self.vcc_volts;
        *self = Self::default();
        self.sampled_pin_v = sampled_v;
        self.sampled_aref_v = aref;
        self.vcc_volts = vcc;
        self.refresh_input_latches();
        self.eifr = 0;
        self.pcifr = 0;
    }

    pub fn begin_step_window(&mut self) {
        self.window_cycles = 0;
        self.high_cycles = [0; UNO_DIGITAL_PIN_COUNT];
    }

    pub fn finish_step_window(&mut self) {
        for pin in 0..UNO_DIGITAL_PIN_COUNT {
            if self.is_pin_output(pin) && self.pin_has_pwm_override(pin) && self.window_cycles > 0 {
                let d = (self.high_cycles[pin] as f64 / self.window_cycles as f64).clamp(0.0, 1.0);
                self.last_duty[pin] = Some(d);
            } else {
                self.last_duty[pin] = None;
            }
        }
    }

    pub fn sample_pin_voltage(&mut self, pin_index: usize, volts: f64) {
        if pin_index < UNO_DIGITAL_PIN_COUNT {
            self.sampled_pin_v[pin_index] = volts;
        }
    }

    /// Recomputes PINB/PINC/PIND from output drivers OR external MNA voltages and updates INT/PCINT edges.
    pub fn refresh_input_latches(&mut self) {
        let mut new_b = 0u8;
        let mut new_c = 0u8;
        let mut new_d = 0u8;
        let v_hi = (0.6 * self.vcc_volts).max(1.5);
        let v_lo = (0.3 * self.vcc_volts).max(0.7);

        for pin in 0..UNO_DIGITAL_PIN_COUNT {
            let cur_bit = match pin {
                0..=7 => (self.pind_in >> pin) & 1 != 0,
                8..=13 => (self.pinb_in >> (pin - 8)) & 1 != 0,
                14..=19 => (self.pinc_in >> (pin - 14)) & 1 != 0,
                _ => false,
            };
            let high = if self.is_pin_output(pin) {
                self.instantaneous_output_high(pin)
            } else {
                let v = self.sampled_pin_v[pin];
                if cur_bit {
                    v > v_lo
                } else {
                    v >= v_hi
                }
            };
            if high {
                match pin {
                    0..=7 => new_d |= 1 << pin,
                    8..=13 => new_b |= 1 << (pin - 8),
                    14..=19 => new_c |= 1 << (pin - 14),
                    _ => {}
                }
            }
        }

        // Pin-change interrupts (PCINT0=PB, PCINT1=PC, PCINT2=PD)
        let db = new_b ^ self.pinb_in;
        let dc = new_c ^ self.pinc_in;
        let dd = new_d ^ self.pind_in;
        if (db & self.pcmsk0) != 0 {
            self.pcifr |= 0x01;
        }
        if (dc & self.pcmsk1) != 0 {
            self.pcifr |= 0x02;
        }
        if (dd & self.pcmsk2) != 0 {
            self.pcifr |= 0x04;
        }

        // External Interrupts INT0 (PD2) and INT1 (PD3)
        self.check_ext_irq(0, (self.pind_in >> 2) & 1 != 0, (new_d >> 2) & 1 != 0);
        self.check_ext_irq(1, (self.pind_in >> 3) & 1 != 0, (new_d >> 3) & 1 != 0);

        self.prev_pinb_in = self.pinb_in;
        self.prev_pinc_in = self.pinc_in;
        self.prev_pind_in = self.pind_in;
        self.pinb_in = new_b;
        self.pinc_in = new_c;
        self.pind_in = new_d;
    }

    fn check_ext_irq(&mut self, idx: u8, prev: bool, cur: bool) {
        let isc = (self.eicra >> (idx * 2)) & 0x03;
        // Per ATmega328P datasheet, ISC=00 (low-level) does not latch EIFR; only edge modes (ISC!=0) latch EIFR.
        let trigger = match isc {
            0 => false,
            1 => prev != cur,   // Any logical change
            2 => prev && !cur,  // Falling edge
            3 => !prev && cur,  // Rising edge
            _ => false,
        };
        if trigger {
            self.eifr |= 1 << idx;
        }
    }

    pub fn is_pin_output(&self, pin: usize) -> bool {
        match pin {
            0..=7 => (self.ddrd >> pin) & 1 != 0,
            8..=13 => (self.ddrb >> (pin - 8)) & 1 != 0,
            14..=19 => (self.ddrc >> (pin - 14)) & 1 != 0,
            _ => false,
        }
    }

    pub fn is_pin_pullup_enabled(&self, pin: usize) -> bool {
        if (self.mcucr & 0x10) != 0 || self.is_pin_output(pin) {
            return false; // PUD disables pull-ups globally
        }
        match pin {
            0..=7 => (self.portd >> pin) & 1 != 0,
            8..=13 => (self.portb >> (pin - 8)) & 1 != 0,
            14..=19 => (self.portc >> (pin - 14)) & 1 != 0,
            _ => false,
        }
    }

    fn pin_has_pwm_override(&self, pin: usize) -> bool {
        match pin {
            3 => (self.tccr2a & 0x30) != 0 && (self.tccr2b & 0x07) != 0,  // OC2B
            5 => (self.tccr0a & 0x30) != 0 && (self.tccr0b & 0x07) != 0,  // OC0B
            6 => (self.tccr0a & 0xC0) != 0 && (self.tccr0b & 0x07) != 0,  // OC0A
            9 => (self.tccr1a & 0xC0) != 0 && (self.tccr1b & 0x07) != 0,  // OC1A
            10 => (self.tccr1a & 0x30) != 0 && (self.tccr1b & 0x07) != 0, // OC1B
            11 => (self.tccr2a & 0xC0) != 0 && (self.tccr2b & 0x07) != 0, // OC2A
            _ => false,
        }
    }

    pub fn instantaneous_output_high(&self, pin: usize) -> bool {
        match pin {
            3 if (self.tccr2a & 0x30) != 0 => self.oc2b_level,
            5 if (self.tccr0a & 0x30) != 0 => self.oc0b_level,
            6 if (self.tccr0a & 0xC0) != 0 => self.oc0a_level,
            9 if (self.tccr1a & 0xC0) != 0 => self.oc1a_level,
            10 if (self.tccr1a & 0x30) != 0 => self.oc1b_level,
            11 if (self.tccr2a & 0xC0) != 0 => self.oc2a_level,
            0..=7 => (self.portd >> pin) & 1 != 0,
            8..=13 => (self.portb >> (pin - 8)) & 1 != 0,
            14..=19 => (self.portc >> (pin - 14)) & 1 != 0,
            _ => false,
        }
    }

    pub fn pin_driver(&self, pin_index: usize) -> McuGpioDriver {
        if pin_index >= UNO_DIGITAL_PIN_COUNT || self.vcc_volts < 1.8 {
            return McuGpioDriver::HighZ;
        }
        // USART TX overrides PD1 when TXEN0 = 1
        if pin_index == 1 && (self.ucsr0b & 0x08) != 0 {
            let idle_or_bit = !self.tx_active;
            return McuGpioDriver::PushPull {
                target_volts: if idle_or_bit { self.vcc_volts } else { 0.0 },
                r_out_ohms: ATMEGA328P_R_OUT_OHMS,
            };
        }
        if self.is_pin_output(pin_index) {
            let drive_v = if let Some(duty) = self.last_duty[pin_index] {
                duty * self.vcc_volts
            } else if self.instantaneous_output_high(pin_index) {
                self.vcc_volts
            } else {
                0.0
            };
            McuGpioDriver::PushPull {
                target_volts: drive_v,
                r_out_ohms: ATMEGA328P_R_OUT_OHMS,
            }
        } else if self.is_pin_pullup_enabled(pin_index) {
            McuGpioDriver::PullUp {
                target_volts: self.vcc_volts,
                r_pull_ohms: ATMEGA328P_R_PULLUP_OHMS,
            }
        } else {
            McuGpioDriver::HighZ
        }
    }

    pub fn pwm_duty(&self, pin_index: usize) -> Option<f64> {
        if pin_index >= UNO_DIGITAL_PIN_COUNT || !self.is_pin_output(pin_index) {
            return None;
        }
        self.last_duty[pin_index].or_else(|| {
            if self.pin_has_pwm_override(pin_index) {
                Some(if self.instantaneous_output_high(pin_index) {
                    1.0
                } else {
                    0.0
                })
            } else {
                None
            }
        })
    }

    /// Reads an ATmega328P I/O register in data space (`0x20..=0xFF`).
    pub fn read_io(&mut self, addr: u16) -> u8 {
        match addr {
            reg::PINB => self.pinb_in,
            reg::DDRB => self.ddrb,
            reg::PORTB => self.portb,
            reg::PINC => self.pinc_in & 0x7F,
            reg::DDRC => self.ddrc & 0x7F,
            reg::PORTC => self.portc & 0x7F,
            reg::PIND => self.pind_in,
            reg::DDRD => self.ddrd,
            reg::PORTD => self.portd,
            reg::TIFR0 => self.tifr0,
            reg::TIFR1 => self.tifr1,
            reg::TIFR2 => self.tifr2,
            reg::PCIFR => self.pcifr,
            reg::EIFR => self.eifr,
            reg::EIMSK => self.eimsk,
            reg::GPIOR0 => self.gpior[0],
            reg::EECR => self.eecr,
            reg::EEDR => self.eedr,
            reg::EEARL => (self.eear & 0xFF) as u8,
            reg::EEARH => ((self.eear >> 8) & 0x03) as u8,
            reg::TCCR0A => self.tccr0a,
            reg::TCCR0B => self.tccr0b,
            reg::TCNT0 => self.tcnt0,
            reg::OCR0A => self.ocr0a,
            reg::OCR0B => self.ocr0b,
            reg::GPIOR1 => self.gpior[1],
            reg::GPIOR2 => self.gpior[2],
            reg::SMCR => self.smcr,
            reg::MCUSR => self.mcusr,
            reg::MCUCR => self.mcucr,
            reg::CLKPR => self.clkpr,
            reg::PRR => self.prr,
            reg::PCICR => self.pcicr,
            reg::EICRA => self.eicra,
            reg::PCMSK0 => self.pcmsk0,
            reg::PCMSK1 => self.pcmsk1,
            reg::PCMSK2 => self.pcmsk2,
            reg::TIMSK0 => self.timsk0,
            reg::TIMSK1 => self.timsk1,
            reg::TIMSK2 => self.timsk2,
            reg::ADCL => {
                self.adc_latched_lo_read = true;
                self.adcl
            }
            reg::ADCH => {
                self.adc_latched_lo_read = false;
                self.adch
            }
            reg::ADCSRA => self.adcsra,
            reg::ADCSRB => self.adcsrb,
            reg::ADMUX => self.admux,
            reg::DIDR0 => self.didr0,
            reg::DIDR1 => self.didr1,
            reg::TCCR1A => self.tccr1a,
            reg::TCCR1B => self.tccr1b,
            reg::TCCR1C => self.tccr1c,
            reg::TCNT1L => {
                self.t1_temp = (self.tcnt1 >> 8) as u8;
                (self.tcnt1 & 0xFF) as u8
            }
            reg::TCNT1H => self.t1_temp,
            reg::ICR1L => {
                self.t1_temp = (self.icr1 >> 8) as u8;
                (self.icr1 & 0xFF) as u8
            }
            reg::ICR1H => self.t1_temp,
            reg::OCR1AL => (self.ocr1a & 0xFF) as u8,
            reg::OCR1AH => (self.ocr1a >> 8) as u8,
            reg::OCR1BL => (self.ocr1b & 0xFF) as u8,
            reg::OCR1BH => (self.ocr1b >> 8) as u8,
            reg::TCCR2A => self.tccr2a,
            reg::TCCR2B => self.tccr2b,
            reg::TCNT2 => self.tcnt2,
            reg::OCR2A => self.ocr2a,
            reg::OCR2B => self.ocr2b,
            reg::UCSR0A => self.ucsr0a,
            reg::UCSR0B => self.ucsr0b,
            reg::UCSR0C => self.ucsr0c,
            reg::UBRR0L => (self.ubrr0 & 0xFF) as u8,
            reg::UBRR0H => ((self.ubrr0 >> 8) & 0x0F) as u8,
            reg::UDR0 => {
                self.ucsr0a &= !0x80; // clear RXC0
                self.udr0_rx
            }
            _ => 0,
        }
    }

    /// Writes an ATmega328P I/O register in data space (`0x20..=0xFF`).
    pub fn write_io(&mut self, addr: u16, val: u8, eeprom: &mut [u8]) {
        match addr {
            reg::PINB => {
                self.portb ^= val;
                self.refresh_input_latches();
            }
            reg::DDRB => {
                self.ddrb = val;
                self.refresh_input_latches();
            }
            reg::PORTB => {
                self.portb = val;
                self.refresh_input_latches();
            }
            reg::PINC => {
                self.portc ^= val & 0x7F;
                self.refresh_input_latches();
            }
            reg::DDRC => {
                self.ddrc = val & 0x7F;
                self.refresh_input_latches();
            }
            reg::PORTC => {
                self.portc = val & 0x7F;
                self.refresh_input_latches();
            }
            reg::PIND => {
                self.portd ^= val;
                self.refresh_input_latches();
            }
            reg::DDRD => {
                self.ddrd = val;
                self.refresh_input_latches();
            }
            reg::PORTD => {
                self.portd = val;
                self.refresh_input_latches();
            }
            // TIFR / EIFR / PCIFR: write-1-to-clear
            reg::TIFR0 => self.tifr0 &= !val,
            reg::TIFR1 => self.tifr1 &= !val,
            reg::TIFR2 => self.tifr2 &= !val,
            reg::PCIFR => self.pcifr &= !val,
            reg::EIFR => self.eifr &= !val,
            reg::EIMSK => self.eimsk = val & 0x03,
            reg::GPIOR0 => self.gpior[0] = val,
            reg::EECR => {
                if (val & 0x04) != 0 {
                    // EEMPE armed for 4 CPU cycles
                    self.eemp_cycles = 4;
                }
                if (val & 0x02) != 0 && self.eemp_cycles > 0 {
                    let idx = (self.eear as usize).min(eeprom.len().saturating_sub(1));
                    eeprom[idx] = self.eedr;
                }
                if (val & 0x01) != 0 {
                    let idx = (self.eear as usize).min(eeprom.len().saturating_sub(1));
                    self.eedr = eeprom[idx];
                }
                self.eecr = val & 0x30;
            }
            reg::EEDR => self.eedr = val,
            reg::EEARL => self.eear = (self.eear & 0x0300) | (val as u16),
            reg::EEARH => self.eear = (self.eear & 0x00FF) | (((val & 0x03) as u16) << 8),
            reg::GTCCR => {
                if (val & 0x01) != 0 {
                    self.t0_div_acc = 0;
                    self.t1_div_acc = 0;
                }
                if (val & 0x02) != 0 {
                    self.t2_div_acc = 0;
                }
            }
            reg::TCCR0A => self.tccr0a = val,
            reg::TCCR0B => self.tccr0b = val,
            reg::TCNT0 => self.tcnt0 = val,
            reg::OCR0A => self.ocr0a = val,
            reg::OCR0B => self.ocr0b = val,
            reg::GPIOR1 => self.gpior[1] = val,
            reg::GPIOR2 => self.gpior[2] = val,
            reg::SMCR => self.smcr = val,
            reg::MCUSR => self.mcusr = val,
            reg::MCUCR => self.mcucr = val,
            reg::CLKPR => self.clkpr = val,
            reg::PRR => self.prr = val,
            reg::PCICR => self.pcicr = val & 0x07,
            reg::EICRA => self.eicra = val & 0x0F,
            reg::PCMSK0 => self.pcmsk0 = val,
            reg::PCMSK1 => self.pcmsk1 = val & 0x7F,
            reg::PCMSK2 => self.pcmsk2 = val,
            reg::TIMSK0 => self.timsk0 = val & 0x07,
            reg::TIMSK1 => self.timsk1 = val & 0x27,
            reg::TIMSK2 => self.timsk2 = val & 0x07,
            reg::ADCSRA => {
                let clear_adif = (val & 0x10) != 0;
                let prev_adsc = (self.adcsra & 0x40) != 0;
                let prev_adif = (self.adcsra & 0x10) != 0 && !clear_adif;
                self.adcsra = (val & !0x10) | if prev_adif { 0x10 } else { 0 };
                if (val & 0x80) != 0 && (val & 0x40) != 0 && !prev_adsc {
                    self.start_adc_conversion();
                } else if (val & 0x80) == 0 {
                    self.adc_cycles_left = 0;
                    self.adcsra &= !0x40;
                }
            }
            reg::ADCSRB => self.adcsrb = val,
            reg::ADMUX => self.admux = val,
            reg::DIDR0 => self.didr0 = val,
            reg::DIDR1 => self.didr1 = val,
            reg::TCCR1A => self.tccr1a = val,
            reg::TCCR1B => self.tccr1b = val,
            reg::TCCR1C => {
                if (val & 0x80) != 0 {
                    self.oc1a_level = !self.oc1a_level;
                }
                if (val & 0x40) != 0 {
                    self.oc1b_level = !self.oc1b_level;
                }
            }
            reg::TCNT1H | reg::ICR1H | reg::OCR1AH | reg::OCR1BH => {
                self.t1_temp = val;
            }
            reg::TCNT1L => {
                self.tcnt1 = ((self.t1_temp as u16) << 8) | (val as u16);
            }
            reg::ICR1L => {
                self.icr1 = ((self.t1_temp as u16) << 8) | (val as u16);
            }
            reg::OCR1AL => {
                self.ocr1a = ((self.t1_temp as u16) << 8) | (val as u16);
            }
            reg::OCR1BL => {
                self.ocr1b = ((self.t1_temp as u16) << 8) | (val as u16);
            }
            reg::TCCR2A => self.tccr2a = val,
            reg::TCCR2B => self.tccr2b = val,
            reg::TCNT2 => self.tcnt2 = val,
            reg::OCR2A => self.ocr2a = val,
            reg::OCR2B => self.ocr2b = val,
            reg::UCSR0A => {
                // TXC0 cleared by writing 1; U2X0 (bit 1) & MPCM0 (bit 0) writable
                let txc_next = if (val & 0x40) != 0 {
                    0
                } else {
                    self.ucsr0a & 0x40
                };
                self.ucsr0a = (self.ucsr0a & 0xA0) | txc_next | (val & 0x03);
            }
            reg::UCSR0B => self.ucsr0b = val,
            reg::UCSR0C => self.ucsr0c = val,
            reg::UBRR0L => self.ubrr0 = (self.ubrr0 & 0x0F00) | (val as u16),
            reg::UBRR0H => self.ubrr0 = (self.ubrr0 & 0x00FF) | (((val & 0x0F) as u16) << 8),
            reg::UDR0 => {
                if (self.ucsr0b & 0x08) != 0 {
                    self.tx_shift_byte = val;
                    self.tx_active = true;
                    let div = if (self.ucsr0a & 0x02) != 0 { 8 } else { 16 };
                    let cycles_per_frame =
                        ((self.ubrr0 as u32 + 1) * div * 10).max(80);
                    self.tx_cycles_left = cycles_per_frame;
                    // UDRE0 remains 0 while buffered, or immediately shifts into shift reg -> ready
                    self.ucsr0a &= !0x60; // clear UDRE0 & TXC0 during shift
                }
            }
            _ => {}
        }
    }

    fn start_adc_conversion(&mut self) {
        let ps_bits = self.adcsra & 0x07;
        let prescaler = match ps_bits {
            0 | 1 => 2,
            2 => 4,
            3 => 8,
            4 => 16,
            5 => 32,
            6 => 64,
            _ => 128,
        };
        self.adc_cycles_left = 13 * prescaler;
        self.adcsra |= 0x40;
    }

    fn finish_adc_conversion(&mut self) {
        let mux = self.admux & 0x0F;
        let refs = (self.admux >> 6) & 0x03;
        let v_ref = match refs {
            0 => self.sampled_aref_v.max(0.1),
            1 => self.vcc_volts.max(0.1),
            3 => 1.1,
            _ => self.vcc_volts.max(0.1),
        };
        let v_in = match mux {
            0..=5 => self.sampled_pin_v[14 + mux as usize],
            14 => 1.1,
            15 => 0.0,
            _ => 0.0,
        };
        let code = ((v_in / v_ref) * 1024.0).floor().clamp(0.0, 1023.0) as u16;
        if (self.admux & 0x20) != 0 {
            // ADLAR left-adjusted
            self.adcl = ((code & 0x03) << 6) as u8;
            self.adch = (code >> 2) as u8;
        } else {
            self.adcl = (code & 0xFF) as u8;
            self.adch = ((code >> 8) & 0x03) as u8;
        }
        self.adcsra &= !0x40; // clear ADSC
        self.adcsra |= 0x10; // set ADIF
        if (self.adcsra & 0x20) != 0 && (self.adcsrb & 0x07) == 0 {
            self.start_adc_conversion(); // free-running mode
        }
    }

    /// Advances all peripherals by `cpu_cycles` (typically 1..4 cycles per instruction).
    pub fn tick_cycles(&mut self, cpu_cycles: u32) {
        if self.eemp_cycles > 0 {
            self.eemp_cycles = self.eemp_cycles.saturating_sub(cpu_cycles as u8);
        }

        self.tick_timer0(cpu_cycles);
        self.tick_timer1(cpu_cycles);
        self.tick_timer2(cpu_cycles);

        if self.adc_cycles_left > 0 {
            if cpu_cycles >= self.adc_cycles_left {
                self.adc_cycles_left = 0;
                self.finish_adc_conversion();
            } else {
                self.adc_cycles_left -= cpu_cycles;
            }
        }

        // USART0 TX shifter
        if self.tx_active {
            if cpu_cycles >= self.tx_cycles_left {
                self.tx_cycles_left = 0;
                self.tx_active = false;
                self.tx_log.push(self.tx_shift_byte as char);
                self.ucsr0a |= 0x60; // UDRE0 + TXC0
            } else {
                self.tx_cycles_left -= cpu_cycles;
            }
        }

        // USART0 RX FIFO
        if !self.rx_fifo.is_empty() && (self.ucsr0b & 0x10) != 0 && (self.ucsr0a & 0x80) == 0 {
            if self.rx_cycles_left <= cpu_cycles {
                if let Some(b) = self.rx_fifo.pop_front() {
                    self.udr0_rx = b;
                    self.ucsr0a |= 0x80; // RXC0
                    let div = if (self.ucsr0a & 0x02) != 0 { 8 } else { 16 };
                    self.rx_cycles_left = ((self.ubrr0 as u32 + 1) * div * 10).max(80);
                }
            } else {
                self.rx_cycles_left -= cpu_cycles;
            }
        }

        // Accumulate PWM / output high cycles for accurate MNA average drive
        let cyc = cpu_cycles as u64;
        self.window_cycles += cyc;
        for pin in 0..UNO_DIGITAL_PIN_COUNT {
            if self.is_pin_output(pin) && self.instantaneous_output_high(pin) {
                self.high_cycles[pin] += cyc;
            }
        }
    }

    pub fn push_serial_rx(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.rx_fifo.push_back(b);
        }
    }

    pub fn drain_serial_tx(&mut self) -> String {
        std::mem::take(&mut self.tx_log)
    }

    fn tick_timer0(&mut self, cpu_cycles: u32) {
        let cs = self.tccr0b & 0x07;
        let div = match cs {
            1 => 1,
            2 => 8,
            3 => 64,
            4 => 256,
            5 => 1024,
            _ => return,
        };
        let total = self.t0_div_acc as u32 + cpu_cycles;
        let ticks = total / div;
        self.t0_div_acc = (total % div) as u16;
        let wgm = ((self.tccr0b & 0x08) >> 1) | (self.tccr0a & 0x03);
        let com_a = (self.tccr0a >> 6) & 0x03;
        let com_b = (self.tccr0a >> 4) & 0x03;

        for _ in 0..ticks {
            match wgm {
                0 => {
                    // Normal
                    let (next, ovf) = self.tcnt0.overflowing_add(1);
                    self.tcnt0 = next;
                    if self.tcnt0 == self.ocr0a {
                        self.tifr0 |= 0x02;
                        apply_nonpwm_com(&mut self.oc0a_level, com_a);
                    }
                    if self.tcnt0 == self.ocr0b {
                        self.tifr0 |= 0x04;
                        apply_nonpwm_com(&mut self.oc0b_level, com_b);
                    }
                    if ovf {
                        self.tifr0 |= 0x01;
                    }
                }
                2 => {
                    // CTC (TOP = OCR0A)
                    let top = self.ocr0a;
                    if self.tcnt0 == top {
                        self.tcnt0 = 0;
                        self.tifr0 |= 0x02;
                        apply_nonpwm_com(&mut self.oc0a_level, com_a);
                    } else {
                        self.tcnt0 = self.tcnt0.wrapping_add(1);
                        if self.tcnt0 == self.ocr0a {
                            self.tifr0 |= 0x02;
                            apply_nonpwm_com(&mut self.oc0a_level, com_a);
                        }
                    }
                    if self.tcnt0 == self.ocr0b {
                        self.tifr0 |= 0x04;
                        apply_nonpwm_com(&mut self.oc0b_level, com_b);
                    }
                }
                3 | 7 => {
                    // Fast PWM (TOP = 0xFF or OCR0A)
                    let top = if wgm == 7 { self.ocr0a } else { 0xFF };
                    if self.tcnt0 >= top {
                        self.tcnt0 = 0;
                        self.tifr0 |= 0x01;
                        if com_a == 2 {
                            self.oc0a_level = self.ocr0a > 0;
                        } else if com_a == 3 {
                            self.oc0a_level = self.ocr0a == 0;
                        }
                        if com_b == 2 {
                            self.oc0b_level = self.ocr0b > 0;
                        } else if com_b == 3 {
                            self.oc0b_level = self.ocr0b == 0;
                        }
                    } else {
                        self.tcnt0 = self.tcnt0.wrapping_add(1);
                        if self.tcnt0 == self.ocr0a {
                            self.tifr0 |= 0x02;
                            if com_a == 2 {
                                self.oc0a_level = false;
                            } else if com_a == 3 {
                                self.oc0a_level = true;
                            }
                        }
                        if self.tcnt0 == self.ocr0b {
                            self.tifr0 |= 0x04;
                            if com_b == 2 {
                                self.oc0b_level = false;
                            } else if com_b == 3 {
                                self.oc0b_level = true;
                            }
                        }
                    }
                }
                1 | 5 => {
                    // Phase-correct PWM
                    let top = if wgm == 5 { self.ocr0a } else { 0xFF };
                    if self.t0_up {
                        if self.tcnt0 >= top {
                            self.t0_up = false;
                            if top > 0 {
                                self.tcnt0 = self.tcnt0.saturating_sub(1);
                            }
                        } else {
                            self.tcnt0 = self.tcnt0.wrapping_add(1);
                        }
                    } else if self.tcnt0 == 0 {
                        self.t0_up = true;
                        self.tifr0 |= 0x01;
                        self.tcnt0 = 1.min(top);
                    } else {
                        self.tcnt0 -= 1;
                    }
                    update_phase_pwm(&mut self.oc0a_level, com_a, self.tcnt0, self.ocr0a, self.t0_up);
                    update_phase_pwm(&mut self.oc0b_level, com_b, self.tcnt0, self.ocr0b, self.t0_up);
                    if self.tcnt0 == self.ocr0a {
                        self.tifr0 |= 0x02;
                    }
                    if self.tcnt0 == self.ocr0b {
                        self.tifr0 |= 0x04;
                    }
                }
                _ => {
                    let (next, ovf) = self.tcnt0.overflowing_add(1);
                    self.tcnt0 = next;
                    if ovf {
                        self.tifr0 |= 0x01;
                    }
                }
            }
        }
    }

    fn tick_timer1(&mut self, cpu_cycles: u32) {
        let cs = self.tccr1b & 0x07;
        let div = match cs {
            1 => 1,
            2 => 8,
            3 => 64,
            4 => 256,
            5 => 1024,
            _ => return,
        };
        let total = self.t1_div_acc as u32 + cpu_cycles;
        let ticks = total / div;
        self.t1_div_acc = (total % div) as u16;
        let wgm = ((self.tccr1b & 0x18) >> 1) | (self.tccr1a & 0x03);
        let com_a = (self.tccr1a >> 6) & 0x03;
        let com_b = (self.tccr1a >> 4) & 0x03;

        for _ in 0..ticks {
            match wgm {
                0 => {
                    let (next, ovf) = self.tcnt1.overflowing_add(1);
                    self.tcnt1 = next;
                    if self.tcnt1 == self.ocr1a {
                        self.tifr1 |= 0x02;
                        apply_nonpwm_com(&mut self.oc1a_level, com_a);
                    }
                    if self.tcnt1 == self.ocr1b {
                        self.tifr1 |= 0x04;
                        apply_nonpwm_com(&mut self.oc1b_level, com_b);
                    }
                    if ovf {
                        self.tifr1 |= 0x01;
                    }
                }
                4 | 12 => {
                    let top = if wgm == 12 { self.icr1 } else { self.ocr1a };
                    if self.tcnt1 == top {
                        self.tcnt1 = 0;
                        self.tifr1 |= 0x02;
                        apply_nonpwm_com(&mut self.oc1a_level, com_a);
                    } else {
                        self.tcnt1 = self.tcnt1.wrapping_add(1);
                        if self.tcnt1 == self.ocr1a {
                            self.tifr1 |= 0x02;
                            apply_nonpwm_com(&mut self.oc1a_level, com_a);
                        }
                    }
                    if self.tcnt1 == self.ocr1b {
                        self.tifr1 |= 0x04;
                        apply_nonpwm_com(&mut self.oc1b_level, com_b);
                    }
                }
                5 | 6 | 7 | 14 | 15 => {
                    let top = match wgm {
                        5 => 0x00FF,
                        6 => 0x01FF,
                        7 => 0x03FF,
                        14 => self.icr1,
                        _ => self.ocr1a,
                    };
                    if self.tcnt1 >= top {
                        self.tcnt1 = 0;
                        self.tifr1 |= 0x01;
                        if com_a == 2 {
                            self.oc1a_level = self.ocr1a > 0;
                        } else if com_a == 3 {
                            self.oc1a_level = self.ocr1a == 0;
                        }
                        if com_b == 2 {
                            self.oc1b_level = self.ocr1b > 0;
                        } else if com_b == 3 {
                            self.oc1b_level = self.ocr1b == 0;
                        }
                    } else {
                        self.tcnt1 = self.tcnt1.wrapping_add(1);
                        if self.tcnt1 == self.ocr1a {
                            self.tifr1 |= 0x02;
                            if com_a == 2 {
                                self.oc1a_level = false;
                            } else if com_a == 3 {
                                self.oc1a_level = true;
                            }
                        }
                        if self.tcnt1 == self.ocr1b {
                            self.tifr1 |= 0x04;
                            if com_b == 2 {
                                self.oc1b_level = false;
                            } else if com_b == 3 {
                                self.oc1b_level = true;
                            }
                        }
                    }
                }
                1 | 2 | 3 | 10 | 11 => {
                    let top = match wgm {
                        1 => 0x00FF,
                        2 => 0x01FF,
                        3 => 0x03FF,
                        10 => self.icr1,
                        _ => self.ocr1a,
                    };
                    if self.t1_up {
                        if self.tcnt1 >= top {
                            self.t1_up = false;
                            if top > 0 {
                                self.tcnt1 = self.tcnt1.saturating_sub(1);
                            }
                        } else {
                            self.tcnt1 = self.tcnt1.wrapping_add(1);
                        }
                    } else if self.tcnt1 == 0 {
                        self.t1_up = true;
                        self.tifr1 |= 0x01;
                        self.tcnt1 = 1.min(top);
                    } else {
                        self.tcnt1 -= 1;
                    }
                    update_phase_pwm_u16(&mut self.oc1a_level, com_a, self.tcnt1, self.ocr1a, self.t1_up);
                    update_phase_pwm_u16(&mut self.oc1b_level, com_b, self.tcnt1, self.ocr1b, self.t1_up);
                    if self.tcnt1 == self.ocr1a {
                        self.tifr1 |= 0x02;
                    }
                    if self.tcnt1 == self.ocr1b {
                        self.tifr1 |= 0x04;
                    }
                }
                _ => {
                    let (next, ovf) = self.tcnt1.overflowing_add(1);
                    self.tcnt1 = next;
                    if ovf {
                        self.tifr1 |= 0x01;
                    }
                }
            }
        }
    }

    fn tick_timer2(&mut self, cpu_cycles: u32) {
        let cs = self.tccr2b & 0x07;
        let div = match cs {
            1 => 1,
            2 => 8,
            3 => 32,
            4 => 64,
            5 => 128,
            6 => 256,
            7 => 1024,
            _ => return,
        };
        let total = self.t2_div_acc as u32 + cpu_cycles;
        let ticks = total / div;
        self.t2_div_acc = (total % div) as u16;
        let wgm = ((self.tccr2b & 0x08) >> 1) | (self.tccr2a & 0x03);
        let com_a = (self.tccr2a >> 6) & 0x03;
        let com_b = (self.tccr2a >> 4) & 0x03;

        for _ in 0..ticks {
            match wgm {
                0 => {
                    let (next, ovf) = self.tcnt2.overflowing_add(1);
                    self.tcnt2 = next;
                    if self.tcnt2 == self.ocr2a {
                        self.tifr2 |= 0x02;
                        apply_nonpwm_com(&mut self.oc2a_level, com_a);
                    }
                    if self.tcnt2 == self.ocr2b {
                        self.tifr2 |= 0x04;
                        apply_nonpwm_com(&mut self.oc2b_level, com_b);
                    }
                    if ovf {
                        self.tifr2 |= 0x01;
                    }
                }
                2 => {
                    if self.tcnt2 == self.ocr2a {
                        self.tcnt2 = 0;
                        self.tifr2 |= 0x02;
                        apply_nonpwm_com(&mut self.oc2a_level, com_a);
                    } else {
                        self.tcnt2 = self.tcnt2.wrapping_add(1);
                        if self.tcnt2 == self.ocr2a {
                            self.tifr2 |= 0x02;
                            apply_nonpwm_com(&mut self.oc2a_level, com_a);
                        }
                    }
                    if self.tcnt2 == self.ocr2b {
                        self.tifr2 |= 0x04;
                        apply_nonpwm_com(&mut self.oc2b_level, com_b);
                    }
                }
                3 | 7 => {
                    let top = if wgm == 7 { self.ocr2a } else { 0xFF };
                    if self.tcnt2 >= top {
                        self.tcnt2 = 0;
                        self.tifr2 |= 0x01;
                        if com_a == 2 {
                            self.oc2a_level = self.ocr2a > 0;
                        } else if com_a == 3 {
                            self.oc2a_level = self.ocr2a == 0;
                        }
                        if com_b == 2 {
                            self.oc2b_level = self.ocr2b > 0;
                        } else if com_b == 3 {
                            self.oc2b_level = self.ocr2b == 0;
                        }
                    } else {
                        self.tcnt2 = self.tcnt2.wrapping_add(1);
                        if self.tcnt2 == self.ocr2a {
                            self.tifr2 |= 0x02;
                            if com_a == 2 {
                                self.oc2a_level = false;
                            } else if com_a == 3 {
                                self.oc2a_level = true;
                            }
                        }
                        if self.tcnt2 == self.ocr2b {
                            self.tifr2 |= 0x04;
                            if com_b == 2 {
                                self.oc2b_level = false;
                            } else if com_b == 3 {
                                self.oc2b_level = true;
                            }
                        }
                    }
                }
                1 | 5 => {
                    let top = if wgm == 5 { self.ocr2a } else { 0xFF };
                    if self.t2_up {
                        if self.tcnt2 >= top {
                            self.t2_up = false;
                            if top > 0 {
                                self.tcnt2 = self.tcnt2.saturating_sub(1);
                            }
                        } else {
                            self.tcnt2 = self.tcnt2.wrapping_add(1);
                        }
                    } else if self.tcnt2 == 0 {
                        self.t2_up = true;
                        self.tifr2 |= 0x01;
                        self.tcnt2 = 1.min(top);
                    } else {
                        self.tcnt2 -= 1;
                    }
                    update_phase_pwm(&mut self.oc2a_level, com_a, self.tcnt2, self.ocr2a, self.t2_up);
                    update_phase_pwm(&mut self.oc2b_level, com_b, self.tcnt2, self.ocr2b, self.t2_up);
                    if self.tcnt2 == self.ocr2a {
                        self.tifr2 |= 0x02;
                    }
                    if self.tcnt2 == self.ocr2b {
                        self.tifr2 |= 0x04;
                    }
                }
                _ => {
                    let (next, ovf) = self.tcnt2.overflowing_add(1);
                    self.tcnt2 = next;
                    if ovf {
                        self.tifr2 |= 0x01;
                    }
                }
            }
        }
    }

    /// Scans pending enabled interrupts in exact ATmega328P priority order and clears auto-cleared flags.
    pub fn take_pending_irq(&mut self) -> Option<IrqVector> {
        if (self.eimsk & 0x01) != 0 {
            let isc0 = self.eicra & 0x03;
            if isc0 == 0 {
                if (self.pind_in & 0x04) == 0 {
                    return Some(IrqVector::Int0);
                }
            } else if (self.eifr & 0x01) != 0 {
                self.eifr &= !0x01;
                return Some(IrqVector::Int0);
            }
        }
        if (self.eimsk & 0x02) != 0 {
            let isc1 = (self.eicra >> 2) & 0x03;
            if isc1 == 0 {
                if (self.pind_in & 0x08) == 0 {
                    return Some(IrqVector::Int1);
                }
            } else if (self.eifr & 0x02) != 0 {
                self.eifr &= !0x02;
                return Some(IrqVector::Int1);
            }
        }
        if (self.pcicr & 0x01) != 0 && (self.pcifr & 0x01) != 0 {
            self.pcifr &= !0x01;
            return Some(IrqVector::PcInt0);
        }
        if (self.pcicr & 0x02) != 0 && (self.pcifr & 0x02) != 0 {
            self.pcifr &= !0x02;
            return Some(IrqVector::PcInt1);
        }
        if (self.pcicr & 0x04) != 0 && (self.pcifr & 0x04) != 0 {
            self.pcifr &= !0x04;
            return Some(IrqVector::PcInt2);
        }
        if (self.timsk2 & 0x02) != 0 && (self.tifr2 & 0x02) != 0 {
            self.tifr2 &= !0x02;
            return Some(IrqVector::Timer2CompA);
        }
        if (self.timsk2 & 0x04) != 0 && (self.tifr2 & 0x04) != 0 {
            self.tifr2 &= !0x04;
            return Some(IrqVector::Timer2CompB);
        }
        if (self.timsk2 & 0x01) != 0 && (self.tifr2 & 0x01) != 0 {
            self.tifr2 &= !0x01;
            return Some(IrqVector::Timer2Ovf);
        }
        if (self.timsk1 & 0x02) != 0 && (self.tifr1 & 0x02) != 0 {
            self.tifr1 &= !0x02;
            return Some(IrqVector::Timer1CompA);
        }
        if (self.timsk1 & 0x04) != 0 && (self.tifr1 & 0x04) != 0 {
            self.tifr1 &= !0x04;
            return Some(IrqVector::Timer1CompB);
        }
        if (self.timsk1 & 0x01) != 0 && (self.tifr1 & 0x01) != 0 {
            self.tifr1 &= !0x01;
            return Some(IrqVector::Timer1Ovf);
        }
        if (self.timsk0 & 0x02) != 0 && (self.tifr0 & 0x02) != 0 {
            self.tifr0 &= !0x02;
            return Some(IrqVector::Timer0CompA);
        }
        if (self.timsk0 & 0x04) != 0 && (self.tifr0 & 0x04) != 0 {
            self.tifr0 &= !0x04;
            return Some(IrqVector::Timer0CompB);
        }
        if (self.timsk0 & 0x01) != 0 && (self.tifr0 & 0x01) != 0 {
            self.tifr0 &= !0x01;
            return Some(IrqVector::Timer0Ovf);
        }
        if (self.ucsr0b & 0x80) != 0 && (self.ucsr0a & 0x80) != 0 {
            return Some(IrqVector::UsartRx);
        }
        if (self.ucsr0b & 0x20) != 0 && (self.ucsr0a & 0x20) != 0 {
            return Some(IrqVector::UsartUdre);
        }
        if (self.ucsr0b & 0x40) != 0 && (self.ucsr0a & 0x40) != 0 {
            self.ucsr0a &= !0x40;
            return Some(IrqVector::UsartTx);
        }
        if (self.adcsra & 0x08) != 0 && (self.adcsra & 0x10) != 0 {
            self.adcsra &= !0x10;
            return Some(IrqVector::Adc);
        }
        None
    }
}

fn apply_nonpwm_com(level: &mut bool, com: u8) {
    match com {
        1 => *level = !*level,
        2 => *level = false,
        3 => *level = true,
        _ => {}
    }
}

fn update_phase_pwm(level: &mut bool, com: u8, tcnt: u8, ocr: u8, up: bool) {
    if tcnt == ocr {
        match com {
            2 => *level = !up,
            3 => *level = up,
            _ => {}
        }
    }
}

fn update_phase_pwm_u16(level: &mut bool, com: u8, tcnt: u16, ocr: u16, up: bool) {
    if tcnt == ocr {
        match com {
            2 => *level = !up,
            3 => *level = up,
            _ => {}
        }
    }
}
