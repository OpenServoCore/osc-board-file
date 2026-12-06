//! The tables of the board config that are no `BoardConfig` field: the
//! board's name and revision, `[chip]`, `[bus]`, `[boot]`, `[motor]` and the
//! optional `[led]`. rustc never sees them as a literal, so this module
//! checks them whole, turns the remaps into pins and runs the one pin check.

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::chip::{self, Part};
use crate::{Doc, Error, integer};

/// A value and where the file states it.
pub(crate) struct Item<T> {
    pub value: T,
    pub key: String,
    key_at: usize,
    value_at: usize,
}

impl<T> Item<T> {
    pub fn tag(&self, doc: &Doc<'_>) -> String {
        doc.tag(self.key_at, &self.key)
    }

    fn err(&self, doc: &Doc<'_>, rule: &str) -> Error {
        doc.err(self.value_at, &self.key, rule)
    }
}

pub(crate) struct Led {
    pub pin: Item<String>,
    pub active: Item<String>,
}

pub(crate) struct Spec {
    pub name: Item<String>,
    pub revision: Item<String>,
    pub part: Item<&'static Part>,
    pub hclk_hz: Item<u32>,
    pub bus_remap: Item<u8>,
    /// The bus TX pin `bus_remap` places.
    pub bus_tx: &'static str,
    pub break_tim2_remap: Item<u8>,
    pub drive: Item<String>,
    pub tx_en: Item<String>,
    pub boot_baud: Item<String>,
    pub payload_bytes: Item<u32>,
    pub addressing: Item<String>,
    pub tim1_remap: Item<u8>,
    pub in1: Item<String>,
    pub in2: Item<String>,
    /// IN1's and IN2's pins under `tim1_remap`.
    pub in_pins: (&'static str, &'static str),
    pub led: Option<Led>,
}

/// The tables this module reads; the literal leaves them out.
pub(crate) const TABLES: [&str; 5] = ["chip", "bus", "boot", "motor", "led"];
/// The `[board]` keys this module reads; the literal leaves them out.
pub(crate) const BOARD_KEYS: [&str; 2] = ["name", "revision"];

struct Table<'d, 'a, 'i> {
    doc: &'d Doc<'d>,
    name: &'static str,
    head: usize,
    t: &'a DeTable<'i>,
}

impl<'a, 'i> Table<'_, 'a, 'i> {
    fn get(&self, key: &str, why: &str) -> Result<(usize, &'a Spanned<DeValue<'i>>), Error> {
        let (k, v) = self.t.get_key_value(key).ok_or_else(|| {
            self.doc.err(
                self.head,
                &format!("{}.{key}", self.name),
                &format!("missing: {why}"),
            )
        })?;
        Ok((k.span().start, v))
    }

    fn int(&self, key: &str, max: u32, why: &str) -> Result<Item<u32>, Error> {
        let (key_at, v) = self.get(key, why)?;
        let full = format!("{}.{key}", self.name);
        let at = v.span().start;
        let DeValue::Integer(i) = v.get_ref() else {
            return Err(self.doc.err(at, &full, "an integer"));
        };
        let n = integer(i)
            .filter(|n| (0..=max as i128).contains(n))
            .ok_or_else(|| self.doc.err(at, &full, &format!("out of range 0..={max}")))?;
        Ok(Item {
            value: n as u32,
            key: full,
            key_at,
            value_at: at,
        })
    }

    fn string(&self, key: &str, why: &str) -> Result<Item<String>, Error> {
        let (key_at, v) = self.get(key, why)?;
        let full = format!("{}.{key}", self.name);
        let at = v.span().start;
        let DeValue::String(s) = v.get_ref() else {
            return Err(self.doc.err(at, &full, "a string"));
        };
        Ok(Item {
            value: s.as_ref().to_owned(),
            key: full,
            key_at,
            value_at: at,
        })
    }

    /// `key` as one of `allowed`.
    fn choice(&self, key: &str, allowed: &[&str], why: &str) -> Result<Item<String>, Error> {
        let s = self.string(key, why)?;
        if allowed.contains(&s.value.as_str()) {
            Ok(s)
        } else {
            Err(s.err(
                self.doc,
                &format!("`{}`: one of {}", s.value, quoted(allowed)),
            ))
        }
    }

    /// Refuses a key the table does not hold.
    fn only(&self, keys: &[&str]) -> Result<(), Error> {
        for (k, _) in self.t.iter() {
            if !keys.contains(&k.get_ref().as_ref()) {
                return Err(self.doc.err(
                    k.span().start,
                    &format!("{}.{}", self.name, k.get_ref()),
                    &format!("[{}] holds {} only", self.name, quoted(keys)),
                ));
            }
        }
        Ok(())
    }
}

