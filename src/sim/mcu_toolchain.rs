use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::sim::avr::loader::{load_firmware_bytes, FirmwareImage};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetectedToolchain {
    ArduinoCli {
        path: String,
        version: String,
    },
    AvrGcc {
        gcc_path: String,
        objcopy_path: String,
        version: String,
    },
    Missing,
}

impl DetectedToolchain {
    pub fn summary(&self) -> String {
        match self {
            Self::ArduinoCli { version, .. } => format!("arduino-cli ({version})"),
            Self::AvrGcc { version, .. } => format!("avr-gcc ({version})"),
            Self::Missing => "No avr-gcc / arduino-cli found (built-in examples & HEX/ELF loading ready)".to_string(),
        }
    }

    pub fn install_instructions() -> &'static str {
        "To compile custom Arduino C/C++ sketches, install either:\n\
         1. Arduino CLI: `arduino-cli core install arduino:avr`\n\
         2. Standalone AVR toolchain: `avr-gcc` + `avr-binutils` (`avr-objcopy`) + `avr-libc`\n\
            - Linux (Debian/Ubuntu): sudo apt install gcc-avr binutils-avr avr-libc\n\
            - macOS (Homebrew): brew tap osx-cross/avr && brew install avr-gcc\n\
         Or load precompiled `.hex` / `.elf` binaries directly into the Uno R3 Flash."
    }
}

#[derive(Debug, Clone)]
pub struct CompileOutcome {
    pub firmware: FirmwareImage,
    pub compiler_log: String,
    pub toolchain_used: String,
}

/// Probes PATH for `arduino-cli` first, then standalone `avr-gcc` + `avr-objcopy`.
pub fn detect_avr_toolchain() -> DetectedToolchain {
    if let Ok(out) = Command::new("arduino-cli").arg("version").output() {
        if out.status.success() {
            let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return DetectedToolchain::ArduinoCli {
                path: "arduino-cli".to_string(),
                version: ver,
            };
        }
    }
    if let Ok(gcc_out) = Command::new("avr-gcc").arg("--version").output() {
        if gcc_out.status.success() {
            if let Ok(obj_out) = Command::new("avr-objcopy").arg("--version").output() {
                if obj_out.status.success() {
                    let first_line = String::from_utf8_lossy(&gcc_out.stdout)
                        .lines()
                        .next()
                        .unwrap_or("avr-gcc")
                        .trim()
                        .to_string();
                    return DetectedToolchain::AvrGcc {
                        gcc_path: "avr-gcc".to_string(),
                        objcopy_path: "avr-objcopy".to_string(),
                        version: first_line,
                    };
                }
            }
        }
    }
    DetectedToolchain::Missing
}

/// Compiles Arduino C/C++ source code for ATmega328P (16 MHz) using an installed system toolchain.
/// Never fakes compilation or silently downloads external packages.
pub fn compile_uno_sketch(sketch_cpp: &str, sketch_name: &str) -> Result<CompileOutcome, String> {
    let toolchain = detect_avr_toolchain();
    match toolchain {
        DetectedToolchain::Missing => Err(format!(
            "AVR C/C++ compiler unavailable on system PATH.\n{}",
            DetectedToolchain::install_instructions()
        )),
        DetectedToolchain::ArduinoCli { path, version } => {
            compile_with_arduino_cli(&path, &version, sketch_cpp, sketch_name)
        }
        DetectedToolchain::AvrGcc {
            gcc_path,
            objcopy_path,
            version,
        } => compile_with_avr_gcc(&gcc_path, &objcopy_path, &version, sketch_cpp, sketch_name),
    }
}

fn make_temp_build_dir(prefix: &str) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), nanos));
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating build dir: {e}"))?;
    Ok(dir)
}

