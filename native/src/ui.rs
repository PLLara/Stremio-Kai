slint::slint! {
#[edition = "1.19"]
import { ScrollView, ListView, Palette } from "std-widgets.slint";
import "../assets/fonts/Barlow-500.ttf";
import "../assets/fonts/Barlow-700.ttf";
import "../assets/fonts/Barlow-800.ttf";
import "../assets/fonts/Etiqueta-700.ttf";

// Locadora 666: plástico preto gasto, papel velho e um amarelo só.
// Amarelo marca o que está escolhido ou a ação principal. Azul-tubo marca progresso. Vermelho é o visor.
// O que muda de um aparelho para outro. Quem preenche é src/lib.rs.
export global Device {
    in property <bool> touch;
    in property <bool> tv;
    in property <bool> voice;
    in property <string> here: "Neste PC";
    in property <string> title: "Cambria";
    in property <string> hand: "Segoe Print";
    out property <string> pick: self.touch ? "Toque mostra só estes. Segure para esconder." : "Clique mostra só estes. Botão direito esconde.";
}
global Skin {
    out property <color> wall: #0c0e10;
    out property <color> pit: #060708;
    out property <color> plate: #14171a;
    out property <color> bone: #efe4cf;
    out property <color> dust: #a89f90;
    out property <color> ink: #16130d;
    out property <color> yellow: #f4d03f;
    out property <color> teal: #57c7b6;
    out property <color> red: #e5343d;
    out property <color> ring: #fff6e0;
    out property <string> tag: "Etiqueta";
    out property <string> title: Device.title;
    out property <string> hand: Device.hand;
}

// Deixas da ruido. Quem toca é src/som.rs.
export global Sound { callback play(string); }

export struct Card { title: string, caption: string, cover: image, loaded: bool, progress: float, saved: bool, seen: bool }
export struct Release {original:int, title:string, summary:string, extra:string, badge:string, torrent:bool, thumb:image, pictured:bool, lang:string, size:string, codec:string, seeds:string, origin:string, provider:string, seen:bool, watched:float}
// Linha da gaveta do player. Tipo 0 escolhe, 1 tem menos e mais, 2 faz uma ação.
// Um trecho do vídeo, de 0 a 1.
export struct Span {from:float, to:float}
export struct SideRow {head:string, label:string, value:string, kind:int, picked:bool}
export struct FilterOption {id:int, label:string, count:int, state:int, icon:int}
export struct FilterGroup {title:string, icon:int, picked:string, options:[FilterOption]}

// Peça de nove fatias. As bordas ficam no tamanho da arte multiplicado por k.
component Plate inherits Rectangle {
    in property <image> art;
    in property <float> k: 0.5;
    // Cor por baixo das emendas entre fatias.
    in property <color> base: transparent;
    in property <float> alpha: 1;
    Rectangle {opacity:root.alpha;x:5px;y:5px;width:max(0px,parent.width - 10px);height:max(0px,parent.height - 10px);background:root.base;}
    Image {
        x:0;y:0;width:root.width / root.k;height:root.height / root.k;source:root.art;image-fit:fill;opacity:root.alpha;
        transform-origin:{x:0px,y:0px};transform-scale-x:root.k;transform-scale-y:root.k;
    }
}

// Brilho amarelo em volta de uma peça. É imagem pronta: borrar na hora custa um quadro inteiro.
component Glow inherits Rectangle {
    in property <float> k: 1;
    in property <float> strength: 1;
    Image {
        x:-28px * root.k;y:-28px * root.k;width:root.width / root.k + 56px;height:root.height / root.k + 56px;image-fit:fill;opacity:root.strength;
        source:@image-url("../assets/locadora/brilho.png", nine-slice(52));
        transform-origin:{x:0px,y:0px};transform-scale-x:root.k;transform-scale-y:root.k;
    }
}

// Título de seção em tira de papel rasgado.
component Strip inherits Rectangle {
    in property <string> label;
    in property <length> size: 20px;
    in property <length> limit: 900px;
    width:min(root.limit,words.preferred-width + root.size * 2.9);height:root.size * 1.62;
    Plate {width:100%;height:100%;k:root.height / 80px;art:@image-url("../assets/locadora/papel.png", nine-slice(4 60));}
    words := Text {x:root.size * 1.35;width:parent.width - root.size * 2.5;height:100%;text:root.label;vertical-alignment:center;overflow:elide;
        font-family:Skin.tag;font-size:root.size;font-weight:700;color:Skin.ink;}
}

component Button inherits Rectangle {
    in property <string> label;
    in property <image> glyph;
    in property <bool> primary;
    in property <bool> quiet;
    in property <bool> menu-row;
    in property <bool> selected;
    in property <bool> available: true;
    in property <bool> icon-only;
    // Falso quando a linha em volta já cuida do teclado.
    in property <bool> reach: true;
    // Fora de uso o botão continua alcançável pelo teclado, só não é desenhado.
    in property <bool> shown: true;
    // A ação do botão já tem a própria deixa.
    in property <bool> hush;
    // Numa linha de menu, o que está escolhido agora.
    in property <string> value;
    in property <bool> wanted;
    changed wanted => { if(root.wanted){key.focus();} }
    in property <length> size: 17px;
    in property <length> least;
    out property <bool> active: hit.has-hover || key.has-focus;
    callback tapped();
    public function take-focus() { key.focus(); }
    function press(){if(!root.hush){Sound.play(root.menu-row ? "select" : root.primary ? "tap" : "tap-leve");}root.tapped();}
    private property <bool> lit: primary || selected;
    private property <color> fg: lit ? Skin.ink : Skin.bone;
    accessible-role: button; accessible-label: label;
    accessible-action-default => { if(root.available){root.press();} }
    forward-focus: key;
    height: 44px;
    width: icon-only ? self.height : max(root.least,txt.preferred-width + root.size * 3.9);
    // A transparência vai em cada peça. No conjunto ela criaria uma camada na placa por botão.
    private property <float> veil: !root.shown ? 0 : root.available || root.menu-row ? 1 : 0.55;
    animate veil {duration:120ms;}
    Rectangle {visible:root.veil > 0;
    if !root.quiet && !root.icon-only && !root.menu-row && root.lit: Plate {width:100%;height:100%;k:root.height / 96px;alpha:root.veil;base:#f9c60c;art:@image-url("../assets/locadora/botao-amarelo.png", nine-slice(30));}
    if !root.quiet && !root.icon-only && !root.menu-row && !root.lit: Plate {width:100%;height:100%;k:root.height / 96px;alpha:root.veil;base:#111213;art:@image-url("../assets/locadora/botao-escuro.png", nine-slice(30));}
    if root.menu-row: Plate {width:100%;height:100%;k:0.5;alpha:root.veil;base:#0c0e0e;art:@image-url("../assets/locadora/linha.png", nine-slice(26));}
    if !root.quiet && root.icon-only: Image {width:100%;height:100%;image-fit:fill;opacity:root.veil;source:root.lit ? @image-url("../assets/locadora/tecla-play.png") : @image-url("../assets/locadora/tecla.png");}
    Rectangle {x:3px;y:3px;width:parent.width - 6px;height:parent.height - 6px;border-radius:6px;opacity:root.veil;
        background:hit.pressed ? #00000040 : hit.has-hover ? (root.lit ? #ffffff30 : #f4d03f1f) : transparent;
        border-width:key.has-focus ? 2px : 0px;border-color:root.lit ? Skin.ink : Skin.ring;
        animate background {duration:120ms;}}
    Image {
        opacity:root.veil;source: root.glyph; x:root.icon-only ? (parent.width - self.width) / 2 : root.menu-row ? 18px : root.size;
        width:root.icon-only ? root.height * (root.quiet ? 0.5 : 0.42) : root.size * 1.1;height:self.width;
        colorize:(hit.has-hover && !root.lit) || (root.quiet && root.selected) ? Skin.yellow : root.fg;
    }
    txt := Text {
        visible: !root.icon-only;opacity:root.veil; text: root.label;
        x:root.menu-row ? 52px : root.size * 2.5; width:max(0px,parent.width - self.x - (root.menu-row ? max(44px,said.width + 34px) : root.size * 0.9)); overflow:elide;
        color: root.fg;font-family:root.menu-row ? "Barlow" : Skin.tag;font-size:root.menu-row ? 15px : root.size;font-weight:700;
    }
    said := Text {visible:root.value != "";x:parent.width - self.width - 20px;width:root.value == "" ? 0px : self.preferred-width;height:100%;vertical-alignment:center;text:root.value;
        font-family:Skin.tag;font-size:17px;font-weight:700;color:root.value == "Desligado" || root.value == "Desligada" ? Skin.dust : Skin.yellow;}
    if root.menu-row && root.value == "": Image {x:parent.width - 34px;width:14px;height:14px;source:@image-url("../assets/right.svg");colorize:hit.has-hover ? Skin.yellow : Skin.dust;}
    }
    key := FocusScope {
        enabled: root.available;focus-on-tab-navigation:root.reach;
        key-pressed(e) => {
            if(e.text == Key.Return || e.text == " "){ root.press(); return accept; }
            return reject;
        }
    }
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{root.press();}}
}

// Lombada de fita. A escolhida é puxada para fora da estante.
// O desenho sai de mascote.rs: qual mascote, qual quadro e o tamanho em pixels.
export global Mascots { pure callback frame(int, int, int) -> image; }

// O balde possuído em 3D. Parado é uma imagem só; `spin` toca o ciclo uma vez.
component Mascot inherits Rectangle {
    in property <int> kind;
    in property <bool> motion;
    // Maior tamanho em que aparece. Não muda no meio do movimento.
    in property <length> size: self.width;
    // De quanto em quanto tempo ele se mexe sozinho. Zero deixa quieto.
    in property <duration> every;
    private property <int> step;
    public function spin(){if(root.motion && root.step == 0){root.step = 1;}}
    Image {width:100%;height:100%;image-fit:contain;source:Mascots.frame(root.kind,root.step,ceil(root.size / 1phx));}
    // Quarenta quadros por segundo bastam e poupam a placa de vídeo.
    Timer {interval:25ms;running:root.step > 0;triggered=>{root.step = root.motion && root.step < 59 ? root.step + 1 : 0;}}
    Timer {interval:root.every > 0ms ? root.every : 10s;running:root.motion && root.visible && root.every > 0ms;triggered=>{root.spin();}}
}

component Tape inherits Rectangle {
    in property <string> label;
    in property <int> mascot;
    in property <bool> selected;
    in property <bool> available;
    in property <bool> motion;
    // A cópia de cima só desenha a fita escolhida, para ela cobrir as vizinhas.
    in property <bool> front;
    // O mouse está na cópia de baixo; a da frente fica sabendo por aqui.
    in property <bool> lit;
    out property <bool> hovered: hit.has-hover;
    callback tapped();
    function press(){Sound.play("select");root.tapped();}
    in property <bool> returning;
    changed returning => {if(root.returning && root.available){key.focus();}}
    private property <bool> by-tab;
    private property <bool> lively: hit.has-hover || (key.has-focus && by-tab) || (front && lit);
    changed lively => {if(root.lively){face.spin();}}
    changed selected => {if(root.selected){face.spin();}}
    private property <float> out: selected ? (front ? 1 : 0) : hit.has-hover || (key.has-focus && by-tab) ? 0.28 : 0;
    animate out {duration:root.motion ? 260ms : 0ms;easing:ease-out-back;}
    accessible-role:button;accessible-label:label;accessible-checkable:true;accessible-checked:root.selected;
    accessible-action-default=>{if(root.available){root.press();}}
    forward-focus:key;
    spine := Rectangle {
        visible:root.front == root.selected;
        x:parent.width * 0.06 * root.out;y:root.front ? -0.07 * parent.height * root.out : 0px;
        width:parent.width * (root.front ? 1 + 0.09 * root.out : 1);height:parent.height * (root.front ? 1 + 0.14 * root.out : 1);transform-rotation:4deg * root.out;transform-origin:{x:0px,y:self.height / 2};
        if root.selected: Glow {x:4px;y:4px;width:parent.width - 8px;height:parent.height - 8px;strength:0.7 * min(1,max(0,root.out));}
        Image {width:100%;height:100%;image-fit:fill;source:@image-url("../assets/locadora/fita.png");opacity:root.selected ? 0 : 1;}
        Image {width:100%;height:100%;image-fit:fill;source:@image-url("../assets/locadora/fita-ativa.png");visible:root.selected;}
        face := Mascot {
            height:min(root.height * 1.02,root.width * 0.28) * (1 + 0.14 * max(0,root.out));width:self.height;
            x:parent.width * 0.172 - self.width / 2;y:(parent.height - self.height) * 0.42;
            size:min(root.height * 1.02,root.width * 0.28) * 1.14;
            kind:root.mascot;motion:root.motion;every:root.front && root.selected ? 12s : 0ms;
        }
        Text {x:parent.width * 0.325;width:parent.width * 0.50;height:100%;text:root.label;vertical-alignment:center;overflow:elide;
            font-family:Skin.tag;font-weight:700;font-size:max(15px,root.height * (root.front ? 0.47 : 0.43));color:Skin.ink;}
        Rectangle {x:2px;y:2px;width:parent.width - 4px;height:parent.height - 4px;border-radius:7px;border-color:Skin.ring;border-width:key.has-focus && root.by-tab ? 2px : 0px;}
    }
    key := FocusScope {enabled:root.available;focus-gained(reason)=>{if(reason != FocusReason.programmatic){root.by-tab = reason == FocusReason.tab-navigation;}}key-pressed(e)=>{
        if(e.text == Key.Return || e.text == " "){root.press();return accept;}
        return reject;
    }}
    hit := TouchArea {enabled:root.available;visible:!root.front;mouse-cursor:pointer;clicked=>{root.by-tab = false;key.focus();root.press();}}
}

// Botão da barra de baixo, só no celular.
component Tab inherits Rectangle {
    in property <int> mascot;
    in property <string> label;
    in property <bool> selected;
    in property <bool> motion;
    callback tapped();
    accessible-role:button;accessible-label:label;accessible-checkable:true;accessible-checked:root.selected;
    accessible-action-default=>{Sound.play("select");root.tapped();}
    Rectangle {y:0;width:root.selected ? 34px : 0px;height:3px;border-radius:1.5px;background:Skin.yellow;animate width {duration:root.motion ? 220ms : 0ms;easing:ease-out-quart;}}
    changed selected => {if(root.selected){face.spin();}}
    face := Mascot {y:root.selected ? 1px : 4px;width:root.selected ? 37px : 32px;height:self.width;size:37px;kind:root.mascot;motion:root.motion;opacity:root.selected || hit.pressed ? 1 : 0.72;
        animate y,width {duration:root.motion ? 220ms : 0ms;easing:ease-out-back;}}
    Text {y:36px;height:16px;width:100%;horizontal-alignment:center;overflow:elide;text:root.label;font-size:root.width < 52px ? 10px : 12px;font-weight:700;color:root.selected ? Skin.bone : Skin.dust;}
    hit := TouchArea {clicked=>{Sound.play("select");root.tapped();}}
}

// Dígito de sete segmentos. Os apagados ainda aparecem no vidro.
component Digit inherits Rectangle {
    in property <int> v;
    private property <length> t: self.height * 0.15;
    private property <length> half: (self.height - t) / 2;
    private property <color> on: #ff2b34;
    private property <color> off: #ff2b3414;
    Rectangle {x:root.t;y:0;width:parent.width - 2 * root.t;height:root.t;background:root.v >= 0 && root.v != 1 && root.v != 4 ? root.on : root.off;}
    Rectangle {x:parent.width - root.t;y:root.t * 0.7;width:root.t;height:root.half - root.t * 0.4;background:root.v >= 0 && root.v != 5 && root.v != 6 ? root.on : root.off;}
    Rectangle {x:parent.width - root.t;y:root.half + root.t * 0.7;width:root.t;height:root.half - root.t * 0.4;background:root.v >= 0 && root.v != 2 ? root.on : root.off;}
    Rectangle {x:root.t;y:parent.height - root.t;width:parent.width - 2 * root.t;height:root.t;background:root.v >= 0 && root.v != 1 && root.v != 4 && root.v != 7 ? root.on : root.off;}
    Rectangle {x:0;y:root.half + root.t * 0.7;width:root.t;height:root.half - root.t * 0.4;background:root.v == 0 || root.v == 2 || root.v == 6 || root.v == 8 ? root.on : root.off;}
    Rectangle {x:0;y:root.t * 0.7;width:root.t;height:root.half - root.t * 0.4;background:root.v == 0 || root.v == 4 || root.v == 5 || root.v == 6 || root.v == 8 || root.v == 9 ? root.on : root.off;}
    Rectangle {x:root.t;y:root.half;width:parent.width - 2 * root.t;height:root.t;background:root.v >= 0 && root.v != 0 && root.v != 1 && root.v != 7 ? root.on : root.off;}
}

component CaptionButton inherits Rectangle {
    in property <int> kind;
    in property <bool> zoomed;
    in property <bool> hover;
    callback clicked();
    function press(){if(root.kind != 2){Sound.play("tap-leve");}root.clicked();}
    private property <bool> hot: mouse.has-hover || hover;
    accessible-role:button;accessible-label:kind == 0 ? "Minimizar" : kind == 2 ? "Fechar janela" : zoomed ? "Restaurar" : "Maximizar";
    accessible-action-default=>{root.press();}
    Rectangle {
        width:min(parent.width - 8px,parent.height - 14px);height:self.width;border-radius:5px;border-width:1.5px;
        border-color:root.kind == 2 ? #b3262e : root.hot ? Skin.yellow : #5d564a;
        background:root.kind == 2 ? (root.hot ? #d3222c : #4a1013) : root.hot ? #2b2a22 : #0d0f11;
        Image {width:15px;height:15px;colorize:root.kind == 2 ? (root.hot ? #ffffff : #ff6a5e) : Skin.bone;
            source: root.kind == 0 ? @image-url("../assets/min.svg") : root.kind == 2 ? @image-url("../assets/close.svg") :
                root.zoomed ? @image-url("../assets/restore.svg") : @image-url("../assets/max.svg");}
    }
    mouse := TouchArea {clicked=>{root.press();}}
}

// Ícone e cor de cada grupo de filtro, na ordem de picker.rs.
global Marks {
    pure public function glyph(i:int) -> image {
        return i == 0 ? @image-url("../assets/screen.svg") : i == 1 ? @image-url("../assets/globe.svg") : i == 2 ? @image-url("../assets/disk.svg") : i == 3 ? @image-url("../assets/seeds.svg") :
            i == 4 ? @image-url("../assets/movie.svg") : i == 5 ? @image-url("../assets/star.svg") : i == 6 ? @image-url("../assets/chip.svg") : i == 7 ? @image-url("../assets/volume.svg") :
            i == 8 ? @image-url("../assets/audio.svg") : i == 9 ? @image-url("../assets/magnet.svg") : i == 10 ? @image-url("../assets/sources.svg") : i == 11 ? @image-url("../assets/catalogs.svg") :
            i == 12 ? @image-url("../assets/external.svg") : i == 13 ? @image-url("../assets/addon.svg") : i == 14 ? @image-url("../assets/link.svg") : @image-url("../assets/profile.svg");
    }
    pure public function tint(i:int) -> color {
        return i == 0 || i == 5 ? #f4d03f : i == 1 ? #57c7b6 : i == 3 ? #9bd64a : i == 2 || i == 9 ? #ff7a6e : i == 4 || i == 12 ? #e0a052 : #b9ad97;
    }
}
// Cápsula de plástico onde moram os controles do topo da lista.
component Pill inherits Rectangle {
    in property <bool> lit;
    border-radius:self.height / 2;border-width:1.5px;
    border-color:root.lit ? Skin.yellow : @linear-gradient(180deg,#6b6254,#3b362f);
    background:@linear-gradient(180deg,#1d2022,#101213);
}
// Pincelada amarela torta atrás do que está escolhido.
component Swipe inherits Path {
    private property <float> w:self.width / 1px;
    private property <float> h:self.height / 1px;
    viewbox-width:self.w;viewbox-height:self.h;fill:Skin.yellow;stroke-width:0px;
    MoveTo {x:7;y:2.5;}
    LineTo {x:root.w * 0.34;y:0.8;}
    LineTo {x:root.w * 0.7;y:2.6;}
    LineTo {x:root.w - 1;y:0;}
    LineTo {x:root.w - 4;y:root.h * 0.36;}
    LineTo {x:root.w - 2.5;y:root.h * 0.5;}
    LineTo {x:root.w - 7;y:root.h - 3;}
    LineTo {x:root.w * 0.62;y:root.h - 1;}
    LineTo {x:root.w * 0.3;y:root.h - 3;}
    LineTo {x:0;y:root.h;}
    LineTo {x:3.5;y:root.h * 0.62;}
    LineTo {x:2;y:root.h * 0.46;}
    Close {}
}
// Pedaço de uma cápsula: aba, menu ou seta.
component Segment inherits Rectangle {
    in property <image> glyph;
    in property <string> label;
    in property <string> spoken:label;
    in property <bool> selected;
    in property <bool> menu;
    in property <bool> available;
    in property <float> turn;
    callback tapped();
    function press(){Sound.play(root.menu ? "open-leve" : "select");root.tapped();}
    private property <color> fg:root.selected ? Skin.ink : hit.has-hover ? Skin.yellow : Skin.bone;
    accessible-role:button;accessible-label:root.spoken;accessible-checkable:true;accessible-checked:root.selected;
    accessible-action-default=>{if(root.available){root.press();}}
    forward-focus:k;
    height:100%;
    width:root.label == "" ? 40px : words.preferred-width + 54px + (root.menu ? 20px : 0px);
    if root.selected: Swipe {x:5px;y:5px;width:parent.width - 10px;height:parent.height - 10px;}
    Image {x:root.label == "" ? (parent.width - self.width) / 2 : 17px;width:17px;height:17px;source:root.glyph;colorize:root.fg;transform-rotation:root.turn * 1deg;opacity:root.available ? 1 : 0.35;}
    words := Text {x:41px;width:parent.width - self.x - (root.menu ? 31px : 11px);text:root.label;overflow:elide;vertical-alignment:center;font-family:Skin.tag;font-size:17px;font-weight:700;color:root.fg;}
    if root.menu: Image {x:parent.width - 28px;width:11px;height:11px;source:@image-url("../assets/right.svg");colorize:root.fg;transform-rotation:90deg;}
    if k.has-focus: Rectangle {x:5px;y:4px;width:parent.width - 10px;height:parent.height - 8px;border-radius:self.height / 2;border-width:2px;border-color:root.selected ? Skin.ink : Skin.ring;}
    k := FocusScope {enabled:root.available;key-pressed(e)=>{if(e.text == Key.Return || e.text == " "){root.press();return accept;}return reject;}}
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{root.press();}}
}
// Etiqueta de filtro. Clique mostra só estes, botão direito ou Delete esconde.
component Chip inherits Rectangle {
    in property <FilterOption> item;
    in property <bool> available;
    in property <bool> iconic;
    callback tapped(int);
    function press(mode:int){Sound.play(mode == 1 ? "toggle-desliga" : "select");root.tapped(mode);}
    callback reached();
    private property <bool> on: item.state == 1;
    private property <bool> out: item.state == 2;
    private property <bool> none: item.count == 0 && item.state == 0;
    private property <length> lead:root.out || (root.on && root.iconic) ? 31px : 14px;
    private property <color> fg: on ? Skin.ink : out ? #ff8a80 : none ? #7d766b : hit.has-hover ? Skin.yellow : Skin.bone;
    accessible-role:checkbox;accessible-checkable:true;accessible-checked:root.on;
    accessible-label:(root.out ? "Escondendo " : "") + root.item.label + (root.out ? "" : ", " + root.item.count);
    accessible-action-default=>{if(root.available){root.press(0);}}
    forward-focus:k;
    height:34px;width:(root.out ? words.x + words.preferred-width : number.x + number.preferred-width) + 14px;
    border-radius:self.height / 2;border-width:k.has-focus ? 2px : 1.5px;
    border-color:k.has-focus ? Skin.ring : root.on ? #fbe489 : root.out ? Skin.red : hit.has-hover ? Skin.yellow : root.none ? #2b2a27 : #554d42;
    background:root.on ? @linear-gradient(180deg,#f9da52,#ecc52f) : root.out ? @linear-gradient(180deg,#3a1211,#2a0c0c) : root.none ? @linear-gradient(180deg,#101213,#0d0e0f) : @linear-gradient(180deg,#1d2022,#111314);
    if root.lead > 14px: Image {x:13px;width:12px;height:12px;source:@image-url("../assets/close.svg");colorize:root.fg;}
    words := Text {x:root.lead;height:parent.height;vertical-alignment:center;text:root.item.label;font-family:Skin.tag;font-size:16.5px;font-weight:700;color:root.fg;}
    if root.out: Rectangle {x:words.x;width:words.preferred-width;y:17px;height:1.5px;background:root.fg;}
    if root.iconic && !root.out: Image {x:words.x + words.preferred-width + 8px;width:14px;height:14px;source:Marks.glyph(root.item.icon);colorize:root.on ? #5a4a08 : root.none ? #5f594f : Marks.tint(root.item.icon);}
    number := Text {visible:!root.out;x:words.x + words.preferred-width + (root.iconic ? 26px : 7px);y:0.5px;height:parent.height;vertical-alignment:center;text:root.item.count;font-size:13px;font-weight:700;
        color:root.on ? #5a4a08 : root.none ? #5f594f : root.iconic ? Marks.tint(root.item.icon) : Skin.dust;}
    k := FocusScope {enabled:root.available;focus-gained(reason)=>{if(reason == FocusReason.tab-navigation){root.reached();}}key-pressed(e)=>{
        if(e.text == Key.Return || e.text == " "){root.press(0);return accept;}
        if(e.text == Key.Delete || e.text == Key.Backspace || e.text == "-"){root.press(1);return accept;}
        return reject;
    }}
    // No toque, segurar faz o papel do botão direito.
    private property <bool> held;
    Timer {interval:480ms;running:Device.touch && hit.pressed && !root.held;triggered=>{root.held = true;root.press(1);}}
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{if(!root.held){root.press(0);}}
        pointer-event(e)=>{if(e.kind == PointerEventKind.down){root.held = false;}if(e.kind == PointerEventKind.up && e.button == PointerEventButton.right && self.has-hover){root.press(1);}}}
}
// Interruptor.
component Switch inherits Rectangle {
    in property <string> label;
    in property <bool> on;
    in property <bool> available;
    in property <bool> motion;
    callback tapped();
    function press(){Sound.play(root.on ? "toggle-desliga" : "toggle-liga");root.tapped();}
    accessible-role:switch;accessible-label:root.label;accessible-checkable:true;accessible-checked:root.on;
    accessible-action-default=>{if(root.available){root.press();}}
    forward-focus:k;
    width:words.preferred-width + 104px;
    Pill {width:100%;height:100%;lit:k.has-focus;}
    Image {x:16px;width:17px;height:17px;source:@image-url("../assets/globe.svg");colorize:root.on ? Skin.yellow : Skin.bone;}
    words := Text {x:40px;height:100%;text:root.label;vertical-alignment:center;font-family:Skin.tag;font-size:17px;font-weight:700;color:hit.has-hover ? Skin.yellow : Skin.bone;}
    Rectangle {x:parent.width - 56px;width:42px;height:22px;border-radius:11px;background:root.on ? Skin.yellow : #45403a;animate background {duration:140ms;}
        Rectangle {x:root.on ? 22px : 2px;width:18px;height:18px;border-radius:9px;background:root.on ? Skin.ink : Skin.bone;animate x {duration:root.motion ? 140ms : 0ms;easing:ease-out;}}}
    k := FocusScope {enabled:root.available;key-pressed(e)=>{if(e.text == Key.Return || e.text == " "){root.press();return accept;}return reject;}}
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{root.press();}}
}

component Field inherits Rectangle {
    in-out property <string> value;
    in property <string> placeholder;
    in property <bool> shortcut;
    in property <bool> search-icon;
    in property <bool> pill;
    in property <length> size: 15px;
    callback input();
    in property <bool> available:true;
    callback submitted(string);
    // Microfone do celular.
    in property <bool> voice;
    callback listen();
    // Tamanho antes da última tecla, para saber se ela escreveu ou apagou.
    private property <int> typed;
    function keyed(){
        Sound.play(root.value.character-count < root.typed ? "type-apaga" : root.value.character-count > 0 && root.value == root.stem + " " ? "type-espaco" : "type");
        root.typed = root.value.character-count;root.stem = root.value;
    }
    private property <string> stem;
    public function take-focus() { root.typed = root.value.character-count;root.stem = root.value;edit.focus(); edit.select-all(); }
    forward-focus:edit;
    height:44px;
    if root.pill: Pill {width:100%;height:100%;lit:edit.has-focus;}
    if !root.pill: Plate {width:100%;height:100%;k:root.height / 96px;base:#111213;art:@image-url("../assets/locadora/botao-escuro.png", nine-slice(30));}
    if !root.pill: Rectangle {x:2px;y:2px;width:parent.width - 4px;height:parent.height - 4px;border-radius:7px;border-color:Skin.yellow;border-width:edit.has-focus ? 2px : 0px;}
    Image {x:root.size;width:root.size * 1.25;height:self.width;colorize:edit.has-focus ? Skin.yellow : Skin.bone;
        source:root.shortcut || root.search-icon ? @image-url("../assets/search.svg") : @image-url("../assets/link.svg");}
    Text {x:edit.x; width:edit.width; text:root.placeholder;visible:root.value == "";font-size:root.size;overflow:elide;color:Skin.dust;}
    edit := TextInput {
        enabled:root.available;x:root.size * 2.9;width:parent.width - self.x - (root.voice ? 50px : keycap.visible ? keycap.width + 22px : 16px);height:parent.height;
        text <=> root.value;single-line:true;vertical-alignment:center; color:Skin.bone;font-size:root.size;
        // Aqui entram links e nomes. Maiúscula automática e corretor estragam os dois.
        input-method-hints:{capitalization:none,auto-correct:false,auto-complete:false};
        selection-background-color:Skin.yellow;selection-foreground-color:Skin.ink;
        accessible-label:root.placeholder; edited=>{root.keyed();root.input();} accepted=>{Sound.play("type-enter");root.submitted(self.text);if(Device.touch){self.clear-focus();}}
    }
    if root.voice: Rectangle {
        x:parent.width - 48px;width:48px;height:parent.height;accessible-role:button;accessible-label:"Buscar por voz";accessible-action-default=>{root.listen();}
        Image {width:22px;height:22px;source:@image-url("../assets/mic.svg");colorize:ear.pressed ? Skin.yellow : Skin.bone;}
        ear := TouchArea {enabled:root.available;clicked=>{Sound.play("tap");root.listen();}}
    }
    keycap := Rectangle {
        visible:root.shortcut && !Device.touch && !edit.has-focus && root.value == "" && parent.width > 330px;
        x:parent.width - self.width - 10px;width:root.size * 4;height:root.height * 0.60;border-radius:4px;background:#1b1e20;border-width:1px;border-color:#5d564a;
        Text {text:"Ctrl K";color:Skin.bone;font-family:Skin.tag;font-size:root.size;font-weight:700;horizontal-alignment:center;}
    }
}

// Caixa de VHS com a capa atrás da janela de plástico.
component Case inherits Rectangle {
    in property <Card> item;
    in property <bool> editable;
    in property <bool> returning;
    changed returning => { if(root.returning && root.available){ key.focus(); } }
    in property <bool> available;
    in property <bool> motion;
    callback tapped(); callback inspect();
    function press(){Sound.play("tap");root.tapped();}
    function look(){Sound.play("tap-leve");root.inspect();}
    private property <bool> hot: hit.has-hover || key.has-focus;
    private property <float> lift: hot && motion ? 1 : 0;
    animate lift {duration:root.motion ? 220ms : 0ms;easing:ease-out-back;}
    forward-focus:key;
    accessible-role:button;accessible-label:item.title;
    accessible-action-default=>{if(root.available){root.press();}}
    key := FocusScope {enabled:root.available;key-pressed(e)=>{
        if(e.text == Key.Return || e.text == " "){root.press();return accept;}
        if(root.editable && e.text == Key.Menu){root.look();return accept;}
        return reject;
    }}
    box := Rectangle {
        x:0px;y:-9px * root.lift;width:parent.width;height:parent.height - 46px;
        if root.hot: Glow {x:5px;y:4px;width:parent.width - 9px;height:parent.height - 8px;k:0.8;strength:0.8;}
        window := Rectangle {
            x:parent.width * 0.095;y:parent.height * 0.012;width:parent.width * 0.885;height:parent.height * 0.976;clip:true;background:Skin.pit;
            Image {width:100%;height:100%;source:@image-url("../assets/locadora/capa-reserva.jpg");image-fit:cover;visible:!root.item.loaded;}
            if !root.item.loaded: Text {x:10px;y:parent.height * 0.54;width:parent.width - 20px;height:parent.height * 0.36;text:root.item.title;color:Skin.bone;wrap:word-wrap;
                font-family:Skin.tag;font-weight:700;font-size:max(15px,root.width * 0.125);vertical-alignment:center;horizontal-alignment:center;overflow:elide;}
            Image {width:100%;height:100%;source:root.item.cover;image-fit:cover;opacity:root.item.loaded ? 1 : 0;animate opacity {duration:root.motion ? 200ms : 0ms;}}
            if root.item.progress > 0 : Rectangle {
                x:0;y:parent.height - 24px;width:100%;height:24px;background:@linear-gradient(180deg,transparent,#000000c0);
                Rectangle {x:8px;y:10px;width:parent.width - 16px;height:6px;background:#05070ad0;border-radius:3px;
                    Rectangle {x:0;background:Skin.teal;border-radius:3px;width:max(6px,parent.width * min(1,root.item.progress));}}
            }
        }
        Image {width:100%;height:100%;image-fit:fill;source:@image-url("../assets/locadora/estojo.png");}
        if key.has-focus: Rectangle {border-radius:6px;border-width:2px;border-color:Skin.ring;}
    }
    // A legenda fica na borda da prateleira, embaixo da fita.
    Text {x:4px;width:parent.width - 8px;y:parent.height - 39px;height:19px;text:root.item.title;overflow:elide;vertical-alignment:center;
        font-family:Skin.tag;font-weight:700;color:root.hot ? Skin.yellow : Skin.bone;font-size:15.5px;}
    Text {x:4px;width:parent.width - 8px;y:parent.height - 20px;height:16px;text:root.item.caption;overflow:elide;vertical-alignment:center;color:Skin.dust;font-size:12px;}
    if root.item.saved: Rectangle {x:parent.width - 36px;y:3px;width:24px;height:34px;background:Skin.yellow;
        Image {width:16px;height:16px;source:@image-url("../assets/saved.svg");colorize:Skin.ink;}}
    if root.item.seen: Rectangle {x:parent.width * 0.095 + 4px;y:5px;width:26px;height:26px;border-radius:13px;background:#060708e0;border-width:1.5px;border-color:Skin.teal;
        Image {width:16px;height:16px;source:@image-url("../assets/check.svg");colorize:Skin.teal;}}
    // A capa fica limpa. O botão direito, ou a tecla de menu, abre a ficha com o resto das ações.
    // No toque, segurar faz o papel do botão direito.
    private property <bool> held;
    Timer {interval:480ms;running:Device.touch && root.editable && hit.pressed && !root.held;triggered=>{root.held = true;root.look();}}
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{if(!root.held){root.press();}}
        pointer-event(e)=>{if(e.kind == PointerEventKind.down){root.held = false;}if(root.editable && e.kind == PointerEventKind.up && e.button == PointerEventButton.right && self.has-hover){root.look();}}}
}

// Tecla do videocassete.
component DeckKey inherits Rectangle {
    in property <image> glyph;
    in property <string> label;
    in property <bool> play;
    in property <bool> available;
    callback tapped();
    accessible-role:button;accessible-label:label;accessible-action-default=>{if(root.available){Sound.play("tap-forte");root.tapped();}}
    forward-focus:key;
    face := Rectangle {
        y:hit.pressed ? 2px : 0px;height:parent.height - 2px;
        private property <float> veil:root.available ? 1 : root.play ? 0.72 : 0.5;
        Image {width:100%;height:100%;image-fit:fill;opacity:face.veil;source:root.play ? @image-url("../assets/locadora/tecla-play.png") : @image-url("../assets/locadora/tecla.png");}
        Image {width:min(parent.width * 0.42,parent.height * (root.play ? 0.32 : 0.42));height:self.width;x:(parent.width - self.width) / 2;y:root.play ? parent.height * 0.14 : (parent.height - self.height) / 2 - 1px;
            opacity:face.veil;source:root.glyph;colorize:root.play ? Skin.ink : hit.has-hover ? Skin.yellow : Skin.bone;}
        if root.play: Text {y:parent.height * 0.46;height:parent.height * 0.36;text:"PLAY";opacity:face.veil;horizontal-alignment:center;vertical-alignment:center;font-family:Skin.tag;font-weight:700;font-size:parent.height * 0.34;color:Skin.ink;}
        if key.has-focus: Rectangle {x:2px;y:2px;width:parent.width - 4px;height:parent.height - 4px;border-radius:6px;border-width:2px;border-color:root.play ? Skin.ink : Skin.ring;}
    }
    key := FocusScope {enabled:root.available;key-pressed(e)=>{if(e.text == Key.Return || e.text == " "){Sound.play("tap-forte");root.tapped();return accept;}return reject;}}
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{root.tapped();}
        pointer-event(e)=>{if(e.button == PointerEventButton.left){if(e.kind == PointerEventKind.down){Sound.play("tap-forte");}else if(e.kind == PointerEventKind.up){Sound.play("tap-solta");}}}}
}

component Plank inherits Rectangle {
    height:52px;
    Rectangle {background:@linear-gradient(180deg,#1f1d1a,#121314 30%,#0c0d0e);}
    Plate {x:0;y:0;width:100%;height:14px;k:14px / 52px;art:@image-url("../assets/locadora/prateleira.png", nine-slice(10 46));}
    Rectangle {y:parent.height - 5px;height:5px;background:@linear-gradient(180deg,#2a2722,#000000);}
    Rectangle {y:parent.height;height:22px;background:@linear-gradient(180deg,#000000c8,transparent);}
}

component Meter inherits Rectangle {
    in property <float> value;
    in property <string> label;
    in property <[float]> ticks;
    // O que já está carregado, em cinza por baixo do amarelo.
    in property <[Span]> spans;
    // Passo das setas do teclado.
    in property <float> step: 0.05;
    // Onde o cursor está, de 0 a 1. Fora da barra, -1.
    out property <float> aim: hit.has-hover || hit.pressed ? root.fraction : -1;
    // Ao soltar.
    callback moved(float);
    // Enquanto arrasta.
    callback sliding(float);
    function nudge(d:float){root.moved(min(1,max(0,root.value + d)));}
    height:24px;
    accessible-role:slider;accessible-label:root.label;accessible-value:round(root.value * 100);accessible-value-minimum:0;accessible-value-maximum:100;accessible-value-step:root.step * 100;
    accessible-action-increment=>{root.nudge(root.step);}accessible-action-decrement=>{root.nudge(-root.step);}
    private property <float> fraction: min(1,max(0,hit.mouse-x / self.width));
    private property <float> point: hit.pressed ? fraction : value;
    Rectangle {height:hit.has-hover ? 8px : 5px;border-radius:self.height / 2;background:#ffffff2e;
        for s in root.spans: Rectangle {x:parent.width * s.from;width:max(2px,parent.width * (s.to - s.from));border-radius:self.height / 2;background:#8d8a82;}
        Rectangle {x:0px;width:parent.width * root.point;border-radius:self.height / 2;background:Skin.yellow;}
        for t in root.ticks: Rectangle {x:parent.width * t - 1px;width:2px;background:#050506;}
    }
    Rectangle {x:min(parent.width - self.width,max(0px,parent.width * root.point - self.width / 2));width:hit.has-hover ? 20px : 16px;height:self.width;background:Skin.yellow;border-radius:self.width / 2;border-width:2px;border-color:k.has-focus ? Skin.ring : #7a5f08;}
    k := FocusScope {key-pressed(e)=>{
        if(e.text == Key.RightArrow){root.nudge(root.step);return accept;}
        if(e.text == Key.LeftArrow){root.nudge(-root.step);return accept;}
        return reject;
    }}
    hit:=TouchArea {mouse-cursor:pointer;
        moved=>{root.sliding(root.fraction);}
        pointer-event(e)=>{if(e.button == PointerEventButton.left){
            if(e.kind == PointerEventKind.down){root.sliding(root.fraction);}
            if(e.kind == PointerEventKind.up){Sound.play("select");root.moved(root.fraction);}}}}
}

// Linha da gaveta do player.
component SideLine inherits Rectangle {
    in property <SideRow> line;
    callback act(int);
    function press(d:int){Sound.play("select");root.act(d);}
    private property <bool> hot:hit.has-hover || k.has-focus;
    private property <length> top:root.line.head != "" ? 44px : 0px;
    height:root.top + 46px;
    accessible-role:button;accessible-label:root.line.label + (root.line.value != "" ? ", " + root.line.value : "");accessible-checkable:root.line.kind == 0;accessible-checked:root.line.picked;
    accessible-action-default=>{root.press(1);}
    forward-focus:k;
    if root.line.head != "": Text {x:14px;y:16px;height:24px;text:root.line.head;font-family:Skin.tag;font-size:18px;font-weight:700;color:Skin.yellow;vertical-alignment:center;}
    Rectangle {x:8px;y:root.top + 2px;width:parent.width - 16px;height:42px;border-radius:6px;background:root.line.picked ? #f4d03f22 : hit.has-hover ? #ffffff10 : transparent;
        border-width:k.has-focus ? 2px : 0px;border-color:Skin.ring;
        k := FocusScope {key-pressed(e)=>{
            if(e.text == Key.Return || e.text == " "){root.press(1);return accept;}
            if(root.line.kind == 1 && e.text == Key.RightArrow){root.press(1);return accept;}
            if(root.line.kind == 1 && e.text == Key.LeftArrow){root.press(-1);return accept;}
            return reject;
        }}
        hit := TouchArea {mouse-cursor:pointer;enabled:root.line.kind != 1;clicked=>{root.press(1);}}
        if root.line.picked: Image {x:10px;width:17px;height:17px;source:@image-url("../assets/check.svg");colorize:Skin.yellow;}
        Text {x:root.line.kind == 0 ? 36px : 12px;width:parent.width - self.x - (root.line.kind == 1 ? 156px : said.preferred-width + 20px);height:100%;vertical-alignment:center;overflow:elide;text:root.line.label;font-size:15px;font-weight:root.line.picked ? 700 : 500;color:root.hot ? Skin.yellow : Skin.bone;}
        said := Text {visible:root.line.kind != 1;x:parent.width - self.width - 12px;width:self.preferred-width;height:100%;vertical-alignment:center;text:root.line.value;font-size:13px;color:Skin.dust;}
        if root.line.kind == 1: Button {x:parent.width - 148px;height:38px;quiet:true;icon-only:true;hush:true;label:"Diminuir " + root.line.label;glyph:@image-url("../assets/left.svg");available:true;reach:false;tapped=>{root.press(-1);}}
        if root.line.kind == 1: Text {x:parent.width - 112px;width:72px;height:100%;horizontal-alignment:center;vertical-alignment:center;text:root.line.value;font-family:Skin.tag;font-size:17px;font-weight:700;color:Skin.yellow;}
        if root.line.kind == 1: Button {x:parent.width - 42px;height:38px;quiet:true;icon-only:true;hush:true;label:"Aumentar " + root.line.label;glyph:@image-url("../assets/right.svg");reach:false;tapped=>{root.press(1);}}
    }
}

// Lista curta. As setas dos lados e do teclado trocam a opção sem abrir o menu.
component Choice inherits Rectangle {
    in property <[string]> model;
    in-out property <int> current-index;
    in property <bool> available;
    in property <image> glyph;
    out property <bool> open:menu.is-open;
    public function close(){menu.close();}
    callback selected();
    private property <int> mark;
    private property <length> top;
    function unfold(){root.mark = root.current-index;root.top = min(0px,max(296px - root.model.length * 40px,128px - root.mark * 40px));Sound.play("open-leve");menu.show();}
    function go(i:int){if(i >= 0 && i < root.model.length && i != root.current-index){Sound.play("select");root.current-index = i;root.selected();}}
    accessible-role:combobox;accessible-label:root.model[root.current-index];accessible-value:root.model[root.current-index];
    accessible-action-default=>{if(root.available){root.unfold();}}
    forward-focus:k;
    Pill {width:100%;height:100%;lit:k.has-focus;}
    Rectangle {x:40px;width:1px;height:parent.height - 3px;background:#3f3a32;}
    Rectangle {x:parent.width - 41px;width:1px;height:parent.height - 3px;background:#3f3a32;}
    private property <bool> tight:self.width < 230px;
    Image {visible:!root.tight;x:53px;width:17px;height:17px;source:root.glyph;colorize:Skin.yellow;}
    Text {x:root.tight ? 47px : 78px;width:parent.width - self.x - (root.tight ? 46px : 68px);text:root.model[root.current-index];vertical-alignment:center;overflow:elide;font-family:Skin.tag;font-size:17px;font-weight:700;color:hit.has-hover ? Skin.yellow : Skin.bone;}
    Image {visible:!root.tight;x:parent.width - 63px;width:11px;height:11px;source:@image-url("../assets/right.svg");colorize:Skin.bone;transform-rotation:90deg;}
    k := FocusScope {enabled:root.available;key-pressed(e)=>{
        if(e.text == Key.Return || e.text == " "){root.unfold();return accept;}
        if(e.text == Key.RightArrow){root.go(root.current-index + 1);return accept;}
        if(e.text == Key.LeftArrow){root.go(root.current-index - 1);return accept;}
        return reject;
    }}
    hit := TouchArea {x:41px;width:parent.width - 82px;enabled:root.available;mouse-cursor:pointer;clicked=>{root.unfold();}}
    before := TouchArea {x:0;width:40px;enabled:root.available && root.current-index > 0;mouse-cursor:pointer;clicked=>{root.go(root.current-index - 1);}}
    after := TouchArea {x:parent.width - 40px;width:40px;enabled:root.available && root.current-index < root.model.length - 1;mouse-cursor:pointer;clicked=>{root.go(root.current-index + 1);}}
    Image {x:15px;width:14px;height:14px;source:@image-url("../assets/left.svg");colorize:before.has-hover ? Skin.yellow : Skin.bone;opacity:before.enabled ? 1 : 0.3;}
    Image {x:parent.width - 27px;width:14px;height:14px;source:@image-url("../assets/right.svg");colorize:after.has-hover ? Skin.yellow : Skin.bone;opacity:after.enabled ? 1 : 0.3;}
    menu := PopupWindow {
        x:0px;y:root.height + 6px;width:root.width;height:min(316px,root.model.length * 40px + 20px);
        Rectangle {background:#111315;border-radius:6px;border-width:1.5px;border-color:#6d6353;
            // A lista inteira tem um foco só: as setas levam a marca, e a rolagem acompanha.
            keys := FocusScope {
                function shift(n:int){
                    root.mark = min(root.model.length - 1,max(0,root.mark + n));
                    if(root.mark * 40px < -list.content-y){list.content-y = -root.mark * 40px;}
                    if((root.mark + 1) * 40px > list.visible-height - list.content-y){list.content-y = list.visible-height - (root.mark + 1) * 40px;}
                }
                init=>{if(!Device.touch){self.focus();}}
                key-pressed(e)=>{
                    if(e.text == Key.Return || e.text == " "){root.go(root.mark);menu.close();return accept;}
                    if(e.text == Key.DownArrow){self.shift(1);return accept;}
                    if(e.text == Key.UpArrow){self.shift(-1);return accept;}
                    if(e.text == Key.PageDown){self.shift(7);return accept;}
                    if(e.text == Key.PageUp){self.shift(-7);return accept;}
                    if(e.text == Key.Home){self.shift(-root.model.length);return accept;}
                    if(e.text == Key.End){self.shift(root.model.length);return accept;}
                    return reject;
                }
            }
            list := ListView {x:10px;y:10px;width:parent.width - 20px;height:parent.height - 20px;horizontal-scrollbar-policy:always-off;
                init=>{self.content-y = root.top;}
                for name[i] in root.model:Rectangle {height:40px;width:100%;
                    Rectangle {y:2px;height:36px;border-radius:4px;background:i == root.current-index ? Skin.yellow : t.has-hover ? #2b2a22 : transparent;}
                    Text {x:12px;width:parent.width - 24px;text:name;vertical-alignment:center;overflow:elide;font-family:Skin.tag;font-size:17px;font-weight:700;color:i == root.current-index ? Skin.ink : Skin.bone;}
                    if keys.has-focus && i == root.mark: Rectangle {y:2px;height:36px;border-radius:4px;border-width:2px;border-color:i == root.current-index ? Skin.ink : Skin.ring;}
                    t := TouchArea {mouse-cursor:pointer;clicked=>{root.go(i);}}
                }
            }
        }
    }
}

component Fact inherits Text {vertical-alignment:center;overflow:elide;font-family:Skin.tag;font-size:18px;font-weight:700;color:Skin.bone;}
component ReleaseTile inherits Rectangle {
    in property <Release> item;
    in property <bool> wide;
    in property <bool> motion;
    in property <bool> available;
    in property <bool> episode;
    callback tapped();
    // Num episódio, marca como visto.
    callback marked();
    function press(){Sound.play("tap");root.tapped();}
    callback pictured();
    init=>{if(root.episode){root.pictured();}}
    private property <bool> hot: hit.has-hover || k.has-focus;
    private property <length> lead: root.episode ? (root.wide ? 168px : 128px) : (root.wide ? 116px : 84px);
    private property <length> tail: root.wide ? 118px : 66px;
    private property <bool> table: !episode && self.width > 700px;
    height:root.episode ? 100px : root.wide ? 82px : 96px;
    accessible-role:button;accessible-label:item.badge + " " + item.title + " " + item.summary + " " + item.extra;
    accessible-action-default=>{if(root.available){root.press();}}
    forward-focus:k;
    k := FocusScope {enabled:root.available;key-pressed(e)=>{if(e.text == Key.Return || e.text == " "){root.press();return accept;}if(root.episode && e.text == Key.Menu){root.marked();return accept;}return reject;}}
    Rectangle {
        x:3px;y:3px;width:parent.width - 14px;height:parent.height - 10px;
        if root.hot: Glow {x:2px;y:2px;width:parent.width - 4px;height:parent.height - 4px;k:0.5;strength:0.45;}
        Plate {width:100%;height:100%;k:0.5;base:#0c0e0e;art:@image-url("../assets/locadora/linha.png", nine-slice(26));}
        if root.hot: Rectangle {border-radius:6px;border-width:2px;border-color:k.has-focus ? Skin.ring : Skin.yellow;}
        if root.episode: Rectangle {x:10px;y:9px;width:root.lead - 28px;height:parent.height - 18px;clip:true;background:Skin.pit;
            Image {width:100%;height:100%;image-fit:cover;source:@image-url("../assets/locadora/capa-reserva.jpg");opacity:0.55;}
            Image {width:100%;height:100%;image-fit:cover;source:root.item.thumb;opacity:root.item.pictured ? 1 : 0;animate opacity {duration:root.motion ? 200ms : 0ms;}}
            if root.item.watched > 0: Rectangle {y:parent.height - 4px;height:4px;background:#05070ad0;Rectangle {x:0;width:parent.width * min(1,root.item.watched);background:Skin.teal;}}
            if root.item.seen: Rectangle {x:parent.width - 28px;y:4px;width:24px;height:24px;border-radius:12px;background:#060708e0;border-width:1.5px;border-color:Skin.teal;
                Image {width:15px;height:15px;source:@image-url("../assets/check.svg");colorize:Skin.teal;}}
            Rectangle {x:0;y:parent.height - 22px;height:22px;width:66px;background:#060708e6;
                Text {text:root.item.badge;font-family:Skin.tag;font-size:15px;font-weight:700;color:Skin.yellow;horizontal-alignment:center;}}}
        if !root.episode && root.wide: Image {x:20px;width:20px;height:20px;colorize:root.item.torrent ? #ff6a5e : Skin.dust;source:root.item.torrent ? @image-url("../assets/magnet.svg") : @image-url("../assets/play.svg");}
        if !root.episode: Text {x:root.wide ? 50px : 14px;width:62px;text:root.item.badge;font-family:Skin.tag;font-size:21px;font-weight:700;color:Skin.bone;overflow:elide;}
        if !root.table: Text {x:root.lead;width:parent.width - self.x - root.tail;y:root.episode ? 13px : 10px;height:parent.height - 42px;font-size:root.episode ? 17px : 14.5px;color:Skin.bone;font-weight:700;wrap:char-wrap;overflow:elide;max-lines:2;vertical-alignment:center;text:root.item.title;}
        if !root.table: Text {x:root.lead;width:parent.width - self.x - root.tail;y:parent.height - 31px;height:20px;font-size:13px;color:Skin.dust;text:root.item.summary;overflow:elide;}
        // Em janela larga os dados da versão ficam em colunas e o nome do arquivo vira apoio.
        if root.table: HorizontalLayout {x:126px;y:11px;height:30px;width:parent.width - self.x - root.tail;spacing:0px;alignment:start;
            private property <float> f:min(1.3,max(1,self.width / 460px));
            Fact {width:84px * f;text:root.item.origin;}
            Fact {width:98px * f;text:root.item.size;}
            Fact {width:114px * f;text:root.item.codec;}
            Rectangle {width:72px * f;
                if root.item.seeds != "": Image {x:0;width:16px;height:30px;image-fit:contain;source:@image-url("../assets/seeds.svg");colorize:#9bd64a;}
                if root.item.seeds != "": Fact {x:21px;width:parent.width - 23px;height:30px;text:root.item.seeds;color:#9bd64a;}
            }
            Fact {width:78px * f;text:root.item.lang;color:Skin.yellow;}
            if parent.width > 900px: Fact {width:max(0px,parent.width - 126px - root.tail - 446px * f);text:root.item.provider;color:Skin.dust;}
        }
        if root.table: Text {x:126px;width:parent.width - self.x - root.tail;y:parent.height - 30px;height:20px;font-size:13px;color:Skin.dust;text:root.item.title;overflow:elide;}
        if root.wide && !root.episode: Plate {x:parent.width - 104px;width:92px;height:40px;k:40px / 96px;
            base:#f9c60c;art:@image-url("../assets/locadora/botao-amarelo.png", nine-slice(30));
            Text {text:"Abrir";font-family:Skin.tag;font-size:18px;font-weight:700;color:Skin.ink;horizontal-alignment:center;}}
        if !root.wide || root.episode: Image {x:parent.width - 62px;width:50px;height:40px;image-fit:fill;source:root.hot ? @image-url("../assets/locadora/tecla-play.png") : @image-url("../assets/locadora/tecla.png");
            Image {width:16px;height:16px;x:(parent.width - 16px) / 2;y:(parent.height - 16px) / 2 - 1px;colorize:root.hot ? Skin.ink : Skin.bone;source:@image-url("../assets/play.svg");}}
    }
    private property <bool> held;
    Timer {interval:480ms;running:Device.touch && root.episode && hit.pressed && !root.held;triggered=>{root.held = true;root.marked();}}
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{if(!root.held){root.press();}}
        pointer-event(e)=>{if(e.kind == PointerEventKind.down){root.held = false;}if(root.episode && e.kind == PointerEventKind.up && e.button == PointerEventButton.right && self.has-hover){root.marked();}}}
}

// Cabeçalho das telas internas: título grande e a cena do filme sumindo no escuro.
component Banner inherits Rectangle {
    in property <image> scene;
    Rectangle {x:parent.width * 0.16;width:parent.width * 0.26 + 1px;background:@linear-gradient(90deg,Skin.wall.transparentize(1),Skin.wall);}
    Rectangle {
        x:parent.width * 0.42;width:parent.width - self.x;height:100%;clip:true;background:Skin.wall;
        Image {width:100%;height:100%;image-fit:cover;source:root.scene;opacity:0.85;}
        Rectangle {background:@linear-gradient(90deg,Skin.wall,Skin.wall.transparentize(0.45) 45%,transparent);}
        Rectangle {background:@linear-gradient(0deg,Skin.wall,Skin.wall.transparentize(0.6) 40%,transparent);}
    }
    Rectangle {x:parent.width * 0.16;width:parent.width * 0.84;y:parent.height - 1px;height:90px;background:@linear-gradient(180deg,Skin.wall,Skin.wall.transparentize(1));}
}

// Fita offline deitada: capa, nome, estado e as ações que existem.
component Slip inherits Rectangle {
    in property <Card> item;
    in property <bool> available;
    in property <bool> motion;
    in property <bool> returning;
    changed returning => { if(root.returning && root.available){ key.focus(); } }
    callback tapped(); callback inspect();
    function press(){Sound.play("tap");root.tapped();}
    private property <bool> hot: hit.has-hover || key.has-focus;
    // Em tela estreita a tecla de tocar vai para cima da capa e o nome ganha duas linhas.
    private property <bool> slim: root.width < 400px;
    private property <length> edge: root.slim ? 72px : 150px;
    private property <length> left: root.slim ? 92px : 104px;
    accessible-role:button;accessible-label:item.title;accessible-action-default=>{if(root.available){root.press();}}
    forward-focus:key;
    key := FocusScope {enabled:root.available;key-pressed(e)=>{if(e.text == Key.Return || e.text == " "){root.press();return accept;}if(e.text == Key.Menu || e.text == Key.Delete){root.inspect();return accept;}return reject;}}
    if root.hot: Glow {x:3px;y:3px;width:parent.width - 6px;height:parent.height - 6px;k:0.6;strength:0.45;}
    Plate {width:100%;height:100%;k:0.5;base:#0c0e0e;art:@image-url("../assets/locadora/linha.png", nine-slice(26));}
    if root.hot: Rectangle {border-radius:7px;border-width:2px;border-color:key.has-focus ? Skin.ring : Skin.yellow;}
    Image {x:14px;y:12px;width:(parent.height - 24px) * 0.667;height:parent.height - 24px;image-fit:cover;source:@image-url("../assets/locadora/capa-reserva.jpg");
        Image {width:100%;height:100%;image-fit:cover;source:root.item.cover;opacity:root.item.loaded ? 1 : 0;}}
    Text {x:root.left;y:root.slim ? 12px : 22px;width:parent.width - self.x - root.edge;height:root.slim ? 46px : 28px;text:root.item.title;overflow:elide;wrap:root.slim ? word-wrap : no-wrap;vertical-alignment:center;font-size:root.slim ? 17px : 19px;font-weight:700;color:Skin.bone;}
    Text {x:root.left;y:root.slim ? 60px : 54px;width:parent.width - self.x - root.edge;height:root.slim ? 38px : 22px;text:root.item.caption;overflow:elide;wrap:root.slim ? word-wrap : no-wrap;vertical-alignment:center;font-size:root.slim ? 14px : 15px;color:Skin.dust;}
    if root.item.progress > 0: Rectangle {x:root.left;y:root.slim ? 104px : 86px;width:parent.width - self.x - root.edge;height:6px;border-radius:3px;background:#ffffff26;
        Rectangle {x:0;width:parent.width * min(1,root.item.progress);border-radius:3px;background:Skin.teal;}}
    hit := TouchArea {enabled:root.available;mouse-cursor:pointer;clicked=>{root.press();}
        pointer-event(e)=>{if(e.kind == PointerEventKind.up && e.button == PointerEventButton.right && self.has-hover){root.inspect();}}}
    Image {x:root.slim ? 18px : parent.width - 128px;width:58px;height:46px;image-fit:fill;source:@image-url("../assets/locadora/tecla-play.png");
        Image {width:18px;height:18px;x:(parent.width - 18px) / 2;y:13px;source:@image-url("../assets/play.svg");colorize:Skin.ink;}}
    Button {x:parent.width - 62px;y:(parent.height - 46px) / 2;height:46px;icon-only:true;available:root.available;label:"Mais opções";glyph:@image-url("../assets/options.svg");tapped=>{root.inspect();}}
}

// Botão do player suspenso. Fica fora do teclado, que já tem as teclas do filme.
component Knob inherits Rectangle {
    in property <string> label;
    in property <image> glyph;
    in property <bool> main;
    in property <bool> leaves;
    callback tapped();
    y:3px;width:40px;height:37px;
    background:!hit.has-hover ? transparent : root.leaves ? #d3222c : #2b2a22;
    accessible-role:button;accessible-label:root.label;accessible-action-default=>{root.tapped();}
    Image {width:20px;height:20px;source:root.glyph;colorize:root.main || (hit.has-hover && !root.leaves) ? Skin.yellow : Skin.bone;}
    hit := TouchArea {clicked=>{root.tapped();}}
}
// Player suspenso dos sistemas em que o MPV desenha dentro da interface.
export component Mini inherits Window {
    in property <string> name;
    in property <bool> has-next;
    in property <image> film;
    in property <bool> paused;
    in property <float> part;
    callback control(string);
    title:root.name;icon:@image-url("../assets/marca/icone.png");always-on-top:true;no-frame:true;background:#000000;default-font-family:"Barlow";
    preferred-width:460px;preferred-height:299px;
    public function over-button(px:float,py:float) -> bool {
        return py * 1px >= root.height - 37px && (px * 1px < (root.has-next ? 80px : 40px) || px * 1px >= root.width - 80px);
    }
    Image {x:0;y:0;width:100%;height:parent.height - 40px;source:root.film;image-fit:fill;}
    Rectangle {
        y:parent.height - 40px;height:40px;background:Skin.wall;
        Rectangle {y:0;height:3px;background:#2a2722;}
        Rectangle {x:0;y:0;height:3px;width:parent.width * root.part;background:Skin.teal;}
        Knob {x:0;main:true;label:root.paused ? "Reproduzir" : "Pausar";glyph:root.paused ? @image-url("../assets/play.svg") : @image-url("../assets/pause.svg");tapped=>{root.control("pause");}}
        if root.has-next:Knob {x:40px;label:"Próximo episódio";glyph:@image-url("../assets/next.svg");tapped=>{root.control("next");}}
        Text {x:root.has-next ? 88px : 48px;y:3px;height:37px;width:parent.width - self.x - 88px;text:root.name;color:Skin.bone;font-size:14px;font-weight:700;vertical-alignment:center;overflow:elide;}
        Knob {x:parent.width - 80px;label:"Voltar para a janela";glyph:@image-url("../assets/leave.svg");tapped=>{root.control("dock");}}
        Knob {x:parent.width - 40px;leaves:true;label:"Fechar";glyph:@image-url("../assets/close.svg");tapped=>{root.control("back");}}
    }
}

export component App inherits Window {
    out property <length> scroll-offset: scroller.content-y;
    in property <bool> playing;
    in property <bool> ready;
    in property <bool> can-download;
    in property <bool> download-enabled;
    in property <string> offline-label;
    in property <bool> controls-visible;
    in property <bool> paused;
    in property <bool> buffering;
    in property <bool> cinema;
    // O vídeo roda fora desta janela, na tela do próprio Android.
    in property <bool> external;
    // O MPV desenha numa imagem daqui. No Windows ele tem uma superfície por cima da janela.
    in property <bool> embedded;
    in property <image> film;
    out property <length> film-width: root.width - (root.side > 0 ? root.side-width : 0px);
    out property <length> film-height: root.height - (root.cinema ? 0px : root.caption-h) - (root.controls-visible ? 94px : 0px);
    in property <bool> muted;
    in property <float> progress;
    in property <float> volume;
    in property <string> elapsed;
    in property <string> length;
    in property <string> now-playing;
    callback control(string,float);
    // Segundos do vídeo e, de 0 a 1, onde começa cada capítulo.
    in property <float> seconds;
    in property <float> loudest: 100;
    in property <[float]> chapters;
    in property <bool> has-next;
    in property <string> skip-label;
    in property <string> ends-at;
    // Conexão: velocidade e pares, quanto há guardado à frente e os trechos carregados.
    in property <string> net-speed;
    in property <string> net-reserve;
    in property <[Span]> loaded;
    // Gaveta do player: 0 fechada, 1 áudio, 2 legendas, 3 ajustes do vídeo.
    in property <int> side;
    in property <[SideRow]> side-rows;
    out property <length> side-width: min(360px,root.width * 0.5);
    callback side-act(int,int);
    // Teclas de navegação. Verdadeiro quando o aplicativo já cuidou dela.
    callback steer(string,bool) -> bool;
    public function hold-focus(){keys.focus();}
    callback more();
    callback inspect-recent(int);
    callback inspect-file(int);
    callback seen-card(int);
    callback settings();
    callback dice();
    // Só no celular: busca por voz, indicar um título e a inclinação do aparelho, de -1 a 1.
    callback listen();
    callback share(int);
    in property <float> tilt-x;
    in property <float> tilt-y;
    callback browse(int,int);
    callback country(int);
    in property <[string]> countries;
    in property <int> country-index;
    in property <bool> by-country;
    in property <bool> searching;
    // Por que a tela está vazia: 1 é falta de internet, 2 é busca sem resultado.
    in property <int> trouble;
    callback again();
    in property <[string]> orders;
    in property <[string]> genre-names;
    in property <int> order-index;
    in property <int> genre-index;
    in property <[string]> searches;
    in property <[string]> option-heads;
    in property <[string]> option-values;
    in property <int> focus-row: -1;
    pure function pad2(n:int) -> string {return n < 10 ? "0" + n : n;}
    pure function time(s:float) -> string {
        return s >= 3600 ? floor(s / 3600) + ":" + root.pad2(Math.mod(floor(s / 60),60)) + ":" + root.pad2(Math.mod(floor(s),60)) : floor(s / 60) + ":" + root.pad2(Math.mod(floor(s),60));
    }
    title:"DESGRAÇAFLIX";icon:@image-url("../assets/marca/icone.png");no-frame:root.embedded;preferred-width:1360px;preferred-height:850px;
    min-width:Device.touch ? 320px : 598px;min-height:Device.touch ? 320px : 545px;background:Skin.wall;default-font-family:"Barlow";
    in property <bool> zoomed;
    in property <bool> integrated;
    in property <bool> max-hover;
    in property <bool> max-pressed;
    private property <int> origin:-1;
    private property <int> return-to:-1;
    // Ajustes abre por cima da seção atual. A fita dele segue acesa nas telas que saem dali.
    private property <bool> tuning;
    changed panel => {root.tuning = root.panel == "Ajustes" || (root.tuning && root.panel != "");}
    private property <int> spot:root.panel == "Ajustes" || root.tuning ? 9 : root.panel != "" && root.edit-addon && !root.filtering ? -1 : root.section;
    in property <int> feature-index;
    in property <string> rating;
    in property <[int]> option-icons;
    callback window-command(int);
    callback pin-card(int);
    in property <int> section;
    in property <string> heading;
    in property <string> title-text; in property <bool> long-title;
    in property <string> meta;
    in property <string> plot;
    in property <string> cta;
    in property <string> notice;
    in property <string> job;
    in property <string> job-action;
    in property <string> job-title;
    in property <image> job-art;
    in property <string> job-detail;
    // -1 sem número. De 0 a 100 enquanto existe transferência.
    in property <int> job-value: -1;
    in property <int> clock;
    in property <bool> pinned;
    in property <bool> show-hero;
    in property <bool> show-art;
    in property <image> artwork;
    in property <[Card]> entries;
    // Em Minha lista os primeiros são os baixados. O resto é o que a pessoa salvou.
    in property <int> files;
    // O que Minha lista mostra: 0 tudo, 1 só os salvos, 2 só os baixados.
    in-out property <int> part;
    in property <[Card]> recent;
    property <int> recent-from;
    changed recent => {root.recent-from = 0;}
    in property <string> panel;
    in property <string> hint;
    in property <[string]> options;
    in property <bool> edit-addon;
    in property <int> installed-from: -1;
    in property <int> installed-count;
    in property <bool> filtering;
    in-out property <string> query;
    in-out property <string> manifest;
    callback navigate(int); callback search(string); callback select(int); callback open-recent(int);
    in property <bool> motion;
    in property <bool> inspecting;
    in property <int> detail-index;
    in property <string> detail-info;
    in property <string> detail-plot;
    in property <string> detail-action;
    in property <image> detail-image;
    in property <image> previous-art;
    in property <string> genres;
    in property <bool> picking;
    in property <int> dialog-id;
    in property <bool> episode-mode;
    in property <[Release]> results;
    in property <[string]> groups;
    // Grupos do painel, atalhos acima da lista e quantos filtros estão valendo.
    in property <[FilterGroup]> filters;
    in property <[FilterOption]> chips;
    in property <[FilterGroup]> bar-groups;
    in property <[FilterOption]> kinds;
    in property <FilterOption> portuguese;
    in property <int> filter-count;
    // Sons da interface: 0 mudo, 1 baixo, 2 normal.
    in property <int> sound: 2;
    callback cycle-sound();
    in property <int> total;
    in property <string> filter-note;
    private property <int> menu-group;
    private property <length> menu-at;
    out property <bool> menu-open:group-menu.is-open || grouping.open;
    changed menu-open=>{if(!root.menu-open){Sound.play("close-leve");}}
    public function close-menus(){group-menu.close();grouping.close();}
    // Painel com todos os grupos.
    private property <bool> drawer;
    private property <float> appear: root.panel != "" ? 1 : 0;
    animate appear {duration:root.motion ? 220ms : 0ms;easing:ease-out-quart;}
    callback refine(int,string,int);
    callback mark(int,int,int);
    callback clear-filters(int);
    callback details(int);
    callback covers(int,int);
    callback picture(int);
    private property <int> first-row: max(0,floor((-root.scroll-offset - root.tiles-y) / root.pitch));
    private property <int> preload-end:min(root.entries.length,root.files + (first-row + 4 + ceil(scroller.visible-height / root.pitch)) * root.columns);
    changed preload-end => { if(root.entries.length > 0 && root.preload-end >= root.entries.length && !root.mine){root.more();} root.wanted(); }
    changed first-row => {root.wanted();}
    function wanted(){if(root.entries.length > 42){root.covers(root.first-row <= 3 ? 0 : root.files + (root.first-row - 3) * root.columns,root.preload-end);}}
    public function focus-detail(){root.return-to = -1;details-scroll.content-y = 0px;details-play.take-focus();}
    public function start-picker(first:int){root.return-to = -1;slug.value="";grouping.current-index=first;filter-list.content-y=0px;chip-row.content-x=0px;result-list.content-y=0px;if(!picker-wide.on){root.drawer = false;}if(Device.touch){dismiss-button.take-focus();}else{slug.take-focus();}}
    function do-filter(){result-list.content-y=0px;root.refine(root.dialog-id,slug.value,grouping.current-index);}
    function do-mark(id:int,mode:int){result-list.content-y=0px;chip-row.content-x=0px;root.mark(root.dialog-id,id,mode);}
    function do-clear(){slug.value="";result-list.content-y=0px;chip-row.content-x=0px;root.clear-filters(root.dialog-id);}
    init=>{Palette.color-scheme = ColorScheme.dark;}
    callback choose(int,int); callback dismiss(); callback save-addon(string);
    callback action(); callback pin(); callback step(int); callback manage(); callback transfer(); callback folder();
    public function reset-scroll() { scroller.content-y = 0px; }
    public function scroll-to(y:length) { scroller.content-y = min(0px,max(scroller.visible-height - scroller.content-height,y)); }

    public function focus-search() { if(!Device.touch){bar.take-focus();} }
    public function focus-dialog() { root.return-to = -1; if(root.edit-addon && !Device.touch){address.take-focus();}else{dismiss-button.take-focus();} }
    public function focus-origin() {
        if(root.origin == -4 || Device.touch){}else if(root.origin == -5){root.return-to = -5;} else if(root.origin == -1){sources.take-focus();}else if(root.origin == -2){main-action.take-focus();}else if(root.origin == -3){bar.take-focus();}else{root.return-to = root.origin;} }
    function go(i:int) {
        root.return-to = -1;
        if (root.panel != "") {root.origin = -4;root.dismiss();}
        root.part = 0;
        if (i == 9) {root.origin = -5;root.settings();} else {root.navigate(i);}
    }
    // PLAY do videocassete: continua o último filme, abre o destaque ou o primeiro da prateleira.
    function press-play() {
        if (root.recent.length > 0) {root.origin = 1000;root.open-recent(0);}
        else if (root.show-hero) {root.origin = -2;root.action();}
        else if (root.entries.length > 0) {root.origin = 0;root.select(0);}
    }
    // Rebobinar e avançar trocam o destaque ou correm a prateleira.
    function wind(n:int) {
        if (root.show-hero && scroller.content-y > -root.hw / 2) {root.step(n);}
        else {scroller.content-y = min(0px,max(scroller.visible-height - scroller.content-height,scroller.content-y - n * root.pitch));}
    }
    function turn-to(n:int) {root.part = n;root.return-to = -1;scroller.content-y = 0px;}
    private property <bool> free: panel == "" && !playing;
    private property <float> s: min(1.25,max(0.62,min(root.width / 1672px,root.height / 941px)));
    // Celular em pé: a estante vira barra embaixo e a busca desce para uma linha só dela.
    private property <bool> phone: root.width < 598px;
    // Celular com letras ampliadas: sobram uns 320 pontos de largura.
    private property <bool> slim: root.width < 380px;
    private property <length> notch: root.safe-area-insets.top;
    private property <length> chin: root.safe-area-insets.bottom;
    private property <length> nav-h: root.phone && !root.playing ? 58px + root.chin : root.chin;
    private property <length> caption-h: root.notch + (root.playing ? 54px : root.phone ? 108px : max(54px,72px * root.s));
    private property <length> cell: max(46px,56px * root.s);
    private property <length> rail: root.phone ? 0px : root.width < 900px ? 186px : 376px * root.s;
    private property <float> q: max(0.1,root.rail / 376px);
    private property <length> pad: root.phone ? 16px : max(20px,60px * root.s);
    private property <length> usable: scroller.visible-width - 2 * pad;
    private property <length> gap: root.phone ? 12px : max(14px,20px * root.s);
    private property <bool> mine: root.section == 3;
    private property <bool> both: root.mine && root.entries.length > root.files && (root.files > 0 || root.job != "");
    private property <int> view: root.both ? root.part : 0;
    private property <int> slips: root.mine && root.view != 1 ? root.files : 0;
    private property <int> tiles: root.mine && root.view == 2 ? 0 : root.entries.length - root.files;
    private property <bool> snug: root.phone || root.usable < 640px;
    private property <int> columns: max(3, min(10, floor((usable + gap) / max(128px,196px * root.s))));
    private property <length> cw: (usable + gap) / columns - gap;
    private property <length> ch: cw * 1.27 + 46px;
    private property <length> pitch: ch + 34px;
    // Os baixados são linhas largas, em duas colunas quando a janela deixa.
    private property <int> slip-columns: root.usable >= 1100px ? 2 : 1;
    private property <length> slip-w: root.slip-columns == 1 ? min(1080px,usable) : (usable - gap) / 2;
    private property <length> hw: root.phone ? min(560px,max(400px,(root.height - root.caption-h - root.nav-h) * 0.72)) : min(640px,max(300px,(root.height - root.caption-h) * 0.42));
    private property <length> head: root.show-hero ? hw + 26px : root.title-h + (root.both && !root.abreast ? 54px : 0px);
    private property <length> title-h: 96px + 44px * root.s;
    // O seletor de Minha lista cabe ao lado do título ou desce para uma linha dele.
    private property <bool> abreast: root.usable >= 900px;
    private property <length> strip: max(18px,24px * root.s);
    private property <length> recent-h: recent.length > 0 && root.show-hero ? pitch + 22px : 0px;
    private property <bool> working: root.mine && root.view != 1 && root.job != "";
    // Espaço para a etiqueta que abre o bloco seguinte.
    private property <length> lead: root.strip * 1.62 + 30px;
    private property <length> job-h: root.working ? 158px + root.lead : 0px;
    private property <length> slips-y: head + job-h + (root.working ? 0px : 40px);
    private property <length> slips-h: ceil(root.slips / root.slip-columns) * 138px;
    private property <length> tiles-y: root.slips > 0 ? slips-y + slips-h + (root.tiles > 0 ? root.lead : 0px) : head + recent-h + job-h;
    private property <length> footer-h: job != "" && (!root.working || root.notice != "") ? 62px : notice != "" ? 38px : 0px;

    // Win32 HTCLIENT, HTCAPTION, HTSYSMENU, HTMAXBUTTON in Slint logical pixels.
    public function hit-test(px:float,py:float) -> int {
        if (py * 1px >= root.caption-h) {return 1;}
        if (px * 1px >= controls.x) {
            if (px * 1px >= controls.x + root.cell && px * 1px < controls.x + 2 * root.cell) {return 9;}
            return 1;
        }
        if (root.playing && (px * 1px < 66px || (root.can-download && px * 1px >= take.x))) {return 1;}
        if (root.free && ((px * 1px >= bar.x && px * 1px < bar.x + bar.width && py * 1px >= bar.y && py * 1px < bar.y + bar.height) ||
            (px * 1px >= sources.x && px * 1px < sources.x + sources.width && py * 1px >= sources.y && py * 1px < sources.y + sources.height))) {return 1;}
        return 2;
    }
    // Em volta de tudo: recebe as setas que o item com foco não usou.
    keys := FocusScope {
    focus-on-click:false;focus-on-tab-navigation:false;
    capture-key-pressed(e)=>{return root.steer(e.text,true) ? accept : reject;}
    key-pressed(e)=>{return root.steer(e.text,false) ? accept : reject;}
    Image {visible:!root.playing;width:100%;height:100%;source:@image-url("../assets/locadora/fundo.jpg");image-fit:cover;}

    scroller := ScrollView {visible:!root.playing && root.panel == "";
        x:root.rail;y:root.caption-h;width:parent.width - root.rail;height:parent.height - root.caption-h - root.footer-h - root.nav-h;
        horizontal-scrollbar-policy:always-off;content-width:self.visible-width;
        content-height:max(self.visible-height,root.tiles-y + ceil(root.tiles / root.columns) * root.pitch + 14px);
        // Fundo escuro da estante, atrás das fitas.
        if root.entries.length > 0 && root.show-hero: Rectangle {y:root.hw;height:scroller.content-height - self.y;background:Skin.pit;
            Rectangle {height:70px;y:0;background:@linear-gradient(180deg,#000000c0,#00000000);}
            Rectangle {x:0;width:12px;background:@linear-gradient(90deg,#26231f,#0b0c0d);}
            Rectangle {x:parent.width - 12px;width:12px;background:@linear-gradient(270deg,#26231f,#0b0c0d);}
        }
        // O destaque é uma cena só: o filme some no escuro onde o texto começa.
        hero := Rectangle {
            visible:root.show-hero;x:0;y:0;width:parent.width;height:root.hw;clip:true;background:#060708;
            private property <length> left:root.pad;
            // A cena fica um pouco maior que o quadro e desliza com a inclinação.
            private property <length> slack:Device.touch ? 16px : 0px;
            private property <length> drift-x:root.motion ? -self.slack * root.tilt-x : 0px;
            private property <length> drift-y:root.motion ? self.slack * root.tilt-y : 0px;
            animate drift-x, drift-y {duration:120ms;}
            // Na janela pequena a ordem fica ao lado do título, que então estreita.
            private property <length> column:root.phone ? self.width - 2 * root.pad : min(620px * root.s + 60px,self.width * 0.52,self.width - 2 * root.pad - (root.snug && root.section != 0 ? 206px : 0px));
            private property <length> big:root.phone ? 42px : min(104px,max(48px,92px * root.s));
            // Letra grande em duas linhas só quando ainda sobra lugar para a nota e a sinopse.
            private property <bool> tight:root.long-title || (probe.preferred-width > self.column && words.height < 2.5 * self.big + 90px);
            probe := Text {visible:false;text:root.title-text;font-family:Skin.title;font-weight:700;font-size:hero.big;}
            Rectangle {
                x:hero.width < 620px ? 0px : parent.width * 0.23;y:0;width:parent.width - self.x;height:parent.height * (root.phone ? 0.68 : 1);clip:true;
                Image {x:hero.drift-x - hero.slack;y:hero.drift-y - hero.slack;width:parent.width + 2 * hero.slack;height:parent.height + 2 * hero.slack;source:root.previous-art;image-fit:cover;}
                Image {x:hero.drift-x - hero.slack;y:hero.drift-y - hero.slack;width:parent.width + 2 * hero.slack;height:parent.height + 2 * hero.slack;source:root.artwork;image-fit:cover;
                    opacity:root.show-art ? 1 : 0;animate opacity {duration:root.motion && root.show-art ? 340ms : 0ms;easing:ease-out;}}
                Rectangle {visible:!root.phone;width:100%;background:hero.width < 620px ? @linear-gradient(90deg,#060708,#060708e0 34%,#06070878 62%,#06070800) : @linear-gradient(90deg,#060708,#060708f0 14%,#0607089c 34%,#0607081a 60%,#06070800);}
                Rectangle {y:parent.height * (root.phone ? 0.3 : 0.62);height:parent.height - self.y + 1px;background:@linear-gradient(180deg,#06070800,#060708d8 82%,#060708);}
            }
            words := VerticalLayout {
                x:hero.left;y:root.phone ? hero.height * 0.44 : max(18px,46px * root.s);width:hero.column;height:hero.height - self.y - max(44px,54px * root.s) - hero.foot - 10px;spacing:max(4px,7px * root.s);
                Text {text:root.title-text;font-family:Skin.title;font-weight:700;color:Skin.bone;wrap:word-wrap;overflow:elide;max-lines:2;
                    font-size:!hero.tight ? hero.big : root.phone ? 30px : min(52px,max(29px,50px * root.s));}
                Text {text:root.meta + (root.genres != "" ? "   •   " + root.genres : "");color:Skin.bone;font-size:max(14px,18px * root.s);font-weight:500;overflow:elide;}
                if root.rating != "": Rectangle {height:max(18px,24px * root.s);vertical-stretch:0;accessible-role:text;accessible-label:"Nota " + root.rating + " de 10";
                    for i in 5: Image {x:i * parent.height * 1.12;y:0;width:parent.height;height:self.width;source:@image-url("../assets/star.svg");
                        colorize:i + 0.5 <= root.rating.to-float() / 2 ? Skin.yellow : #5d5a52;}
                    Text {x:5 * parent.height * 1.12 + 8px;height:100%;vertical-alignment:center;text:root.rating;font-family:Skin.tag;font-size:max(15px,19px * root.s);font-weight:700;color:Skin.dust;}
                }
                if root.plot == "": Rectangle {vertical-stretch:1;}
                if root.plot != "": Text {vertical-stretch:1;min-height:0px;vertical-alignment:top;opacity:self.height < self.font-size * 1.15 ? 0 : 1;text:root.plot;color:Skin.bone;font-size:max(14px,18px * root.s);wrap:word-wrap;overflow:elide;max-lines:hero.height > 460px ? 4 : 3;horizontal-stretch:0;max-width:root.phone ? hero.column : max(300px,500px * root.s);}
            }
            private property <length> foot:max(32px,52px * root.s);
            HorizontalLayout {
                x:hero.left - 3px;y:hero.height - hero.foot - self.height;height:max(44px,54px * root.s);spacing:hero.width < 620px ? 7px : 12px;alignment:start;
                main-action := Button {height:parent.height;size:max(18px,24px * root.s);available:root.free && root.show-hero;primary:true;glyph:@image-url("../assets/play.svg");label:root.cta;least:hero.width < 620px ? 128px : max(150px,204px * root.s);tapped=>{root.origin = -2;root.action();}}
                Button {height:parent.height;size:max(17px,22px * root.s);available:root.free && root.show-hero;icon-only:hero.width < 560px;label:root.pinned ? "Na minha lista" : "Minha lista";
                    glyph:root.pinned ? @image-url("../assets/saved.svg") : @image-url("../assets/plus.svg");hush:true;tapped=>{root.pin();}}
                Button {height:parent.height;available:root.free && root.show-hero;icon-only:true;glyph:@image-url("../assets/info.svg");label:"Detalhes";tapped=>{root.origin = -2;root.details(root.feature-index);}}
            }
            if root.entries.length > 1: Rectangle {
                x:parent.width - self.width - (hero.width < 620px ? 12px : 46px * root.s);y:root.phone ? 12px : hero.height - hero.foot - 46px;height:44px;width:hero.width < 620px ? 134px : 166px;
                Rectangle {x:40px;y:6px;width:parent.width - 80px;height:32px;background:#060708b8;}
                Button {x:0;available:root.free && root.show-hero;icon-only:true;glyph:@image-url("../assets/left.svg");label:"Anterior";tapped=>{root.step(-1);}}
                Text {x:44px;width:parent.width - 88px;height:44px;vertical-alignment:center;text:(root.feature-index + 1) + "/" + root.entries.length;color:Skin.bone;font-family:Skin.tag;font-size:20px;horizontal-alignment:center;font-weight:700;}
                Button {x:parent.width - 44px;available:root.free && root.show-hero;icon-only:true;glyph:@image-url("../assets/right.svg");label:"Próximo";tapped=>{root.step(1);}}
            }
        }
        if !root.show-hero: Text {x:root.pad;y:20px;width:root.usable - (root.section == 6 ? (root.slim ? 56px : 200px) : root.mine && !Device.touch && !Device.tv ? (root.usable < 460px ? 56px : 200px) : 0px) - (root.both && root.abreast ? 380px : 0px);height:root.title-h - 58px;vertical-alignment:center;text:root.heading;
            color:Skin.bone;font-family:Skin.title;font-weight:700;font-size:root.phone ? 32px : max(38px,60px * root.s);overflow:elide;}
        if root.section == 6:Button {
            x:parent.width - root.pad - self.width;y:20px + (root.title-h - 58px - self.height) / 2;label:"Filtros e páginas";icon-only:root.slim;available:root.free;
            glyph:@image-url("../assets/sources.svg");tapped=>{root.navigate(7);}
        }
        if root.mine && !Device.touch && !Device.tv:Button {
            x:parent.width - root.pad - self.width;y:20px + (root.title-h - 58px - self.height) / 2;label:"Abrir pasta";icon-only:root.usable < 460px;available:root.free;
            glyph:@image-url("../assets/folder.svg");tapped=>{root.folder();}
        }
        if root.both: parts := Pill {
            x:root.abreast ? parent.width - root.pad - self.width - (Device.touch || Device.tv ? 0px : 180px) : root.pad;
            y:root.abreast ? 20px + (root.title-h - 58px - self.height) / 2 : root.title-h - 32px;
            private property <length> each:root.slim ? 60px : (min(372px,root.usable) - 8px) / 3;
            width:3 * self.each + 8px;height:44px;
            HorizontalLayout {x:4px;width:parent.width - 8px;
                Segment {width:parts.each;spoken:"Tudo";label:root.slim ? "" : "Tudo";glyph:@image-url("../assets/grid.svg");available:root.free;selected:root.view == 0;tapped=>{root.turn-to(0);}}
                Segment {width:parts.each;spoken:"Salvos";label:root.slim ? "" : "Salvos";glyph:@image-url("../assets/saved.svg");available:root.free;selected:root.view == 1;tapped=>{root.turn-to(1);}}
                Segment {width:parts.each;spoken:"Baixados";label:root.slim ? "" : "Baixados";glyph:@image-url("../assets/download.svg");available:root.free;selected:root.view == 2;tapped=>{root.turn-to(2);}}
            }
        }
        // Continuar assistindo e a grade usam a mesma prateleira.
        if root.recent-h > 0px:Plank {y:root.hw + 26px + root.ch - 48px;}
        if root.recent-h > 0px:Strip {x:max(4px,root.pad - root.strip * 1.35);y:root.hw - self.height * 0.62;label:"Continuar assistindo";size:root.strip;}
        if root.recent-h > 0px && root.recent.length > root.columns: HorizontalLayout {x:root.pad + root.usable - self.width;y:root.hw - 12px;width:98px;height:40px;spacing:6px;
            Button {height:40px;icon-only:true;available:root.free && root.recent-from > 0;label:"Títulos anteriores";glyph:@image-url("../assets/left.svg");tapped=>{root.recent-from = max(0,root.recent-from - root.columns);}}
            Button {height:40px;icon-only:true;available:root.free && root.recent-from + root.columns < root.recent.length;label:"Mais títulos";glyph:@image-url("../assets/right.svg");tapped=>{root.recent-from += root.columns;}}
        }
        for data[i] in root.recent:Case {property <bool> here:i >= root.recent-from && i < root.recent-from + root.columns;visible:self.here && root.recent-h > 0px;item:data;editable:true;motion:root.motion;available:root.free && self.here;
            width:root.cw;height:root.ch;x:root.pad + (i - root.recent-from) * (root.cw + root.gap);y:root.hw + 26px;
            returning:root.return-to == 1000 + i;tapped=>{root.origin = 1000 + i;root.open-recent(i);}
            inspect=>{root.origin = 1000 + i;root.inspect-recent(i);}
        }
        if root.working: Rectangle {
            x:root.pad;y:root.head - 14px;width:root.usable;height:158px;
            private property <length> start: root.phone ? 92px : 120px;
            private property <length> line: self.width - self.start - (root.phone ? 14px : 140px);
            if root.job-action == "Pausar": Glow {x:3px;y:3px;width:parent.width - 6px;height:parent.height - 6px;k:0.6;strength:0.5;}
            Plate {width:100%;height:100%;k:0.5;base:#0c0e0e;art:@image-url("../assets/locadora/linha.png", nine-slice(26));}
            Rectangle {border-radius:7px;border-width:2px;border-color:root.job-action == "Pausar" ? Skin.yellow : #6d6353;}
            Image {x:14px;y:(parent.height - self.height)/2;width:root.phone ? 66px : 87px;height:root.phone ? 99px : 130px;image-fit:cover;source:root.job-art.width > 0 ? root.job-art : @image-url("../assets/locadora/capa-reserva.jpg");}
            Text {x:parent.start;y:root.phone ? 10px : 16px;width:parent.line;height:24px;text:root.job-title == "" ? "Transferência" : root.job-title;overflow:elide;color:Skin.bone;font-size:17px;font-weight:700;vertical-alignment:center;}
            Text {x:parent.start;y:root.phone ? 34px : 42px;width:parent.line;height:root.phone ? 36px : 20px;text:root.job-detail != "" ? root.job-detail : root.job;overflow:elide;wrap:root.phone ? word-wrap : no-wrap;color:Skin.dust;font-size:root.phone ? 13px : 14px;vertical-alignment:center;}
            if root.job-value >= 0: Text {x:parent.width - self.width - 18px;y:root.phone ? 98px : 16px;width:root.phone ? 72px : 112px;height:44px;horizontal-alignment:right;vertical-alignment:center;text:root.job-value + "%";font-family:Skin.tag;font-size:root.phone ? 29px : 36px;font-weight:700;color:Skin.yellow;}
            Rectangle {x:parent.start;y:root.phone ? 76px : 72px;width:parent.width - self.x - 18px;height:8px;border-radius:4px;background:#ffffff26;
                Rectangle {x:0;border-radius:4px;background:Skin.teal;width:parent.width * max(0,root.job-value) / 100;}}
            if root.job-action != "": Button {x:parent.start;y:98px;label:root.job-action;available:root.free;primary:root.job-action != "Pausar";
                glyph:root.job-action == "Pausar" ? @image-url("../assets/pause.svg") : @image-url("../assets/play.svg");tapped=>{root.transfer();}}
        }
        for r in min(300,ceil(root.tiles / root.columns)): Rectangle {
            y:root.tiles-y + r * root.pitch;height:root.ch;
            if self.y + scroller.content-y > -2 * root.ch && self.y + scroller.content-y < scroller.visible-height + root.ch: Plank {y:root.ch - 48px;}
        }
        // Uma lista de um item só: com o rótulo novo a fita nasce de novo, no tamanho certo.
        // Trocar o texto de uma fita pronta deixaria a largura do rótulo anterior.
        for tag in root.slips > 0 ? [Device.here + " (" + root.files + ")"] : []: Strip {x:max(4px,root.pad - root.strip * 1.35);y:root.slips-y - 26px - self.height * 0.62;size:root.strip;limit:root.usable;
            label:tag;}
        for tag in root.entries.length > 0 && (root.show-hero || (root.tiles > 0 && (root.slips > 0 || root.working)))
            ? [root.mine ? "Para ver depois (" + root.tiles + ")" : root.heading] : []: Strip {x:max(4px,root.pad - root.strip * 1.35);y:root.tiles-y - 26px - self.height * 0.62;size:root.strip;limit:root.usable;
            label:tag;}
        // Ordem, gênero e sorteio das telas Filmes e Séries.
        if (root.section == 1 || root.section == 2 || root.section == 8) && root.show-hero: shop := Rectangle {
            x:root.pad;y:root.tiles-y - 56px;width:root.usable;height:44px;
            private property <length> each:root.snug ? 0px : min(250px,(self.width - 260px) / 2);
            Button {x:parent.width - 46px;height:44px;icon-only:true;available:root.free;label:"Fita surpresa: sorteia um título";glyph:@image-url("../assets/dice.svg");tapped=>{root.dice();}}
            genre-box := Choice {visible:root.genre-names.length > 1;x:parent.width - 56px - self.width;width:root.snug ? 196px : shop.each;height:44px;available:root.free;glyph:@image-url("../assets/movie.svg");
                model:root.genre-names;current-index:root.genre-index;selected=>{root.browse(root.order-index,self.current-index);}}
            if !root.snug: Choice {x:genre-box.visible ? genre-box.x - self.width - 10px : genre-box.x;width:shop.each;height:44px;available:root.free;glyph:@image-url("../assets/trend.svg");
                model:root.orders;current-index:root.order-index;selected=>{root.browse(self.current-index,root.genre-index);}}
        }
        // Sem largura para os dois, a ordem fica no alto da capa, onde sobra lugar.
        if (root.section == 1 || root.section == 2 || root.section == 8) && root.show-hero && root.snug: Choice {
            x:root.phone ? root.pad : hero.x + hero.width - self.width - root.pad;y:hero.y + 12px;width:196px;height:44px;available:root.free;glyph:@image-url("../assets/trend.svg");
            model:root.orders;current-index:root.order-index;selected=>{root.browse(self.current-index,root.genre-index);}}
        if (root.section == 1 || root.section == 2 || root.section == 8) && root.show-hero && root.by-country: Choice {
            x:root.phone ? root.pad : hero.x + hero.width - self.width - root.pad;y:hero.y + (root.snug ? 64px : 14px);width:root.snug ? 196px : 250px;height:44px;
            available:root.free;glyph:@image-url("../assets/globe.svg");model:root.countries;current-index:root.country-index;selected=>{root.country(self.current-index);}}
        if root.section == 5 && root.searches.length > 0: HorizontalLayout {x:root.pad;y:root.head - 44px;height:34px;width:min(root.usable,self.preferred-width);spacing:8px;
            Text {text:"Buscas recentes";color:Skin.dust;font-size:14px;vertical-alignment:center;}
            for q in root.searches: Button {height:34px;size:15px;available:root.free;label:q;glyph:@image-url("../assets/clock.svg");tapped=>{root.origin = -3;root.search(q);}}
        }
        for data[i] in root.entries:Rectangle {
            property <bool> file:i < root.files;
            property <int> at:self.file ? i : i - root.files;
            width:self.file ? root.slip-w : root.cw;height:self.file ? 124px : root.ch;
            x:root.pad + (self.file ? Math.mod(self.at,root.slip-columns) * (root.slip-w + root.gap) : Math.mod(self.at,root.columns) * (root.cw + root.gap));
            y:self.file ? root.slips-y + floor(self.at / root.slip-columns) * 138px : root.tiles-y + floor(self.at / root.columns) * root.pitch;
            if !self.file && root.tiles > 0 && self.y + scroller.content-y > -2 * root.ch - 32px && self.y + scroller.content-y < scroller.visible-height + root.ch + 16px:Case {
                width:100%;height:100%;item:data;motion:root.motion;available:root.free;editable:true;
                returning:root.return-to == i;tapped=>{root.origin = i;root.select(i);}
                inspect=>{root.origin = i;root.details(i);}
            }
            if self.file && root.slips > 0 && self.y + scroller.content-y > -420px && self.y + scroller.content-y < scroller.visible-height + 300px: Slip {width:100%;height:100%;item:data;motion:root.motion;available:root.free;returning:root.return-to == i;
                tapped=>{root.origin = i;root.select(i);}inspect=>{root.origin = i;root.inspect-file(i);}}
        }
        if root.entries.length == 0 && !root.working:Rectangle {
            private property <bool> waiting:root.searching || (root.trouble == 0 && root.section != 3 && root.section != 5 && root.section != 6);
            private property <length> face:min(300px,max(120px,self.height - 210px));
            y:root.tiles-y - 20px;height:max(330px,scroller.visible-height - self.y);clip:true;
            Rectangle {y:parent.face * 0.02;width:parent.face * 1.9;height:self.width;x:(parent.width - self.width) / 2;background:@radial-gradient(circle,#c8420a66,#7a1c0626 45%,transparent 70%);}
            Image {width:parent.face;height:self.width;x:(parent.width - self.width) / 2 + (root.motion ? 14px * root.tilt-x : 0px);source:@image-url("../assets/locadora/adesivo.png");
                y:12px - (parent.waiting && root.motion ? 7px * abs(sin(360deg * mod(animation-tick(),1.6s) / 1.6s)) : 0px);}
            Strip {x:(parent.width - self.width) / 2;y:parent.face + 10px;size:min(34px,max(22px,34px * root.s));limit:parent.width - 20px;
                label:root.searching ? "Procurando em todo canto…" : root.trouble == 1 ? "A internet morreu." : root.trouble == 2 ? "Nem o capeta achou." : root.section == 3 ? "Nenhuma alma na lista." : root.section == 5 ? "Nem o capeta achou." : root.section == 6 ? "Escolha um catálogo." : "Rebobinando o catálogo…";}
            if root.trouble == 1: Text {x:20px;y:parent.face + 62px;width:parent.width - 40px;height:26px;horizontal-alignment:center;color:Skin.dust;font-size:15px;overflow:elide;text:"Tento de novo sozinho quando ela voltar.";}
            if root.trouble == 1: HorizontalLayout {x:(parent.width - self.preferred-width) / 2;y:parent.face + 100px;width:self.preferred-width;height:46px;spacing:10px;
                Button {height:46px;primary:true;available:root.free;glyph:@image-url("../assets/rewind.svg");label:"Tentar de novo";tapped=>{root.again();}}
                Button {height:46px;available:root.free;glyph:@image-url("../assets/download.svg");label:"Ver baixados";tapped=>{root.navigate(4);}}}
            if root.mine: Text {x:20px;y:parent.face + 70px;width:parent.width - 40px;height:44px;horizontal-alignment:center;vertical-alignment:center;wrap:word-wrap;color:Skin.dust;font-size:15px;overflow:elide;
                text:(Device.touch ? "Segure uma capa para guardar aqui." : "Clique com o botão direito em uma capa para guardar aqui.") + "\nO que você baixar também aparece nesta tela.";}
            if root.mine: Button {x:(parent.width - self.width) / 2;y:parent.face + 126px;height:46px;primary:true;available:root.free;glyph:@image-url("../assets/movie.svg");label:"Explorar filmes";tapped=>{root.navigate(1);}}
        }
    }
    if root.footer-h > 0px && !root.playing && root.panel == "":Rectangle {
        x:root.rail;width:parent.width - root.rail;y:parent.height - self.height - root.nav-h;height:root.footer-h;background:#0a0b0c;
        Rectangle {y:0;height:2px;background:root.job != "" ? #57c7b633 : #2a2722;
            if root.job != "" && root.job-value >= 0: Rectangle {x:0;width:parent.width * root.job-value / 100;background:Skin.teal;}}
        Image {x:root.pad;width:18px;height:18px;colorize:root.job != "" ? Skin.teal : Skin.dust;source:root.job != "" ? @image-url("../assets/download.svg") : @image-url("../assets/clock.svg");}
        Text {x:root.pad + 30px;width:parent.width - self.x - (root.job-action != "" ? root.pad + 140px : 14px);overflow:elide;vertical-alignment:center;
            text:root.notice != "" ? root.notice : root.job;color:root.notice != "" && root.job != "" ? Skin.yellow : Skin.bone;font-weight:root.job != "" ? 700 : 500;font-size:14px;}
        if root.job-action != "":Button {x:parent.width - root.pad - self.width;height:42px;label:root.job-action;available:root.free;primary:root.job-action != "Pausar";
            glyph:root.job-action == "Pausar" ? @image-url("../assets/pause.svg") : @image-url("../assets/play.svg");tapped=>{root.transfer();}}
    }

    // Telas internas: episódios, fontes, detalhes, addons e avisos. A estante continua à vista.
    page := Rectangle {
        visible:root.panel != "";
        private property <image> scene:root.origin >= 1000 ? root.recent[root.origin - 1000].cover : root.origin >= 0 && root.entries.length > root.origin ? root.entries[root.origin].cover : root.artwork;
        private property <bool> lit:(root.picking || root.inspecting) && !root.playing;
        x:root.playing ? 0px : root.rail;y:root.caption-h;width:parent.width - self.x;height:parent.height - self.y - root.nav-h;clip:true;
        Image {width:100%;height:100%;source:@image-url("../assets/locadora/fundo.jpg");image-fit:cover;}
        TouchArea {scroll-event(e)=>{return accept;}}
        if page.lit && !root.inspecting: Banner {x:0;y:0;width:parent.width;height:min(260px,parent.height * 0.42);scene:page.scene;}
        if root.panel != "" && !root.picking && !root.inspecting && !root.playing && root.options.length < 4 && !root.edit-addon: Image {
            width:min(330px,parent.height * 0.42);height:self.width;x:parent.width - self.width - 40px * root.s;y:parent.height - self.height - 34px * root.s;
            source:@image-url("../assets/locadora/adesivo.png");transform-rotation:-5deg;}
        board := Rectangle {
            private property <length> m:root.phone ? 14px : max(20px,root.playing ? (page.width - 860px) / 2 : 44px * root.s);
            x:self.m;width:parent.width - 2 * self.m;y:(1 - root.appear) * 16px;height:parent.height;
            Text {x:4px;y:max(18px,30px * root.s);width:parent.width - (share-button.visible ? 124px : 70px);height:max(46px,64px * root.s);font-size:root.phone ? (root.panel.character-count > 14 ? 23px : 30px) : root.panel.character-count > 26 ? max(28px,40px * root.s) : max(36px,56px * root.s);
                font-family:Skin.title;font-weight:700;text:root.panel;color:Skin.bone;overflow:elide;vertical-alignment:center;}
            share-button := Button {visible:root.inspecting && Device.touch;x:parent.width - 102px;y:dismiss-button.y;icon-only:true;hush:true;height:46px;label:"Indicar para alguém";glyph:@image-url("../assets/share.svg");available:self.visible;tapped=>{root.share(root.detail-index);}}
            dismiss-button := Button {x:parent.width - 48px;y:max(18px,30px * root.s);icon-only:true;hush:true;height:46px;label:"Fechar";glyph:@image-url("../assets/close.svg");available:root.panel != "";tapped=>{root.dismiss();}}
            private property <length> crown:max(18px,30px * root.s) + max(46px,64px * root.s) + 4px;
            picker-wide := Rectangle {
                out property <bool> on:self.width >= 940px;
                private property <bool> sources:root.picking && !root.episode-mode;
                private property <bool> open:self.sources && root.drawer;
                private property <bool> filtered:root.filter-count > 0 || slug.value != "";
                private property <length> side:!self.on ? self.width : self.width >= 1060px ? 330px : 262px;
                private property <string> found:root.results.length + (root.results.length == root.total ? "" : " de " + root.total) + (root.total == 1 ? " resultado" : " resultados");
                visible:root.picking;x:0;y:parent.crown;width:parent.width;height:parent.height - self.y;
                Text {x:4px;y:0;width:parent.width * (root.episode-mode ? 0.7 : 1);height:22px;font-size:15px;text:root.filter-note != "" ? root.filter-note : root.hint == "" ? (root.episode-mode ? "Escolha um episódio para consultar as fontes" : "Escolha uma versão para assistir ou baixar") : root.hint;color:root.filter-note != "" ? Skin.yellow : Skin.dust;overflow:elide;}
                slug := Field {
                    x:0;y:36px;pill:true;width:parent.width - grouping.width - 12px;available:root.picking;search-icon:true;
                    placeholder:root.episode-mode ? "Buscar episódio ou código" : parent.width < 610px ? "Buscar no nome" : "Buscar no nome do arquivo, grupo, codec…";
                    input=>{root.do-filter();}
                }
                grouping := Choice {
                    x:parent.width - self.width;y:36px;height:44px;width:min(parent.width * 0.5,290px);glyph:root.episode-mode ? @image-url("../assets/catalogs.svg") : @image-url("../assets/sources.svg");
                    available:root.picking;model:root.groups;selected=>{root.do-filter();}
                }
                // Primeira faixa: tipo de fonte, menus dos grupos que cabem, português e o painel completo.
                Rectangle {
                    visible:parent.sources;x:0;y:90px;height:44px;width:parent.width;
                    tabs := Pill {
                        visible:root.kinds.length > 1 && parent.width > 480px;x:0;height:100%;width:self.visible ? tab-row.preferred-width + 8px : 0px;
                        tab-row := HorizontalLayout {x:4px;width:self.preferred-width;height:100%;
                            all-tab := Segment {label:"Tudo";glyph:@image-url("../assets/grid.svg");available:tabs.visible && picker-wide.sources;selected:self.free;tapped=>{root.do-mark(-1,2);}
                                private property <bool> free:!(root.kinds.length > 0 && root.kinds[0].state == 1) && !(root.kinds.length > 1 && root.kinds[1].state == 1) && !(root.kinds.length > 2 && root.kinds[2].state == 1);}
                            for kind in root.kinds: Segment {label:kind.label;available:tabs.visible && picker-wide.sources;selected:kind.state == 1;
                                glyph:kind.label == "Torrent" ? @image-url("../assets/magnet.svg") : kind.label == "Navegador" ? @image-url("../assets/external.svg") : @image-url("../assets/play.svg");tapped=>{root.do-mark(kind.id,2);}}
                        }
                    }
                    drops := Pill {
                        private property <length> space:(pt.visible ? pt.x : every.x) - self.x - 10px;
                        private property <int> fit:min(root.bar-groups.length,max(0,floor((self.space - 8px) / 134px)));
                        private property <length> each:min(156px,(self.space - 8px) / max(1,self.fit));
                        visible:self.fit > 0;x:tabs.visible ? tabs.width + 10px : 0px;height:100%;width:self.each * self.fit + 8px;
                        for i in drops.fit: Segment {
                            private property <FilterGroup> group:root.bar-groups[i];
                            x:4px + i * drops.each;width:drops.each;menu:true;glyph:Marks.glyph(self.group.icon);label:self.group.picked == "" ? self.group.title : self.group.picked;
                            spoken:"Filtrar por " + self.group.title;selected:self.group.picked != "";available:drops.visible && picker-wide.sources;
                            tapped=>{root.menu-group = i;root.menu-at = max(0px,min(drops.x + self.x,picker-wide.width - 348px));group-menu.show();}
                            if i > 0: Rectangle {x:0;width:1px;height:20px;background:#4a443a;}
                        }
                    }
                    pt := Switch {visible:root.portuguese.id >= 0 && parent.width > 720px;x:every.x - self.width - 10px;height:100%;label:"Em português";on:root.portuguese.state == 1;motion:root.motion;available:self.visible && picker-wide.sources;tapped=>{root.do-mark(root.portuguese.id,0);}}
                    every := Pill {
                        private property <bool> named:picker-wide.width > 1100px || picker-wide.width < 480px;
                        x:parent.width - self.width;height:100%;width:self.named ? 200px : 48px;
                        Segment {x:4px;width:parent.width - 8px;glyph:@image-url("../assets/filter.svg");spoken:"Todos os filtros";selected:picker-wide.open;available:picker-wide.sources;
                            label:every.named ? "Todos os filtros" : "";tapped=>{root.drawer = !root.drawer;}}
                        if root.filter-count > 0: Rectangle {x:parent.width - 20px;y:-5px;width:max(22px,badge.preferred-width + 12px);height:22px;border-radius:11px;background:Skin.red;
                            badge := Text {text:root.filter-count;font-size:13px;font-weight:700;color:white;horizontal-alignment:center;}}
                    }
                }
                // Um menu só para todos os grupos. Fica aberto para escolher mais de uma opção.
                group-menu := PopupWindow {
                    x:root.menu-at;y:142px;width:348px;height:min(330px,menu-stack.preferred-height + 4px);close-policy:PopupClosePolicy.close-on-click-outside;
                    Rectangle {background:#111315;border-radius:14px;border-width:1.5px;border-color:#6d6353;
                        menu-scroll := ScrollView {x:2px;y:2px;width:parent.width - 4px;height:parent.height - 4px;content-width:self.visible-width;content-height:menu-stack.preferred-height;horizontal-scrollbar-policy:always-off;
                            menu-stack := VerticalLayout {width:menu-scroll.visible-width;padding:14px;spacing:10px;alignment:start;
                                Text {text:Device.pick;font-size:13px;color:Skin.dust;overflow:elide;}
                                FlexboxLayout {spacing:7px;alignment:start;
                                    for option in root.bar-groups[root.menu-group].options: Chip {item:option;available:root.picking;tapped(mode)=>{root.do-mark(option.id,mode);}}
                                }
                            }
                        }
                    }
                }
                // Segunda faixa: etiquetas com contagem que correm para o lado.
                Rectangle {
                    visible:parent.sources;x:0;y:144px;height:36px;width:parent.width;
                    trend := HorizontalLayout {visible:parent.width > 700px;x:4px;height:100%;width:self.visible ? self.preferred-width : 0px;spacing:7px;
                        Image {width:16px;source:@image-url("../assets/trend.svg");colorize:Skin.red;image-fit:contain;}
                        Text {text:"ATALHOS";font-family:Skin.tag;font-size:16px;font-weight:700;letter-spacing:0.8px;color:Skin.dust;vertical-alignment:center;}
                    }
                    chip-row := Flickable {
                        x:trend.visible ? trend.width + 18px : 0px;height:100%;width:max(0px,(wipe.visible ? wipe.x : tally.x) - self.x - 12px);
                        content-width:max(self.width,quick.preferred-width);content-height:self.height;
                        quick := HorizontalLayout {x:0;width:self.preferred-width;spacing:8px;padding-top:1px;padding-bottom:1px;
                            for chip in root.chips: Chip {item:chip;iconic:true;available:picker-wide.sources;tapped(mode)=>{root.do-mark(chip.id,mode);}
                                reached=>{chip-row.content-x = -max(0px,min(self.x - 60px,chip-row.content-width - chip-row.width));}}
                        }
                    }
                    if chip-row.content-x < -2px: Rectangle {x:chip-row.x - 1px;width:64px;background:@linear-gradient(90deg,Skin.wall 30%,Skin.wall.transparentize(1));
                        Pill {x:0;width:34px;height:34px;Segment {width:34px;glyph:@image-url("../assets/left.svg");spoken:"Etiquetas anteriores";available:picker-wide.sources;tapped=>{chip-row.content-x = min(0px,chip-row.content-x + chip-row.width * 0.7);}}}}
                    if chip-row.content-x > chip-row.width - chip-row.content-width + 2px: Rectangle {x:chip-row.x + chip-row.width - 63px;width:64px;background:@linear-gradient(90deg,Skin.wall.transparentize(1),Skin.wall 70%);
                        Pill {x:30px;width:34px;height:34px;Segment {width:34px;glyph:@image-url("../assets/right.svg");spoken:"Mais etiquetas";available:picker-wide.sources;tapped=>{chip-row.content-x = max(chip-row.width - chip-row.content-width,chip-row.content-x - chip-row.width * 0.7);}}}}
                    wipe := Button {visible:picker-wide.filtered;x:tally.x - self.width;height:36px;quiet:true;label:"Limpar";glyph:@image-url("../assets/close.svg");available:self.visible && picker-wide.sources;tapped=>{root.do-clear();}}
                    tally := Text {x:parent.width - self.width - 4px;height:100%;width:self.preferred-width + 6px;text:picker-wide.found;horizontal-alignment:right;vertical-alignment:center;color:Skin.bone;font-family:Skin.tag;font-weight:700;font-size:17px;}
                }
                Text {visible:root.episode-mode;x:parent.width - 170px;y:-8px;height:40px;width:166px;text:parent.found;horizontal-alignment:right;vertical-alignment:center;color:Skin.dust;font-family:Skin.tag;font-weight:700;font-size:17px;}
                result-list := ListView {
                    visible:parent.on || !parent.open;
                    x:-3px;y:root.episode-mode ? 96px : 190px;height:parent.height - self.y - 48px;width:parent.width + 6px - (parent.on && parent.open ? parent.side + 14px : 0px);horizontal-scrollbar-policy:always-off;
                    for row in root.results:ReleaseTile {
                        item:row;available:root.picking && (picker-wide.on || !picker-wide.open);wide:result-list.visible-width > 610px;motion:root.motion;episode:root.episode-mode;
                        width:result-list.visible-width;
                        tapped=>{root.choose(row.original,root.dialog-id);}marked=>{root.seen-card(-1 - row.original);}pictured=>{root.picture(row.original);}
                    }
                }
                if root.results.length == 0 && result-list.visible: Image {x:result-list.x + (result-list.width - self.width) / 2;y:result-list.y + 10px;width:min(210px,result-list.height * 0.42);height:self.width;source:@image-url("../assets/locadora/adesivo.png");}
                if root.results.length == 0 && result-list.visible: Strip {x:result-list.x + (result-list.width - self.width) / 2;y:result-list.y + min(210px,result-list.height * 0.42) + 20px;size:24px;limit:result-list.width;label:"Nem o capeta achou essa versão.";}
                if root.results.length == 0 && result-list.visible && picker-wide.filtered: Button {x:result-list.x + (result-list.width - self.width) / 2;y:result-list.y + min(210px,result-list.height * 0.42) + 70px;primary:true;available:root.picking;label:root.filter-count > 0 ? "Limpar filtros" : "Limpar busca";glyph:@image-url("../assets/close.svg");tapped=>{root.do-clear();}}
                filter-box := Rectangle {
                    visible:parent.open;x:parent.width - self.width;y:result-list.y;width:parent.side;height:parent.height - self.y - 48px;
                    Plate {width:100%;height:100%;k:0.5;base:#0d0f0f;art:@image-url("../assets/locadora/painel.png", nine-slice(44));}
                    filter-list := ScrollView {
                        x:16px;y:16px;width:parent.width - 24px;height:parent.height - 30px;horizontal-scrollbar-policy:always-off;
                        content-width:self.visible-width;content-height:stack.preferred-height;
                        stack := VerticalLayout {
                            width:filter-list.visible-width;alignment:start;spacing:16px;padding-right:10px;padding-bottom:6px;
                            Text {text:Device.pick;wrap:word-wrap;font-size:13px;color:Skin.dust;}
                            for group in root.filters: block := VerticalLayout {
                                spacing:8px;alignment:start;
                                HorizontalLayout {height:20px;spacing:8px;alignment:start;
                                    Image {width:16px;image-fit:contain;source:Marks.glyph(group.icon);colorize:Marks.tint(group.icon);}
                                    Text {text:group.title;font-family:Skin.tag;font-size:18px;font-weight:700;color:Skin.bone;vertical-alignment:center;}}
                                FlexboxLayout {spacing:7px;alignment:start;
                                    for option in group.options: Chip {item:option;available:filter-box.visible;tapped(mode)=>{root.do-mark(option.id,mode);}
                                        reached=>{
                                            if(block.y < -filter-list.content-y || block.y + block.height > filter-list.visible-height - filter-list.content-y){
                                                filter-list.content-y = -max(0px,min(block.y,filter-list.content-height - filter-list.visible-height));}}}
                                }
                            }
                        }
                    }
                }
                Text {visible:parent.on || !parent.open;x:4px;y:parent.height - 44px;width:parent.width - 150px;height:40px;text:root.episode-mode ? (Device.touch ? "Toque para ver as fontes. Segure para marcar como visto." : "Selecione para ver as fontes. Botão direito marca como visto.") : Device.touch ? "Assistir ou baixar" : "Pré-download disponível para torrents";vertical-alignment:center;color:Skin.dust;font-size:13.5px;overflow:elide;}
                if !picker-wide.on && picker-wide.open: Button {x:0;y:parent.height - 44px;height:42px;primary:true;available:root.picking;glyph:@image-url("../assets/right.svg");label:"Ver " + picker-wide.found;tapped=>{root.drawer = false;}}
                Button {x:parent.width - self.width;y:parent.height - 44px;height:40px;quiet:true;available:root.picking;glyph:@image-url("../assets/addon.svg");label:"Addons";tapped=>{root.manage();}}
            }
            Rectangle {
                visible:root.inspecting;x:0;y:parent.crown;width:parent.width;height:parent.height - self.y - 26px;
                private property <length> art-w:min(parent.width * 0.34,(self.height - 6px) / 1.37);
                Image {x:parent.art-w * 0.095;y:parent.art-w * 0.016;width:parent.art-w * 0.885;height:parent.art-w * 1.337;image-fit:cover;source:root.detail-image;}
                Image {x:0;y:0;width:parent.art-w;height:parent.art-w * 1.37;image-fit:fill;source:@image-url("../assets/locadora/estojo.png");}
                Text {y:0;x:parent.art-w + 34px;width:parent.width - self.x;height:24px;color:Skin.yellow;font-weight:700;font-family:Skin.tag;font-size:19px;text:root.hint;overflow:elide;}
                details-scroll := ScrollView {x:parent.art-w + 34px;y:38px;width:parent.width - self.x;height:parent.height - self.y - 66px;content-width:self.visible-width;content-height:details-text.preferred-height;
                    details-text := Text {width:min(720px,parent.width - 14px);x:0;y:0;wrap:word-wrap;vertical-alignment:top;font-size:16px;color:Skin.bone;text:root.detail-info + (root.detail-info != "" ? "\n\n" : "") + root.detail-plot;}}
                details-play := Button {x:root.phone ? 0px : parent.art-w + 30px;y:parent.height - 52px;height:50px;size:20px;available:root.inspecting;primary:true;glyph:@image-url("../assets/play.svg");label:root.detail-action;tapped=>{root.select(root.detail-index);}}
                private property <bool> tight:parent.width - details-play.x - details-play.width < 400px;
                keep := Button {x:details-play.x + details-play.width + 12px;y:details-play.y;height:50px;size:20px;icon-only:parent.tight;available:root.inspecting;hush:true;
                    private property <bool> kept:root.entries[root.detail-index].saved;
                    label:self.kept ? "Na minha lista" : "Minha lista";glyph:self.kept ? @image-url("../assets/saved.svg") : @image-url("../assets/plus.svg");tapped=>{root.pin-card(root.detail-index);}}
                if root.detail-action == "Ver fontes": Button {x:keep.x + keep.width + 12px;y:details-play.y;height:50px;size:20px;icon-only:parent.tight;available:root.inspecting;selected:root.entries[root.detail-index].seen;
                    label:root.entries[root.detail-index].seen ? "Já vi" : "Marcar como visto";glyph:@image-url("../assets/check.svg");tapped=>{root.seen-card(root.detail-index);}}
            }
            Rectangle {
                visible:root.panel != "" && !root.picking && !root.inspecting;x:0;y:parent.crown;width:min(980px,parent.width);height:parent.height - self.y;
                Text {x:4px;y:0;height:44px;vertical-alignment:top;width:parent.width - 8px;wrap:word-wrap;overflow:elide;text:root.hint;color:Skin.dust;font-size:16px;}
                HorizontalLayout {
                    visible:root.edit-addon;x:0;y:54px;width:parent.width;height:46px;spacing:12px;
                    address := Field {height:46px;horizontal-stretch:1;available:root.edit-addon;value<=>root.manifest;placeholder:root.filtering ? "Digite o valor do filtro" : "Colar endereço do addon";submitted(value)=>{root.save-addon(value);}}
                    Button {height:46px;size:19px;available:root.edit-addon;label:root.filtering ? "Aplicar" : "Adicionar";primary:true;glyph:@image-url("../assets/plus.svg");tapped=>{root.save-addon(root.manifest);}}
                }
                menu := ScrollView {
                    visible:root.options.length > 0;x:0;y:root.edit-addon ? 116px : 54px;width:parent.width;height:max(0px,parent.height - self.y - 18px);
                    content-width:self.visible-width;horizontal-scrollbar-policy:always-off;
                    VerticalLayout {spacing:9px;alignment:start;
                        for label[i] in root.options:VerticalLayout {spacing:9px;
                            if i < root.option-heads.length && root.option-heads[i] != "": Rectangle {height:52px;Strip {x:0;y:12px;size:21px;label:root.option-heads[i];}}
                            if i == root.installed-from: Rectangle {height:52px;Strip {x:0;y:12px;size:21px;label:"Instalados (" + root.installed-count + ")";}}
                            Button {width:menu.visible-width - 10px;height:52px;menu-row:true;label:label;value:i < root.option-values.length ? root.option-values[i] : "";wanted:i == root.focus-row;tapped=>{root.choose(i,root.dialog-id);}
                            glyph:root.option-icons[i] == 8 ? @image-url("../assets/catalogs.svg") :
                                root.option-icons[i] == 9 ? @image-url("../assets/star.svg") :
                                root.option-icons[i] == 10 ? @image-url("../assets/search.svg") :
                                root.option-icons[i] == 11 ? @image-url("../assets/profile.svg") :
                                root.option-icons[i] == 12 ? @image-url("../assets/external.svg") :
                                root.option-icons[i] == 13 ? @image-url("../assets/gear.svg") : root.option-icons[i] == 14 ? @image-url("../assets/check.svg") : root.option-icons[i] == 15 ? @image-url("../assets/bell.svg") :
                                root.option-icons[i] == 16 ? @image-url("../assets/volume.svg") : root.option-icons[i] == 17 ? @image-url("../assets/next.svg") : root.option-icons[i] == 18 ? @image-url("../assets/screen.svg") :
                                root.option-icons[i] == 19 ? @image-url("../assets/info.svg") : root.option-icons[i] == 20 ? @image-url("../assets/phone.svg") : root.option-icons[i] == 21 ? @image-url("../assets/lock.svg") :
                                root.option-icons[i] == 7 ? @image-url("../assets/subs.svg") : root.option-icons[i] == 1 ? @image-url("../assets/download.svg") :
                                root.option-icons[i] == 2 ? @image-url("../assets/trash.svg") :
                                root.option-icons[i] == 3 ? @image-url("../assets/addon.svg") :
                                root.option-icons[i] == 4 ? @image-url("../assets/folder.svg") :
                                root.option-icons[i] == 5 ? @image-url("../assets/close.svg") :
                                root.option-icons[i] == 6 ? @image-url("../assets/left.svg") : @image-url("../assets/play.svg");
                            }
                        }
                    }
                }
            }
        }
        // Um véu que some custa um retângulo. Opacidade no quadro inteiro redesenharia tudo numa camada.
        if root.appear < 1: Rectangle {background:Skin.wall.transparentize(0.2 + 0.8 * root.appear);}
    }

    // Estante de fitas, adesivo e videocassete.
    shelf := Rectangle {
        visible:!root.playing && !root.phone;x:0;y:root.caption-h;width:root.rail;height:parent.height - root.caption-h - root.chin;
        private property <length> slot:max(41px,min(70px * root.q,(self.height - 40px) / 6 - 8px));
        // Animes é a seção 8 e fica logo abaixo de Séries. Ajustes é a 9.
        private property <[int]> pages:[0,1,2,8,3,9];
        // Com um download em andamento, o balde da lista engole a seta.
        private property <[int]> faces:[0,1,2,3,root.job-action == "Pausar" ? 5 : 4,6];
        private property <int> hot:-1;
        private property <length> box-h:62px * root.q + 6 * self.slot + 26px * root.q;
        private property <length> keys:max(42px,62px * root.q);
        private property <length> deck-h:self.keys + (root.q < 0.6 ? 58px : 98px * root.q + 8px);
        private property <length> spare:self.height - self.box-h - self.deck-h;
        private property <bool> has-deck:self.spare > -4px;
        Rectangle {x:parent.width - 1px;width:1px;background:#000000;}
        Plate {x:8px * root.q;y:0;width:parent.width - 14px * root.q;height:shelf.box-h;k:0.5;art:@image-url("../assets/locadora/estante.png", nine-slice(34));}
        Rectangle {x:parent.width * 0.42;y:4px;width:parent.width * 0.6;height:shelf.box-h * 0.6;background:@radial-gradient(circle,#7fe9ff30,#7fe9ff0c 45%,transparent 70%);}
        Image {x:parent.width * 0.55;y:14px * root.q;width:196px * root.q;height:25px * root.q;image-fit:fill;source:@image-url("../assets/locadora/tubo.png");transform-rotation:4deg;}
        for name[i] in ["Início","Filmes","Séries","Animes","Minha lista","Ajustes"]: Tape {
            property <int> target:shelf.pages[i];
            label:name;mascot:shelf.faces[i];selected:root.spot == self.target;returning:self.target == 9 && root.return-to == -5;available:!root.playing && !root.phone;motion:root.motion;
            x:28px * root.q;y:50px * root.q + i * shelf.slot;width:parent.width - 56px * root.q;height:shelf.slot;
            tapped=>{root.go(self.target);}
            changed hovered => {if(self.hovered){shelf.hot = i;}else if(shelf.hot == i){shelf.hot = -1;}}
        }
        for name[i] in ["Início","Filmes","Séries","Animes","Minha lista","Ajustes"]: Tape {
            front:true;lit:shelf.hot == i;label:name;mascot:shelf.faces[i];selected:root.spot == shelf.pages[i];available:false;motion:root.motion;accessible-role:none;
            x:28px * root.q;y:50px * root.q + i * shelf.slot;width:parent.width - 56px * root.q;height:shelf.slot;
        }
        if shelf.has-deck && shelf.spare > 96px * root.q + 20px: Plate {
            x:8px * root.q;y:shelf.box-h + 4px;width:parent.width - 14px * root.q;height:shelf.spare - 8px;k:0.5;base:#0d0f0f;art:@image-url("../assets/locadora/painel.png", nine-slice(44));
            Image {height:min(230px * root.q,parent.height - 14px);width:self.height;x:(parent.width - self.width) / 2;y:(parent.height - self.height) / 2;source:@image-url("../assets/locadora/adesivo.png");image-fit:contain;}
        }
        if shelf.has-deck: deck := Plate {
            x:8px * root.q;y:shelf.height - shelf.deck-h;width:parent.width - 14px * root.q;height:shelf.deck-h - 4px;k:0.5;base:#0d0f0f;art:@image-url("../assets/locadora/painel.png", nine-slice(44));
            private property <length> m:14px * root.q + 4px;
            private property <length> led-h:root.q < 0.6 ? 30px : 46px * root.q;
            private property <length> key-w:(self.width - 2 * self.m - 12px) / 4.7;
            led := Rectangle {
                x:parent.m;y:parent.m;width:parent.width - 2 * parent.m;height:parent.led-h;
                Image {width:100%;height:100%;image-fit:fill;source:@image-url("../assets/locadora/visor.png");}
                private property <length> dh:self.height * 0.44;
                private property <length> dw:self.dh * 0.56;
                private property <length> x0:self.width * 0.09;
                private property <int> value:root.job-value >= 0 ? root.job-value : root.clock;
                private property <bool> clocked:root.job-value < 0;
                accessible-role:text;accessible-label:self.clocked ? "Relógio" : "Download em " + root.job-value + " por cento";
                for i in 4: Digit {height:led.dh;width:led.dw;x:led.x0 + i * led.dw * 1.42 + (i > 1 ? led.dw * 0.55 : 0px);y:(led.height - led.dh) / 2;
                    v:led.clocked || i == 3 || (i == 2 && led.value >= 10) || (i == 1 && led.value >= 100) ? floor(Math.mod(led.value / (i == 0 ? 1000 : i == 1 ? 100 : i == 2 ? 10 : 1),10)) : -1;}
                if led.clocked: Rectangle {x:led.x0 + led.dw * 2.88;y:led.height / 2 - led.dh * 0.26;width:led.dh * 0.13;height:self.width;background:#ff2b34;}
                if led.clocked: Rectangle {x:led.x0 + led.dw * 2.88;y:led.height / 2 + led.dh * 0.14;width:led.dh * 0.13;height:self.width;background:#ff2b34;}
                if !led.clocked: Text {x:led.x0 + led.dw * 6.5;height:100%;vertical-alignment:center;text:"%";color:#ff2b34;font-family:Skin.tag;font-weight:700;font-size:led.dh * 1.1;}
                voice := Rectangle {
                    x:vhs.x - self.width - 2px;width:max(26px,parent.height * 0.8);height:parent.height;
                    accessible-role:button;accessible-label:"Sons da interface: " + (root.sound == 0 ? "mudo" : root.sound == 1 ? "baixo" : "normal");accessible-action-default=>{root.cycle-sound();}
                    Image {width:max(15px,led.dh * 0.95);height:self.width;colorize:voice-hit.has-hover ? Skin.yellow : root.sound == 0 ? #ff2b3470 : #ff2b34;
                        source:root.sound == 0 ? @image-url("../assets/mute.svg") : root.sound == 1 ? @image-url("../assets/volume-low.svg") : @image-url("../assets/volume.svg");}
                    if voice-key.has-focus: Rectangle {y:4px;height:parent.height - 8px;border-radius:5px;border-width:2px;border-color:Skin.ring;}
                    voice-key := FocusScope {key-pressed(e)=>{if(e.text == Key.Return || e.text == " "){root.cycle-sound();return accept;}return reject;}}
                    voice-hit := TouchArea {mouse-cursor:pointer;clicked=>{root.cycle-sound();}}
                }
                vhs := Rectangle {x:parent.width * 0.955 - self.width;width:self.height * 1.75;height:parent.height * 0.52;border-radius:3px;border-width:1.5px;border-color:Skin.dust;
                    Text {text:"VHS";color:Skin.bone;font-family:Skin.tag;font-weight:700;font-size:parent.height * 0.72;horizontal-alignment:center;}}
            }
            Rectangle {visible:root.q >= 0.6;width:8px * root.q + 1px;height:self.width;border-radius:self.width / 2;x:deck.m + 1.5 * deck.key-w + 4px + (deck.width - 2 * deck.m - 12px - 3 * deck.key-w) / 2 - deck.key-w / 2 - self.width / 2;y:led.y + led.height + 9px * root.q;
                background:root.job-action == "Pausar" ? #ff2b34 : #5a1216;drop-shadow-blur:root.job-action == "Pausar" ? 9px : 0px;drop-shadow-color:#ff2b34;}
            HorizontalLayout {
                x:parent.m;y:parent.height - parent.m - shelf.keys;width:parent.width - 2 * parent.m;height:shelf.keys;spacing:4px;
                DeckKey {width:deck.key-w;glyph:@image-url("../assets/deck-back.svg");label:root.show-hero ? "Destaque anterior" : "Subir a prateleira";available:root.free;tapped=>{root.wind(-1);}}
                DeckKey {horizontal-stretch:1;play:true;glyph:@image-url("../assets/play.svg");available:root.free && root.entries.length + root.recent.length > 0;
                    label:root.recent.length > 0 ? "Continuar " + root.recent[0].title : "Assistir";tapped=>{root.press-play();}}
                DeckKey {width:deck.key-w;glyph:root.job-action == "Retomar" ? @image-url("../assets/download.svg") : @image-url("../assets/pause.svg");label:root.job-action == "Retomar" ? "Retomar download" : "Pausar download";
                    available:root.free && root.job-action != "";tapped=>{root.transfer();}}
                DeckKey {width:deck.key-w;glyph:@image-url("../assets/deck-next.svg");label:root.show-hero ? "Próximo destaque" : "Descer a prateleira";available:root.free;tapped=>{root.wind(1);}}
            }
        }
    }

    Rectangle {
        x:0;y:0;height:root.caption-h;background:root.playing ? Skin.pit : transparent;
        if !root.playing: Rectangle {background:@linear-gradient(180deg,#1f222480,#0b0c0d90);}
        if !root.playing: Plate {y:parent.height - 7px;height:7px;width:100%;k:7px / 52px;art:@image-url("../assets/locadora/prateleira.png", nine-slice(10 46));}
        // O balde e o nome andam juntos e ficam centrados na coluna das fitas.
        mark := Mascot {
            visible:!root.playing;height:logo.height + 6px;width:self.height;kind:7;motion:root.motion;every:30s;
            x:max(8px,(root.rail - self.width - logo.width - 4px) / 2);y:logo.y - 2px;
            property <int> spot:root.spot;
            changed spot => {self.spin();}
            init => {self.spin();}
        }
        logo := Image {visible:!root.playing;x:mark.x + mark.width + 4px;height:root.phone ? (root.width < 380px ? 36px : 44px) : min(root.caption-h - root.notch - 10px,62px * root.s + 4px);width:self.height * 3.777;y:root.notch + (root.phone ? 5px : (root.caption-h - root.notch - self.height) / 2 - 2px);source:@image-url("../assets/locadora/letreiro.svg");image-fit:contain;}
        if root.playing:Button {x:13px;icon-only:true;height:42px;glyph:@image-url("../assets/back.svg");label:"Voltar ao catálogo";tapped=>{root.control("back",0);}}
        if root.playing:Text {x:67px;width:take.x - 85px;overflow:elide;text:root.now-playing;color:Skin.bone;font-size:16px;font-weight:700;}
        take := Button {visible:root.playing && root.can-download;available:self.visible && root.download-enabled;
            x:controls.x - self.width - 16px;height:42px;glyph:@image-url("../assets/download.svg");
            selected:root.offline-label != "Baixar";label:root.offline-label;tapped=>{root.control("download",0);}}
        bar := Field {visible:!root.playing;height:max(42px,46px * root.s);size:max(15px,18px * root.s);
            x:root.phone ? 12px : max(logo.x + logo.width + 16px,(parent.width - self.width) / 2);y:root.notch + (root.phone ? 54px : (root.caption-h - root.notch - 3px - self.height) / 2);
            width:root.phone ? parent.width - 24px : max(120px,min(680px * root.s,sources.x - logo.x - logo.width - 32px));
            shortcut:true;available:root.free;placeholder:self.width < 205px ? "Buscar" : self.width < 300px ? "Buscar ou colar magnet" : Device.touch ? "Buscar ou colar magnet" : "Buscar filmes, séries ou colar magnet";
            voice:Device.voice;listen=>{root.listen();}
            value <=> root.query; submitted(q)=>{root.origin = -3;root.search(q);}
        }
        sources := Button {visible:!root.playing;height:max(42px,46px * root.s);size:max(16px,20px * root.s);icon-only:root.width < 820px;y:root.notch + (root.phone ? 5px : (root.caption-h - root.notch - 3px - self.height) / 2);
            x:(root.integrated ? controls.x : parent.width) - self.width - (root.phone ? 12px : root.width < 820px ? 8px : 30px * root.s);available:root.free;
            glyph:@image-url("../assets/addon.svg");label:"Addons";tapped=>{root.origin = -1;root.manage();}
        }
        controls := Rectangle {
            visible:root.integrated;x:parent.width - 3 * root.cell - 6px;width:3 * root.cell + 6px;
            for i in 3:CaptionButton {kind:i;width:root.cell;height:root.caption-h - 3px;y:0;x:i * root.cell;zoomed:root.zoomed;hover:i == 1 && (root.max-hover || root.max-pressed);clicked=>{root.window-command(i);}}
        }
    }

    if root.phone && !root.playing: Rectangle {
        x:0;y:parent.height - self.height;height:root.nav-h;background:#0a0b0c;
        Plate {y:-5px;height:7px;width:100%;k:7px / 52px;art:@image-url("../assets/locadora/prateleira.png", nine-slice(10 46));}
        TouchArea {}
        HorizontalLayout {height:58px;y:2px;
            Tab {mascot:0;label:"Início";selected:root.spot == 0;motion:root.motion;tapped=>{root.go(0);}}
            Tab {mascot:1;label:"Filmes";selected:root.spot == 1;motion:root.motion;tapped=>{root.go(1);}}
            Tab {mascot:2;label:"Séries";selected:root.spot == 2;motion:root.motion;tapped=>{root.go(2);}}
            Tab {mascot:3;label:"Animes";selected:root.spot == 8;motion:root.motion;tapped=>{root.go(8);}}
            Tab {mascot:root.job-action == "Pausar" ? 5 : 4;label:"Lista";selected:root.spot == 3;motion:root.motion;tapped=>{root.go(3);}}
            Tab {mascot:6;label:"Ajustes";selected:root.spot == 9;motion:root.motion;tapped=>{root.go(9);}}
        }
    }

    if root.playing && root.panel == "":Rectangle {
        x:0;y:root.cinema ? 0px : root.caption-h;height:parent.height - self.y;background:#050506;
        if !root.ready || root.external:Image {width:190px;height:190px;y:parent.height / 2 - 170px;source:@image-url("../assets/locadora/adesivo.png");image-fit:contain;
            transform-rotation:root.motion ? 4deg * sin(360deg * mod(animation-tick(),1.8s) / 1.8s) : 0deg;}
        if !root.ready || root.external:Strip {x:(parent.width - self.width) / 2;y:parent.height / 2 + 34px;size:26px;label:root.external ? "Passando em outra tela…" : "Rebobinando a fita…";}
        if root.ready && root.embedded:Image {x:0;y:0;width:root.film-width;height:root.film-height;source:root.film;image-fit:fill;
            TouchArea {clicked=>{root.control("pause",0);}double-clicked=>{root.control("fullscreen",0);}
                mouse-cursor:root.cinema && !root.controls-visible ? none : default;}
        }
        if root.controls-visible && !root.external:bay := Rectangle {
            x:0;y:parent.height - 94px;height:94px;background:Skin.pit;
            Rectangle {y:0;height:1px;background:#3a352c;}
            line := Meter {x:24px;y:4px;width:parent.width - 48px;value:root.progress;label:"Posição do vídeo";ticks:root.chapters;spans:root.loaded;step:root.seconds > 0 ? 10 / root.seconds : 0.01;
                moved(f)=>{root.control("seek",f);}}
            private property <bool> roomy:root.width > 860px;
            private property <bool> wired:root.net-speed != "" && root.width > (root.skip-label != "" || (root.cinema && root.can-download) ? 1240px : 1030px);
            HorizontalLayout {
                x:16px;y:34px;height:50px;spacing:6px;alignment:start;
                Button {height:48px;quiet:true;icon-only:true;label:"Voltar";glyph:@image-url("../assets/rewind.svg");
                    tapped=>{root.control("rewind",0);}}
                Button {height:48px;primary:true;icon-only:true;label:root.paused ? "Reproduzir" : "Pausar";
                    glyph:root.paused ? @image-url("../assets/play.svg") : @image-url("../assets/pause.svg");tapped=>{root.control("pause",0);}}
                Button {height:48px;quiet:true;icon-only:true;label:"Avançar";glyph:@image-url("../assets/forward.svg");
                    tapped=>{root.control("forward",0);}}
                if root.has-next && root.width > 640px: Button {height:48px;quiet:true;icon-only:true;label:"Próximo episódio";glyph:@image-url("../assets/next.svg");tapped=>{root.control("next",0);}}
                Text {height:48px;width:bay.roomy ? 176px : root.width > 640px ? 142px : 118px;text:line.aim >= 0 && root.seconds > 0 ? "  " + root.time(line.aim * root.seconds) : "  " + root.elapsed + (root.width > 640px ? "  /  " + root.length : "");
                    font-size:14.5px;font-weight:700;color:line.aim >= 0 && root.seconds > 0 ? Skin.yellow : Skin.bone;vertical-alignment:center;}
                if root.skip-label != "" && bay.roomy: Button {height:48px;label:root.skip-label;glyph:@image-url("../assets/skip.svg");tapped=>{root.control("skip",0);}}
                if root.cinema && root.can-download && root.width > 1000px:Button {height:48px;icon-only:root.width <= 1200px;glyph:@image-url("../assets/download.svg");label:root.offline-label;available:root.download-enabled;tapped=>{root.control("download",0);}}
                if bay.wired: VerticalLayout {height:48px;width:172px;padding-top:5px;padding-bottom:5px;
                    HorizontalLayout {spacing:6px;
                        Image {width:14px;source:@image-url("../assets/download.svg");colorize:Skin.teal;image-fit:contain;}
                        Text {text:root.net-speed;color:Skin.bone;font-size:14px;font-weight:700;vertical-alignment:center;overflow:elide;horizontal-stretch:1;}
                    }
                    Text {text:root.buffering ? "Carregando…" : root.net-reserve;color:root.buffering ? Skin.yellow : Skin.dust;font-size:13px;vertical-alignment:center;overflow:elide;}
                }
                if root.buffering && bay.roomy && !bay.wired: Text {height:48px;vertical-alignment:center;color:Skin.yellow;font-family:Skin.tag;font-size:17px;font-weight:700;text:"Carregando…";}
                if !root.buffering && root.ends-at != "" && root.width > (!bay.wired ? 1060px : root.cinema && root.can-download ? 1440px : 1220px) && root.skip-label == "": Text {height:48px;vertical-alignment:center;color:Skin.dust;font-size:14px;text:"Termina às " + root.ends-at;}
            }
            HorizontalLayout {
                x:parent.width - self.width - 16px;y:34px;height:50px;spacing:3px;alignment:end;
                width:bay.roomy ? 408px : 252px;
                Button {height:48px;quiet:true;icon-only:true;label:root.muted ? "Ativar som" : "Silenciar";glyph:root.muted || root.volume == 0 ? @image-url("../assets/mute.svg") : @image-url("../assets/volume.svg");
                    tapped=>{root.control("mute",0);}}
                if bay.roomy: Rectangle {width:102px;height:48px;
                    Meter {x:3px;width:86px;value:root.muted ? 0 : min(1,root.volume / root.loudest);label:"Volume";sliding(f)=>{root.control("volume",f * root.loudest);}moved(f)=>{root.control("volume",f * root.loudest);}}
                }
                if bay.roomy: Button {height:48px;quiet:true;icon-only:true;label:"Áudio";selected:root.side == 1;glyph:@image-url("../assets/audio.svg");tapped=>{root.control("audio",0);}}
                Button {height:48px;quiet:true;icon-only:true;label:"Legendas";selected:root.side == 2;glyph:@image-url("../assets/subs.svg");tapped=>{root.control("subtitles",0);}}
                Button {height:48px;quiet:true;icon-only:true;label:"Ajustes do vídeo";selected:root.side == 3;glyph:@image-url("../assets/options.svg");tapped=>{root.control("options",0);}}
                Button {height:48px;quiet:true;icon-only:true;label:"Player suspenso";glyph:@image-url("../assets/mini.svg");tapped=>{root.control("mini",0);}}
                Button {height:48px;quiet:true;icon-only:true;label:root.cinema ? "Sair da tela cheia" : "Tela cheia";
                    glyph:root.cinema ? @image-url("../assets/leave.svg") : @image-url("../assets/fullscreen.svg");tapped=>{root.control("fullscreen",0);}}
            }
        }
        // O vídeo encolhe para o lado e continua passando.
        if root.side > 0: Rectangle {
            x:parent.width - root.side-width;y:0;width:root.side-width;height:parent.height - 94px;background:#0c0e10;clip:true;
            Rectangle {x:0;width:1px;background:#3a352c;}
            Text {x:16px;y:8px;height:42px;text:root.side == 1 ? "Áudio" : root.side == 2 ? "Legendas" : "Ajustes do vídeo";font-family:Skin.title;font-size:25px;font-weight:700;color:Skin.bone;vertical-alignment:center;}
            shut := Button {x:parent.width - 52px;y:6px;icon-only:true;quiet:true;label:"Fechar";glyph:@image-url("../assets/close.svg");tapped=>{root.control("options",-1);}init=>{self.take-focus();}}
            side-list := ListView {x:0;y:56px;width:parent.width;height:parent.height - 62px;horizontal-scrollbar-policy:always-off;
                for row[i] in root.side-rows: SideLine {width:side-list.visible-width;line:row;act(d)=>{root.side-act(i,d);}}
            }
        }
    }
    }
}
}
