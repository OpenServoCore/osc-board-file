use std::path::Path;

use osc_board_spec::{
    boot_config, chip, emit_board_config, emit_boot_config, emit_pins, generate, pins, read_chip,
};

const DEV_2A: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/boards/osc-dev-v006/2A.toml"
);
const DEV_3A: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/boards/osc-dev-v006/3A.toml"
);
const SG90_1A: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/boards/osc-sg90-v006/1A.toml"
);

/// The dev board's literal, as rustc reads it in the app build: a change
/// here is a change to what every osc-dev-v006 2A image is built from.
#[test]
fn the_dev_v006_board_config_emits_its_literal() {
    let g = emit_board_config(Path::new(DEV_2A)).expect("the dev board config is well formed");
    assert_eq!(g.config, include_str!("osc-dev-v006.config.txt"));
    assert_eq!(g.compat, "\"osc-dev-v006/2A\"");
    assert_eq!(g.board, "\"osc-dev-v006 2A\"");
}

/// The constants osc-servo-ch32's `cfg::chip` holds for the dev board.
#[test]
fn the_dev_v006_board_config_emits_its_pins() {
    let p = emit_pins(Path::new(DEV_2A)).expect("well formed");
    assert_eq!(p.rust, include_str!("osc-dev-v006.pins.txt"));
    assert!(p.stat_led);
}

/// The bootloader's call site for the dev board, as its main.rs held it.
#[test]
fn the_dev_v006_board_config_emits_its_boot_config() {
    let b = emit_boot_config(Path::new(DEV_2A)).expect("well formed");
    assert_eq!(b.usart, include_str!("osc-dev-v006.boot-usart.txt"));
    assert_eq!(b.payload_bytes, "240 // 2A.toml:29 boot.payload_bytes\n");
    assert_eq!(
        b.addressing,
        "Addressable::new(chip_uid) // 2A.toml:31 boot.addressing\n"
    );
    assert_eq!(b.compat, "\"osc-dev-v006/2A\"");
}

