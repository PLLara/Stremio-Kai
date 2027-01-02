//! Grava os oito mascotes como SVG animado, sem script, para usar fora do app.
//! `rustc --edition 2024 -O brand/src/mascote.rs -o mascote.exe && ./mascote.exe brand/mascote`
#[allow(dead_code)]
#[path = "../../native/src/mascote.rs"]
mod mascote;
use std::fmt::Write;

const FRAMES: usize = 30;
const MOVE: f32 = 1.5;
const CYCLE: f32 = 4.;

fn main() {
    let folder = std::env::args().nth(1).expect("pasta de saída");
    for (kind, name) in mascote::NAMES.iter().enumerate() {
        let step = MOVE / FRAMES as f32;
        let mut out = format!(
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-9 -13 118 118" stroke-linejoin="round" stroke-linecap="round"><style>"#,
                "g{{visibility:hidden;animation:q {c}s step-end infinite}}#q0{{visibility:visible;animation-name:p}}",
                "@keyframes q{{0%{{visibility:visible}}{a:.3}%,to{{visibility:hidden}}}}",
                "@keyframes p{{0%{{visibility:visible}}{a:.3}%{{visibility:hidden}}{b:.3}%,to{{visibility:visible}}}}",
                "@media(prefers-reduced-motion:reduce){{g{{animation:none}}}}</style>"
            ),
            c = CYCLE,
            a = step * 1.1 / CYCLE * 100.,
            b = MOVE / CYCLE * 100.
        );
        for i in 0..FRAMES {
            let frame = mascote::svg(kind, i as f32 / FRAMES as f32, true);
            let mut inner = frame[frame.find('>').unwrap() + 1..frame.len() - 6].to_owned();
            for id in ["f", "v", "i"] {
                let used = format!("url(#{id})");
                if inner.contains(&used) {
                    inner = inner
                        .replace(&used, &format!("url(#{id}{i})"))
                        .replace(&format!("id=\"{id}\""), &format!("id=\"{id}{i}\""));
                }
            }
            let _ = write!(out, r#"<g id="q{i}" style="animation-delay:{:.3}s">{inner}</g>"#, step * i as f32);
        }
        out.push_str("</svg>");
        std::fs::write(format!("{folder}/{name}.svg"), &out).unwrap();
        println!("{name}: {} KB", out.len() / 1024);
    }
}
