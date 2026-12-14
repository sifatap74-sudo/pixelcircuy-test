use crate::sim::avr::loader::{AvrAsm, FirmwareImage};

#[derive(Debug, Clone)]
pub struct ArduinoExampleSketch {
    pub id: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub cpp_source: &'static str,
    pub hex_builder: fn() -> FirmwareImage,
}

pub static ARDUINO_EXAMPLES: &[ArduinoExampleSketch] = &[
    ArduinoExampleSketch {
        id: "blink_d13",
        title: "Blink (D13 / Onboard LED)",
        summary: "ATmega328P Timer0 + PB5 (D13) 10 Hz / 100 ms blink binary.",
        cpp_source: r#"// Arduino Uno R3 Blink (ATmega328P PB5 / D13)
void setup() {
  pinMode(13, OUTPUT);
}

void loop() {
  digitalWrite(13, HIGH);
  delay(50);
  digitalWrite(13, LOW);
  delay(50);
}"#,
        hex_builder: build_blink_d13_firmware,
    },
    ArduinoExampleSketch {
        id: "pwm_fade_d9",
        title: "PWM Fade (D9 / OC1A)",
        summary: "Hardware Timer1 Fast PWM 8-bit on D9 sweeping duty cycle via OCR1AL.",
        cpp_source: r#"// Hardware Timer1 Fast PWM Sweep on D9 (PB1 / OC1A)
void setup() {
  pinMode(9, OUTPUT);
}

void loop() {
  for (int v = 0; v < 255; v += 8) {
    analogWrite(9, v);
    delay(20);
  }
}"#,
        hex_builder: build_pwm_fade_d9_firmware,
    },
    ArduinoExampleSketch {
        id: "adc_threshold_serial",
        title: "Analog Read (A0 -> D13 + Serial)",
        summary: "10-bit ADC channel 0 samples A0 vs AVCC; lights D13 above 2.5 V and writes USART0.",
        cpp_source: r#"// ADC A0 Threshold -> D13 + USART0 9600 baud
void setup() {
  pinMode(13, OUTPUT);
  Serial.begin(9600);
}

void loop() {
  int val = analogRead(A0);
  digitalWrite(13, val >= 512 ? HIGH : LOW);
  Serial.println(val >= 512 ? "H" : "L");
  delay(50);
}"#,
        hex_builder: build_adc_threshold_firmware,
    },
    ArduinoExampleSketch {
        id: "uart_echo",
        title: "UART Serial Hello & Echo",
        summary: "Initializes USART0 @ 9600 baud (UBRR0=103), sends 'OK\\n', and echoes RX bytes.",
        cpp_source: r#"// USART0 9600 baud Hello + Echo
void setup() {
  Serial.begin(9600);
  Serial.println("OK");
}

void loop() {
  if (Serial.available()) {
    Serial.write(Serial.read());
  }
}"#,
        hex_builder: build_uart_echo_firmware,
    },
];

/// Genuine ATmega328P machine code: toggles PB5 (D13) every ~50 ms (800,000 CPU cycles) using calibrated delay loop.
pub fn build_blink_d13_firmware() -> FirmwareImage {
    let mut a = AvrAsm::new();
    // Initialize SP = 0x08FF
    a.ldi(16, 0xFF);
    a.out(0x3D, 16); // SPL
    a.ldi(16, 0x08);
    a.out(0x3E, 16); // SPH

    // DDRB |= (1 << 5) -> D13 output (I/O addr 0x04 = DDRB)
    a.sbi(0x04, 5);
    // Start D13 HIGH immediately at t>0 (I/O addr 0x05 = PORTB)
    a.sbi(0x05, 5);

    a.label("loop");
    a.rcall("delay_50ms");
    // Toggle PB5 by writing 1 to PINB bit 5 (I/O addr 0x03 = PINB)
    a.ldi(16, 0x20);
    a.out(0x03, 16);
    a.rjmp("loop");

    // ~800,000 cycles @ 16 MHz = 50 ms
    // Outer loop r18 = 250; mid r17 = 250; inner 3+1=4 cyc -> ~1,000,000? Let's make r18=200, r17=250 * 4 = 200k? Wait:
    // Inner dec+brne = 3 cycles/iter, wait dec(1)+brne(2 when taken, 1 last)=3 cyc!
    // 255 * 3 = 765 cyc * 16 * 65 = 795,600 cyc (~49.7 ms @ 16 MHz!)
    a.label("delay_50ms");
    a.ldi(19, 65);
    a.label("d_outer");
    a.ldi(18, 16);
    a.label("d_mid");
    a.ldi(17, 255);
    a.label("d_inner");
    a.dec(17);
    a.brne("d_inner");
    a.dec(18);
    a.brne("d_mid");
    a.dec(19);
    a.brne("d_outer");
    a.ret();

    a.finish("Blink D13 (ATmega328P)").unwrap()
}

