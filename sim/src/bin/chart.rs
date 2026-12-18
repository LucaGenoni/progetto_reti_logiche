//! Draws a state chart as SVG from a layout file (see diagrams/*.json): the
//! positions of the states, the path of every arrow and where its label goes.
//! Each state becomes `<g id="NAME" class="node">`, so the web page can light
//! it up; each arrow carries `data-from` and `data-to`.
//!
//! Usage: cargo run --bin chart -- diagrams/ottimizzazione.json docs/state-chart-2026.svg

use std::fmt::Write as _;
use std::fs;

use sim::json::{self, Json};

const INK: &str = "#1e1e1c";

fn number(j: &Json) -> f64 {
    j.as_f64().expect("a number")
}

fn pair(j: &Json) -> (f64, f64) {
    let a = j.as_array().expect("a pair");
    (number(&a[0]), number(&a[1]))
}

fn text(j: Option<&Json>) -> Option<&str> {
    j.and_then(Json::as_str)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn fill(kind: &str) -> &'static str {
    match kind {
        "io" => "#ffc80a",
        "compute" => "#3ae13a",
        _ => "#81cff3",
    }
}

/// A label with a white halo, so it stays readable where it crosses a line.
fn label(out: &mut String, edge: &Json) {
    let (Some(words), Some(at)) = (text(edge.get("label")), edge.get("label_at")) else { return };
    let (x, y) = pair(at);
    let anchor = text(edge.get("anchor")).unwrap_or("middle");
    let _ = writeln!(
        out,
        r##"    <text x="{x}" y="{y}" text-anchor="{anchor}" font-size="18" fill="{INK}" stroke="#fff" stroke-width="6" stroke-linejoin="round" paint-order="stroke">{}</text>"##,
        escape(words)
    );
}

fn draw(layout: &Json) -> String {
    let width = number(layout.get("width").expect("width"));
    let height = number(layout.get("height").expect("height"));
    let w = number(layout.get("node_width").expect("node_width"));
    let h = number(layout.get("node_height").expect("node_height"));
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" font-family="Helvetica, Arial, sans-serif">"#
    );
    let _ = writeln!(
        out,
        r#"  <defs><marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" fill="{INK}"/></marker></defs>"#
    );
    let _ = writeln!(out, r##"  <rect width="{width}" height="{height}" fill="#fff"/>"##);

    if let Some(start) = layout.get("start") {
        let (dx, dy) = pair(start.get("dot").expect("dot"));
        let (tx, ty) = pair(start.get("to").expect("to"));
        let _ = writeln!(out, r#"  <g class="start">"#);
        let _ = writeln!(out, r##"    <circle cx="{dx}" cy="{dy}" r="7" fill="#e8211b"/>"##);
        let _ = writeln!(
            out,
            r#"    <path d="M {dx},{} L {tx},{ty}" fill="none" stroke="{INK}" stroke-width="1.4" marker-end="url(#arrow)"/>"#,
            dy + 7.0
        );
        label(&mut out, start);
        let _ = writeln!(out, "  </g>");
    }

    for edge in layout.get("edges").and_then(Json::as_array).expect("edges") {
        let from = text(edge.get("from")).expect("from");
        let to = text(edge.get("to")).expect("to");
        let d = match (text(edge.get("d")), edge.get("points").and_then(Json::as_array)) {
            (Some(d), _) => d.to_string(),
            (None, Some(points)) => points
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let (x, y) = pair(p);
                    format!("{} {x},{y}", if i == 0 { "M" } else { "L" })
                })
                .collect::<Vec<_>>()
                .join(" "),
            _ => panic!("edge {from} -> {to} has neither d nor points"),
        };
        let _ = writeln!(out, r#"  <g class="edge" data-from="{from}" data-to="{to}">"#);
        let _ = writeln!(
            out,
            r#"    <path d="{d}" fill="none" stroke="{INK}" stroke-width="1.4" stroke-linejoin="round" marker-end="url(#arrow)"/>"#
        );
        label(&mut out, edge);
        let _ = writeln!(out, "  </g>");
    }

    for node in layout.get("nodes").and_then(Json::as_array).expect("nodes") {
        let name = text(node.get("name")).expect("name");
        let x = number(node.get("x").expect("x"));
        let y = number(node.get("y").expect("y"));
        let kind = text(node.get("kind")).unwrap_or("control");
        let _ = writeln!(out, r#"  <g id="{name}" class="node">"#);
        let _ = writeln!(
            out,
            r#"    <rect x="{}" y="{}" width="{w}" height="{h}" rx="10" fill="{}" stroke="{INK}" stroke-width="1.4"/>"#,
            x - w / 2.0,
            y - h / 2.0,
            fill(kind)
        );
        let _ = writeln!(
            out,
            r#"    <text x="{x}" y="{}" text-anchor="middle" font-size="20" fill="{INK}">{name}</text>"#,
            y + 7.0
        );
        let _ = writeln!(out, "  </g>");
    }

    if let Some(title) = text(layout.get("title")) {
        let _ = writeln!(
            out,
            r#"  <text x="{}" y="{}" text-anchor="middle" font-size="18" fill="{INK}">{}</text>"#,
            width / 2.0,
            height - 14.0,
            escape(title)
        );
    }
    out.push_str("</svg>\n");
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, input, output] = args.as_slice() else {
        eprintln!("usage: chart <layout.json> <out.svg>");
        std::process::exit(2);
    };
    let layout = json::parse(&fs::read_to_string(input).expect("read the layout")).expect("parse the layout");
    fs::write(output, draw(&layout)).expect("write the SVG");
}
