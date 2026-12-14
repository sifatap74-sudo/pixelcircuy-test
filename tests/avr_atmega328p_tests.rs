use pixelcircuit::core::datasheet::McuGpioDriver;
use pixelcircuit::sim::avr::cpu::Atmega328pCpu;
use pixelcircuit::sim::avr::loader::{
    load_firmware_bytes, parse_intel_hex, AvrAsm,
};
use pixelcircuit::sim::avr::peripherals::reg;
use pixelcircuit::sim::mcu_toolchain::detect_avr_toolchain;

#[test]
fn avr_core_alu_sreg_stack_branches_and_sram_execute_accurately() {
    let mut asm = AvrAsm::new();
    // Initialize SP = 0x08FF
    asm.ldi(16, 0xFF);
    asm.out(0x3D, 16);
    asm.ldi(16, 0x08);
    asm.out(0x3E, 16);

    // ALU + SREG carry/zero/half-carry tests
    asm.ldi(16, 0xF5);
    asm.ldi(17, 0x10);
    asm.add(16, 17); // r16 = 0x05, C=1
    asm.ldi(18, 0x01);
    asm.ldi(19, 0x02);
    asm.adc(18, 19); // r18 = 0x01 + 0x02 + 1 = 0x04
    asm.subi(18, 0x04); // r18 = 0x00, Z=1
    asm.brne("fail");

    // Push/Pop & subroutine call
    asm.ldi(20, 0x5A);
    asm.push(20);
    asm.rcall("sub_double");
    asm.pop(21); // r21 = 0x5A unchanged
    asm.sts(0x0120, 20); // SRAM 0x0120 = 0xB4
    asm.lds(22, 0x0120);
    asm.cpi(22, 0xB4);
    asm.brne("fail");
    asm.rjmp("done");

    asm.label("sub_double");
    asm.add(20, 20); // 0x5A * 2 = 0xB4
    asm.ret();

    asm.label("fail");
    asm.ldi(23, 0xEE);
    asm.label("done");
    asm.nop();

    let img = asm.finish("alu_test").unwrap();
    let mut cpu = Atmega328pCpu::new();
    cpu.load_firmware(&img);
    cpu.run_cycles(80);

    assert_eq!(cpu.r[16], 0x05);
    assert_eq!(cpu.r[18], 0x00);
    assert_eq!(cpu.r[20], 0xB4);
    assert_eq!(cpu.r[21], 0x5A);
    assert_eq!(cpu.r[22], 0xB4);
    assert_eq!(cpu.r[23], 0x00);
    assert_eq!(cpu.sp, 0x08FF);
}

