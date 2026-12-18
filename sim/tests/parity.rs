//! The synthesised circuits against GHDL: docs/netlist-<design>.json, simulated
//! gate by gate, must show on every rising edge the same port values that
//! scripts/traces.sh recorded from the VHDL with test_bench/trace_tb.vhd.
//! Both designs must also give the area the specification asks for.

use std::fs;
use std::path::{Path, PathBuf};

use sim::bench::Bench;
use sim::netlist::Netlist;
use sim::sim::Sim;

const PORTS: [&str; 6] = ["o_en", "o_we", "o_address", "o_data", "o_done", "i_data"];
const DESIGNS: [&str; 2] = ["2018", "2026"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn bench_with(design: &str, probes: &[&str]) -> Bench {
    let text = fs::read_to_string(root().join(format!("docs/netlist-{design}.json"))).unwrap();
    Bench::new(Sim::new(Netlist::from_json_text(&text).unwrap()), probes).unwrap()
}

fn bench(design: &str) -> Bench {
    bench_with(design, &PORTS)
}

fn read_image(path: &Path) -> Vec<u8> {
    fs::read_to_string(path)
        .unwrap()
        .split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect()
}

/// The same line trace_tb.vhd writes: bits as 0, 1 or U, vectors in decimal
/// or '-' while undefined.
fn line(cycle: usize, values: &[Option<u64>]) -> String {
    let bit = |v: Option<u64>| v.map_or("U".to_string(), |b| b.to_string());
    let number = |v: Option<u64>| v.map_or("-".to_string(), |n| n.to_string());
    let [en, we, address, data, done, data_in] = values else { panic!("six probes") };
    format!(
        "{cycle} {} {} {} {} {} {}",
        bit(*en),
        bit(*we),
        number(*address),
        number(*data),
        bit(*done),
        number(*data_in)
    )
}

fn images() -> Vec<PathBuf> {
    let mut images: Vec<_> =
        fs::read_dir(root().join("sim/tests/images")).unwrap().map(|e| e.unwrap().path()).collect();
    images.sort();
    images
}

#[test]
fn every_edge_matches_ghdl() {
    let images = images();
    assert!(images.len() >= 30, "images are missing");
    for design in DESIGNS {
        let mut bench = bench(design);
        for image in &images {
            let name = image.file_name().unwrap();
            let expected =
                fs::read_to_string(root().join("sim/tests/traces").join(design).join(name)).unwrap();
            bench.load(&read_image(image));
            let mut got = Vec::new();
            bench.run(1_000_000, |v| got.push(line(got.len(), v)));
            let expected: Vec<&str> = expected.lines().collect();
            for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
                assert_eq!(g, e, "{design} {name:?}: first difference at edge {i}");
            }
            assert_eq!(got.len(), expected.len(), "{design} {name:?}: different number of edges");
        }
    }
}

#[test]
fn extra_testbench_area() {
    for design in DESIGNS {
        let mut bench = bench(design);
        bench.load(&read_image(&root().join("sim/tests/large/testbenchextra1.txt")));
        bench.run(1_000_000, |_| {});
        // Rows 2 to 9 and columns 0 to 50 of a 100 x 200 image: 8 x 51.
        assert_eq!(bench.area(), 408, "{design}");
    }
}

#[test]
fn ignores_the_byte_after_the_image() {
    // A 4 x 3 image with no pixel at the threshold, followed by a 255. Until the
    // 2026 fix the 2018 design read that byte as an extra pixel and wrote 1.
    let mut image = vec![4, 3, 50];
    image.extend([0; 12]);
    image.push(255);
    for design in DESIGNS {
        let mut bench = bench(design);
        bench.load(&image);
        bench.run(1_000, |_| {});
        assert_eq!(bench.area(), 0, "{design}");
    }
}

#[test]
fn circuits_agree_with_the_specification() {
    for design in DESIGNS {
        let mut bench = bench(design);
        for image in images() {
            let bytes = read_image(&image);
            bench.load(&bytes);
            bench.run(1_000_000, |_| {});
            assert_eq!(sim::reference::area(&bytes), bench.area(), "{design} {image:?}");
        }
    }
}

#[test]
fn the_2018_state_register_follows_the_vhdl_type() {
    // GHDL encodes the state as its position in `state_type`: START_WAIT = 0,
    // AUMENTA_INDIRIZZO = 1, WAIT_CLOCK_CICLE = 2, LETTURA_BYTE = 3.
    let mut bench = bench_with("2018", &["state"]);
    bench.load(&[2, 2, 1, 0, 0, 0, 0]);
    let mut states = Vec::new();
    bench.run(100, |v| states.push(v[0].unwrap()));
    assert_eq!(&states[..5], &[0, 1, 2, 3, 1]);
    assert_eq!(states.last(), Some(&0));
}

