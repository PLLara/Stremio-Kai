//! O que o player mostra da conexão: velocidade, pares e quanto do vídeo já está aqui.
use serde::Deserialize;

/// O que o MPV conta, uma vez por segundo.
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Cache {
    /// Falso quando o vídeo é um arquivo do computador. Vazio enquanto não abriu.
    pub far: Option<bool>,
    /// Bytes por segundo.
    pub rate: f64,
    /// Segundos guardados depois do ponto atual.
    pub ahead: f64,
    /// A reserva encheu e o MPV parou de pedir mais.
    pub idle: bool,
    /// Trechos guardados, em segundos.
    pub ranges: Vec<[f64; 2]>,
}
/// O que o motor de torrent conta, também uma vez por segundo.
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Swarm {
    pub speed: f64,
    pub peers: u32,
    /// Trechos já baixados, de 0 a 1.
    pub have: Vec<[f64; 2]>,
}
#[derive(Default, Debug, PartialEq)]
pub struct Report {
    pub speed: String,
    pub reserve: String,
    /// Trechos prontos, de 0 a 1, sem sobreposição.
    pub loaded: Vec<(f32, f32)>,
}

pub fn speed(bytes: f64) -> String {
    if bytes < 999_500. {
        format!("{:.0} KB/s", bytes.max(0.) / 1e3)
    } else {
        format!("{:.1} MB/s", bytes / 1e6).replace('.', ",")
    }
}
fn ahead(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    match s {
        0..60 => format!("{s} s à frente"),
        60..3600 => format!("{} min {:02} s à frente", s / 60, s % 60),
        _ => format!("{} h {:02} min à frente", s / 3600, s % 3600 / 60),
    }
}
/// Junta trechos que se tocam. Um vão que nem apareceria na barra também some.
fn join(mut list: Vec<[f64; 2]>) -> Vec<(f32, f32)> {
    list.retain(|[a, b]| a.is_finite() && b.is_finite() && b > a);
    list.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<[f64; 2]> = vec![];
    for [a, b] in list {
        let (a, b) = (a.clamp(0., 1.), b.clamp(0., 1.));
        match out.last_mut() {
            Some(last) if a <= last[1] + 0.0008 => last[1] = last[1].max(b),
            _ => out.push([a, b]),
        }
    }
    out.iter().map(|[a, b]| (*a as f32, *b as f32)).collect()
}

pub fn report(cache: &Cache, swarm: Option<&Swarm>, duration: f64) -> Report {
    if cache.far == Some(false) && swarm.is_none() {
        // Já está inteiro no computador.
        return Report {
            loaded: vec![(0., 1.)],
            ..Default::default()
        };
    }
    let mut list = swarm.map(|s| s.have.clone()).unwrap_or_default();
    if duration > 0. {
        list.extend(cache.ranges.iter().map(|[a, b]| [a / duration, b / duration]));
    }
    let loaded = join(list);
    let whole = matches!(loaded[..], [(a, b)] if a < 0.002 && b > 0.998);
    let rate = swarm.map_or(cache.rate, |s| s.speed);
    let mut text = if rate < 1e3 && whole {
        "Tudo carregado".into()
    } else if rate < 1e3 && cache.idle {
        "Reserva cheia".into()
    } else {
        speed(rate)
    };
    if let Some(s) = swarm {
        text += &match s.peers {
            1 => "  ·  1 par".into(),
            n => format!("  ·  {n} pares"),
        };
    }
    Report {
        speed: if cache.far.is_none() && swarm.is_none() {
            String::new()
        } else {
            text
        },
        reserve: if duration > 0. {
            ahead(cache.ahead)
        } else {
            String::new()
        },
        loaded,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speed_and_reserve_read_naturally() {
        assert_eq!(speed(0.), "0 KB/s");
        assert_eq!(speed(850_400.), "850 KB/s");
        assert_eq!(speed(999_700.), "1,0 MB/s");
        assert_eq!(speed(12_340_000.), "12,3 MB/s");
        assert_eq!(ahead(42.9), "42 s à frente");
        assert_eq!(ahead(245.), "4 min 05 s à frente");
        assert_eq!(ahead(3_720.), "1 h 02 min à frente");
    }
    #[test]
    fn remote_video_shows_what_the_player_holds() {
        let c: Cache = serde_json::from_str(
            r#"{"far":true,"rate":3200000,"ahead":60,"idle":false,"ranges":[[100,200],[190,260],[500,600]]}"#,
        )
        .unwrap();
        let r = report(&c, None, 1000.);
        assert_eq!(r.speed, "3,2 MB/s");
        assert_eq!(r.reserve, "1 min 00 s à frente");
        assert_eq!(r.loaded, [(0.1, 0.26), (0.5, 0.6)]);
        let full = Cache { rate: 0., idle: true, ..c.clone() };
        assert_eq!(report(&full, None, 1000.).speed, "Reserva cheia");
        let all = Cache { ranges: vec![[0., 1000.]], ..full };
        assert_eq!(report(&all, None, 1000.).speed, "Tudo carregado");
        // Antes de abrir não há o que dizer.
        assert_eq!(report(&Cache::default(), None, 0.), Report::default());
    }
    #[test]
    fn torrent_adds_pieces_and_peers() {
        let s: Swarm =
            serde_json::from_str(r#"{"speed":500000,"peers":18,"have":[[0,0.25],[0.25,0.3]]}"#).unwrap();
        let c = Cache { far: Some(true), rate: 9e9, ranges: vec![[290., 400.]], ..Default::default() };
        let r = report(&c, Some(&s), 1000.);
        assert_eq!(r.speed, "500 KB/s  ·  18 pares");
        assert_eq!(r.loaded, [(0., 0.4)]);
        // A procura por pares aparece antes da primeira imagem.
        let early = report(&Cache::default(), Some(&Swarm { peers: 1, ..Default::default() }), 0.);
        assert_eq!(early.speed, "0 KB/s  ·  1 par");
        assert!(early.reserve.is_empty());
    }
    #[test]
    fn local_file_is_all_there() {
        let c = Cache { far: Some(false), ..Default::default() };
        let r = report(&c, None, 1000.);
        assert!(r.speed.is_empty() && r.reserve.is_empty());
        assert_eq!(r.loaded, [(0., 1.)]);
    }
}