fn quoted(keys: &[&str]) -> String {
    keys.iter()
        .map(|k| format!("`{k}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn table<'d, 'a, 'i>(
    doc: &'d Doc<'d>,
    root: &'a DeTable<'i>,
    name: &'static str,
    why: &str,
) -> Result<Option<Table<'d, 'a, 'i>>, Error> {
    let Some((k, v)) = root.get_key_value(name) else {
        if why.is_empty() {
            return Ok(None);
        }
        return Err(Error {
            file: doc.file.to_owned(),
            at: Some((1, 1)),
            key: Some(name.to_owned()),
            rule: format!("missing: {why}"),
        });
    };
    let DeValue::Table(t) = v.get_ref() else {
        return Err(doc.err(k.span().start, name, &format!("[{name}] is a table")));
    };
    Ok(Some(Table {
        doc,
        name,
        head: k.span().start,
        t,
    }))
}

fn u8_item(i: Item<u32>) -> Item<u8> {
    Item {
        value: i.value as u8,
        key: i.key,
        key_at: i.key_at,
        value_at: i.value_at,
    }
}

/// Reads and checks the tables, and the pins `[wiring]` names for the pin
/// check.
pub(crate) fn read(doc: &Doc<'_>, root: &DeTable<'_>) -> Result<Spec, Error> {
    let board = table(
        doc,
        root,
        "board",
        "the board's name and revision name its images",
    )?
    .expect("required");
    let name = board.string("name", "the board repository's name")?;
    let ok_name = !name.value.is_empty()
        && name
            .value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !ok_name {
        return Err(name.err(doc, "lowercase letters, digits and `-`"));
    }
    let revision = board.string("revision", "the board revision the file is for")?;
    let r = revision.value.as_bytes();
    if !(r.len() == 2 && r[0].is_ascii_digit() && (b'A'..=b'F').contains(&r[1])) {
        return Err(revision.err(doc, "a digit and a letter A-F, as `3A`"));
    }
    let stem = doc.file.strip_suffix(".toml").unwrap_or(doc.file);
    if stem != revision.value {
        return Err(revision.err(
            doc,
            &format!("the file of revision {0} is `{0}.toml`", revision.value),
        ));
    }

    let c = table(doc, root, "chip", "the part sets the image's target")?.expect("required");
    c.only(&["part", "hclk_hz"])?;
    let part = c.string("part", "the part sets the image's target")?;
    let Some(p) = chip::part(&part.value) else {
        let names: Vec<&str> = chip::PARTS.iter().map(|p| p.name).collect();
        return Err(part.err(doc, &format!("a part of {}", quoted(&names))));
    };
    let part = Item {
        value: p,
        key: part.key,
        key_at: part.key_at,
        value_at: part.value_at,
    };
    let hclk_hz = c.int("hclk_hz", u32::MAX, "the bootloader's USART clock")?;
    if hclk_hz.value as i128 != chip::HCLK_HZ {
        return Err(hclk_hz.err(
            doc,
            &format!("the HAL runs the HSI PLL at {} Hz only", chip::HCLK_HZ),
        ));
    }

    let bus = table(doc, root, "bus", "the bus pin")?.expect("required");
    bus.only(&["usart", "remap", "break_tim2_remap", "drive", "tx_en"])?;
    bus.choice(
        "usart",
        &[chip::BUS_USART],
        "the bus runs on USART1's DMA channels and vectors",
    )?;
    let bus_remap = u8_item(bus.int("remap", 255, "the USART1 remap places the bus pin")?);
    let Some(bus_tx) = chip::remap_pin(chip::BUS_USART, bus_remap.value, "TX") else {
        return Err(no_remap(doc, &bus_remap, chip::BUS_USART));
    };
    let break_tim2_remap = u8_item(bus.int(
        "break_tim2_remap",
        255,
        "the break wake reads the bus pin on TIM2 CH1",
    )?);
    match chip::remap_pin("TIM2", break_tim2_remap.value, "CH1") {
        None => return Err(no_remap(doc, &break_tim2_remap, "TIM2")),
        Some(pin) if pin != bus_tx => {
            return Err(break_tim2_remap.err(
                doc,
                &format!(
                    "remap {} puts TIM2 CH1 on {pin}, not on the bus pin {bus_tx}: \
                     the break wake reads the bus on TI1",
                    break_tim2_remap.value
                ),
            ));
        }
        Some(_) => {}
    }
    let drive = bus.choice(
        "drive",
        &["OpenDrain"],
        "the app holds the bus pin open-drain",
    )?;
    let tx_en = bus.choice("tx_en", &["None"], "the app drives no TX enable pin")?;

    let boot = table(doc, root, "boot", "the bootloader's bus setup")?.expect("required");
    boot.only(&["baud", "payload_bytes", "addressing"])?;
    let boot_baud = boot.string("baud", "the bootloader's default rate")?;
    doc.variant(boot_baud.value_at, &boot_baud.key, &boot_baud.value)?;
    let payload_bytes = boot.int(
        "payload_bytes",
        u16::MAX as u32,
        "the bootloader's frame payload",
    )?;
    let addressing = boot.choice(
        "addressing",
        &["ChipUid", "Unaddressed"],
        "how the bootloader shares the bus",
    )?;

    let motor = table(doc, root, "motor", "the motor's PWM pins")?.expect("required");
    motor.only(&["tim1_remap", "in1", "in2"])?;
    let tim1_remap = u8_item(motor.int("tim1_remap", 255, "the TIM1 remap places IN1 and IN2")?);
    if !chip::remaps("TIM1").contains(&tim1_remap.value) {
        return Err(no_remap(doc, &tim1_remap, "TIM1"));
    }
    let channels = ["CH1", "CH2", "CH3"];
    let in1 = motor.choice("in1", &channels, "CH4 is the ADC's injected trigger")?;
    let in2 = motor.choice("in2", &channels, "CH4 is the ADC's injected trigger")?;
    if in1.value == in2.value {
        return Err(in2.err(doc, "IN1 and IN2 are two channels"));
    }
    let in_pin = |ch: &Item<String>| {
        chip::remap_pin("TIM1", tim1_remap.value, &ch.value).ok_or_else(|| {
            ch.err(
                doc,
                &format!("remap {} places no TIM1 {}", tim1_remap.value, ch.value),
            )
        })
    };
    let in_pins = (in_pin(&in1)?, in_pin(&in2)?);

    let led = match table(doc, root, "led", "")? {
        None => None,
        Some(t) => {
            t.only(&["pin", "active"])?;
            let pin = t.string("pin", "the lamp's pin")?;
            if !chip::has_pin(&pin.value) {
                return Err(pin.err(doc, &format!("the chip has no pin {}", pin.value)));
            }
            let active = t.choice("active", &["Low", "High"], "the level that lights it")?;
            Some(Led { pin, active })
        }
    };

    let spec = Spec {
        name,
        revision,
        part,
        hclk_hz,
        bus_remap,
        bus_tx,
        break_tim2_remap,
        drive,
        tx_en,
        boot_baud,
        payload_bytes,
        addressing,
        tim1_remap,
        in1,
        in2,
        in_pins,
        led,
    };
    check_pins(doc, root, &spec)?;
    Ok(spec)
}

fn no_remap(doc: &Doc<'_>, remap: &Item<u8>, peripheral: &str) -> Error {
    let have: Vec<String> = chip::remaps(peripheral)
        .iter()
        .map(|r| r.to_string())
        .collect();
    remap.err(
        doc,
        &format!(
            "{peripheral} has no remap {} on this chip ({})",
            remap.value,
            have.join(", ")
        ),
    )
}

/// The pin check, light: the pins were validated in the schematic, and the
/// file is copied from it once per board. It catches a slip in the copy.
///
/// 1. Every pin the file uses is used once.
/// 2. No pin the firmware drives as an AF output (the bus TX, IN1, IN2)
///    carries another output signal of a remap the firmware enables: a remap
///    places every function, used or not, and a never-enabled output drives
///    its reset level. Pins in GPIO output, analog or input mode take no AF
///    signal.
fn check_pins(doc: &Doc<'_>, root: &DeTable<'_>, s: &Spec) -> Result<(), Error> {
    let mut uses: Vec<(String, Item<String>)> = vec![
        (s.bus_tx.to_owned(), retag(&s.bus_remap, s.bus_tx)),
        (s.in_pins.0.to_owned(), retag(&s.in1, s.in_pins.0)),
        (s.in_pins.1.to_owned(), retag(&s.in2, s.in_pins.1)),
    ];
    if let Some(led) = &s.led {
        uses.push((led.pin.value.clone(), retag(&led.pin, &led.pin.value)));
    }
    for key in [
        "wiring.drv_en.pin",
        "wiring.current_sense.opa.pos",
        "wiring.current_sense.opa.neg",
        "wiring.current_sense.opa.out",
    ] {
        if let Some(i) = leaf_string(root, key, 0) {
            uses.push((i.value.clone(), i));
        }
    }
    for (key, index) in [
        ("wiring.sensors.pos", 0),
        ("wiring.sensors.vmotor", 0),
        ("wiring.sensors.vmotor", 1),
        ("wiring.sensors.vbus", 0),
        ("wiring.sensors.ntc", 0),
    ] {
        let Some(i) = leaf_string(root, key, index) else {
            continue;
        };
        if let Some((_, pin)) = chip::ANALOG_PINS.iter().find(|(a, _)| *a == i.value) {
            uses.push(((*pin).to_owned(), i));
        }
    }
    for (n, (pin, item)) in uses.iter().enumerate() {
        if let Some((_, first)) = uses[..n].iter().find(|(p, _)| p == pin) {
            return Err(item.err(
                doc,
                &format!("{pin} is {}'s pin already: a pin has one use", first.key),
            ));
        }
    }

    let af_outputs = [
        (
            s.bus_tx,
            "the bus pin",
            ("USART1", "TX"),
            retag(&s.bus_remap, s.bus_tx),
        ),
        (
            s.in_pins.0,
            "IN1's pin",
            ("TIM1", s.in1.value.as_str()),
            retag(&s.in1, s.in_pins.0),
        ),
        (
            s.in_pins.1,
            "IN2's pin",
            ("TIM1", s.in2.value.as_str()),
            retag(&s.in2, s.in_pins.1),
        ),
    ];
    let remaps: [(&str, &Item<u8>, &[&str]); 2] = [
        ("TIM1", &s.tim1_remap, chip::TIM1_OUTPUTS),
        ("TIM2", &s.break_tim2_remap, chip::TIM2_OUTPUTS),
    ];
    for (pin, role, own, item) in af_outputs {
        for (peripheral, remap, signals) in remaps {
            for &signal in signals {
                if (peripheral, signal) == own
                    || chip::remap_pin(peripheral, remap.value, signal) != Some(pin)
                {
                    continue;
                }
                return Err(remap.err(
                    doc,
                    &format!(
                        "remap {} puts {peripheral} {signal} on {pin}, {role}: \
                         an unused output still drives its reset level",
                        remap.value
                    ),
                ));
            }
        }
        if let Some((signal, _)) = chip::CRC_SPI1_OUTPUTS.iter().find(|(_, p)| *p == pin) {
            return Err(item.err(
                doc,
                &format!(
                    "{pin}, {role}, carries SPI1 {signal} of the CRC engine's remap {:03b} \
                     (RM Table 7-12)",
                    chip::CRC_SPI1_REMAP
                ),
            ));
        }
    }
    Ok(())
}

fn retag<T>(i: &Item<T>, pin: &str) -> Item<String> {
    Item {
        value: pin.to_owned(),
        key: i.key.clone(),
        key_at: i.key_at,
        value_at: i.value_at,
    }
}

/// The string at a dotted key, or the `index`th string of the array there;
/// `None` where the file has no string, which the literal's form checks and
/// rustc report.
fn leaf_string(root: &DeTable<'_>, key: &str, index: usize) -> Option<Item<String>> {
    let mut table = root;
    let mut parts = key.split('.').peekable();
    while let Some(part) = parts.next() {
        let (k, v) = table.get_key_value(part)?;
        if parts.peek().is_some() {
            let DeValue::Table(t) = v.get_ref() else {
                return None;
            };
            table = t;
            continue;
        }
        let v = match v.get_ref() {
            DeValue::Array(a) => a.get(index)?,
            _ if index == 0 => v,
            _ => return None,
        };
        let DeValue::String(s) = v.get_ref() else {
            return None;
        };
        return Some(Item {
            value: s.as_ref().to_owned(),
            key: key.to_owned(),
            key_at: k.span().start,
            value_at: v.span().start,
        });
    }
    None
}