#[test]
fn intel_hex_and_elf32_em_avr_loaders_roundtrip_and_validate() {
    let mut asm = AvrAsm::new();
    asm.ldi(16, 0x42);
    asm.sbi(0x04, 5);
    asm.sbi(0x05, 5);
    let img = asm.finish("hex_elf_test").unwrap();

    // 1. Intel HEX roundtrip
    let hex_str = img.to_intel_hex();
    let parsed_hex = parse_intel_hex(&hex_str, "test.hex").expect("valid Intel HEX");
    assert_eq!(parsed_hex.programmed_words, img.programmed_words);
    assert_eq!(
        &parsed_hex.flash_words[..img.programmed_words],
        &img.flash_words[..img.programmed_words]
    );

    // 2. Construct valid minimal little-endian ELF32 (e_machine = 83 = EM_AVR)
    let code_bytes: Vec<u8> = img.flash_words[..img.programmed_words]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let p_offset = 52u32 + 32u32; // ELF header + 1 Phdr
    let mut elf = vec![0u8; p_offset as usize + code_bytes.len()];
    // e_ident
    elf[0..4].copy_from_slice(b"\x7FELF");
    elf[4] = 1; // ELFCLASS32
    elf[5] = 1; // ELFDATA2LSB
    elf[6] = 1; // EV_CURRENT
    elf[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    elf[18..20].copy_from_slice(&83u16.to_le_bytes()); // EM_AVR
    elf[20..24].copy_from_slice(&1u32.to_le_bytes()); // e_version
    elf[28..32].copy_from_slice(&52u32.to_le_bytes()); // e_phoff
    elf[40..42].copy_from_slice(&52u16.to_le_bytes()); // e_ehsize
    elf[42..44].copy_from_slice(&32u16.to_le_bytes()); // e_phentsize
    elf[44..46].copy_from_slice(&1u16.to_le_bytes()); // e_phnum

    // Program header (PT_LOAD = 1 at paddr = 0x0000)
    let ph = 52usize;
    elf[ph..ph + 4].copy_from_slice(&1u32.to_le_bytes()); // p_type
    elf[ph + 4..ph + 8].copy_from_slice(&p_offset.to_le_bytes());
    elf[ph + 16..ph + 20].copy_from_slice(&(code_bytes.len() as u32).to_le_bytes()); // p_filesz
    elf[ph + 20..ph + 24].copy_from_slice(&(code_bytes.len() as u32).to_le_bytes()); // p_memsz
    elf[p_offset as usize..].copy_from_slice(&code_bytes);

    let parsed_elf = load_firmware_bytes(&elf, "blink.elf").expect("valid EM_AVR ELF32");
    assert_eq!(parsed_elf.programmed_words, img.programmed_words);
    assert_eq!(
        &parsed_elf.flash_words[..img.programmed_words],
        &img.flash_words[..img.programmed_words]
    );

    // Reject wrong ELF architecture cleanly
    let mut bad_elf = elf.clone();
    bad_elf[18..20].copy_from_slice(&62u16.to_le_bytes()); // x86_64
    assert!(load_firmware_bytes(&bad_elf, "bad.elf").is_err());

    // Toolchain probe returns summary without panicking
    let _summary = detect_avr_toolchain().summary();
}

#[test]
fn gpio_direction_pullup_pud_and_pin_toggle_follow_datasheet() {
    let mut asm = AvrAsm::new();
    // D13 (PB5): output high, then toggle via PINB write-1
    asm.sbi(0x04, 5); // DDRB.5 = 1
    asm.sbi(0x05, 5); // PORTB.5 = 1
    // D2 (PD2): input with pull-up enabled (PORTD.2 = 1, DDRD.2 = 0)
    asm.cbi(0x0A, 2); // DDRD.2 = 0
    asm.sbi(0x0B, 2); // PORTD.2 = 1
    asm.nop();
    // Toggle PB5 via PINB (0x03)
    asm.ldi(16, 1 << 5);
    asm.out(0x03, 16);
    // Set MCUCR.PUD (bit 4 of 0x35) to disable all pull-ups
    asm.ldi(17, 1 << 4);
    asm.out(0x35, 17);
    asm.rjmp("halt");
    asm.label("halt");
    asm.rjmp("halt");

    let img = asm.finish("gpio_test").unwrap();
    let mut cpu = Atmega328pCpu::new();
    cpu.load_firmware(&img);
    cpu.peripherals.vcc_volts = 5.0;

    // Step first 4 instructions: D13 PushPull 5V, D2 PullUp 5V
    cpu.run_cycles(8);
    assert!(matches!(
        cpu.peripherals.pin_driver(13),
        McuGpioDriver::PushPull { target_volts, .. } if (target_volts - 5.0).abs() < 1e-6
    ));
    assert!(matches!(
        cpu.peripherals.pin_driver(2),
        McuGpioDriver::PullUp { target_volts, .. } if (target_volts - 5.0).abs() < 1e-6
    ));

    // Finish remaining instructions: D13 toggled to 0V, D2 pull-up disabled -> HighZ
    cpu.run_cycles(20);
    assert!(matches!(
        cpu.peripherals.pin_driver(13),
        McuGpioDriver::PushPull { target_volts, .. } if target_volts.abs() < 1e-6
    ));
    assert_eq!(cpu.peripherals.pin_driver(2), McuGpioDriver::HighZ);
}

#[test]
fn timer1_fast_pwm_and_adc_and_usart0_work_at_register_level() {
    let mut asm = AvrAsm::new();
    // Configure D9 (PB1 / OC1A) output + Timer1 Fast PWM 8-bit, non-inverting, clk/1
    asm.sbi(0x04, 1); // DDRB.1 = 1
    asm.ldi(16, 0x81); // COM1A1=1, WGM10=1
    asm.sts(reg::TCCR1A, 16);
    asm.ldi(16, 0x09); // WGM12=1, CS10=1
    asm.sts(reg::TCCR1B, 16);
    asm.ldi(16, 127); // ~50% duty -> (127+1)/256 = 0.50
    asm.sts(reg::OCR1AL, 16);

    // Configure ADC0 with AVCC reference (REFS0 = 1 -> ADMUX=0x40), start conversion (ADEN|ADSC|PS=128 -> 0xC7)
    asm.ldi(16, 0x40);
    asm.sts(reg::ADMUX, 16);
    asm.ldi(16, 0xC7);
    asm.sts(reg::ADCSRA, 16);
    asm.label("wait_adc");
    asm.lds(16, reg::ADCSRA);
    asm.sbrc(16, 6); // skip when ADSC clears
    asm.rjmp("wait_adc");
    asm.lds(18, reg::ADCL);
    asm.lds(19, reg::ADCH);

    // Send 'A' on USART0 (UDR0)
    asm.ldi(16, 103);
    asm.sts(reg::UBRR0L, 16);
    asm.ldi(16, 0x18); // RXEN0 | TXEN0
    asm.sts(reg::UCSR0B, 16);
    asm.ldi(16, b'A');
    asm.sts(reg::UDR0, 16);
    asm.label("done");
    asm.rjmp("done");

    let img = asm.finish("periph_test").unwrap();
    let mut cpu = Atmega328pCpu::new();
    cpu.load_firmware(&img);
    cpu.peripherals.vcc_volts = 5.0;
    // Apply 2.50 V to A0 (pin index 14) -> expected ADC ~ 512
    cpu.peripherals.sample_pin_voltage(14, 2.50);

    cpu.run_cycles(25_000);
    // Measure steady-state PWM window over exact multiples of 256-cycle PWM period
    cpu.run_cycles(25_600);

    let duty = cpu.peripherals.pwm_duty(9).expect("OC1A PWM active on D9");
    assert!((duty - 0.50).abs() < 0.01, "expected ~50% duty, got {duty}");
    let avg_drv = cpu.peripherals.pin_driver(9);
    assert!(matches!(
        avg_drv,
        McuGpioDriver::PushPull { target_volts, .. } if (target_volts - 2.5).abs() < 0.05
    ));

    let adc_val = ((cpu.r[19] as u16) << 8) | (cpu.r[18] as u16);
    assert!((510..=514).contains(&adc_val), "expected ADC ~512 at 2.5V, got {adc_val}");

    let tx = cpu.peripherals.drain_serial_tx();
    assert_eq!(tx, "A");
}

#[test]
fn external_interrupt_int0_vectors_on_falling_edge_and_returns() {
    let mut asm = AvrAsm::new();
    asm.rjmp("reset");
    asm.org(0x0002); // INT0 vector (word addr 0x0002 -> byte 0x0004)
    asm.rjmp("isr_int0");

    asm.label("reset");
    asm.ldi(16, 0xFF);
    asm.out(0x3D, 16);
    asm.ldi(16, 0x08);
    asm.out(0x3E, 16);
    asm.ldi(16, 0x02); // ISC01=1 (falling edge on INT0 / PD2 / D2)
    asm.sts(reg::EICRA, 16);
    asm.ldi(16, 0x01); // INT0 enable
    asm.out(0x1D, 16); // EIMSK
    asm.sei();
    asm.label("idle");
    asm.rjmp("idle");

    asm.label("isr_int0");
    asm.inc(20); // count INT0 interrupts in r20
    asm.reti();

    let img = asm.finish("int0_test").unwrap();
    let mut cpu = Atmega328pCpu::new();
    cpu.load_firmware(&img);
    cpu.peripherals.vcc_volts = 5.0;
    cpu.peripherals.sample_pin_voltage(2, 5.0);
    cpu.peripherals.refresh_input_latches();
    cpu.run_cycles(50);
    cpu.peripherals.refresh_input_latches();
    cpu.run_cycles(50);
    assert_eq!(cpu.r[20], 0);

    // Falling edge on D2 (INT0): 5.0 V -> 0.0 V
    cpu.peripherals.sample_pin_voltage(2, 0.0);
    cpu.peripherals.refresh_input_latches();
    cpu.run_cycles(50);
    assert_eq!(cpu.r[20], 1, "expected INT0 ISR to execute on falling edge");
}