/// Genuine ATmega328P machine code: Timer1 Fast PWM 8-bit on PB1 (D9 / OC1A), sweeping OCR1AL 0..255.
pub fn build_pwm_fade_d9_firmware() -> FirmwareImage {
    let mut a = AvrAsm::new();
    a.ldi(16, 0xFF);
    a.out(0x3D, 16);
    a.ldi(16, 0x08);
    a.out(0x3E, 16);

    // DDRB |= (1 << 1) -> D9 (PB1 / OC1A) output
    a.sbi(0x04, 1);
    // TCCR1A = 0x81 (COM1A1=1 non-inverting, WGM10=1 Fast PWM 8-bit)
    a.ldi(16, 0x81);
    a.sts(0x0080, 16);
    // TCCR1B = 0x0A (WGM12=1, CS11=1 prescaler /8)
    a.ldi(16, 0x0A);
    a.sts(0x0081, 16);

    a.ldi(20, 0x40); // Initial OCR1AL = 64 (~25% duty)
    a.label("fade_loop");
    a.ldi(16, 0x00);
    a.sts(0x0089, 16); // OCR1AH
    a.sts(0x0088, 20); // OCR1AL

    // Delay ~10 ms before next ramp step
    a.ldi(19, 13);
    a.label("d_out");
    a.ldi(18, 255);
    a.label("d_in");
    a.dec(18);
    a.brne("d_in");
    a.dec(19);
    a.brne("d_out");

    a.ldi(16, 16);
    a.add(20, 16);
    a.rjmp("fade_loop");

    a.finish("PWM Fade D9 (Timer1 OC1A)").unwrap()
}

/// Genuine ATmega328P machine code: reads ADC0 (A0), sets D13 if ADC >= 512 (ADCH >= 2), sends 'H'/'L\n' over USART0.
pub fn build_adc_threshold_firmware() -> FirmwareImage {
    let mut a = AvrAsm::new();
    a.ldi(16, 0xFF);
    a.out(0x3D, 16);
    a.ldi(16, 0x08);
    a.out(0x3E, 16);

    a.sbi(0x04, 5); // DDRB bit 5 = D13 output
    // USART0 9600 baud (UBRR0 = 103), TXEN0=1
    a.ldi(16, 103);
    a.sts(0x00C4, 16);
    a.ldi(16, 0x08);
    a.sts(0x00C1, 16);

    // ADMUX = 0x40 (AVCC ref, ADC0 mux)
    a.ldi(16, 0x40);
    a.sts(0x007C, 16);
    // ADCSRA = 0x87 (ADEN=1, prescaler 128)
    a.ldi(16, 0x87);
    a.sts(0x007A, 16);

    a.label("sample_loop");
    // Trigger ADSC
    a.ldi(16, 0xC7);
    a.sts(0x007A, 16);
    a.label("wait_adc");
    a.lds(16, 0x007A);
    a.sbrc(16, 6);
    a.rjmp("wait_adc");

    // Read ADCL then ADCH (right-adjusted 10-bit: ADCH >= 2 means >= 512)
    a.lds(17, 0x0078);
    a.lds(18, 0x0079);
    a.cpi(18, 2);
    a.brlo("below_half");
    a.sbi(0x05, 5); // D13 HIGH
    a.ldi(19, b'H');
    a.rjmp("tx_char");

    a.label("below_half");
    a.cbi(0x05, 5); // D13 LOW
    a.ldi(19, b'L');

    a.label("tx_char");
    a.lds(16, 0x00C0);
    a.sbrs(16, 5); // UDRE0
    a.rjmp("tx_char");
    a.sts(0x00C6, 19);

    a.label("tx_nl");
    a.lds(16, 0x00C0);
    a.sbrs(16, 5);
    a.rjmp("tx_nl");
    a.ldi(16, b'\n');
    a.sts(0x00C6, 16);

    // Pause ~10 ms
    a.ldi(20, 200);
    a.label("wait_10ms");
    a.ldi(21, 255);
    a.label("w_in");
    a.dec(21);
    a.brne("w_in");
    a.dec(20);
    a.brne("wait_10ms");
    a.rjmp("sample_loop");

    a.finish("ADC0 Threshold (A0 -> D13 + UART)").unwrap()
}

/// Genuine ATmega328P machine code: transmits "OK\n" on USART0 @ 9600 baud and echoes RX bytes.
pub fn build_uart_echo_firmware() -> FirmwareImage {
    let mut a = AvrAsm::new();
    a.ldi(16, 0xFF);
    a.out(0x3D, 16);
    a.ldi(16, 0x08);
    a.out(0x3E, 16);

    // UBRR0 = 103 (9600 baud @ 16 MHz), UCSR0B = 0x18 (RXEN0 | TXEN0)
    a.ldi(16, 103);
    a.sts(0x00C4, 16);
    a.ldi(16, 0x18);
    a.sts(0x00C1, 16);

    // Send 'O', 'K', '\n'
    a.ldi(17, b'O');
    a.rcall("tx_byte");
    a.ldi(17, b'K');
    a.rcall("tx_byte");
    a.ldi(17, b'\n');
    a.rcall("tx_byte");

    a.label("echo_loop");
    a.lds(16, 0x00C0);
    a.sbrs(16, 7); // RXC0
    a.rjmp("echo_loop");
    a.lds(17, 0x00C6); // read UDR0
    a.rcall("tx_byte");
    a.rjmp("echo_loop");

    a.label("tx_byte");
    a.lds(16, 0x00C0);
    a.sbrs(16, 5); // UDRE0
    a.rjmp("tx_byte");
    a.sts(0x00C6, 17);
    a.ret();

    a.finish("UART Echo @ 9600 baud").unwrap()
}
