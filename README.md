# osc-board-file

osc-board-file reads a servo board's `board.toml` and writes the `BoardConfig` literal the board's firmware image passes to the chip crate's `run!`. A board's build script calls it. The same file also gives the simulator's mirror of the board, so the simulated servo and the image start from one board description.

The Rust types of the firmware are the schema. The crate checks only the form of the file (integers, strings that name a variant, arrays where the config holds a pair or a table) and leaves every other check to the compiler on the generated literal. Each generated line ends in a comment that names its line and key in `board.toml`, so a compiler error points at the key.

It was built for [OpenServoCore](https://github.com/OpenServoCore), an open smart servo project.

## Getting started

It is not on crates.io yet. A board image takes it as a build dependency:

```toml
[build-dependencies]
osc-board-file = { git = "https://github.com/OpenServoCore/osc-board-file", branch = "main" }
```

and writes the literal from its build script:

```rust
let generated = osc_board_file::emit_board_config(&board_toml_path)?;
std::fs::write(out_dir.join("board_config.rs"), generated.config)?;
std::fs::write(out_dir.join("board_compat.rs"), generated.compat)?;
```

[osc-dev-v006](https://github.com/OpenServoCore/osc-dev-v006) has a complete `board.toml` and build script.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