#[test]
fn an_empty_image_after_threshold_zero_gives_zero() {
    // Until the 2026 fix the 2018 CALC_AREA tested the threshold first. With 0
    // columns the threshold is never read, so after an image with threshold 0
    // the component wrote that image's area again.
    for design in DESIGNS {
        let mut bench = bench(design);
        bench.load(&[3, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        bench.run(10_000, |_| {});
        assert_eq!(bench.area(), 12, "{design}");
        bench.load_next(&[0, 5, 10]);
        bench.run(10_000, |_| {});
        assert_eq!(bench.area(), 0, "{design}");
    }
}

/// xorshift64: the same images on every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Random images of many shapes: empty, full, a single pixel, scattered
/// pixels, a filled rectangle, with the byte after the image set or not.
fn random_image(r: &mut Random) -> Vec<u8> {
    let wide = r.below(10) == 0;
    let columns = 1 + r.below(if wide { 255 } else { 30 }) as usize;
    let tall = r.below(10) == 0;
    let rows = 1 + r.below(if tall { 60 } else { 30 }) as usize;
    let threshold = match r.below(8) {
        0 => 0,
        1 => 255,
        _ => 1 + r.below(255) as u8,
    };
    let n = (columns * rows) as u64;
    let mut pixels = vec![0u8; n as usize];
    match r.below(5) {
        0 => {}
        1 => {
            for p in &mut pixels {
                *p = r.below(256) as u8;
            }
        }
        2 => pixels[r.below(n) as usize] = 255,
        3 => {
            for _ in 0..1 + r.below(4) {
                pixels[r.below(n) as usize] = threshold.max(1);
            }
        }
        _ => {
            let (r0, c0) = (r.below(rows as u64) as usize, r.below(columns as u64) as usize);
            let (r1, c1) = (r0 + r.below((rows - r0) as u64) as usize, c0 + r.below((columns - c0) as u64) as usize);
            for row in r0..=r1 {
                for col in c0..=c1 {
                    pixels[row * columns + col] = 200;
                }
            }
        }
    }
    let mut image = vec![columns as u8, rows as u8, threshold];
    image.extend(pixels);
    image.push(if r.below(2) == 0 { 255 } else { 0 });
    image
}

#[test]
fn random_images_one_after_another() {
    // The registers are not powered off between images, as on a real board.
    for design in DESIGNS {
        let mut bench = bench(design);
        let mut r = Random(0x2018_2026);
        bench.load(&[1, 1, 1, 1]);
        for i in 0..500 {
            let image = random_image(&mut r);
            bench.load_next(&image);
            bench.run(1_000_000, |_| {});
            assert_eq!(bench.area(), sim::reference::area(&image), "{design}, image {i}: {:?}", &image[..3]);
        }
    }
}

/// The state names of a VHDL file, in the order of `type state_type is (...)`.
fn state_names(vhdl: &str) -> Vec<String> {
    let start = vhdl.find("type state_type is (").expect("state_type") + "type state_type is (".len();
    let end = start + vhdl[start..].find(')').unwrap();
    vhdl[start..end].split(',').map(|s| s.trim().to_string()).collect()
}

#[test]
fn the_2026_chart_matches_the_circuit() {
    // Arrows of diagrams/ottimizzazione.json, the layout of the chart.
    let layout = fs::read_to_string(root().join("diagrams/ottimizzazione.json")).unwrap();
    let layout = sim::json::parse(&layout).unwrap();
    let drawn: std::collections::BTreeSet<(String, String)> = layout
        .get("edges")
        .and_then(sim::json::Json::as_array)
        .unwrap()
        .iter()
        .map(|e| {
            let name = |k| e.get(k).and_then(sim::json::Json::as_str).unwrap().to_string();
            (name("from"), name("to"))
        })
        .collect();

    let vhdl = fs::read_to_string(
        root().join("project_reti_logiche/project_reti_logiche.srcs/sources_1/new/ottimizzazione.vhd"),
    )
    .unwrap();
    let names = state_names(&vhdl);
    let mut seen = std::collections::BTreeSet::new();
    let mut bench = bench_with("2026", &["state"]);
    let mut r = Random(0x5ca1ab1e);
    let mut images: Vec<Vec<u8>> = images().iter().map(|p| read_image(p)).collect();
    images.extend((0..200).map(|_| random_image(&mut r)));
    for image in images {
        bench.load(&image);
        let mut previous: Option<u64> = None;
        bench.run(1_000_000, |v| {
            let state = v[0].expect("the 2026 state is never unknown after reset");
            if let Some(p) = previous {
                seen.insert((names[p as usize].clone(), names[state as usize].clone()));
            }
            previous = Some(state);
        });
    }
    // The bench records from the edge that samples i_start, so the wait in
    // IDLE before it is never in the trace.
    seen.insert(("IDLE".to_string(), "IDLE".to_string()));
    let missing: Vec<_> = seen.difference(&drawn).collect();
    assert!(missing.is_empty(), "transitions the chart does not draw: {missing:?}");
    let unused: Vec<_> = drawn.difference(&seen).collect();
    assert!(unused.is_empty(), "arrows never taken in simulation: {unused:?}");
}
