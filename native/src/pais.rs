//! O que cada país mais procura, pelo ranking público do JustWatch. Sem conta e sem dados da pessoa.
use crate::catalog::{self, Entry, Result};
use serde_json::{Value, json};

/// Código e nome, em ordem alfabética.
pub const COUNTRIES: [(&str, &str); 59] = [
    ("ZA", "África do Sul"),
    ("DE", "Alemanha"),
    ("AO", "Angola"),
    ("SA", "Arábia Saudita"),
    ("AR", "Argentina"),
    ("AU", "Austrália"),
    ("AT", "Áustria"),
    ("BE", "Bélgica"),
    ("BO", "Bolívia"),
    ("BR", "Brasil"),
    ("CV", "Cabo Verde"),
    ("CA", "Canadá"),
    ("CL", "Chile"),
    ("SG", "Cingapura"),
    ("CO", "Colômbia"),
    ("KR", "Coreia do Sul"),
    ("CR", "Costa Rica"),
    ("HR", "Croácia"),
    ("CU", "Cuba"),
    ("DK", "Dinamarca"),
    ("EG", "Egito"),
    ("AE", "Emirados Árabes"),
    ("EC", "Equador"),
    ("SK", "Eslováquia"),
    ("SI", "Eslovênia"),
    ("ES", "Espanha"),
    ("US", "Estados Unidos"),
    ("PH", "Filipinas"),
    ("FI", "Finlândia"),
    ("FR", "França"),
    ("GR", "Grécia"),
    ("NL", "Holanda"),
    ("HK", "Hong Kong"),
    ("HU", "Hungria"),
    ("IN", "Índia"),
    ("ID", "Indonésia"),
    ("IE", "Irlanda"),
    ("IL", "Israel"),
    ("IT", "Itália"),
    ("JP", "Japão"),
    ("MY", "Malásia"),
    ("MX", "México"),
    ("MZ", "Moçambique"),
    ("NG", "Nigéria"),
    ("NO", "Noruega"),
    ("NZ", "Nova Zelândia"),
    ("PY", "Paraguai"),
    ("PE", "Peru"),
    ("PL", "Polônia"),
    ("PT", "Portugal"),
    ("GB", "Reino Unido"),
    ("CZ", "República Tcheca"),
    ("SE", "Suécia"),
    ("CH", "Suíça"),
    ("TH", "Tailândia"),
    ("TW", "Taiwan"),
    ("TR", "Turquia"),
    ("UY", "Uruguai"),
    ("VE", "Venezuela"),
];
pub const GENRES: [(&str, &str); 18] = [
    ("Ação", "act"),
    ("Animação", "ani"),
    ("Comédia", "cmy"),
    ("Crime", "crm"),
    ("Documentário", "doc"),
    ("Drama", "drm"),
    ("Esporte", "spt"),
    ("Família", "fml"),
    ("Fantasia", "fnt"),
    ("Faroeste", "wsn"),
    ("Ficção científica", "scf"),
    ("Guerra", "war"),
    ("História", "hst"),
    ("Música", "msc"),
    ("Reality show", "rly"),
    ("Romance", "rma"),
    ("Suspense", "trl"),
    ("Terror", "hrr"),
];
const QUERY: &str = "query P($country:Country!,$language:Language!,$first:Int!,$offset:Int,$filter:TitleFilter){\
popularTitles(country:$country,first:$first,offset:$offset,filter:$filter,sortBy:POPULAR,sortRandomSeed:0){edges{node{\
objectType content(country:$country,language:$language){title originalReleaseYear shortDescription runtime \
posterUrl(profile:S592,format:JPG) backdrops(profile:S1440,format:JPG){backdropUrl} \
genres{translation(language:$language)} externalIds{imdbId} scoring{imdbScore}}}}}}";

