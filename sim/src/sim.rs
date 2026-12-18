//! Cycle-based simulation of a netlist: the gates settle between clock edges,
//! the flip-flops change only on the edge. Values are 0, 1 or X.

use crate::logic::{self, ONE, X, ZERO};
use crate::netlist::{Control, Flop, Gate, NET_ONE, NET_ZERO, Netlist, Op, ResetKind};

pub struct Sim {
    pub netlist: Netlist,
    values: Vec<u8>,
}

fn eval_gate(v: &[u8], g: &Gate) -> u8 {
    let a = v[g.a as usize];
    let b = v[g.b as usize];
    match g.op {
        Op::Buf => a,
        Op::Not => logic::not(a),
        Op::And => logic::and(a, b),
        Op::Nand => logic::not(logic::and(a, b)),
        Op::Or => logic::or(a, b),
        Op::Nor => logic::not(logic::or(a, b)),
        Op::Xor => logic::xor(a, b),
        Op::Xnor => logic::not(logic::xor(a, b)),
        Op::AndNot => logic::and(a, logic::not(b)),
        Op::OrNot => logic::or(a, logic::not(b)),
        Op::Mux => logic::mux(v[g.s as usize], a, b),
    }
}

/// 1 when the control is asserted, 0 when not, X when unknown.
fn active(v: &[u8], c: Control) -> u8 {
    let level = v[c.net as usize];
    if c.active_high { level } else { logic::not(level) }
}

/// The value the flip-flop takes on the clock edge.
fn next(v: &[u8], f: &Flop) -> u8 {
    let q = v[f.q as usize];
    let d = v[f.d as usize];
    let enable = f.enable.map_or(ONE, |e| active(v, e));
    match f.reset {
        None => logic::mux(enable, q, d),
        Some(r) => {
            let reset = active(v, r.control);
            match r.kind {
                ResetKind::Async | ResetKind::SyncOverEnable => {
                    logic::mux(reset, logic::mux(enable, q, d), r.value)
                }
                ResetKind::SyncUnderEnable => logic::mux(enable, q, logic::mux(reset, d, r.value)),
            }
        }
    }
}

impl Sim {
    pub fn new(netlist: Netlist) -> Self {
        let mut sim = Self { values: Vec::new(), netlist };
        sim.power_on();
        sim
    }

    /// Every net back to X, except constants and `init` values.
    pub fn power_on(&mut self) {
        self.values.clear();
        self.values.resize(self.netlist.nets, X);
        self.values[NET_ZERO as usize] = ZERO;
        self.values[NET_ONE as usize] = ONE;
        for &(net, value) in &self.netlist.init {
            self.values[net as usize] = value;
        }
        self.settle();
    }

    /// Evaluates every gate, then applies asynchronous resets; repeats while a
    /// reset changes a flip-flop.
    pub fn settle(&mut self) {
        for _ in 0..8 {
            let v = &mut self.values;
            for g in &self.netlist.gates {
                v[g.y as usize] = eval_gate(v, g);
            }
            let mut changed = false;
            for f in &self.netlist.flops {
                if let Some(r) = f.reset.filter(|r| r.kind == ResetKind::Async) {
                    let reset = active(v, r.control);
                    let q = &mut v[f.q as usize];
                    let new = logic::mux(reset, *q, r.value);
                    if new != *q {
                        *q = new;
                        changed = true;
                    }
                }
            }
            if !changed {
                return;
            }
        }
    }

    /// A rising edge of the clock (the netlist has a single clock), followed by
    /// the gates settling.
    pub fn edge(&mut self) {
        let next: Vec<u8> = self.netlist.flops.iter().map(|f| next(&self.values, f)).collect();
        for (f, value) in self.netlist.flops.iter().zip(next) {
            self.values[f.q as usize] = value;
        }
        self.settle();
    }

    /// The nets of a port or named wire, least significant bit first.
    pub fn nets(&self, name: &str) -> &[u32] {
        self.netlist.names.get(name).map_or(&[], Vec::as_slice)
    }

    /// Drives the given nets with `value`, or X. Call `settle` afterwards.
    pub fn set_nets(&mut self, nets: &[u32], value: Option<u64>) {
        for (i, &net) in nets.iter().enumerate() {
            self.values[net as usize] = match value {
                Some(v) => ((v >> i) & 1) as u8,
                None => X,
            };
        }
    }

    /// The value on the given nets, `None` if any bit is X.
    pub fn read_nets(&self, nets: &[u32]) -> Option<u64> {
        let mut out = 0u64;
        for (i, &net) in nets.iter().enumerate() {
            match self.values[net as usize] {
                ZERO => {}
                ONE => out |= 1 << i,
                _ => return None,
            }
        }
        Some(out)
    }

    pub fn has(&self, name: &str) -> bool {
        self.netlist.names.contains_key(name)
    }

    /// Drives an input port. Call `settle` afterwards.
    pub fn set(&mut self, name: &str, value: Option<u64>) {
        let nets = self.nets(name).to_vec();
        self.set_nets(&nets, value);
    }

    /// The value on a port or named wire, `None` if any bit is X.
    pub fn get(&self, name: &str) -> Option<u64> {
        self.read_nets(self.nets(name))
    }

    /// One-bit value: `None` for X.
    pub fn bit(&self, name: &str) -> Option<bool> {
        self.get(name).map(|v| v == 1)
    }

    pub fn width(&self, name: &str) -> usize {
        self.nets(name).len()
    }
}
