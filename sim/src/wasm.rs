//! Functions exported to the page.
//!
//! 1. The page writes the netlist JSON followed by a comma-separated list of
//!    wire names into the buffer from `input(len)`, then calls `setup`.
//! 2. For each image it writes the bytes at `image_ptr()` and calls `run`.
//! 3. It reads the trace at `trace_ptr()`: for every rising edge, one u32 per
//!    wire, with bit 31 set when the value is unknown (X).

use crate::bench::{Bench, RAM_SIZE};
use crate::netlist::Netlist;
use crate::sim::Sim;

const MAX_EDGES: usize = 2_000_000;
const UNKNOWN: u32 = 1 << 31;

#[derive(Default)]
struct Page {
    input: Vec<u8>,
    image: Vec<u8>,
    bench: Option<Bench>,
    trace: Vec<u32>,
    message: String,
}

static mut PAGE: Option<Page> = None;

fn page() -> &'static mut Page {
    // The module runs on one thread and the page never calls in re-entrantly.
    let slot = unsafe { (&raw mut PAGE).as_mut() }.expect("static pointer is never null");
    slot.get_or_insert_with(|| Page { image: vec![0; RAM_SIZE - 2], ..Page::default() })
}

#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    let page = page();
    page.input.resize(len, 0);
    page.input.as_mut_ptr()
}

/// Loads the netlist from the first `json_len` bytes of the input buffer and
/// the wire names from the rest. Returns the number of wires, or 0 on error
/// (see `message_ptr`).
#[unsafe(no_mangle)]
pub extern "C" fn setup(json_len: usize) -> usize {
    let page = page();
    let result = (|| {
        let (json, names) = page.input.split_at(json_len.min(page.input.len()));
        let json = std::str::from_utf8(json).map_err(|_| "the netlist is not UTF-8".to_string())?;
        let names = std::str::from_utf8(names).map_err(|_| "the wire names are not UTF-8".to_string())?;
        let names: Vec<&str> = names.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
        let bench = Bench::new(Sim::new(Netlist::from_json_text(json)?), &names)?;
        Ok::<_, String>(bench)
    })();
    page.input = Vec::new();
    match result {
        Ok(bench) => {
            let n = bench.probes().len();
            page.bench = Some(bench);
            n
        }
        Err(e) => {
            page.message = e;
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn message_ptr() -> *const u8 {
    page().message.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn message_len() -> usize {
    page().message.len()
}

/// Width in bits of wire `i` in the list given to `setup`.
#[unsafe(no_mangle)]
pub extern "C" fn width(i: usize) -> usize {
    page().bench.as_ref().map_or(0, |b| b.probe_width(i))
}

#[unsafe(no_mangle)]
pub extern "C" fn image_ptr() -> *mut u8 {
    page().image.as_mut_ptr()
}

/// Powers the circuit on, runs it on the first `len` bytes of the image buffer
/// and returns the number of rising edges recorded.
#[unsafe(no_mangle)]
pub extern "C" fn run(len: usize) -> usize {
    let page = page();
    let Some(bench) = page.bench.as_mut() else { return 0 };
    bench.load(&page.image[..len.min(page.image.len())]);
    let trace = &mut page.trace;
    trace.clear();
    bench.run(MAX_EDGES, |values| {
        trace.extend(values.iter().map(|v| v.map_or(UNKNOWN, |v| v as u32)));
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn trace_ptr() -> *const u32 {
    page().trace.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn area() -> u32 {
    page().bench.as_ref().map_or(0, |b| u32::from(b.area()))
}

/// The area the specification asks for, from the first `len` bytes of the
/// image buffer.
#[unsafe(no_mangle)]
pub extern "C" fn reference_area(len: usize) -> u32 {
    let page = page();
    u32::from(crate::reference::area(&page.image[..len.min(page.image.len())]))
}
