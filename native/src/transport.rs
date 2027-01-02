//! Stremio's own transport builds the resource URLs (including legacy RPC),
//! validates the manifests and decodes responses. It runs off the Slint thread.
use crate::catalog::{self, Result};
use chrono::{DateTime, Utc};
use futures::executor::block_on;
use http::Request;
use serde::{Deserialize, Serialize};
use std::{future::Future, time::Duration};
use stremio_core::{
    models::{ctx::Ctx, streaming_server::StreamingServer},
    runtime::{ConditionalSend, Env, EnvError, EnvFuture, TryEnvFuture},
    types::{addon::*, api::*, profile::AuthKey, remote_config::ClientInfo},
};
use url::Url;

struct Native;
impl Env for Native {
    fn fetch<
        I: Serialize + ConditionalSend + 'static,
        O: for<'a> Deserialize<'a> + ConditionalSend + 'static,
    >(
        req: Request<I>,
    ) -> TryEnvFuture<O> {
        Box::pin(async move {
            #[cfg(test)]
            if let Some(data) = tests::mock_account_response(&req) {
                return serde_json::from_value(data).map_err(Into::into);
            }
            let uri = req.uri().to_string();
            let bytes = if req.method() == http::Method::GET {
                catalog::get(&uri, 16_000_000).map_err(EnvError::Fetch)?
            } else if req.method() == http::Method::POST
                && req.uri().host() == Some("api.strem.io")
                && req.uri().scheme_str() == Some("https")
            {
                let agent = ureq::Agent::config_builder()
                    .https_only(true)
                    .max_redirects(0)
                    .timeout_global(Some(Duration::from_secs(20)))
                    .build()
                    .new_agent();
                agent
                    .post(&uri)
                    .header("Content-Type", "application/json")
                    .send(&serde_json::to_vec(req.body())?)
                    .map_err(|_| EnvError::Fetch("Conta indisponível.".into()))?
                    .body_mut()
                    .with_config()
                    .limit(16_000_000)
                    .read_to_vec()
                    .map_err(|_| EnvError::Fetch("Resposta incompleta.".into()))?
            } else {
                return Err(EnvError::Fetch("Método indisponível.".into()));
            };
            serde_json::from_slice(&bytes).map_err(Into::into)
        })
    }
    // Kai owns its profile. Transport operations require neither model storage nor analytics.
    fn get_storage<T: for<'a> Deserialize<'a> + ConditionalSend + 'static>(
        _: &str,
    ) -> TryEnvFuture<Option<T>> {
        Box::pin(async { Err(EnvError::StorageUnavailable) })
    }
    fn set_storage<T: Serialize>(_: &str, _: Option<&T>) -> TryEnvFuture<()> {
        Box::pin(async { Err(EnvError::StorageUnavailable) })
    }
    fn exec_concurrent<F: Future<Output = ()> + ConditionalSend + 'static>(f: F) {
        block_on(f)
    }
    fn exec_sequential<F: Future<Output = ()> + ConditionalSend + 'static>(f: F) {
        block_on(f)
    }
    fn now() -> DateTime<Utc> {
        Utc::now()
    }
    fn flush_analytics() -> EnvFuture<'static, ()> {
        Box::pin(async {})
    }
    fn client_info() -> ClientInfo {
        ClientInfo {
            platform: "desktop".into(),
            os: Some(std::env::consts::OS.into()),
            ..Default::default()
        }
    }
    fn analytics_context(_: &Ctx, _: &StreamingServer, _: &str) -> serde_json::Value {
        serde_json::Value::Null
    }
    #[cfg(debug_assertions)]
    fn log(_: String) {}
}
pub fn install(input: &str) -> Result<Descriptor> {
    let url = Url::parse(&catalog::manifest(input.trim())?).map_err(|_| "Link inválido.")?;
    let manifest = block_on(Native::addon_transport(&url).manifest())
        .map_err(|_| "Não foi possível validar o manifesto. Confira a URL e a conexão.")?;
    if manifest.id.trim().is_empty() || manifest.name.trim().is_empty() {
        return Err("Manifesto sem identificação.".into());
    }
    Ok(Descriptor {
        manifest,
        transport_url: url,
        flags: Default::default(),
    })
}
pub fn request(base: &Url, path: &ResourcePath) -> Result<ResourceResponse> {
    if catalog::manifest(base.as_str()).is_err()
        || path.id.is_empty()
        || path.r#type.is_empty()
        || matches!(path.r#type.as_str(), "." | "..")
        || (!path.extra.is_empty() && matches!(path.id.as_str(), "." | ".."))
    {
        return Err("Recurso inválido.".into());
    }
    block_on(Native::addon_transport(base).resource(path))
        .map_err(|_| "O complemento não respondeu ou retornou dados inválidos.".into())
}

pub fn link() -> Result<LinkCodeResponse> {
    block_on(fetch_api::<Native, _, _, LinkCodeResponse>(
        &LinkRequest::Create,
    ))
    .ok()
    .and_then(|r| r.into_result().ok())
    .ok_or("Não foi possível iniciar a conexão com o Stremio.".into())
}
pub fn import(code: String) -> Result<crate::account::Account> {
    let LinkDataResponse::AuthKey(key) = block_on(fetch_api::<Native, _, _, LinkDataResponse>(
        &LinkRequest::Read { code },
    ))
    .ok()
    .and_then(|r| r.into_result().ok())
    .ok_or("Autorize no Stremio e tente novamente. Se o código expirou, gere outro.")?;
    crate::account::Account::fetch(AuthKey(key.auth_key))
}
pub fn collection(auth_key: AuthKey) -> Result<Vec<Descriptor>> {
    let request = APIRequest::AddonCollectionGet {
        auth_key,
        update: false,
    };
    let collection = block_on(fetch_api::<Native, _, _, CollectionResponse>(&request))
        .ok()
        .and_then(|r| r.into_result().ok())
        .ok_or("Não foi possível ler os complementos desta conta.")?;
    Ok(collection
        .addons
        .into_iter()
        .filter(|d| catalog::manifest(d.transport_url.as_str()).is_ok())
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    pub(super) fn mock_account_response<I: Serialize>(req: &Request<I>) -> Option<Value> {
        match req.uri().host()? {
            "link.stremio.com" => {
                assert_eq!(req.method(), http::Method::GET);
                Some(match req.uri().path() {
                    "/api/v2/create" => {
                        json!({"result":{"code":"test-code","link":"https://link.stremio.com/test","qrcode":"stub"}})
                    }
                    "/api/v2/read" => {
                        assert!(req.uri().query().unwrap().contains("test-code"));
                        json!({"result":{"authKey":"test-key"}})
                    }
                    _ => panic!("Unexpected pairing request"),
                })
            }
            "api.strem.io" => {
                assert_eq!(req.method(), http::Method::POST);
                assert_eq!(req.uri().path(), "/api/addonCollectionGet");
                let body = serde_json::to_value(req.body()).unwrap();
                assert_eq!(body["authKey"], "test-key");
                Some(
                    json!({"result":{"lastModified":"2026-01-01T00:00:00.000Z","addons":stremio_core::constants::OFFICIAL_ADDONS.to_vec()}}),
                )
            }
            _ => None,
        }
    }

    #[test]
    fn pairing_and_read_only_collection() {
        let code = link().unwrap().code;
        let profile = import(code).unwrap();
        assert!(!profile.items.is_empty());
        assert_eq!(profile.key, AuthKey("test-key".into()));
    }
}