#[test]
fn every_worked_file_passes() {
    for path in [DEV_2A, DEV_3A, SG90_1A] {
        let path = Path::new(path);
        emit_board_config(path).unwrap_or_else(|e| panic!("{e}"));
        emit_pins(path).unwrap_or_else(|e| panic!("{e}"));
        emit_boot_config(path).unwrap_or_else(|e| panic!("{e}"));
        osc_board_spec::emit_sim_mirror(path, "B").unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn the_chip_names_the_target_and_the_feature() {
    let c = read_chip(Path::new(DEV_3A)).unwrap();
    assert_eq!(
        (
            c.board.as_str(),
            c.revision.as_str(),
            c.part.as_str(),
            c.family,
            c.target
        ),
        (
            "osc-dev-v006",
            "3A",
            "CH32V006F8U7",
            "ch32v006x8x6",
            "riscv32ec_zmmul-unknown-none-elf"
        )
    );
}

#[test]
fn a_board_with_no_led_has_no_lamp() {
    let p = emit_pins(Path::new(SG90_1A)).unwrap();
    assert!(!p.stat_led);
    let p = p.rust;
    assert!(!p.contains("STAT_LED:"), "{p}");
    assert!(
        p.contains("timer::Channel::CH2; // 1A.toml:34 motor.in1 (PC5)"),
        "{p}"
    );
}

/// The head of a file with every required table; tests append to it.
const MIN: &str = "[board]
name = \"b\"
revision = \"1A\"
[chip]
part = \"CH32V006F8U7\"
hclk_hz = 48_000_000
[bus]
usart = \"USART1\"
remap = 3
break_tim2_remap = 4
drive = \"OpenDrain\"
tx_en = \"None\"
[boot]
baud = \"B500000\"
payload_bytes = 240
addressing = \"ChipUid\"
[motor]
tim1_remap = 8
in1 = \"CH3\"
in2 = \"CH2\"
";

fn refused(text: &str) -> String {
    generate(text, "1A.toml")
        .expect_err("the generator refuses the file")
        .to_string()
}

fn with(key: &str, value: &str) -> String {
    let line = MIN
        .lines()
        .find(|l| l.starts_with(&format!("{key} =")))
        .expect("a key of MIN");
    MIN.replace(line, &format!("{key} = {value}"))
}

#[test]
fn a_well_formed_file_emits_one_expression() {
    let g = generate(
        &format!("{MIN}[defaults]\nid = 0x10\nbaud = \"B500000\"\n"),
        "1A.toml",
    )
    .unwrap();
    assert_eq!(
        g.config,
        "::osc_servo_ch32::prelude::BoardConfig {\n    \
         hw_rev: 0x1A, // 1A.toml:3 board.revision\n    \
         defaults: ::osc_servo_ch32::prelude::ConfigDefaults { // 1A.toml:21 defaults\n        \
         id: 16, // 1A.toml:22 defaults.id\n        \
         baud: ::osc_servo_ch32::prelude::BaudRate::B500000, // 1A.toml:23 defaults.baud\n        \
         response_deadline_us: ::osc_servo_ch32::prelude::DEFAULT_RESPONSE_DEADLINE_US,\n    \
         },\n    \
         model: ::osc_servo_ch32::prelude::MODEL_OSC_SERVO,\n}\n"
    );
    assert_eq!(g.compat, "\"b/1A\"");
}

#[test]
fn a_syntax_error_names_its_line() {
    let e = refused(&format!("{MIN}[protection\n"));
    assert!(e.starts_with("1A.toml:21:"), "{e}");
}

#[test]
fn a_float_is_refused_at_its_key() {
    assert_eq!(
        refused(&format!("{MIN}[calibration]\nvdd_mv = 3.3\n")),
        "1A.toml:22:10: calibration.vdd_mv: integers only: the firmware's units are whole mA, mV, ohm, us, ticks"
    );
}

#[test]
fn a_string_is_refused_where_no_variant_is_named() {
    assert_eq!(
        refused(&format!("{MIN}[calibration]\nvdd_mv = \"3300\"\n")),
        "1A.toml:22:10: calibration.vdd_mv: a string where the board config takes a number or a flag: strings only name a variant"
    );
}

#[test]
fn a_variant_must_be_an_identifier() {
    assert_eq!(
        refused(&format!("{MIN}[wiring.drv_en]\npin = \"P C3\"\n")),
        "1A.toml:22:7: wiring.drv_en.pin: `P C3` is no variant name: write it as the firmware spells it"
    );
    assert_eq!(
        refused(&format!(
            "{MIN}[wiring.sensors]\nvmotor = [\"A5\", \"6\"]\n"
        )),
        "1A.toml:22:17: wiring.sensors.vmotor: `6` is no variant name: write it as the firmware spells it"
    );
}

#[test]
fn an_array_is_refused_where_one_value_is_taken() {
    assert_eq!(
        refused(&format!("{MIN}[protection]\noc_trip_ma = [1, 2]\n")),
        "1A.toml:22:14: protection.oc_trip_ma: an array where the board config takes one value"
    );
}

#[test]
fn the_pair_and_the_table_hold_their_own_kinds() {
    assert_eq!(
        refused(&format!("{MIN}[wiring.sensors]\nvmotor = [5, 6]\n")),
        "1A.toml:22:11: wiring.sensors.vmotor: the pair names two variants, as strings"
    );
    assert_eq!(
        refused(&format!(
            "{MIN}[calibration.i_settle_gain]\nq15 = [1, \"2\"]\n"
        )),
        "1A.toml:22:11: calibration.i_settle_gain.q15: the table holds integers only"
    );
}

#[test]
fn a_table_must_name_a_struct() {
    assert_eq!(
        refused(&format!("{MIN}[wiring.motor]\nin1 = 2\n")),
        "1A.toml:21:1: wiring.motor: the board config holds no table by this name"
    );
    assert_eq!(
        refused(&format!("{MIN}[defaults]\nbaud = {{ rate = 1 }}\n")),
        "1A.toml:22:8: defaults.baud: a table where the board config takes one value"
    );
}

#[test]
fn a_generator_owned_key_is_refused() {
    assert_eq!(
        refused(&format!("{MIN}[defaults]\nresponse_deadline_us = 100\n")),
        "1A.toml:22:1: defaults.response_deadline_us: the generator writes this field from `DEFAULT_RESPONSE_DEADLINE_US`: leave it out"
    );
    assert_eq!(
        refused(&MIN.replace("revision = \"1A\"\n", "revision = \"1A\"\nmodel = 7\n")),
        "1A.toml:4:1: board.model: the generator writes this field from `MODEL_OSC_SERVO`: leave it out"
    );
}

#[test]
fn the_identity_is_the_generators() {
    for (key, value) in [("compat", "\"b\""), ("hw_rev", "1")] {
        assert_eq!(
            refused(&MIN.replace(
                "revision = \"1A\"\n",
                &format!("revision = \"1A\"\n{key} = {value}\n")
            )),
            format!(
                "1A.toml:4:1: board.{key}: the generator writes this from `[board] name` and `revision`: leave it out"
            )
        );
    }
}

#[test]
fn the_identity_is_the_board_and_its_revision() {
    for (path, compat, hw_rev) in [
        (DEV_2A, "\"osc-dev-v006/2A\"", "0x2A"),
        (DEV_3A, "\"osc-dev-v006/3A\"", "0x3A"),
        (SG90_1A, "\"osc-sg90-v006/1A\"", "0x1A"),
    ] {
        let g = emit_board_config(Path::new(path)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(g.compat, compat);
        assert_eq!(emit_boot_config(Path::new(path)).unwrap().compat, compat);
        assert!(
            g.config.contains(&format!("    hw_rev: {hw_rev}, // ")),
            "{}",
            g.config
        );
    }
}

#[test]
fn a_missing_file_names_its_path() {
    let e = emit_board_config(Path::new("/nonexistent/board.toml"))
        .expect_err("no file")
        .to_string();
    assert!(
        e.starts_with("/nonexistent/board.toml: reading the board config:"),
        "{e}"
    );
}

#[test]
fn the_revision_is_the_file_name() {
    assert_eq!(
        generate(MIN, "2A.toml").unwrap_err().to_string(),
        "2A.toml:3:12: board.revision: the file of revision 1A is `1A.toml`"
    );
    assert_eq!(
        refused(&with("revision", "\"1G\"")),
        "1A.toml:3:12: board.revision: a digit and a letter A-F, as `3A`"
    );
}

#[test]
fn every_table_but_the_lamp_is_required() {
    let no_motor = &MIN[..MIN.find("[motor]").unwrap()];
    assert_eq!(
        refused(no_motor),
        "1A.toml:1:1: motor: missing: the motor's PWM pins"
    );
    assert_eq!(
        refused(&MIN.replace("in2 = \"CH2\"\n", "")),
        "1A.toml:17:2: motor.in2: missing: CH4 is the ADC's injected trigger"
    );
    assert_eq!(
        refused(&MIN.replace("drive = ", "speed = 1\ndrive = ")),
        "1A.toml:11:1: bus.speed: [bus] holds `usart`, `remap`, `break_tim2_remap`, `drive`, `tx_en` only"
    );
}

#[test]
fn the_chip_is_a_known_part_at_the_hals_clock() {
    assert_eq!(
        refused(&with("part", "\"CH32V003F4P6\"")),
        "1A.toml:5:8: chip.part: a part of `CH32V006F8P6`, `CH32V006F8U7`"
    );
    assert_eq!(
        refused(&with("hclk_hz", "24_000_000")),
        "1A.toml:6:11: chip.hclk_hz: the HAL runs the HSI PLL at 48000000 Hz only"
    );
}

#[test]
fn the_bus_is_usart1_open_drain_with_no_tx_enable() {
    assert_eq!(
        refused(&with("usart", "\"USART2\"")),
        "1A.toml:8:9: bus.usart: `USART2`: one of `USART1`"
    );
    assert_eq!(
        refused(&with("drive", "\"PushPull\"")),
        "1A.toml:11:9: bus.drive: `PushPull`: one of `OpenDrain`"
    );
    assert_eq!(
        refused(&with("remap", "12")),
        "1A.toml:9:9: bus.remap: USART1 has no remap 12 on this chip (0, 1, 2, 3, 4, 5, 6, 7, 8, 9)"
    );
}

#[test]
fn the_break_wake_reads_the_bus_pin() {
    assert_eq!(
        refused(&with("break_tim2_remap", "0")),
        "1A.toml:10:20: bus.break_tim2_remap: remap 0 puts TIM2 CH1 on PD4, not on the bus pin PC0: the break wake reads the bus on TI1"
    );
}

#[test]
fn the_motor_takes_two_channels_under_ch4() {
    assert_eq!(
        refused(&with("in1", "\"CH4\"")),
        "1A.toml:19:7: motor.in1: `CH4`: one of `CH1`, `CH2`, `CH3`"
    );
    assert_eq!(
        refused(&with("in1", "\"CH2\"")),
        "1A.toml:20:7: motor.in2: IN1 and IN2 are two channels"
    );
}

/// Remap 7 places the IN pins as remap 8 does, and CH1N on the bus pin: a
/// never-enabled output drives its reset level and clamps the bus.
#[test]
fn remap_7_with_the_bus_on_pc0_is_refused_naming_ch1n() {
    assert_eq!(
        refused(&with("tim1_remap", "7")),
        "1A.toml:18:14: motor.tim1_remap: remap 7 puts TIM1 CH1N on PC0, the bus pin: an unused output still drives its reset level"
    );
}

#[test]
fn an_in_pin_under_the_crc_engines_spi1_is_refused() {
    let text = with("tim1_remap", "0")
        .replace("in1 = \"CH3\"", "in1 = \"CH2\"")
        .replace("in2 = \"CH2\"", "in2 = \"CH1\"");
    assert_eq!(
        refused(&text),
        "1A.toml:19:7: motor.in1: PA1, IN1's pin, carries SPI1 SCK of the CRC engine's remap 101 (RM Table 7-12)"
    );
}

#[test]
fn a_pin_has_one_use() {
    assert_eq!(
        refused(&format!("{MIN}[led]\npin = \"PC5\"\nactive = \"Low\"\n")),
        "1A.toml:22:7: led.pin: PC5 is motor.in2's pin already: a pin has one use"
    );
    assert_eq!(
        refused(&format!(
            "{MIN}[wiring.sensors]\npos = \"A1\"\n[wiring.current_sense.opa]\nneg = \"PA1\"\n"
        )),
        "1A.toml:22:7: wiring.sensors.pos: PA1 is wiring.current_sense.opa.neg's pin already: a pin has one use"
    );
    assert_eq!(
        refused(&format!("{MIN}[led]\npin = \"PE1\"\nactive = \"Low\"\n")),
        "1A.toml:22:7: led.pin: the chip has no pin PE1"
    );
}

#[test]
fn every_emitter_refuses_what_the_literal_refuses() {
    let bad = format!("{MIN}[calibration]\nvdd_mv = 3.3\n");
    assert!(pins(&bad, "1A.toml").is_err());
    assert!(boot_config(&bad, "1A.toml").is_err());
    assert!(chip(&bad, "1A.toml").is_err());
}

/// The sim's dev-v006 board, as osc-integration includes it.
#[test]
fn the_dev_v006_board_config_emits_its_sim_mirror() {
    let m = osc_board_spec::emit_sim_mirror(Path::new(DEV_2A), "DEV_V006")
        .expect("the dev board config is well formed");
    assert_eq!(m, include_str!("osc-dev-v006.mirror.txt"));
}

#[test]
fn the_mirror_names_a_key_it_lacks() {
    let e = osc_board_spec::sim_mirror(MIN, "1A.toml", "B")
        .expect_err("the mirror reads the sense chain")
        .to_string();
    assert_eq!(
        e,
        "1A.toml:1:1: calibration.shunt_r_mohm: missing: the sim's mirror of the board reads it"
    );
}

#[test]
fn the_mirror_refuses_what_the_image_refuses() {
    let dev = std::fs::read_to_string(DEV_2A).unwrap();
    let bad = dev.replace("vdd_mv = 3300", "vdd_mv = 3.3");
    let e = osc_board_spec::sim_mirror(&bad, "2A.toml", "DEV_V006")
        .expect_err("a float is refused")
        .to_string();
    assert!(e.contains("calibration.vdd_mv: integers only"), "{e}");
}

#[test]
fn the_mirror_takes_the_ntc_site_as_a_variant() {
    let dev = std::fs::read_to_string(DEV_2A).unwrap();
    let bad = dev.replace("site = \"Air\"", "site = 1");
    assert_ne!(bad, dev);
    let e = osc_board_spec::sim_mirror(&bad, "2A.toml", "DEV_V006")
        .expect_err("a number is no site")
        .to_string();
    assert!(
        e.ends_with("calibration.ntc.site: the sim's mirror takes a variant name here"),
        "{e}"
    );
}
