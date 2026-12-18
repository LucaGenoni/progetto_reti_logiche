//! Loads a gate-level netlist written by Yosys (`synth -flatten; write_json`)
//! and orders its gates so that one pass evaluates them all.
//!
//! Supported cells: the simple gates of Yosys' internal library and its
//! single-clock flip-flops with optional enable, synchronous or asynchronous
//! reset. Anything else (latches, set-reset flip-flops, memories) is refused.

use std::collections::BTreeMap;

use crate::json::{self, Json};
use crate::logic::{ONE, ZERO};

pub type Net = u32;

/// Nets 0 and 1 hold the constants, as in Yosys' numbering; `X_NET` is added
/// for "x" and "z" bits.
pub const NET_ZERO: Net = 0;
pub const NET_ONE: Net = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Buf,
    Not,
    And,
    Nand,
    Or,
    Nor,
    Xor,
    Xnor,
    AndNot,
    OrNot,
    Mux,
}

#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub op: Op,
    pub a: Net,
    pub b: Net,
    pub s: Net,
    pub y: Net,
}

#[derive(Clone, Copy, Debug)]
pub struct Control {
    pub net: Net,
    pub active_high: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetKind {
    Async,
    /// Synchronous reset that wins over the enable (`$_SDFFE_`).
    SyncOverEnable,
    /// Synchronous reset applied only when enabled (`$_SDFFCE_`).
    SyncUnderEnable,
}

#[derive(Clone, Copy, Debug)]
pub struct Reset {
    pub control: Control,
    pub value: u8,
    pub kind: ResetKind,
}

#[derive(Clone, Copy, Debug)]
pub struct Flop {
    pub d: Net,
    pub q: Net,
    pub clock: Control,
    pub enable: Option<Control>,
    pub reset: Option<Reset>,
}

#[derive(Debug)]
pub struct Netlist {
    pub top: String,
    pub nets: usize,
    pub x_net: Net,
    /// Combinational gates in evaluation order.
    pub gates: Vec<Gate>,
    pub flops: Vec<Flop>,
    /// Ports and named wires, least significant bit first.
    pub names: BTreeMap<String, Vec<Net>>,
    /// Initial values from `init` attributes.
    pub init: Vec<(Net, u8)>,
}

fn pol(c: u8) -> Result<bool, String> {
    match c {
        b'P' => Ok(true),
        b'N' => Ok(false),
        _ => Err(format!("bad polarity '{}'", c as char)),
    }
}

fn level(c: u8) -> Result<u8, String> {
    match c {
        b'0' => Ok(ZERO),
        b'1' => Ok(ONE),
        _ => Err(format!("bad reset value '{}'", c as char)),
    }
}

impl Netlist {
    pub fn from_json_text(text: &str) -> Result<Self, String> {
        Self::from_json(&json::parse(text)?)
    }