fn compile_with_arduino_cli(
    cli_path: &str,
    version: &str,
    sketch_cpp: &str,
    sketch_name: &str,
) -> Result<CompileOutcome, String> {
    let work = make_temp_build_dir("pixelcircuit_ino")?;
    let safe_name = sanitize_name(sketch_name);
    let sketch_dir = work.join(&safe_name);
    let out_dir = work.join("build");
    fs::create_dir_all(&sketch_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    let ino_path = sketch_dir.join(format!("{safe_name}.ino"));
    fs::write(&ino_path, sketch_cpp).map_err(|e| e.to_string())?;

    let output = Command::new(cli_path)
        .args([
            "compile",
            "--fqbn",
            "arduino:avr:uno",
            "--build-path",
            out_dir.to_str().unwrap_or("."),
            ino_path.to_str().unwrap_or("."),
        ])
        .output()
        .map_err(|e| format!("Failed invoking arduino-cli: {e}"))?;

    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if !output.status.success() {
        let _ = fs::remove_dir_all(&work);
        return Err(format!("arduino-cli compile failed:\n{log}"));
    }

    let elf_path = out_dir.join(format!("{safe_name}.ino.elf"));
    let hex_path = out_dir.join(format!("{safe_name}.ino.hex"));
    let artifact_bytes = if elf_path.exists() {
        fs::read(&elf_path).map_err(|e| e.to_string())?
    } else if hex_path.exists() {
        fs::read(&hex_path).map_err(|e| e.to_string())?
    } else {
        let _ = fs::remove_dir_all(&work);
        return Err("arduino-cli succeeded but produced neither .elf nor .hex artifact".to_string());
    };
    let firmware = load_firmware_bytes(&artifact_bytes, &format!("{safe_name}.ino"))?;
    let _ = fs::remove_dir_all(&work);
    Ok(CompileOutcome {
        firmware,
        compiler_log: log,
        toolchain_used: format!("arduino-cli ({version})"),
    })
}

fn compile_with_avr_gcc(
    gcc_path: &str,
    objcopy_path: &str,
    version: &str,
    sketch_cpp: &str,
    sketch_name: &str,
) -> Result<CompileOutcome, String> {
    let work = make_temp_build_dir("pixelcircuit_avr")?;
    let safe_name = sanitize_name(sketch_name);
    let src_path = work.join(format!("{safe_name}.cpp"));
    let elf_path = work.join(format!("{safe_name}.elf"));
    let hex_path = work.join(format!("{safe_name}.hex"));

    let wrapped_src = wrap_minimal_arduino_prelude_if_needed(sketch_cpp);
    fs::write(&src_path, wrapped_src).map_err(|e| e.to_string())?;

    let gcc_out = Command::new(gcc_path)
        .args([
            "-mmcu=atmega328p",
            "-DF_CPU=16000000UL",
            "-Os",
            "-ffunction-sections",
            "-fdata-sections",
            "-Wl,--gc-sections",
            src_path.to_str().unwrap_or("sketch.cpp"),
            "-o",
            elf_path.to_str().unwrap_or("sketch.elf"),
        ])
        .output()
        .map_err(|e| format!("Failed invoking avr-gcc: {e}"))?;

    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&gcc_out.stdout),
        String::from_utf8_lossy(&gcc_out.stderr)
    );
    if !gcc_out.status.success() {
        let _ = fs::remove_dir_all(&work);
        return Err(format!("avr-gcc compile error:\n{log}"));
    }

    let obj_out = Command::new(objcopy_path)
        .args([
            "-O",
            "ihex",
            "-R",
            ".eeprom",
            elf_path.to_str().unwrap_or("sketch.elf"),
            hex_path.to_str().unwrap_or("sketch.hex"),
        ])
        .output()
        .map_err(|e| format!("Failed invoking avr-objcopy: {e}"))?;
    if !obj_out.status.success() {
        let _ = fs::remove_dir_all(&work);
        return Err(format!(
            "avr-objcopy error:\n{}",
            String::from_utf8_lossy(&obj_out.stderr)
        ));
    }

    let elf_bytes = fs::read(&elf_path).map_err(|e| e.to_string())?;
    let firmware = load_firmware_bytes(&elf_bytes, &format!("{safe_name}.elf"))?;
    let _ = fs::remove_dir_all(&work);
    Ok(CompileOutcome {
        firmware,
        compiler_log: log,
        toolchain_used: format!("avr-gcc ({version})"),
    })
}

fn wrap_minimal_arduino_prelude_if_needed(src: &str) -> String {
    if src.contains("main(") || src.contains("#include <Arduino.h>") {
        return src.to_string();
    }
    // Lightweight bare-metal Arduino wrapper when compiling standalone with avr-gcc (no Arduino Core library)
    format!(
        "#include <avr/io.h>\n#include <util/delay.h>\n\
         #define INPUT 0\n#define OUTPUT 1\n#define INPUT_PULLUP 2\n#define HIGH 1\n#define LOW 0\n\
         {src}\n\
         int main(void) {{ setup(); while (1) {{ loop(); }} return 0; }}\n"
    )
}

fn sanitize_name(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if s.is_empty() {
        "sketch".to_string()
    } else {
        s
    }
}

/// Helper to load firmware from disk `.hex` or `.elf`.
pub fn load_firmware_file(path: &Path) -> Result<FirmwareImage, String> {
    let bytes = fs::read(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let label = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("firmware")
        .to_string();
    load_firmware_bytes(&bytes, &label)
}
