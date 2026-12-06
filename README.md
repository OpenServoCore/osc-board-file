# osc-board-spec

[![CI](https://github.com/OpenServoCore/osc-board-spec/actions/workflows/ci.yml/badge.svg)](https://github.com/OpenServoCore/osc-board-spec/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

osc-board-spec reads the board config (`board.toml`) of an [OpenServoCore](https://github.com/OpenServoCore) servo board and writes the `BoardConfig` literal that the board's firmware image is built from.

A firmware image for a servo board needs the facts of that board. These are the pin that enables the motor driver, the current-sense gain, the shunt and the dividers, the protection limits and the bus defaults. The board states these facts in its board config, one `board.toml` file, with the reason for each value as a comment beside it. The board's build script calls this crate to write the file as Rust source for [osc-servo-ch32](https://github.com/OpenServoCore/osc-servo-ch32). The same file also seeds the simulated servo in the tests, so the simulation and the image start from one description of the board.

## Highlights

- Each board has one TOML file. The firmware's Rust types are its schema, so no second schema has to be kept in step.
- Each error names the file, the line, the column and the key.
- It is only for OpenServoCore firmware on osc-servo-ch32. The generated code names that crate's types.

## Getting started

The crate is not on crates.io. A board image takes it as a build dependency:

```toml
[build-dependencies]
osc-board-spec = { git = "https://github.com/OpenServoCore/osc-board-spec", branch = "main" }
```

The build script writes the literal and the bootloader's compatibility key (`[board] compat`) to `OUT_DIR`:

```rust
let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
let out_dir = std::env::var("OUT_DIR").unwrap();
let board = std::path::Path::new(&manifest_dir).join("../board.toml");
println!("cargo:rerun-if-changed=../board.toml");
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

The `firmware/` folder of [osc-dev-v006](https://github.com/OpenServoCore/osc-dev-v006) has a complete `board.toml` and the build scripts of the app and the bootloader.

## The board config

The Rust types are the schema. The crate checks only the form of the file. The form is the TOML syntax, integers where the firmware takes a number, strings only where they name a variant (`"PC3"`, `"B1000000"`), and arrays only where the config holds a pair or a table. The compiler checks everything else on the generated literal. It finds an unknown or missing field, a value out of its type's range, or a pin that does not exist. Each generated line ends in a comment such as `// board.toml:5 defaults.id`, so a compiler error shows the key and its line.

The file states every field. No field is inherited or falls back to a default. Values are whole numbers, flags or variant names. The units are in the key names (`_ma`, `_mv`, `_ohm`, `_us`, `_ticks`). The crate writes the model and the response deadline itself and refuses a file that sets them.

`[board] compat` is required. It is the compatibility key of the [tinyboot](https://github.com/OpenServoCore/tinyboot) bootloader. The bootloader is built from the same file, so it accepts only images built for that board.

`emit_sim_mirror(path, prefix)` writes the simulator's copy of the board. The copy is the same board as constants named `<prefix>_SENSE`, `<prefix>_PROTECTION`, `<prefix>_BOARD` and so on, for a simulated servo. The function first runs the image's form checks. It also adds the image's value rules as const asserts, so the simulator cannot seed a board that the image refuses. The value rules are const fns on the config types, such as `BoardConfig::assert_valid`. `run!` evaluates them at build time.

## Further reading

- The API docs: `cargo doc --open`.
- [driver-pattern sec 2.6](https://github.com/OpenServoCore/osc-servo-drivers/blob/main/docs/driver-pattern.md) in osc-servo-drivers: every table of `board.toml`, its units and the value rules the image runs.
- [osc-dev-v006 `firmware/board.toml`](https://github.com/OpenServoCore/osc-dev-v006/blob/main/firmware/board.toml): a complete board config with the reason for each value.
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