    pub fn from_json(root: &Json) -> Result<Self, String> {
        let modules = root.get("modules").and_then(Json::as_object).ok_or("no modules")?;
        let (top, module) = modules
            .iter()
            .find(|(_, m)| m.get("attributes").and_then(|a| a.get("top")).is_some())
            .or_else(|| (modules.len() == 1).then(|| modules.iter().next()).flatten())
            .ok_or("cannot tell the top module: flatten the design")?;

        let x_net = max_net(module) + 1;
        let builder = Builder { x_net };
        let mut names = BTreeMap::new();
        let mut init = Vec::new();
        for (name, net) in module.get("netnames").and_then(Json::as_object).ok_or("no netnames")? {
            let bits = builder.bits(net.get("bits"))?;
            if let Some(value) = net.get("attributes").and_then(|a| a.get("init")).and_then(Json::as_str) {
                // Written most significant bit first.
                for (bit, c) in bits.iter().zip(value.bytes().rev()) {
                    match c {
                        b'0' => init.push((*bit, ZERO)),
                        b'1' => init.push((*bit, ONE)),
                        _ => {}
                    }
                }
            }
            names.insert(name.clone(), bits);
        }

        let mut gates = Vec::new();
        let mut flops = Vec::new();
        for (name, cell) in module.get("cells").and_then(Json::as_object).ok_or("no cells")? {
            let kind = cell.get("type").and_then(Json::as_str).ok_or("cell without a type")?;
            let pins = cell.get("connections").ok_or("cell without connections")?;
            let pin = |p: &str| -> Result<Net, String> {
                let bits = builder.bits(pins.get(p))?;
                match bits.as_slice() {
                    [bit] => Ok(*bit),
                    _ => Err(format!("{name}: pin {p} is not one bit")),
                }
            };
            if let Some(op) = gate_op(kind) {
                let a = pin("A")?;
                let b = if matches!(op, Op::Buf | Op::Not) { a } else { pin("B")? };
                let s = if op == Op::Mux { pin("S")? } else { a };
                gates.push(Gate { op, a, b, s, y: pin("Y")? });
            } else if let Some(flop) = flop_kind(kind)? {
                let control = |p: &str, active_high: bool| pin(p).map(|net| Control { net, active_high });
                flops.push(Flop {
                    d: pin("D")?,
                    q: pin("Q")?,
                    clock: control("C", flop.clock)?,
                    enable: flop.enable.map(|e| control("E", e)).transpose()?,
                    reset: flop
                        .reset
                        .map(|(high, value, kind)| control("R", high).map(|c| Reset { control: c, value, kind }))
                        .transpose()?,
                });
            } else {
                return Err(format!("{name}: cell type {kind} is not supported"));
            }
        }

        let clocks: Vec<_> = flops.iter().map(|f| (f.clock.net, f.clock.active_high)).collect();
        if clocks.windows(2).any(|w| w[0] != w[1]) {
            return Err("the design has more than one clock".into());
        }

        let nets = x_net as usize + 1;
        let gates = order(gates, nets)?;
        Ok(Self { top: top.clone(), nets, x_net, gates, flops, names, init })
    }
}

struct Builder {
    x_net: Net,
}

impl Builder {
    /// Yosys bits are net numbers (from 2) or the strings "0", "1", "x", "z".
    fn bits(&self, value: Option<&Json>) -> Result<Vec<Net>, String> {
        let items = value.and_then(Json::as_array).ok_or("expected a list of bits")?;
        items
            .iter()
            .map(|b| match b {
                Json::Number(n) => Ok(*n as Net),
                Json::String(s) if s == "0" => Ok(NET_ZERO),
                Json::String(s) if s == "1" => Ok(NET_ONE),
                Json::String(s) if s == "x" || s == "z" => Ok(self.x_net),
                _ => Err("bad bit".to_string()),
            })
            .collect()
    }
}

/// The highest net number used by the module's wires and cells.
fn max_net(module: &Json) -> Net {
    let mut max = NET_ONE;
    let mut scan = |bits: Option<&Json>| {
        for b in bits.and_then(Json::as_array).unwrap_or_default() {
            if let Some(n) = b.as_f64() {
                max = max.max(n as Net);
            }
        }
    };
    for net in module.get("netnames").and_then(Json::as_object).into_iter().flatten() {
        scan(net.1.get("bits"));
    }
    for cell in module.get("cells").and_then(Json::as_object).into_iter().flatten() {
        for pin in cell.1.get("connections").and_then(Json::as_object).into_iter().flatten() {
            scan(Some(pin.1));
        }
    }
    max
}

fn gate_op(kind: &str) -> Option<Op> {
    Some(match kind {
        "$_BUF_" => Op::Buf,
        "$_NOT_" => Op::Not,
        "$_AND_" => Op::And,
        "$_NAND_" => Op::Nand,
        "$_OR_" => Op::Or,
        "$_NOR_" => Op::Nor,
        "$_XOR_" => Op::Xor,
        "$_XNOR_" => Op::Xnor,
        "$_ANDNOT_" => Op::AndNot,
        "$_ORNOT_" => Op::OrNot,
        "$_MUX_" => Op::Mux,
        _ => return None,
    })
}

struct FlopKind {
    clock: bool,
    enable: Option<bool>,
    reset: Option<(bool, u8, ResetKind)>,
}

/// Parses the flip-flop names of Yosys' internal cell library, for example
/// `$_DFFE_PN0P_`: clock polarity, reset polarity, reset value, enable polarity.
fn flop_kind(kind: &str) -> Result<Option<FlopKind>, String> {
    let Some(rest) = kind.strip_prefix("$_").and_then(|k| k.strip_suffix('_')) else {
        return Ok(None);
    };
    let Some((family, code)) = rest.split_once('_') else {
        return Ok(None);
    };
    let c = code.as_bytes();
    let flop = match (family, c.len()) {
        ("DFF", 1) => FlopKind { clock: pol(c[0])?, enable: None, reset: None },
        ("DFFE", 2) => FlopKind { clock: pol(c[0])?, enable: Some(pol(c[1])?), reset: None },
        ("DFF", 3) => FlopKind {
            clock: pol(c[0])?,
            enable: None,
            reset: Some((pol(c[1])?, level(c[2])?, ResetKind::Async)),
        },
        ("DFFE", 4) => FlopKind {
            clock: pol(c[0])?,
            enable: Some(pol(c[3])?),
            reset: Some((pol(c[1])?, level(c[2])?, ResetKind::Async)),
        },
        ("SDFF", 3) => FlopKind {
            clock: pol(c[0])?,
            enable: None,
            reset: Some((pol(c[1])?, level(c[2])?, ResetKind::SyncOverEnable)),
        },
        ("SDFFE", 4) => FlopKind {
            clock: pol(c[0])?,
            enable: Some(pol(c[3])?),
            reset: Some((pol(c[1])?, level(c[2])?, ResetKind::SyncOverEnable)),
        },
        ("SDFFCE", 4) => FlopKind {
            clock: pol(c[0])?,
            enable: Some(pol(c[3])?),
            reset: Some((pol(c[1])?, level(c[2])?, ResetKind::SyncUnderEnable)),
        },
        _ => return Ok(None),
    };
    Ok(Some(flop))
}

/// Sorts the gates so that every gate comes after the gates driving its inputs.
fn order(gates: Vec<Gate>, nets: usize) -> Result<Vec<Gate>, String> {
    let mut driver = vec![usize::MAX; nets];
    for (i, g) in gates.iter().enumerate() {
        driver[g.y as usize] = i;
    }
    let inputs = |g: &Gate| [g.a, g.b, g.s];
    let mut waiting = vec![0u8; gates.len()];
    let mut users: Vec<Vec<usize>> = vec![Vec::new(); gates.len()];
    for (i, g) in gates.iter().enumerate() {
        let mut seen = [usize::MAX; 3];
        for (k, net) in inputs(g).into_iter().enumerate() {
            let d = driver.get(net as usize).copied().unwrap_or(usize::MAX);
            if d != usize::MAX && !seen.contains(&d) {
                seen[k] = d;
                waiting[i] += 1;
                users[d].push(i);
            }
        }
    }
    let mut ready: Vec<usize> = (0..gates.len()).filter(|&i| waiting[i] == 0).collect();
    let mut sorted = Vec::with_capacity(gates.len());
    while let Some(i) = ready.pop() {
        sorted.push(gates[i]);
        for &u in &users[i] {
            waiting[u] -= 1;
            if waiting[u] == 0 {
                ready.push(u);
            }
        }
    }
    if sorted.len() != gates.len() {
        return Err("the netlist has a combinational loop".into());
    }
    Ok(sorted)
}
