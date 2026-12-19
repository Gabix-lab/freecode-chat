//! HTTP kliens a gépen futó Freecode szolgáltatáshoz (reqwest + rustls).
//!
//! A kapcsolatokat és a TLS-munkamenetet újrahasznosítjuk, hogy egy kérés se
//! kezdődjön új kézfogással. Az eseménysávhoz (SSE) külön kliens tartozik,
//! amelynek nincs olvasási időkorlátja.

use std::sync::OnceLock;
use std::time::Duration;

use freecode_core::api as core_api;
use freecode_core::choice::{self, ChoiceForm, PendingPermission};
use freecode_core::json::{opt_str, str_of};
use freecode_core::models::{ApiError, MessagesPage, ServerEvent, SessionSummary};
use freecode_core::session_parser;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Client, Method, Response};
use serde_json::{json, Map, Value};
use tokio::sync::mpsc::UnboundedSender;

struct Clients {
    http: Client,
    stream: Client,
}

static CLIENTS: OnceLock<Clients> = OnceLock::new();

fn base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        out.push(TABLE[(b[0] >> 2) as usize] as char);
        out.push(TABLE[(((b[0] & 0x03) << 4) | (b[1] >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b[1] & 0x0f) << 2) | (b[2] >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b[2] & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[allow(deprecated)]
fn tls_config() -> rustls::ClientConfig {
    let mut roots = rustls::RootCertStore::empty();
    for cert in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
        let _ = roots.add(cert.clone());
    }
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("TLS protokollverziók")
        .with_root_certificates(roots)
        .with_no_client_auth()
}

fn clients() -> &'static Clients {
    CLIENTS.get_or_init(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let tls = tls_config();
        let http = Client::builder()
            .tls_backend_preconfigured(tls.clone())
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| Client::new());
        let stream = Client::builder()
            .tls_backend_preconfigured(tls)
            .connect_timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| Client::new());
        Clients { http, stream }
    })
}

fn net_error() -> ApiError {
    ApiError::new(0, "Nincs kapcsolat a szerverrel.")
}

fn as_object(v: Value) -> Value {
    if v.is_object() {
        v
    } else {
        Value::Object(Map::new())
    }
}

/// Egy API-példány adott címhez és tokenhez.
#[derive(Clone)]
pub struct Api {
    pub base: String,
    auth: String,
}

impl Api {
    pub fn new(host: &str, token: &str) -> Self {
        let base = core_api::normalize_host(host);
        let auth = format!("Basic {}", base64(format!("opencode:{token}").as_bytes()));
        Self { base, auth }
    }

    async fn send_raw(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        accept: &str,
    ) -> Result<Response, ApiError> {
        let url = format!("{}{}", self.base, path);
        let mut req = clients()
            .http
            .request(method, &url)
            .header(AUTHORIZATION, &self.auth)
            .header(ACCEPT, accept);
        if let Some(payload) = body {
            req = req
                .header(CONTENT_TYPE, "application/json; charset=utf-8")
                .body(payload.to_string());
        }
        req.send().await.map_err(|_| net_error())
    }

    async fn parse_response(resp: Response) -> Result<String, ApiError> {
        let status = resp.status().as_u16();
        let raw = resp.text().await.map_err(|_| net_error())?;
        if status < 200 || status >= 300 {
            return Err(ApiError::new(status, core_api::error_message(status, &raw)));
        }
        Ok(raw)
    }

