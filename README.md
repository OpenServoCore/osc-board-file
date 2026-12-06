# osc-board-spec

[![CI](https://github.com/OpenServoCore/osc-board-spec/actions/workflows/ci.yml/badge.svg)](https://github.com/OpenServoCore/osc-board-spec/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

osc-board-spec reads the board config of an [OpenServoCore](https://github.com/OpenServoCore) servo board revision and writes the Rust source that the board's app and bootloader images are built from.

A firmware image for a servo board needs the facts of that board. These are the chip part, the pins of the bus, the motor timer and the STAT lamp, the pin that enables the motor driver, the current-sense gain, the shunt and the dividers, the protection limits and the bus defaults. Each board revision states these facts in one board config, `<revision>.toml`, with the reason for each value as a comment beside it. The board configs are in [osc-servo-firmware](https://github.com/OpenServoCore/osc-servo-firmware) (`boards/<board>/<revision>.toml`). The build scripts of osc-servo-firmware and the build script of [osc-servo-ch32](https://github.com/OpenServoCore/osc-servo-ch32) call this crate. The same file also seeds the simulated servo in the tests, so the simulation and the image start from one description of the board.

## Highlights

- Each board revision has one TOML file. The firmware's Rust types are its schema, so no second schema has to be kept in step.
- The crate checks the pins against the chip's remap tables from [ch32-metapac](https://crates.io/crates/ch32-metapac). Before the image compiles, the crate refuses a remap that puts a second output on the bus or motor pins.
- Each error names the file, the line, the column and the key.
- The crate is only for OpenServoCore firmware on osc-servo-ch32. The generated code names that crate's types.

## Getting started

The crate is not on crates.io. A board image takes it as a build dependency:

```toml
[build-dependencies]
osc-board-spec = { git = "https://github.com/OpenServoCore/osc-board-spec", branch = "main" }
```

The image's build script finds the board config in `OSC_BOARD` and writes two files to `OUT_DIR`. One file holds the board config as a `BoardConfig` literal, which `run!` takes. The other file holds the bootloader's compatibility key. The build script looks like this:

```rust
let out_dir = std::env::var("OUT_DIR").unwrap();
let board = std::path::PathBuf::from(std::env::var_os("OSC_BOARD").unwrap());
println!("cargo:rerun-if-env-changed=OSC_BOARD");
println!("cargo:rerun-if-changed={}", board.display());
let generated = osc_board_spec::emit_board_config(&board).unwrap_or_else(|e| {
    eprintln!("{e}");
    std::process::exit(1)
});
std::fs::write(format!("{out_dir}/board_config.rs"), generated.config).unwrap();
std::fs::write(format!("{out_dir}/board_compat.rs"), generated.compat).unwrap();
```

The app includes them:

```rust
tinyboot_ch32::app::app_version!(
    compat = include!(concat!(env!("OUT_DIR"), "/board_compat.rs")),
    version = osc_servo_ch32::FIRMWARE_VERSION
);

#[qingke_rt::entry]
fn main() -> ! {
    osc_servo_ch32::run!(include!(concat!(env!("OUT_DIR"), "/board_config.rs")))
}
```

The other emitters cover the rest of the build:

- `emit_pins` writes the pin constants that osc-servo-ch32 includes. These are the bus USART and break-wake TIM2 remaps, the motor TIM1 remap and its two channels, and the STAT lamp. A board with no `[led]` has no lamp constant. `Pins::stat_led` tells the build to leave the lamp code out.
- `emit_boot_config` writes the bootloader's USART configuration, its payload size and its addressing.
- `read_chip` reads the board, the revision, the part, the chip feature family and the target. A build tool uses them to pick the target and the memory maps.

[osc-servo-firmware](https://github.com/OpenServoCore/osc-servo-firmware) has the complete board configs and the build scripts of the app and the bootloader.

## The board config

The `[board]`, `[chip]`, `[bus]`, `[boot]`, `[motor]` and `[led]` tables describe the revision and its pins. The crate checks them in full:

- `[board] name` is the board's repository name. `revision` is a digit and a letter A-F (`3A`). The file is named after its revision. The two form the board's identity.
- `[chip] part` is a part the crate knows (`CH32V006F8P6`, `CH32V006F8U7`). `hclk_hz` is the clock that the HAL runs, 48 MHz.
- `[bus]` names the USART, its remap, the TIM2 remap of the break wake, the pin drive and the transmit-enable pin. CH1 of the TIM2 remap must be the TX pin.
- `[motor]` names the TIM1 remap and the two channels that drive IN1 and IN2. Each channel is one of CH1 to CH3.
- `[led]` is optional. It holds `pin` and `active` of the STAT lamp.
- Each pin has one use. No other output that the firmware's remaps enable (TIM1 CH1 to CH4 and CH1N to CH3N, TIM2 CH3 and CH4, the CRC engine's SPI1 SCK and MOSI) may use the bus or motor pins. For example, remap 7 of TIM1 puts CH1N on PC0. The crate refuses that remap on a board whose bus is on PC0.

These are the light checks a schematic cannot do for the firmware. They do not check the schematic itself.

For the other tables the Rust types are the schema. The crate checks only their form. The form is the TOML syntax, integers where the firmware takes a number, strings only where they name a variant (`"PC3"`, `"B1000000"`), and arrays only where the config holds a pair or a table. The compiler checks everything else on the generated literal. It finds an unknown or missing field, a value out of its type's range, or a pin that does not exist. Each generated line ends in a comment such as `// 2A.toml:5 defaults.id`, so a compiler error shows the key and its line.

The file states every field. No field is inherited or falls back to a default. Values are whole numbers, flags or variant names. The units are in the key names (`_ma`, `_mv`, `_ohm`, `_us`, `_ticks`). The crate writes the model and the response deadline itself and refuses a file that sets them.

The crate writes the board's identity from `[board] name` and `revision`, and refuses a file that states it. The compatibility key of the [tinyboot](https://github.com/OpenServoCore/tinyboot) bootloader is `"<name>/<revision>"`, such as `"osc-dev-v006/3A"`. The app and the bootloader are built from the same file, so a bootloader accepts only images built for its board revision. The hardware revision in the servo's identity is the revision as one hex byte, `0x3A` for `3A`.

`emit_sim_mirror(path, prefix)` writes the simulator's copy of the board. `sim_mirror` does the same from the text of a board config. The copy is the same board as constants named `<prefix>_SENSE`, `<prefix>_PROTECTION`, `<prefix>_BOARD` and so on, for a simulated servo. The function first runs the image's form checks. It also adds the image's value rules as const asserts, so the simulator cannot seed a board that the image refuses. The value rules are const fns on the config types, such as `BoardConfig::assert_valid`. `run!` evaluates them at build time.

## Further reading

- The API docs: `cargo doc --open`.
- [driver-pattern sec 2.6](https://github.com/OpenServoCore/osc-servo-drivers/blob/main/docs/driver-pattern.md) in osc-servo-drivers: every table of the board config, its units and the value rules the image runs.
- [osc-servo-firmware `boards/`](https://github.com/OpenServoCore/osc-servo-firmware/tree/main/boards): the complete board configs, with the reason for each value.
- [osc-integration](https://github.com/OpenServoCore/osc-integration): the simulator, whose build script reads each board config through `emit_sim_mirror`.

## Contributing

The crate builds on nightly Rust, which `rust-toolchain.toml` selects. CI runs these checks on every pull request:

```sh
cargo fmt --all -- --check
cargo clippy --tests -- -D warnings
cargo build
cargo test
```

## License

The crate is licensed under either the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT) at your option.
