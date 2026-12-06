//! The chip facts the board config is checked against: the parts a board
//! may name, the chip's GPIO pins, the per-remap pin rows of ch32-metapac
//! and the ADC channel pins.

use ch32_metapac::metadata::METADATA;

/// A part a board may name, with the chip feature, the target and the
/// memory maps its images build with.
pub(crate) struct Part {
    pub name: &'static str,
    pub family: &'static str,
    pub target: &'static str,
}

/// The parts of the one chip family the metadata here describes. Both bond
/// the same 18 ports (datasheet Table 2-1-1); metapac has one chip for every
/// package, so the bonding is not checkable from the data.
pub(crate) const PARTS: &[Part] = &[
    Part {
        name: "CH32V006F8P6",
        family: "ch32v006x8x6",
        target: "riscv32ec_zmmul-unknown-none-elf",
    },
    Part {
        name: "CH32V006F8U7",
        family: "ch32v006x8x6",
        target: "riscv32ec_zmmul-unknown-none-elf",
    },
];

/// The one clock the HAL runs: the HSI through the PLL.
pub(crate) const HCLK_HZ: i128 = 48_000_000;

/// The peripheral the bus runs on: the app's DMA channels and vectors are
/// USART1's.
pub(crate) const BUS_USART: &str = "USART1";

/// The SPI1 remap the CRC engine runs with, and its output pins. metapac
/// lists SPI1 remaps 0-1 only; this row is RM Table 7-12's 101.
pub(crate) const CRC_SPI1_REMAP: u8 = 0b101;
pub(crate) const CRC_SPI1_OUTPUTS: &[(&str, &str)] = &[("SCK", "PA1"), ("MOSI", "PA2")];

/// The signals a remap the firmware enables drives, used or not: a
/// never-enabled output function drives its reset level on its pin. TIM2
/// CH1 and CH2 are inputs (the break wake's TI1).
pub(crate) const TIM1_OUTPUTS: &[&str] = &["CH1", "CH2", "CH3", "CH4", "CH1N", "CH2N", "CH3N"];
pub(crate) const TIM2_OUTPUTS: &[&str] = &["CH3", "CH4"];

/// osc-servo-ch32's `AnalogChannel::pin`.
pub(crate) const ANALOG_PINS: &[(&str, &str)] = &[
    ("A0", "PA2"),
    ("A1", "PA1"),
    ("A2", "PC4"),
    ("A3", "PD2"),
    ("A4", "PD3"),
    ("A5", "PD5"),
    ("A6", "PD6"),
    ("A7", "PD4"),
];

pub(crate) fn part(name: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.name == name)
}

/// Whether the chip has the GPIO `pin` (`PC3`).
pub(crate) fn has_pin(pin: &str) -> bool {
    let mut chars = pin.chars();
    let (Some('P'), Some(port), Some(n), None) =
        (chars.next(), chars.next(), chars.next(), chars.next())
    else {
        return false;
    };
    let Some(n) = n.to_digit(10) else {
        return false;
    };
    METADATA.peripherals.iter().any(|p| {
        p.name.len() == 5
            && p.name.starts_with("GPIO")
            && p.name.ends_with(port)
            && p.registers.as_ref().is_some_and(|r| {
                r.kind == "gpio"
                    && n < match r.version {
                        "v3" => 16,
                        "x0" => 24,
                        _ => 8,
                    }
            })
    })
}

/// The remaps `peripheral` has.
pub(crate) fn remaps(peripheral: &str) -> Vec<u8> {
    let mut v: Vec<u8> = pins(peripheral).iter().filter_map(|p| p.remap).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The pin `signal` of `peripheral` lands on under `remap`.
pub(crate) fn remap_pin(peripheral: &str, remap: u8, signal: &str) -> Option<&'static str> {
    pins(peripheral)
        .iter()
        .find(|p| p.remap == Some(remap) && p.signal == signal)
        .map(|p| p.pin)
}

fn pins(peripheral: &str) -> &'static [ch32_metapac::metadata::PeripheralPin] {
    METADATA
        .peripherals
        .iter()
        .find(|p| p.name == peripheral)
        .map_or(&[], |p| p.pins)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows the dev board's remaps read, as RM Tables 7-8 to 7-10 give
    /// them.
    #[test]
    fn the_metadata_holds_the_dev_boards_rows() {
        assert_eq!(remap_pin("USART1", 3, "TX"), Some("PC0"));
        assert_eq!(remap_pin("TIM2", 4, "CH1"), Some("PC0"));
        assert_eq!(remap_pin("TIM1", 8, "CH2"), Some("PC5"));
        assert_eq!(remap_pin("TIM1", 8, "CH3"), Some("PC6"));
        assert_eq!(remap_pin("TIM1", 8, "CH4"), Some("PC7"));
        assert_eq!(remap_pin("TIM1", 7, "CH1N"), Some("PC0"));
        assert_eq!(remaps("TIM1"), (0..=9).collect::<Vec<_>>());
    }

    #[test]
    fn the_chip_has_ports_a_to_d_of_eight_pins() {
        assert!(has_pin("PA0") && has_pin("PD7") && has_pin("PC3"));
        assert!(!has_pin("PD8") && !has_pin("PE0") && !has_pin("C3") && !has_pin("PC10"));
    }
}