    async fn request_raw(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<String, ApiError> {
        let resp = self.send_raw(method, path, body, "application/json").await?;
        Self::parse_response(resp).await
    }

    async fn request_json(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, ApiError> {
        let raw = self.request_raw(method, path, body).await?;
        if raw.trim().is_empty() {
            return Ok(Value::Object(Map::new()));
        }
        serde_json::from_str::<Value>(&raw)
            .map(as_object)
            .map_err(|_| ApiError::new(0, "Hibás válasz a szervertől."))
    }

    async fn get(&self, path: &str) -> Result<Value, ApiError> {
        self.request_json(Method::GET, path, None).await
    }

    async fn post(&self, path: &str, payload: &Value) -> Result<Value, ApiError> {
        self.request_json(Method::POST, path, Some(payload)).await
    }

    async fn patch(&self, path: &str, payload: &Value) -> Result<Value, ApiError> {
        self.request_json(Method::PATCH, path, Some(payload)).await
    }

    async fn delete(&self, path: &str) -> Result<Value, ApiError> {
        self.request_json(Method::DELETE, path, None).await
    }

    /// Van-e érvényes kapcsolat a tokennel.
    pub async fn check_connection(&self) -> Result<bool, ApiError> {
        let body = self.get("/api/session?limit=1").await?;
        Ok(body.get("data").is_some() && !body.get("data").unwrap().is_null())
    }

    pub async fn list_sessions_raw(&self, limit: usize) -> Result<String, ApiError> {
        self.request_raw(
            Method::GET,
            &format!("/api/session?limit={limit}&order=desc&archived=false&parentID=null"),
            None,
        )
        .await
    }

    pub async fn list_project_roots_raw(&self) -> Result<String, ApiError> {
        self.request_raw(Method::GET, "/api/project", None).await
    }

    /// Egy oldal üzenet idősorrendben. `order` csak az első kérésnél kell.
    pub async fn message_page(
        &self,
        session_id: &str,
        limit: usize,
        order: Option<&str>,
        cursor: Option<&str>,
    ) -> Result<MessagesPage, ApiError> {
        let mut params = format!("limit={limit}");
        match cursor {
            Some(c) if !c.trim().is_empty() => {
                params.push_str("&cursor=");
                params.push_str(&core_api::enc(c));
            }
            _ => {
                if let Some(o) = order {
                    if !o.trim().is_empty() {
                        params.push_str("&order=");
                        params.push_str(o);
                    }
                }
            }
        }
        let body = self
            .get(&format!("/api/session/{}/message?{params}", core_api::enc(session_id)))
            .await?;
        let mut items: Vec<Value> = body
            .get("data")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter(|x| x.is_object()).cloned().collect())
            .unwrap_or_default();
        if order == Some("desc") {
            items.reverse();
        }
        let page_cursor = body.get("cursor");
        let older_raw = match page_cursor {
            Some(c) => {
                if order == Some("desc") {
                    opt_str(c, "next")
                } else {
                    opt_str(c, "previous")
                }
            }
            None => String::new(),
        };
        let has_older = items.len() >= limit;
        let older_cursor = if has_older && !older_raw.trim().is_empty() {
            Some(older_raw)
        } else {
            None
        };
        Ok(MessagesPage {
            messages: items,
            older_cursor,
        })
    }

    pub async fn create_session(
        &self,
        title: &str,
        directory: &str,
        template: Option<&SessionSummary>,
    ) -> Result<SessionSummary, ApiError> {
        let mut payload = Map::new();
        payload.insert("title".to_string(), Value::String(title.to_string()));
        if !directory.trim().is_empty() {
            payload.insert(
                "location".to_string(),
                json!({ "directory": directory }),
            );
        }
        // Az ügynök és a modell átvétele. Ha a hívó nem ismeri a legutóbbi
        // beszélgetést, lekérjük (hiba esetén nélküle is létrejön).
        let template_value = match template {
            Some(t) => session_parser::template_payload(Some(t)),
            None => {
                let fetched: Option<SessionSummary> = async {
                    let raw = self
                        .request_raw(
                            Method::GET,
                            "/api/session?limit=1&order=desc&archived=false&parentID=null",
                            None,
                        )
                        .await
                        .ok()?;
                    let v: Value = serde_json::from_str(&raw).ok()?;
                    session_parser::parse_sessions(&v).into_iter().next()
                }
                .await;
                session_parser::template_payload(fetched.as_ref())
            }
        };
        if let Some(Value::Object(extra)) = template_value {
            for (k, v) in extra {
                payload.insert(k, v);
            }
        }
        let body = self
            .post("/api/session", &Value::Object(payload))
            .await?;
        let data = body.get("data").cloned().unwrap_or(Value::Null);
        session_parser::parse_sessions(&json!({ "data": [data] }))
            .into_iter()
            .next()
            .ok_or_else(|| ApiError::new(500, "Nem jött létre a beszélgetés."))
    }

    pub async fn delete_session(&self, session_id: &str) -> Result<(), ApiError> {
        self.delete(&format!("/api/session/{}", core_api::enc(session_id)))
            .await
            .map(|_| ())
    }

    pub async fn rename_session(&self, session_id: &str, title: &str) -> Result<(), ApiError> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(ApiError::new(400, "A cím nem lehet üres."));
        }
        self.patch(
            &format!("/api/session/{}", core_api::enc(session_id)),
            &json!({ "title": trimmed }),
        )
        .await
        .map(|_| ())
    }

    pub async fn session_info(&self, session_id: &str) -> Result<Option<SessionSummary>, ApiError> {
        let body = self
            .get(&format!("/api/session/{}", core_api::enc(session_id)))
            .await?;
        let data = body.get("data").cloned().unwrap_or(Value::Null);
        if !data.is_object() {
            return Ok(None);
        }
        Ok(session_parser::parse_sessions(&json!({ "data": [data] }))
            .into_iter()
            .next())
    }

    pub async fn send_prompt(&self, session_id: &str, text: &str) -> Result<(), ApiError> {
        self.post(
            &format!("/api/session/{}/prompt", core_api::enc(session_id)),
            &json!({ "text": text }),
        )
        .await
        .map(|_| ())
    }

    pub async fn interrupt(&self, session_id: &str) -> Result<(), ApiError> {
        self.post(
            &format!("/api/session/{}/interrupt", core_api::enc(session_id)),
            &json!({}),
        )
        .await
        .map(|_| ())
    }

    pub async fn pending_forms(&self, session_id: &str) -> Result<Vec<ChoiceForm>, ApiError> {
        let body = self
            .get(&format!("/api/session/{}/form", core_api::enc(session_id)))
            .await?;
        Ok(choice::parse_forms(&body))
    }

    pub async fn pending_permissions(
        &self,
        session_id: &str,
    ) -> Result<Vec<PendingPermission>, ApiError> {
        let body = self
            .get(&format!("/api/session/{}/permission", core_api::enc(session_id)))
            .await?;
        Ok(choice::parse_permissions(&body))
    }

    pub async fn reply_form(
        &self,
        session_id: &str,
        form_id: &str,
        answer: &Value,
    ) -> Result<(), ApiError> {
        self.post(
            &format!(
                "/api/session/{}/form/{}/reply",
                core_api::enc(session_id),
                core_api::enc(form_id)
            ),
            &json!({ "answer": answer }),
        )
        .await
        .map(|_| ())
    }

    pub async fn cancel_form(&self, session_id: &str, form_id: &str) -> Result<(), ApiError> {
        self.delete(&format!(
            "/api/session/{}/form/{}",
            core_api::enc(session_id),
            core_api::enc(form_id)
        ))
        .await
        .map(|_| ())
    }

    pub async fn reply_permission(
        &self,
        session_id: &str,
        request_id: &str,
        decision: &str,
    ) -> Result<(), ApiError> {
        self.post(
            &format!(
                "/api/session/{}/permission/{}/reply",
                core_api::enc(session_id),
                core_api::enc(request_id)
            ),
            &json!({ "decision": decision }),
        )
        .await
        .map(|_| ())
    }

    pub async fn set_auto_run(&self, session_id: &str, allow: bool) -> Result<(), ApiError> {
        let permissions: Value = if allow {
            json!([{ "action": "*", "resource": "*", "effect": "allow" }])
        } else {
            json!([])
        };
        self.patch(
            &format!("/api/session/{}", core_api::enc(session_id)),
            &json!({ "permissions": permissions }),
        )
        .await
        .map(|_| ())
    }
}

