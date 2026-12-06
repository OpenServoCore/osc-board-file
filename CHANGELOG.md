# Changelog

## 0.1.0 (unreleased)

The first release of osc-board-spec.

- `emit_board_config`: the `BoardConfig` literal and the compatibility key of a board image, from the board config of a revision.
- The revision tables `[board]`, `[chip]`, `[bus]`, `[boot]`, `[motor]` and the optional `[led]`, checked against the chip's remap tables from ch32-metapac: one use per pin, and no other enabled output on the bus or motor pins.
- The identity from `[board] name` and `revision`: the compatibility key `"<name>/<revision>"` and the hardware revision `0x<revision>`. A file that states `compat` or `hw_rev` is refused.
- `emit_pins`: the pin constants osc-servo-ch32 builds with.
- `emit_boot_config`: the bootloader's USART configuration, payload size and addressing.
- `read_chip`: the part, the chip feature family and the target of a board config.
- `emit_sim_mirror`: the simulator's mirror of a board.
