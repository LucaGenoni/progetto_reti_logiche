//! A gate-level simulator for netlists written by Yosys, used to run the
//! circuit that GHDL and Yosys synthesise from `project_reti_logiche.vhd`.
//! Nothing here knows the design: `tests/parity.rs` checks the result
//! against GHDL's simulation of the VHDL, edge by edge.

pub mod bench;
pub mod json;
pub mod logic;
pub mod netlist;
pub mod reference;
pub mod sim;
#[cfg(target_arch = "wasm32")]
mod wasm;