/// Posição de um país na lista. Um código desconhecido volta para o Brasil.
pub fn index(code: &str) -> usize {
    COUNTRIES
        .iter()
        .position(|c| c.0 == code)
        .or_else(|| COUNTRIES.iter().position(|c| c.0 == "BR"))
        .unwrap_or(0)
}
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Movie,
    Series,
    Anime,
}
/// Um pedaço do ranking. Quem não tem número do IMDb fica de fora: nenhum addon o acharia.
pub fn popular(country: &str, kind: Kind, genre: usize, skip: usize) -> Result<Vec<Entry>> {
    let mut filter = match kind {
        Kind::Movie => json!({"objectTypes":["MOVIE"]}),
        Kind::Series => json!({"objectTypes":["SHOW"]}),
        // O JustWatch não tem a categoria anime. Animação feita no Japão é o mesmo na prática.
        Kind::Anime => {
            json!({"objectTypes":["SHOW","MOVIE"],"genres":["ani"],"productionCountries":["JP"]})
        }
    };
    if kind != Kind::Anime
        && let Some((_, code)) = genre.checked_sub(1).and_then(|i| GENRES.get(i))
    {
        filter["genres"] = json!([code]);
    }
    let country = COUNTRIES[index(country)].0;
    let body = json!({"query":QUERY,"variables":{
        "country":country,"language":"pt","first":50,"offset":skip,"filter":filter}});
    let reply = catalog::post(
        "https://apis.justwatch.com/graphql",
        &body.to_string(),
        8_000_000,
    )?;
    let reply: Value = serde_json::from_slice(&reply).map_err(|_| "Ranking indisponível.")?;
    read(&reply).ok_or_else(|| "Ranking indisponível.".into())
}
fn read(reply: &Value) -> Option<Vec<Entry>> {
    let edges = reply["data"]["popularTitles"]["edges"].as_array()?;
    Some(edges.iter().filter_map(|e| entry(&e["node"])).collect())
}
fn entry(node: &Value) -> Option<Entry> {
    let c = &node["content"];
    let id = c["externalIds"]["imdbId"].as_str()?;
    if !id.starts_with("tt") || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let series = node["objectType"] == "SHOW";
    let image = |path: &Value| {
        path.as_str()
            .filter(|p| p.starts_with('/'))
            .map(|p| format!("https://images.justwatch.com{p}"))
            .unwrap_or_default()
    };
    let info = [
        Some(if series { "Série" } else { "Filme" }.to_owned()),
        c["originalReleaseYear"].as_u64().map(|y| y.to_string()),
        c["runtime"]
            .as_u64()
            .filter(|m| *m > 0)
            .map(|m| format!("{m} min")),
        c["scoring"]["imdbScore"]
            .as_f64()
            .map(|n| format!("IMDb {n:.1}")),
    ];
    Some(Entry {
        id: id.to_owned(),
        kind: if series { "series" } else { "movie" }.into(),
        name: c["title"].as_str().filter(|t| !t.is_empty())?.to_owned(),
        info: info
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("   •   "),
        poster: image(&c["posterUrl"]),
        background: image(&c["backdrops"][0]["backdropUrl"]),
        plot: c["shortDescription"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        genres: c["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| g["translation"].as_str())
            .take(4)
            .collect::<Vec<_>>()
            .join("  ·  "),
        provider: "Cinemeta".into(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_ranking_and_skips_unknown_titles() {
        let node = |id: Value, kind: &str| {
            json!({"node":{"objectType":kind,"content":{"title":"Filme","originalReleaseYear":2026,"runtime":90,
                "posterUrl":"/poster/1/s592/x.jpg","backdrops":[],"genres":[{"translation":"Drama"}],
                "externalIds":{"imdbId":id},"scoring":{"imdbScore":7}}}})
        };
        let reply = json!({"data":{"popularTitles":{"edges":[
            node(json!("tt1"),"MOVIE"), node(Value::Null,"MOVIE"), node(json!("../x"),"SHOW"), node(json!("tt2"),"SHOW")]}}});
        let rows = read(&reply).unwrap();
        assert_eq!(
            rows.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["tt1", "tt2"]
        );
        assert_eq!(rows[0].info, "Filme   •   2026   •   90 min   •   IMDb 7.0");
        assert_eq!(
            rows[0].poster,
            "https://images.justwatch.com/poster/1/s592/x.jpg"
        );
        assert_eq!(
            (rows[1].kind.as_str(), rows[1].background.as_str()),
            ("series", "")
        );
        assert!(read(&json!({"errors":[]})).is_none());
        assert_eq!(COUNTRIES[index("??")].0, "BR");
    }
    #[test]
    #[ignore = "usa a internet"]
    fn live_countries_differ() {
        let ids = |c: &str, k, g, s| -> Vec<String> {
            popular(c, k, g, s)
                .unwrap()
                .into_iter()
                .map(|e| e.id)
                .collect()
        };
        let brazil = ids("BR", Kind::Movie, 0, 0);
        assert!(brazil.len() > 20 && brazil != ids("JP", Kind::Movie, 0, 0));
        assert!(!ids("PT", Kind::Series, 18, 50).is_empty());
        assert!(!ids("US", Kind::Anime, 0, 0).is_empty());
    }
}
