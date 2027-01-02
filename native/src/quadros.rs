//! Pinta os quadros dos mascotes em segundo plano, antes da hora de cada um.
//! Um quadro leva uns 3 ms, tempo demais para gastar na linha que desenha a tela.
use crate::mascote::{NAMES, STEPS, svg};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{Options, Tree},
};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{
    cell::RefCell,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

/// Ciclos guardados: o do título e o da seção aberta repetem. Os outros saem da memória.
const KEPT: usize = 2;
type Pixels = SharedPixelBuffer<Rgba8Pixel>;

struct Cycle {
    kind: usize,
    size: u32,
    frames: Arc<Vec<OnceLock<Pixels>>>,
    used: Instant,
}
thread_local! {
    /// Poses paradas. Ficam em pixels porque um SVG seria pintado de novo a cada mudança de tamanho.
    static STILL: RefCell<Vec<((usize, u32), Image)>> = const { RefCell::new(Vec::new()) };
    static CYCLES: RefCell<Vec<Cycle>> = const { RefCell::new(Vec::new()) };
}

fn paint(kind: usize, step: usize, size: u32) -> Option<Pixels> {
    let data = svg(kind, step as f32 / STEPS as f32, true);
    let tree = Tree::from_data(data.as_bytes(), &Options::default()).ok()?;
    let mut map = Pixmap::new(size, size)?;
    let zoom = size as f32 / tree.size().width();
    resvg::render(&tree, Transform::from_scale(zoom, zoom), &mut map.as_mut());
    Some(SharedPixelBuffer::clone_from_slice(map.data(), size, size))
}
fn start(kind: usize, size: u32) -> Cycle {
    let frames: Arc<Vec<_>> = Arc::new((0..STEPS).map(|_| OnceLock::new()).collect());
    let mine = frames.clone();
    std::thread::spawn(move || {
        for step in 1..STEPS as usize {
            // Se a tela já largou este ciclo, não há para quem pintar.
            if Arc::strong_count(&mine) == 1 {
                return;
            }
            let Some(pixels) = paint(kind, step, size) else { return };
            let _ = mine[step].set(pixels);
        }
    });
    Cycle {
        kind,
        size,
        frames,
        used: Instant::now(),
    }
}

/// O quadro `step` do mascote `kind`. Se ele ainda não ficou pronto, vale o último que ficou.
pub fn frame(kind: i32, step: i32, size: i32) -> Image {
    let kind = kind.clamp(0, NAMES.len() as i32 - 1) as usize;
    // De oito em oito, para redimensionar a janela não pintar tudo a cada ponto.
    let size = (size.clamp(16, 512) as u32).next_multiple_of(8);
    let step = step.clamp(0, STEPS - 1) as usize;
    let moving = (step > 0).then(|| {
        CYCLES.with_borrow_mut(|cycles| {
            let mut cycle = match cycles.iter().position(|c| c.kind == kind && c.size == size) {
                Some(i) => cycles.remove(i),
                None => start(kind, size),
            };
            let ready = (1..=step).rev().find_map(|i| cycle.frames[i].get()).cloned();
            cycle.used = Instant::now();
            cycles.push(cycle);
            // Só sai quem já parou, senão vários em movimento ficariam se expulsando.
            while cycles.len() > KEPT && cycles[0].used.elapsed() > Duration::from_millis(500) {
                cycles.remove(0);
            }
            ready
        })
    });
    if let Some(pixels) = moving.flatten() {
        return Image::from_rgba8_premultiplied(pixels);
    }
    STILL.with_borrow_mut(|still| {
        if let Some((_, image)) = still.iter().find(|(key, _)| *key == (kind, size)) {
            return image.clone();
        }
        let image = paint(kind, 0, size)
            .map(Image::from_rgba8_premultiplied)
            .unwrap_or_default();
        // Menu, título e barra do celular usam no máximo três tamanhos ao mesmo tempo.
        if still.len() >= 3 * NAMES.len() {
            still.remove(0);
        }
        still.push(((kind, size), image.clone()));
        image
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mascot_paints_and_moves() {
        for kind in 0..NAMES.len() {
            let still = paint(kind, 0, 64).unwrap();
            let moved = paint(kind, STEPS as usize / 4, 64).unwrap();
            let solid = still.as_slice().iter().filter(|p| p.a > 200).count();
            assert!(solid > 64 * 64 / 3, "{}", NAMES[kind]);
            assert!(still.as_slice() != moved.as_slice(), "{}", NAMES[kind]);
        }
    }
}