// ---------------------------------------------------------------- párosítás

/// Párosítás a gépen kiírt egyszer használatos kóddal. Visszaadja a tokent.
pub async fn pair(host: &str, code: &str) -> Result<String, ApiError> {
    let candidates = core_api::candidate_bases(host);
    if candidates.is_empty() {
        return Err(ApiError::new(0, "Hiányzik a szerver címe."));
    }
    let mut last_error: Option<ApiError> = None;
    for base in candidates {
        let url = format!("{base}/auth/connect/{}", core_api::enc(code.trim()));
        let result = clients()
            .http
            .get(&url)
            .header(ACCEPT, "application/json")
            .send()
            .await;
        let resp = match result {
            Ok(r) => r,
            Err(_) => {
                last_error = Some(ApiError::new(
                    0,
                    format!("Nem érhető el a szerver ezen a címen: {base}"),
                ));
                continue;
            }
        };
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        if status < 200 || status >= 300 {
            let message = match status {
                400 | 401 | 404 => "Érvénytelen vagy lejárt kód.".to_string(),
                _ => format!("Kapcsolódási hiba ({status})."),
            };
            last_error = Some(ApiError::new(status, message));
            if status == 400 || status == 401 {
                break;
            }
            continue;
        }
        let token = serde_json::from_str::<Value>(&text)
            .ok()
            .map(|v| opt_str(&v, "token"))
            .unwrap_or_default();
        if token.trim().is_empty() {
            last_error = Some(ApiError::new(500, "A szerver nem adott tokent."));
            continue;
        }
        return Ok(token);
    }
    Err(last_error.unwrap_or_else(|| ApiError::new(0, "Nem érhető el a szerver.")))
}

