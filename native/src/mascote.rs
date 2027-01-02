//! O balde possuído em 3D, escrito em SVG quadro a quadro. Cada seção do menu tem a sua variação.
//! Sem malha nem textura: pontos no espaço, uma câmera com perspectiva e caminhos vetoriais.
use std::{f32::consts::PI, fmt::Write};

/// Quadros de um ciclo. O primeiro e o último são a pose parada.
pub const STEPS: i32 = 60;
pub const NAMES: [&str; 8] = [
    "inicio", "filmes", "series", "animes", "lista", "downloads", "ajustes", "marca",
];

type P3 = [f32; 3];
type P2 = [f32; 2];
const INK: &str = "#0d0b0c";
const CREAM: [f32; 3] = [245., 231., 200.];
const RED: [f32; 3] = [226., 30., 44.];
const COAL: [f32; 3] = [38., 36., 42.];
const YELLOW: [f32; 3] = [244., 208., 63.];
const TEAL: [f32; 3] = [87., 199., 182.];
const STEEL: [f32; 3] = [176., 190., 200.];

fn tone(c: [f32; 3], light: f32) -> String {
    let b = |v: f32| (v * light).clamp(0., 255.) as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Sobe e desce uma vez entre `a` e `b`, parado nas pontas.
fn bump(t: f32, a: f32, b: f32) -> f32 {
    if t <= a || t >= b {
        0.
    } else {
        (PI * (t - a) / (b - a)).sin().powi(2)
    }
}
fn smooth(t: f32, a: f32, b: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

struct Scene {
    yaw: f32,
    pitch: f32,
    roll: f32,
    lift: f32,
    squash: f32,
    /// Contorno de adesivo, por trás de tudo.
    halo: String,
    body: String,
    sticker: bool,
}
impl Scene {
    fn turn(&self, p: P3) -> P3 {
        // Achata e estica a partir da base, como borracha.
        let p = [
            p[0] * (2. - self.squash),
            (p[1] + 1.) * self.squash - 1. + self.lift,
            p[2] * (2. - self.squash),
        ];
        let (s, c) = self.yaw.sin_cos();
        let (x, z) = (p[0] * c + p[2] * s, p[2] * c - p[0] * s);
        let (s, c) = self.pitch.sin_cos();
        let (y, z) = (p[1] * c - z * s, z * c + p[1] * s);
        let (s, c) = self.roll.sin_cos();
        [x * c - y * s, x * s + y * c, z]
    }
    fn zoom(&self, p: P3) -> f32 {
        4.6 / (4.6 - self.turn(p)[2])
    }
    fn at(&self, p: P3) -> P2 {
        let q = self.turn(p);
        let k = 4.6 / (4.6 - q[2]) * 37.;
        [50. + q[0] * k, 55. - q[1] * k]
    }
    fn path(&self, points: &[P2], closed: bool) -> String {
        let mut d = String::new();
        for (i, p) in points.iter().enumerate() {
            let _ = write!(d, "{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, p[0], p[1]);
        }
        if closed {
            d.push('Z');
        }
        d
    }
    fn draw(&mut self, d: &str, fill: &str, line: &str, width: f32) {
        if self.sticker && fill != "none" {
            let _ = write!(self.halo, "{d}");
        }
        let _ = write!(self.body, r#"<path d="{d}" fill="{fill}""#);
        if width > 0. {
            let _ = write!(self.body, r#" stroke="{line}" stroke-width="{width:.1}""#);
        }
        self.body.push_str("/>");
    }
    fn poly(&mut self, points: &[P3], fill: &str, width: f32) {
        let flat = points.iter().map(|p| self.at(*p)).collect::<Vec<_>>();
        self.draw(&self.path(&flat, true), fill, INK, width);
    }
    fn line(&mut self, points: &[P3], color: &str, width: f32) {
        let flat = points.iter().map(|p| self.at(*p)).collect::<Vec<_>>();
        let d = self.path(&flat, false);
        self.draw(&d, "none", color, width);
    }
    fn ball(&mut self, c: P3, r: f32, fill: &str, width: f32) {
        let ([x, y], r) = (self.at(c), r * self.zoom(c) * 37.);
        let d = format!(
            "M{:.1} {y:.1}a{r:.1} {r:.1} 0 1 0 {:.1} 0a{r:.1} {r:.1} 0 1 0 {:.1} 0Z",
            x - r,
            2. * r,
            -2. * r
        );
        self.draw(&d, fill, INK, width);
    }
    /// Verdadeiro quando a face, em sentido anti-horário, olha para a câmera.
    fn faces(&self, f: &[P3]) -> bool {
        let [a, b, c] = [self.at(f[0]), self.at(f[1]), self.at(f[2])];
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) < 0.
    }
    /// Recorte plano com espessura. `put` leva o ponto do desenho ao espaço.
    fn slab(&mut self, shape: &[P2], depth: f32, color: [f32; 3], put: impl Fn(P3) -> P3) {
        let (front, back): (Vec<_>, Vec<_>) = shape
            .iter()
            .map(|p| (put([p[0], p[1], depth]), put([p[0], p[1], -depth])))
            .unzip();
        let n = shape.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let side = [front[i], back[i], back[j], front[j]];
            if self.faces(&side) {
                self.poly(&side, &tone(color, 0.5), 1.6);
            }
        }
        let (face, light) = if self.faces(&front) { (front, 1.) } else { (back, 0.7) };
        self.poly(&face, &tone(color, light), 2.2);
    }
    /// Caixa reta com frente, lados e tampa.
    fn cube(&mut self, c: P3, h: P3, color: [f32; 3], put: impl Fn(P3) -> P3) {
        let v = |x: f32, y: f32, z: f32| put([c[0] + x * h[0], c[1] + y * h[1], c[2] + z * h[2]]);
        for (f, light) in [
            ([v(-1., 1., 1.), v(1., 1., 1.), v(1., 1., -1.), v(-1., 1., -1.)], 1.35),
            ([v(-1., -1., -1.), v(-1., -1., 1.), v(-1., 1., 1.), v(-1., 1., -1.)], 0.62),
            ([v(1., -1., 1.), v(1., -1., -1.), v(1., 1., -1.), v(1., 1., 1.)], 0.5),
            ([v(-1., -1., 1.), v(1., -1., 1.), v(1., 1., 1.), v(-1., 1., 1.)], 1.),
        ] {
            if self.faces(&f) {
                self.poly(&f, &tone(color, light), 1.8);
            }
        }
    }
}

// Medidas do balde. A frente abre para cima.
const TOP: f32 = 0.50;
const BASE: f32 = -1.0;
fn open(y: f32) -> f32 {
    mix(0.80, 1.17, (y - BASE) / (TOP - BASE))
}
/// Ponto na frente do balde.
fn skin(x: f32, y: f32) -> P3 {
    [x, y, 0.52 * open(y) + 0.004]
}

fn bucket(s: &mut Scene) {
    let (w, d) = (0.78, 0.52);
    let corner = |x: f32, y: f32, z: f32| [x * w * open(y), y, z * d * open(y)];
    for (side, count, light) in [(-1., 3, 0.66), (1., 3, 0.52), (0., 7, 1.)] {
        // Ponto da parede pela fração da largura.
        let wall = |u: f32, y: f32| {
            if side == 0. {
                corner(u * 2. - 1., y, 1.)
            } else {
                corner(side, y, (u * 2. - 1.) * -side)
            }
        };
        let face = [wall(0., BASE), wall(1., BASE), wall(1., TOP), wall(0., TOP)];
        if !s.faces(&face) {
            continue;
        }
        s.poly(&face, &tone(CREAM, light), 3.4);
        for i in (0..count).step_by(2) {
            let (a, b) = (i as f32 / count as f32, (i + 1) as f32 / count as f32);
            s.poly(
                &[wall(a, BASE), wall(b, BASE), wall(b, TOP), wall(a, TOP)],
                &tone(RED, light),
                0.,
            );
        }
        // Sombra da aba e vincos do papelão.
        s.poly(
            &[wall(0., TOP - 0.17), wall(1., TOP - 0.17), wall(1., TOP), wall(0., TOP)],
            "#1a070a66",
            0.,
        );
        let edge = face.map(|p| s.at(p));
        s.draw(&s.path(&edge, true), "none", INK, 3.);
    }
}
fn rim(s: &mut Scene) {
    s.cube([0., 0.55, 0.], [0.97, 0.10, 0.66], COAL, |p| p);
    s.line(
        &[[-0.93, 0.61, 0.67], [0.93, 0.61, 0.67]],
        "#8d8271",
        1.1,
    );
}
fn horns(s: &mut Scene, twitch: f32) {
    for side in [-1f32, 1.] {
        let (mut left, mut right, mut dark) = (vec![], vec![], vec![]);
        let spine = |t: f32| {
            [
                side * (0.74 + 0.36 * (t * 2.9).sin() - twitch * t * t),
                0.58 + 0.82 * t - 0.10 * t * t,
                0.08 * t,
            ]
        };
        for i in 0..=14 {
            let t = i as f32 / 14.;
            let (a, b) = (s.at(spine((t - 0.02).max(0.))), s.at(spine((t + 0.02).min(1.))));
            let (c, l) = (s.at(spine(t)), ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt());
            let n = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
            let r = (0.215 * (1. - t).powf(0.66) + 0.006) * 37.;
            left.push([c[0] + n[0] * r, c[1] + n[1] * r]);
            right.push([c[0] - n[0] * r, c[1] - n[1] * r]);
            dark.push([c[0] - n[0] * r * 0.15 * side, c[1] - n[1] * r * 0.15 * side]);
        }
        let shade = if side > 0. { left.clone() } else { right.clone() };
        let ribs = [3, 5, 7].map(|i| (left[i], right[i]));
        let whole = left.iter().copied().chain(right.into_iter().rev()).collect::<Vec<_>>();
        s.draw(&s.path(&whole, true), &tone(CREAM, 1.), INK, 3.);
        let under = dark.into_iter().chain(shade.into_iter().rev()).collect::<Vec<_>>();
        s.draw(&s.path(&under, true), "#b79d73", INK, 0.);
        for (a, b) in ribs {
            let m = |t: f32| [mix(a[0], b[0], t), mix(a[1], b[1], t)];
            s.draw(&s.path(&[m(0.28), m(0.72)], false), "none", "#4a3a2a", 1.2);
        }
        s.draw(&s.path(&whole, true), "none", INK, 2.4);
    }
}
fn kernel(s: &mut Scene, c: P3, r: f32, spin: f32) {
    // Quatro pétalas: primeiro o contorno, depois o miolo por cima das emendas.
    let petals = [0.3, 1.9, 3.4, 4.9].map(|a: f32| {
        let (q, p) = (a + spin).sin_cos();
        [c[0] + p * r * 0.62, c[1] + q * r * 0.56, c[2] + 0.02]
    });
    for p in petals {
        s.ball(p, r * 0.64, &tone(CREAM, 1.03), 3.);
    }
    for p in petals {
        s.ball(p, r * 0.60, "#fff8e6", 0.);
    }
    s.ball([c[0] + r * 0.1, c[1] - r * 0.25, c[2] + 0.1], r * 0.30, "#eec56a", 0.);
}
fn popcorn(s: &mut Scene, t: f32, jump: f32) {
    for (i, (x, y, z)) in [
        (-0.24, 0.96, -0.22), (0.26, 0.96, -0.22), (-0.50, 0.76, 0.16), (0.50, 0.76, 0.16), (0., 0.80, 0.24),
    ]
    .into_iter()
    .enumerate()
    {
        let at = 0.16 + i as f32 * 0.07;
        let up = jump * bump(t, at, at + 0.42);
        kernel(s, [x, y + up * (0.34 + 0.06 * (i % 3) as f32), z], 0.215, i as f32 * 1.7 + up * 5.);
    }
}

fn mouth(w: f32, h: f32, curve: f32, teeth: usize) -> Vec<P2> {
    let y0 = -0.50;
    let edge = |x: f32| (1. - (x / w).powi(2)).max(0.).powf(0.38) * h;
    let mid = |x: f32| y0 + curve * (x * x - w * w * 0.4);
    let n = teeth * 2;
    let x = |i: usize| -w + 2. * w * i as f32 / n as f32;
    let mut out = vec![[-w, mid(w) + h * 0.25]];
    // Dentes de cima descem nos ímpares, os de baixo sobem nos pares.
    out.extend((1..n).map(|i| {
        let x = x(i);
        [x, mid(x) + edge(x) * if i % 2 == 1 { 0.56 } else { 0.10 }]
    }));
    out.push([w, mid(w) + h * 0.25]);
    out.extend((1..n).rev().map(|i| {
        let x = x(i);
        [x, mid(x) - edge(x) * if i % 2 == 1 { 0.16 } else { 0.56 }]
    }));
    out
}
fn carve(s: &mut Scene, shape: &[P2], fill: &str) {
    let p = shape.iter().map(|p| skin(p[0], p[1])).collect::<Vec<_>>();
    s.poly(&p, fill, 3.);
}
/// Olhos bravos. `shut` fecha de 0 a 1.
fn eyes(s: &mut Scene, look: P2, shut: [f32; 2], fill: &str) {
    for (i, side) in [-1f32, 1.].into_iter().enumerate() {
        let k = 1. - shut[i] * 0.86;
        let p = [[-0.25, -0.13], [0.02, 0.05], [0.30, 0.23], [0.23, -0.13]]
            .map(|e| [side * (0.35 + e[0]) + look[0], 0.13 + (e[1] + 0.03) * k + look[1]]);
        carve(s, &p, fill);
    }
}
fn heart(r: f32) -> Vec<P2> {
    (0..22)
        .map(|i| {
            let a = i as f32 / 22. * 2. * PI;
            let y = 13. * a.cos() - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos();
            [16. * a.sin().powi(3) * r / 16., y * r / 16.]
        })
        .rev()
        .collect()
}

/// Roda dentada com `r` até a ponta dos dentes.
fn gear(r: f32, teeth: usize, angle: f32) -> Vec<P2> {
    (0..teeth * 4)
        .map(|i| {
            let (k, step) = ([-0.30, -0.20, 0.20, 0.30][i % 4], (i / 4) as f32);
            let (q, c) = (angle + (step + k) / teeth as f32 * 2. * PI).sin_cos();
            let r = if matches!(i % 4, 1 | 2) { r } else { r * 0.74 };
            [c * r, q * r]
        })
        .collect()
}

/// Um quadro completo. `t` vai de 0 a 1 dentro do ciclo.
pub fn svg(kind: usize, t: f32, sticker: bool) -> String {
    let t = t.rem_euclid(1.);
    // Vai para um lado, para o outro e volta, com começo e fim suaves.
    let sway = (2. * PI * t).sin() * (PI * t).sin().powi(2).powf(0.5);
    let mut s = Scene {
        yaw: -0.34 + 0.62 * sway,
        pitch: 0.16 + 0.07 * bump(t, 0., 1.),
        roll: -0.04 * sway,
        lift: 0.,
        squash: 1.,
        halo: String::new(),
        body: String::new(),
        sticker,
    };
    let flick = 1. + 0.10 * bump(t, 0.1, 0.35) + 0.12 * bump(t, 0.5, 0.9);
    let hop = bump(t, 0.20, 0.52);
    let fire = "url(#f)";
    let blink = bump(t, 0.62, 0.72);
    let look = [0.05 * sway, 0.];
    let grin = mouth(0.58, 0.44 + 0.07 * hop, 0.50, 5);
    match kind {
        // Casa assombrada: telhado, chaminé e fumaça.
        0 => {
            s.lift = 0.05 * hop;
            for i in 0..3 {
                let u = (t + i as f32 / 3.).fract();
                let fade = (u * 6.).min(1.) * (1. - u);
                s.ball(
                    [0.50 + 0.10 * (u * 7.).sin(), 1.28 + u * 0.42, -0.2],
                    (0.07 + 0.11 * u) * fade.sqrt(),
                    "#cfc4ae",
                    1.6,
                );
            }
            horns(&mut s, 0.05 * hop);
            s.cube([0.50, 1.02, -0.2], [0.11, 0.26, 0.11], RED, |p| p);
            bucket(&mut s);
            s.cube([0., 0.53, 0.], [0.97, 0.06, 0.66], COAL, |p| p);
            // Duas águas com beiral.
            let (l, r, top) = (-1.10, 1.10, 1.30);
            let (f, b, y) = (0.78, -0.70, 0.54);
            for (slope, light) in [
                ([[l, y, b], [l, y, f], [0., top, f], [0., top, b]], 1.9),
                ([[r, y, f], [r, y, b], [0., top, b], [0., top, f]], 1.2),
            ] {
                if s.faces(&slope) {
                    s.poly(&slope, &tone(COAL, light), 2.6);
                    for k in 1..4 {
                        let u = k as f32 / 4.;
                        let m = |p: P3, q: P3| [mix(p[0], q[0], u), mix(p[1], q[1], u), mix(p[2], q[2], u)];
                        s.line(&[m(slope[0], slope[3]), m(slope[1], slope[2])], INK, 1.3);
                    }
                }
            }
            s.poly(&[[l, y, f], [r, y, f], [0., top, f]], &tone(RED, 0.92), 3.);
            s.line(&[[l, y, f], [0., top, f], [r, y, f]], "#57535f", 3.4);
            // Janelinha redonda acesa.
            let ring = (0..14)
                .map(|i| {
                    let a = i as f32 / 14. * 2. * PI;
                    [0.15 * a.cos(), 0.82 + 0.15 * a.sin(), f + 0.01]
                })
                .collect::<Vec<_>>();
            s.poly(&ring, fire, 2.6);
            s.line(&[[0., 0.67, f + 0.02], [0., 0.97, f + 0.02]], INK, 2.);
            s.line(&[[-0.15, 0.82, f + 0.02], [0.15, 0.82, f + 0.02]], INK, 2.);
            eyes(&mut s, look, [blink; 2], fire);
            carve(&mut s, &grin, fire);
        }
        // Claquete no lugar da aba. Bate duas vezes.
        1 => {
            let gap = 0.36 - 0.36 * smooth(t, 0.18, 0.24) + 0.36 * smooth(t, 0.30, 0.44) - 0.36 * smooth(t, 0.56, 0.62)
                + 0.36 * smooth(t, 0.72, 0.92);
            let hit = bump(t, 0.22, 0.32) + bump(t, 0.60, 0.70);
            s.squash = 1. - 0.06 * hit;
            horns(&mut s, 0.10 * hit);
            bucket(&mut s);
            let stick = |s: &mut Scene, angle: f32, y: f32| {
                let (q, c) = angle.sin_cos();
                let put = move |p: P3| {
                    let x = p[0] + 1.02;
                    [x * c - p[1] * q - 1.02, y + x * q + p[1] * c, p[2]]
                };
                s.cube([0., 0.10, 0.], [1.02, 0.11, 0.66], COAL, put);
                for i in 0..5 {
                    let x = -0.98 + i as f32 * 0.42;
                    let lean = if y > 0.6 { 0.12 } else { -0.12 };
                    let p = [[x, 0.], [x + 0.20, 0.], [x + 0.20 + lean, 0.20], [x + lean, 0.20]]
                        .map(|p: P2| put([p[0].clamp(-1.02, 1.02), p[1], 0.665]));
                    s.poly(&p, &tone(CREAM, 1.), 0.);
                }
            };
            stick(&mut s, 0., 0.48);
            stick(&mut s, gap, 0.70);
            s.ball([-0.94, 0.69, 0.69], 0.07, "#b3a58a", 2.);
            eyes(&mut s, look, [hit.min(1.); 2], fire);
            carve(&mut s, &grin, fire);
        }
        // Televisão de tubo.
        2 => {
            s.lift = 0.05 * hop;
            horns(&mut s, 0.);
            let wag = 0.12 * (t * 8. * PI).sin() * bump(t, 0.05, 0.95);
            for side in [-1f32, 1.] {
                let tip = [side * 0.52 + wag, 1.42 - wag * side * 0.3, 0.1];
                s.line(&[[side * 0.06, 0.66, 0.1], tip], INK, 5.);
                s.line(&[[side * 0.06, 0.66, 0.1], tip], "#d9ccb0", 2.2);
                s.ball(tip, 0.085, &tone(RED, 1.), 2.4);
            }
            bucket(&mut s);
            rim(&mut s);
            s.ball([0., 0.68, 0.1], 0.16, &tone(COAL, 1.4), 2.4);
            let frame = |w: f32, h: f32| -> Vec<P2> {
                let c = 0.13;
                [
                    [-w + c, -h], [w - c, -h], [w, -h + c], [w, h - c], [w - c, h], [-w + c, h], [-w, h - c], [-w, -h + c],
                ]
                .map(|p| [p[0], p[1] - 0.26])
                .to_vec()
            };
            carve(&mut s, &frame(0.74, 0.60), &tone(COAL, 1.25));
            carve(&mut s, &frame(0.61, 0.47), "url(#v)");
            // Linhas da imagem descendo pelo vidro.
            for i in 0..5 {
                let y = -0.68 + ((i as f32 / 5. + t).fract()) * 0.84;
                s.line(&[skin(-0.56, y), skin(0.56, y)], "#ffffff38", 1.5);
            }
            let small = |p: &[P2]| p.iter().map(|p| [p[0] * 0.80, p[1] * 0.74 - 0.10]).collect::<Vec<_>>();
            for side in [-1f32, 1.] {
                let k = 1. - 0.86 * blink;
                let e = [[-0.25, -0.13], [0.30, 0.23], [0.23, -0.13]]
                    .map(|e: P2| [side * (0.35 + e[0]) + look[0], 0.16 + e[1] * k]);
                carve(&mut s, &small(&e), "#0a1a1c");
            }
            carve(&mut s, &small(&grin), "#0a1a1c");
        }
        // Olhões brilhantes, cabelo espetado e faixa ao vento.
        3 => {
            s.lift = 0.10 * hop;
            s.squash = 1. + 0.05 * hop;
            horns(&mut s, 0.);
            let wind = 0.10 * (t * 6. * PI).sin() * bump(t, 0., 1.);
            for (k, y) in [(0., 0.50), (0.5, 0.40)] {
                let tail = [
                    [0.90, y + 0.14, -0.5],
                    [1.18, y + 0.10 + wind + k * 0.1, -0.6],
                    [1.34, y - 0.10 - wind - k * 0.3, -0.6],
                    [1.12, y - 0.10 + wind, -0.6],
                ];
                s.poly(&tail, &tone(RED, 0.85), 2.4);
            }
            let spikes = [
                [-0.92, 0.55], [-1.04, 1.02], [-0.66, 0.92], [-0.60, 1.38], [-0.24, 1.06], [0.06, 1.52], [0.26, 1.08], [0.66, 1.36],
                [0.64, 0.94], [1.02, 1.00], [0.92, 0.55],
            ]
            .map(|p: P2| [p[0] + wind * (p[1] - 0.55), p[1]]);
            s.slab(&spikes, 0.34, [58., 48., 84.], |p| p);
            bucket(&mut s);
            s.cube([0., 0.53, 0.], [0.96, 0.12, 0.64], RED, |p| p);
            s.slab(
                &[[-0.15, 0.53], [0., 0.38], [0.15, 0.53], [0., 0.68]],
                0.03,
                YELLOW,
                |p| [p[0], p[1], p[2] + 0.68],
            );
            for side in [-1f32, 1.] {
                let oval = |w: f32, h: f32, x: f32, y: f32| -> Vec<P2> {
                    (0..18)
                        .map(|i| {
                            let a = i as f32 / 18. * 2. * PI;
                            [side * 0.36 + x + w * a.cos(), -0.02 + y + h * (1. - 0.9 * blink) * a.sin()]
                        })
                        .collect()
                };
                carve(&mut s, &oval(0.27, 0.33, 0., 0.), "#fffaf0");
                let lx = look[0] * 1.2;
                let fill = |s: &mut Scene, p: Vec<P2>, c: &str| {
                    let p = p.iter().map(|p| skin(p[0], p[1])).collect::<Vec<_>>();
                    s.poly(&p, c, 0.);
                };
                fill(&mut s, oval(0.19, 0.27, lx, -0.02), "url(#i)");
                fill(&mut s, oval(0.085, 0.13, lx, -0.01), INK);
                fill(&mut s, oval(0.085, 0.10, lx - 0.08, 0.12), "#ffffff");
                fill(&mut s, oval(0.045, 0.05, lx + 0.09, -0.13), "#ffffff");
                fill(
                    &mut s,
                    oval(0.13, 0.055, side * 0.20, -0.43).to_vec(),
                    "#ff6f8fd0",
                );
            }
            let smile = [
                [-0.26, -0.50], [0., -0.55], [0.26, -0.50], [0.17, -0.78 - 0.08 * hop], [0., -0.86 - 0.08 * hop], [-0.17, -0.78 - 0.08 * hop],
            ];
            carve(&mut s, &smile, fire);
            carve(&mut s, &[[0.08, -0.53], [0.19, -0.52], [0.13, -0.64]], "#fffaf0");
        }
        // Coração saltando do balde, e coração nos olhos.
        4 => {
            let beat = bump(t, 0.16, 0.34) + bump(t, 0.36, 0.56);
            s.squash = 1. - 0.03 * beat;
            horns(&mut s, 0.06 * beat);
            s.cube([0., 0.55, 0.], [0.97, 0.10, 0.66], COAL, |p| p);
            let spin = 0.3 * sway;
            let (q, c) = spin.sin_cos();
            let big = heart(0.52 * (1. + 0.16 * beat));
            s.slab(&big, 0.15, [240., 34., 62.], |p| {
                [p[0] * c + p[2] * q, p[1] + 1.02 + 0.12 * beat, p[2] * c - p[0] * q]
            });
            s.line(
                &[[-0.32 * c, 1.20 + 0.12 * beat, 0.2], [-0.20 * c, 1.30 + 0.12 * beat, 0.2]],
                "#ffd9d3",
                3.4,
            );
            bucket(&mut s);
            rim(&mut s);
            for side in [-1f32, 1.] {
                let e = heart(0.27 * (1. + 0.22 * beat))
                    .iter()
                    .map(|p| [p[0] + side * 0.36 + look[0], p[1] + 0.13])
                    .collect::<Vec<_>>();
                carve(&mut s, &e, fire);
            }
            carve(&mut s, &grin, fire);
        }
        // Seta que cai dentro do balde.
        5 => {
            // Some lá dentro, volta por cima e para no ar.
            let (y, show) = if t < 0.42 {
                (1.12 - 1.15 * smooth(t, 0.12, 0.42).powi(2), true)
            } else {
                (mix(1.75, 1.12, smooth(t, 0.60, 0.88)), t > 0.60)
            };
            let gulp = bump(t, 0.38, 0.62);
            s.squash = 1. - 0.09 * gulp;
            s.cube([0., 0.55, 0.], [0.97, 0.10, 0.66], COAL, |p| p);
            horns(&mut s, 0.12 * gulp);
            for (i, x) in [-0.56f32, 0.56].into_iter().enumerate() {
                kernel(&mut s, [x, 0.72 + 0.32 * gulp, 0.05], 0.20, i as f32 + 4. * gulp);
            }
            if show {
                let (q, c) = (sway * 0.4).sin_cos();
                s.slab(
                    &[
                        [0., -0.44], [0.42, 0.02], [0.17, 0.02], [0.17, 0.44], [-0.17, 0.44], [-0.17, 0.02], [-0.42, 0.02],
                    ],
                    0.14,
                    YELLOW,
                    |p| [p[0] * c + p[2] * q, p[1] + y, p[2] * c - p[0] * q],
                );
            }
            bucket(&mut s);
            rim(&mut s);
            eyes(&mut s, [0., 0.05 - 0.07 * gulp], [gulp * 0.8; 2], fire);
            carve(&mut s, &mouth(0.46 + 0.10 * gulp, 0.50 - 0.16 * gulp, 0.25, 4), fire);
        }
        // Engrenagens girando dentro do balde, uma puxando a outra.
        6 => {
            s.cube([0., 0.55, 0.], [0.97, 0.10, 0.66], COAL, |p| p);
            horns(&mut s, 0.05 * bump(t, 0.1, 0.9));
            // Cada uma para num dente igual ao de onde saiu.
            let turn = 2. * PI * smooth(t, 0.06, 0.90);
            for (at, r, teeth, angle, color) in [
                ([0.44, 0.86, -0.12], 0.34, 6, -turn * 8. / 6. + 0.3, TEAL),
                ([-0.17, 1.00, 0.10], 0.50, 8, turn, STEEL),
            ] {
                let put = move |p: P3| [p[0] + at[0], p[1] + at[1], p[2] + at[2]];
                s.slab(&gear(r, teeth, angle), 0.12, color, put);
                let hole = (0..14)
                    .map(|i| {
                        let (q, c) = (i as f32 / 14. * 2. * PI).sin_cos();
                        put([c * r * 0.36, q * r * 0.36, 0.125])
                    })
                    .collect::<Vec<_>>();
                s.poly(&hole, INK, 0.);
            }
            bucket(&mut s);
            rim(&mut s);
            eyes(&mut s, [look[0], 0.02], [blink, 0.35 + 0.5 * bump(t, 0.1, 0.9)], fire);
            carve(&mut s, &grin, fire);
        }
        // A marca: o balde de sempre, com a pipoca pulando.
        _ => {
            let land = bump(t, 0.50, 0.66);
            s.squash = 1. + 0.05 * hop - 0.05 * land;
            s.lift = 0.10 * hop;
            s.cube([0., 0.55, 0.], [0.97, 0.10, 0.66], COAL, |p| p);
            horns(&mut s, 0.08 * land);
            popcorn(&mut s, t, 1.);
            bucket(&mut s);
            rim(&mut s);
            eyes(&mut s, look, [0., bump(t, 0.70, 0.86)], fire);
            carve(&mut s, &grin, fire);
        }
    }
    // O fogo fica preso ao centro do rosto e acompanha o giro.
    let (c, g) = (s.at(skin(0., -0.22)), 0.40 * flick);
    let mut out = format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-9 -13 118 118" stroke-linejoin="round" stroke-linecap="round"><defs>"##,
            r##"<radialGradient id="f" gradientUnits="userSpaceOnUse" cx="{x:.1}" cy="{y:.1}" r="{r:.1}"><stop offset="0" stop-color="#fff3a0"/><stop offset=".45" stop-color="#ffc21f"/><stop offset=".8" stop-color="#ff7a12"/><stop offset="1" stop-color="#d8260c"/></radialGradient>"##,
            r##"<radialGradient id="v" gradientUnits="userSpaceOnUse" cx="{x:.1}" cy="{y:.1}" r="{r:.1}"><stop offset="0" stop-color="#d9fff6"/><stop offset=".6" stop-color="#5fd6c6"/><stop offset="1" stop-color="#1b7f86"/></radialGradient>"##,
            r##"<linearGradient id="i" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a1466"/><stop offset=".55" stop-color="#b02ad0"/><stop offset="1" stop-color="#ff9ad5"/></linearGradient></defs>"##
        ),
        x = c[0],
        y = c[1],
        r = 72. * g
    );
    if s.sticker {
        let _ = write!(
            out,
            r##"<path d="{}" fill="#f1e2c2" stroke="#f1e2c2" stroke-width="8"/>"##,
            s.halo
        );
    }
    out.push_str(&s.body);
    out.push_str("</svg>");
    out
}
