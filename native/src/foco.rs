//! Foco por setas: teclado, controle remoto e controle de videogame usam o mesmo caminho.
//! O Slint só sabe ir ao próximo item com Tab. Aqui o foco vai ao vizinho que os olhos esperam.
use crate::App;
#[cfg(mesa)]
use i_slint_core::items::AccessibleRole;
use i_slint_core::{
    item_tree::{ItemRc, ParentItemTraversalMode},
    items::{Clip, Flickable, FocusReason, FocusScope, ScrollBehavior, TextInput},
    lengths::LogicalRect,
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use std::ops::ControlFlow;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
struct Spot {
    item: ItemRc,
    area: Area,
    seen: bool,
    /// O item rolante onde ele mora.
    scroller: Option<ItemRc>,
}
fn climb(item: &ItemRc) -> impl Iterator<Item = ItemRc> {
    std::iter::successors(
        item.parent_item(ParentItemTraversalMode::StopAtPopups),
        |i| i.parent_item(ParentItemTraversalMode::StopAtPopups),
    )
}
fn area(item: &ItemRc) -> Area {
    let g: LogicalRect = item.geometry();
    let p = item.map_to_window(g.origin);
    Area {
        x: p.x,
        y: p.y,
        w: g.size.width,
        h: g.size.height,
    }
}
fn spot(item: &ItemRc) -> Option<Spot> {
    let open = if let Some(f) = item.downcast::<FocusScope>() {
        let f = f.as_pin_ref();
        f.enabled() && f.focus_on_tab_navigation()
    } else if let Some(t) = item.downcast::<TextInput>() {
        t.as_pin_ref().enabled()
    } else {
        false
    };
    if !open {
        return None;
    }
    let mut scroller = None;
    for up in climb(item) {
        if let Some(c) = up.downcast::<Clip>() {
            let c = c.as_pin_ref();
            if c.is_visibility_clip() && c.clip() {
                return None;
            }
        }
        if scroller.is_none() && up.downcast::<Flickable>().is_some() {
            scroller = Some(up);
        }
    }
    let area = area(item);
    (area.w > 1. && area.h > 1.).then(|| Spot {
        seen: item.is_visible(),
        item: item.clone(),
        area,
        scroller,
    })
}
/// Tudo o que aceita foco agora. Um menu aberto por cima esconde o resto.
fn spots(inner: &WindowInner) -> Vec<Spot> {
    let popup = inner.active_popups().last().map(|p| p.component.clone());
    let Some(root) = popup.or_else(|| inner.try_component()) else {
        return vec![];
    };
    let mut out = vec![];
    ItemRc::new_root(root).visit_descendants(|item| {
        out.extend(spot(item));
        ControlFlow::<()>::Continue(())
    });
    out
}
/// Quanto custa ir de `a` até `b`. `None` quando `b` não fica para aquele lado.
fn cost(a: Area, b: Area, way: Way) -> Option<f32> {
    // Vira tudo para "à direita".
    let turn = |r: Area| match way {
        Way::Right => (r.x, r.x + r.w, r.y, r.y + r.h),
        Way::Left => (-r.x - r.w, -r.x, r.y, r.y + r.h),
        Way::Down => (r.y, r.y + r.h, r.x, r.x + r.w),
        Way::Up => (-r.y - r.h, -r.y, r.x, r.x + r.w),
    };
    let ((a0, a1, c0, c1), (b0, b1, d0, d1)) = (turn(a), turn(b));
    let slack = 0.35 * (a1 - a0).min(b1 - b0);
    if b0 < a1 - slack || (b0 + b1) <= (a0 + a1) {
        return None;
    }
    let ahead = (b0 - a1).max(0.);
    let aside = (d0 - c1).max(c0 - d1).max(0.);
    let shift = ((d0 + d1) - (c0 + c1)).abs() / 2.;
    // Para os lados, só vale quem está na mesma faixa ou quase.
    if matches!(way, Way::Left | Way::Right) && aside > 24. {
        return None;
    }
    Some(ahead + 2.6 * aside + 0.25 * shift)
}
fn current(inner: &WindowInner) -> Option<ItemRc> {
    inner.focus_item.try_borrow().ok()?.upgrade()
}
/// Leva o foco ao vizinho. Falso quando não há ninguém para aquele lado.
pub fn go(app: &App, way: Way) -> bool {
    walk(app, way, 5)
}
/// As listas só criam as linhas à vista. Na beirada, rola um pouco e procura de novo.
fn nudge(app: &App, from: &Spot, way: Way, tries: u8) -> bool {
    let down = match way {
        Way::Down => true,
        Way::Up => false,
        _ => return false,
    };
    let Some(list) = from.scroller.as_ref().filter(|_| tries > 0) else {
        return false;
    };
    let Some(f) = list.downcast::<Flickable>() else {
        return false;
    };
    let f = f.as_pin_ref();
    let view = area(list);
    let left = if down {
        f.content_height().get() + f.content_y().get() - view.h
    } else {
        -f.content_y().get()
    };
    if left < 2. || view.h < 2. {
        return false;
    }
    let step = (from.area.h * 1.2).clamp(50., 220.).min(left);
    scroll(
        app,
        from.area.x + from.area.w / 2.,
        (from.area.y + from.area.h / 2.).clamp(view.y + 2., view.y + view.h - 2.),
        if down { -step } else { step },
    );
    let weak = app.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(45), move || {
        if let Some(app) = weak.upgrade() {
            walk(&app, way, tries - 1);
        }
    });
    true
}
fn scroll(app: &App, x: f32, y: f32, delta_y: f32) {
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(x, y),
            delta_x: 0.,
            delta_y,
        });
}
#[cfg(mesa)]
fn page(app: &App, d: f32) {
    let size = app.window().size().to_logical(app.window().scale_factor());
    scroll(
        app,
        size.width * 0.5,
        size.height * 0.55,
        -d * size.height * 0.6,
    );
}
fn walk(app: &App, way: Way, tries: u8) -> bool {
    let inner = WindowInner::from_pub(app.window());
    let list = spots(inner);
    let now = current(inner).and_then(|f| list.iter().position(|s| s.item == f));
    let best = match now {
        Some(i) => list
            .iter()
            .enumerate()
            .filter(|(j, s)| {
                // Fora da vista só vale o que a mesma lista consegue rolar até aqui.
                *j != i && (s.seen || (s.scroller.is_some() && s.scroller == list[i].scroller))
            })
            .filter_map(|(_, s)| Some((cost(list[i].area, s.area, way)?, s)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s),
        // Nada com foco: começa pelo que está mais perto do meio.
        None => {
            let size = app.window().size().to_logical(app.window().scale_factor());
            let (x, y) = (size.width * 0.42, size.height * 0.45);
            list.iter().filter(|s| s.seen).min_by(|a, b| {
                let far = |s: &Spot| (s.area.x - x).abs() + (s.area.y - y).abs();
                far(a).total_cmp(&far(b))
            })
        }
    };
    if let Some(i) = now
        && best.is_none_or(|b| b.scroller != list[i].scroller)
        && nudge(app, &list[i], way, tries)
    {
        return true;
    }
    let Some(s) = best else {
        return false;
    };
    inner.set_focus_item(&s.item, true, FocusReason::TabNavigation);
    s.item.try_scroll_into_visible(ScrollBehavior::Smooth);
    true
}
pub fn way(text: &str) -> Option<Way> {
    let is = |k: Key| text == slint::SharedString::from(k).as_str();
    if is(Key::UpArrow) {
        Some(Way::Up)
    } else if is(Key::DownArrow) {
        Some(Way::Down)
    } else if is(Key::LeftArrow) {
        Some(Way::Left)
    } else if is(Key::RightArrow) {
        Some(Way::Right)
    } else {
        None
    }
}
/// Antes do item com foco ver a tecla. Um campo de texto de uma linha não precisa de cima e baixo.
pub fn early(app: &App, text: &str) -> bool {
    let Some(way) = way(text).filter(|w| matches!(w, Way::Up | Way::Down)) else {
        return false;
    };
    let inner = WindowInner::from_pub(app.window());
    let typing = current(inner).is_some_and(|f| f.downcast::<TextInput>().is_some());
    if typing {
        later(app, way);
    }
    typing
}
/// Depois que o item com foco recusou a tecla.
pub fn late(app: &App, text: &str) -> bool {
    way(text).is_some_and(|w| {
        later(app, w);
        true
    })
}
/// Trocar o foco no meio do tratamento de uma tecla confunde o Slint.
fn later(app: &App, way: Way) {
    let _ = app.as_weak().upgrade_in_event_loop(move |app| {
        go(&app, way);
    });
}
/// Verdadeiro quando ninguém receberia uma tecla.
pub fn lost(app: &App) -> bool {
    let inner = WindowInner::from_pub(app.window());
    current(inner).is_none_or(|f| spot(&f).is_none_or(|s| !s.seen && s.scroller.is_none()))
}
fn press(app: &App, text: slint::SharedString) {
    use slint::platform::WindowEvent::*;
    let w = app.window();
    let _ = w.dispatch_event_with_result(KeyPressed { text: text.clone() });
    let _ = w.dispatch_event_with_result(KeyReleased { text });
}
/// Fecha um menu aberto por cima, se houver.
pub fn close_menu(app: &App) -> bool {
    let inner = WindowInner::from_pub(app.window());
    let open = !inner.active_popups().is_empty();
    if open {
        inner.close_top_popup();
    }
    open
}
#[cfg(mesa)]
pub fn pad(app: &App, p: crate::controle::Pad) {
    use crate::{Event, controle::Pad, post};
    let control = |s: &str| app.invoke_control(s.into(), 0.);
    let way = match p {
        Pad::Up => Some(Way::Up),
        Pad::Down => Some(Way::Down),
        Pad::Left => Some(Way::Left),
        Pad::Right => Some(Way::Right),
        _ => None,
    };
    if app.get_playing() && app.get_panel().is_empty() && app.get_side() == 0 {
        match p {
            Pad::Left => control("rewind"),
            Pad::Right => control("forward"),
            Pad::Up => control("louder"),
            Pad::Down => control("quieter"),
            Pad::Ok | Pad::Menu => control("pause"),
            Pad::Back => control("escape"),
            Pad::Sheet => control("subtitles"),
            Pad::Options => control("options"),
            Pad::Before => control("previous"),
            Pad::After => control("next"),
            Pad::View => control("fullscreen"),
            Pad::PageUp => control("mute"),
            Pad::PageDown => control("skip"),
        }
        return;
    }
    if let Some(way) = way {
        let inner = WindowInner::from_pub(app.window());
        let list = current(inner)
            .and_then(|f| f.parent_item(ParentItemTraversalMode::StopAtPopups))
            .is_some_and(|f| f.accessible_role() == AccessibleRole::Slider);
        // Numa barra, os lados mudam o valor.
        if list && matches!(way, Way::Left | Way::Right) {
            press(
                app,
                if way == Way::Left {
                    Key::LeftArrow
                } else {
                    Key::RightArrow
                }
                .into(),
            );
        } else {
            go(app, way);
        }
        return;
    }
    match p {
        Pad::Ok => press(app, Key::Return.into()),
        Pad::Back => {
            if !close_menu(app) {
                post(Event::Back);
            }
        }
        Pad::Sheet => press(app, Key::Menu.into()),
        Pad::Options if app.get_panel().is_empty() => app.invoke_focus_search(),
        Pad::Before => post(Event::Section(-1)),
        Pad::After => post(Event::Section(1)),
        Pad::Menu => post(Event::Settings),
        Pad::View => post(Event::Control("dock".into(), 0.)),
        Pad::PageUp => page(app, -1.),
        Pad::PageDown => page(app, 1.),
        _ => (),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const fn at(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }
    fn pick(from: Area, list: &[Area], way: Way) -> Option<usize> {
        list.iter()
            .enumerate()
            .filter_map(|(i, b)| Some((cost(from, *b, way)?, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }
    /// Três colunas, a última linha pela metade, e a estante à esquerda.
    const PAGE: [Area; 7] = [
        at(200., 100., 150., 220.),
        at(370., 100., 150., 220.),
        at(540., 100., 150., 220.),
        at(200., 354., 150., 220.),
        at(370., 354., 150., 220.),
        at(20., 100., 140., 50.),
        at(20., 158., 140., 50.),
    ];
    #[test]
    fn arrows_follow_the_eyes() {
        assert_eq!(pick(PAGE[0], &PAGE, Way::Right), Some(1));
        assert_eq!(pick(PAGE[1], &PAGE, Way::Down), Some(4));
        assert_eq!(pick(PAGE[4], &PAGE, Way::Up), Some(1));
        // Sem ninguém embaixo na última coluna, vai para o mais próximo.
        assert_eq!(pick(PAGE[2], &PAGE, Way::Down), Some(4));
        assert_eq!(pick(PAGE[2], &PAGE, Way::Right), None);
        assert_eq!(pick(PAGE[0], &PAGE, Way::Left), Some(6));
        assert_eq!(pick(PAGE[5], &PAGE, Way::Down), Some(6));
        assert_eq!(pick(PAGE[5], &PAGE, Way::Right), Some(0));
        assert_eq!(pick(PAGE[5], &PAGE, Way::Up), None);
        // No fim de uma linha curta, a seta não pula para a linha de cima.
        assert_eq!(pick(PAGE[4], &PAGE, Way::Right), None);
    }
}