/// Az első bázis, amely a tokennel valóban kiszolgál minket.
pub async fn resolve_base(host: &str, token: &str) -> Result<String, ApiError> {
    let candidates = core_api::candidate_bases(host);
    if candidates.is_empty() {
        return Err(ApiError::new(0, "Hiányzik a szerver címe."));
    }
    let mut last_error: Option<ApiError> = None;
    for base in candidates {
        let api = Api::new(&base, token);
        match api.check_connection().await {
            Ok(true) => return Ok(base),
            Ok(false) => {}
            Err(e) => {
                let unauthorized = e.status == 401;
                last_error = Some(e);
                if unauthorized {
                    break;
                }
            }
        }
    }
    Err(last_error.unwrap_or_else(|| ApiError::new(0, "Nem érhető el a szerver ezen a címen.")))
}

// ---------------------------------------------------------------- eseménysáv

/// Élő események (SSE). A küldő bezárulása vagy a feladat megszakítása
/// esetén a kapcsolat lezárul. A függvény az eseményeket a csatornába teszi.
pub async fn stream_events(
    host: &str,
    token: &str,
    types: &[&str],
    tx: UnboundedSender<ServerEvent>,
) -> Result<(), ApiError> {
    let api = Api::new(host, token);
    let mut query = String::new();
    if !types.is_empty() {
        query.push('?');
        for (i, t) in types.iter().enumerate() {
            if i > 0 {
                query.push('&');
            }
            query.push_str("types=");
            query.push_str(&core_api::enc(t));
        }
    }
    let url = format!("{}/api/event{query}", api.base);
    let resp = clients()
        .stream
        .get(&url)
        .header(AUTHORIZATION, &api.auth)
        .header(ACCEPT, "text/event-stream")
        .send()
        .await
        .map_err(|_| net_error())?;
    let status = resp.status().as_u16();
    if status < 200 || status >= 300 {
        return Err(ApiError::new(status, format!("Eseményfolyam hiba ({status}).")));
    }
    let mut resp = resp;
    let mut buf: Vec<u8> = Vec::new();
    loop {
        match resp.chunk().await {
            Ok(Some(bytes)) => {
                buf.extend_from_slice(&bytes);
                while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                    let mut line: Vec<u8> = buf.drain(..=pos).collect();
                    line.pop();
                    if line.last() == Some(&b'\r') {
                        line.pop();
                    }
                    let line = String::from_utf8_lossy(&line);
                    let payload = match line.strip_prefix("data:") {
                        Some(rest) => rest.trim(),
                        None => continue,
                    };
                    if payload.is_empty() {
                        continue;
                    }
                    let obj: Value = match serde_json::from_str(payload) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let event_type = opt_str(&obj, "type");
                    if event_type.is_empty() {
                        continue;
                    }
                    let data = obj
                        .get("data")
                        .filter(|d| d.is_object())
                        .cloned();
                    let mut session_id = data
                        .as_ref()
                        .map(|d| opt_str(d, "sessionID"))
                        .unwrap_or_default();
                    if session_id.trim().is_empty() {
                        session_id = data
                            .as_ref()
                            .and_then(|d| d.get("form"))
                            .map(|f| opt_str(f, "sessionID"))
                            .unwrap_or_default();
                    }
                    let directory = obj
                        .get("location")
                        .map(|l| opt_str(l, "directory"))
                        .unwrap_or_default();
                    let event = ServerEvent {
                        event_type,
                        session_id,
                        directory,
                        data,
                    };
                    if tx.send(event).is_err() {
                        return Ok(());
                    }
                }
                if buf.len() > 2_000_000 {
                    buf.clear();
                }
            }
            Ok(None) => return Ok(()),
            Err(_) => return Err(net_error()),
        }
    }
}

/// Az esemény `data` mezőjéből egy egész szám olvasása (pl. `ordinal`).
pub fn data_int(data: Option<&Value>, key: &str, fallback: i64) -> i64 {
    freecode_core::json::opt_int(data.unwrap_or(&Value::Null), key, fallback)
}

/// Az esemény `data` mezőjéből szöveg olvasása.
pub fn data_str(data: Option<&Value>, key: &str) -> String {
    data.map(|d| str_of(d.get(key).unwrap_or(&Value::Null)))
        .unwrap_or_default()
}
