//! The board around the component, as in the 2018 testbenches: a 64 KiB
//! synchronous RAM on the ports `o_address`, `o_en`, `o_we`, `o_data` and
//! `i_data`, plus `i_rst` and `i_start`. The component itself is the netlist.

use crate::sim::Sim;

pub const RAM_SIZE: usize = 1 << 16;

const PORTS: [&str; 9] = ["i_clk", "i_rst", "i_start", "i_data", "o_address", "o_en", "o_we", "o_data", "o_done"];

pub struct Bench {
    pub sim: Sim,
    pub ram: Vec<u8>,
    /// The RAM's output register, wired to `i_data`.
    data_in: Option<u8>,
    /// Wires sampled at every edge, by name.
    probes: Vec<String>,
    probe_nets: Vec<Vec<u32>>,
    ports: [Vec<u32>; 9],
}

impl Bench {
    pub fn new(sim: Sim, probes: &[&str]) -> Result<Self, String> {
        for name in PORTS.iter().chain(probes) {
            if !sim.has(name) {
                return Err(format!("the netlist has no wire called {name}"));
            }
        }
        Ok(Self {
            ram: vec![0; RAM_SIZE],
            data_in: None,
            probes: probes.iter().map(|s| s.to_string()).collect(),
            probe_nets: probes.iter().map(|p| sim.nets(p).to_vec()).collect(),
            ports: PORTS.map(|p| sim.nets(p).to_vec()),
            sim,
        })
    }

    pub fn probes(&self) -> &[String] {
        &self.probes
    }

    pub fn probe_width(&self, i: usize) -> usize {
        self.probe_nets.get(i).map_or(0, Vec::len)
    }

    /// Powers the component on again and loads `bytes` from address 2 on:
    /// columns, rows, threshold, then the pixels row by row.
    pub fn load(&mut self, bytes: &[u8]) {
        self.sim.power_on();
        self.load_next(bytes);
    }

    /// Loads another image without powering off: the registers keep what the
    /// previous run left in them, as on a real board.
    pub fn load_next(&mut self, bytes: &[u8]) {
        self.ram.fill(0);
        self.data_in = None;
        let end = (2 + bytes.len()).min(RAM_SIZE);
        self.ram[2..end].copy_from_slice(&bytes[..end - 2]);
    }

    /// One rising edge. Returns the probes and `o_done` as they were just
    /// before it: the RAM and the flip-flops both see those values.
    fn edge(&mut self, reset: bool, start: bool) -> (Vec<Option<u64>>, Option<bool>) {
        let [clk, rst, start_in, data_in, address, en, we, data_out, done] = &self.ports;
        let sim = &mut self.sim;
        sim.set_nets(clk, Some(0));
        sim.set_nets(rst, Some(reset.into()));
        sim.set_nets(start_in, Some(start.into()));
        sim.set_nets(data_in, self.data_in.map(u64::from));
        sim.settle();
        let seen = self.probe_nets.iter().map(|n| sim.read_nets(n)).collect();
        let done = sim.read_nets(done).map(|d| d == 1);
        if sim.read_nets(en) == Some(1) {
            let address = sim.read_nets(address).expect("o_address is defined when o_en is 1") as usize;
            if sim.read_nets(we) == Some(1) {
                let value = sim.read_nets(data_out).expect("o_data is defined when o_we is 1") as u8;
                self.ram[address] = value;
                self.data_in = Some(value);
            } else {
                self.data_in = Some(self.ram[address]);
            }
        }
        sim.edge();
        (seen, done)
    }

    /// Like `test_bench/trace_tb.vhd`: one edge with `i_rst` high, one idle
    /// edge, then `i_start` high for one edge and on until the edge after
    /// `o_done` falls. Calls `each` with the probes of every edge from the one
    /// that samples `i_start`; gives up after `limit` edges.
    pub fn run(&mut self, limit: usize, mut each: impl FnMut(&[Option<u64>])) -> usize {
        self.edge(true, false);
        self.edge(false, false);
        let mut finished = false;
        for cycle in 0..limit {
            let (seen, done) = self.edge(false, cycle == 0);
            each(&seen);
            if finished {
                return cycle + 1;
            }
            finished = done == Some(true);
        }
        limit
    }

    /// The 16-bit result at addresses 1 (high byte) and 0 (low byte).
    pub fn area(&self) -> u16 {
        u16::from(self.ram[1]) << 8 | u16::from(self.ram[0])
    }
}
