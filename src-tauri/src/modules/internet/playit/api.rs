//! Cliente mínimo de la API de playit (`api.playit.gg`), escrito a partir del
//! código oficial v2.0.2 (`packages/api_client/src/api.rs` y
//! `http_client.rs`; `docs/TUNELES.md` §8.7 y §9).
//!
//! - Todo pedido es `POST <base><ruta>` con JSON; si hay clave, va en
//!   `Authorization: Agent-Key <clave>`.
//! - Toda respuesta viene en un sobre `{"status": "success"|"fail"|"error",
//!   "data": …}`.
//! - La clave **nunca** aparece en un error: se tapa en todo texto que sale
//!   de aquí (un servidor podría repetirla en su respuesta).
//! - Los valores de playit que son listas cerradas (tipo de agente, estado
//!   de la cuenta, motivo de apagado…) se guardan como texto: si playit
//!   agrega uno nuevo, el panel lo muestra en vez de fallar.

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

pub const API_BASE: &str = "https://api.playit.gg";

/// Algo salió mal al hablar con playit. El texto nunca trae la clave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// playit respondió "no" con un motivo propio de ese pedido
    /// (p. ej. `NotAccepted`, `RequiresVerifiedAccount`).
    Fail(String),
    /// Error general de la API: `kind` = validation, path-not-found, auth,
    /// internal; `message` = detalle (p. ej. `NotAllowedWithReadOnly`).
    Api { kind: String, message: String },
    /// Demasiados pedidos (HTTP 429): esperar antes de reintentar.
    RateLimited,
    /// No se pudo hablar con playit (red, respuesta que no es JSON…).
    Http(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Fail(m) => write!(f, "playit: {m}"),
            ApiError::Api { kind, message } => write!(f, "playit ({kind}): {message}"),
            ApiError::RateLimited => write!(f, "playit: too many requests, try again later"),
            ApiError::Http(m) => write!(f, "playit unreachable: {m}"),
        }
    }
}

pub struct Api {
    http: reqwest::Client,
    base: String,
    key: Option<String>,
}

/// Respuesta de `/claim/setup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaimSetup {
    /// Nadie abrió todavía la página del vínculo.
    WaitingForUserVisit,
    /// La página está abierta; falta que el usuario apruebe.
    WaitingForUser,
    Accepted,
    Rejected,
    /// Un valor que esta versión del panel no conoce.
    Other(String),
}

/// Lo que playit dice del agente dueño de la clave (`/agents/rundata`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunData {
    pub agent_id: String,
    /// `self-managed` es el único que puede crear túneles (§7.4b).
    pub agent_type: String,
    /// `guest`, `email-not-verified`, `verified`…
    pub account_status: String,
}

/// Puertos de la cuenta: permitidos y usados.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ports {
    pub allowed: u32,
    pub claimed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tunnel {
    pub id: String,
    pub name: Option<String>,
    pub tunnel_type: Option<String>,
    pub port_type: String,
    /// Prendido en playit (el usuario o el panel pueden apagarlo).
    pub active: bool,
    /// Por qué playit lo tiene apagado (`requires-premium`,
    /// `over-port-limit`…).
    pub disabled_reason: Option<String>,
    /// `pending`, `disabled` o `allocated`.
    pub alloc_status: String,
    /// Dirección pública, cuando ya está asignada.
    pub host: Option<String>,
    pub port: Option<u16>,
    /// Registro SRV (Minecraft: entrar sin escribir el puerto).
    pub srv: Option<String>,
    /// A dónde lleva en esta PC.
    pub agent_id: Option<String>,
    pub local_ip: Option<String>,
    pub local_port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TunnelList {
    pub tunnels: Vec<Tunnel>,
    pub tcp: Ports,
    pub udp: Ports,
}

/// Plantillas de playit para las que el panel crea túneles (lista cerrada:
/// lo que venga del juego se compara contra esta lista).
pub const TUNNEL_TYPES: [&str; 2] = ["terraria", "minecraft-java"];

impl Api {
    pub fn new(http: reqwest::Client, base: impl Into<String>, key: Option<String>) -> Self {
        Self { http, base: base.into().trim_end_matches('/').to_string(), key }
    }

    fn hide(&self, text: &str) -> String {
        match &self.key {
            Some(k) if !k.is_empty() => text.replace(k.as_str(), "[OCULTO]"),
            _ => text.to_string(),
        }
    }

    async fn call<T: DeserializeOwned>(&self, path: &str, body: &impl Serialize) -> Result<T, ApiError> {
        let mut req = self.http.post(format!("{}{}", self.base, path)).json(body);
        if let Some(k) = &self.key {
            req = req.header(reqwest::header::AUTHORIZATION, format!("Agent-Key {k}"));
        }
        let resp = req.send().await.map_err(|e| ApiError::Http(self.hide(&e.to_string())))?;
        let status = resp.status();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(ApiError::RateLimited);
        }
        let text = resp.text().await.map_err(|e| ApiError::Http(self.hide(&e.to_string())))?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| ApiError::Http(format!("HTTP {} with an unexpected answer", status.as_u16())))?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        match v.get("status").and_then(Value::as_str) {
            Some("success") => serde_json::from_value(data)
                .map_err(|e| ApiError::Http(format!("unexpected answer: {}", self.hide(&e.to_string())))),
            Some("fail") => Err(ApiError::Fail(self.hide(&value_text(&data)))),
            Some("error") => Err(ApiError::Api {
                kind: self.hide(&value_text(data.get("type").unwrap_or(&Value::Null))),
                message: self.hide(&value_text(data.get("message").unwrap_or(&Value::Null))),
            }),
            _ => Err(ApiError::Http(format!("HTTP {} with an unexpected answer", status.as_u16()))),
        }
    }

    /// Pregunta en qué va el vínculo del código (`/claim/setup`). El agente
    /// se pide **`self-managed`**: el único que puede crear túneles (§7.4b).
    pub async fn claim_setup(&self, code: &str, version: &str) -> Result<ClaimSetup, ApiError> {
        let r: String = self
            .call("/claim/setup", &json!({ "code": code, "agent_type": "self-managed", "version": version }))
            .await?;
        Ok(match r.as_str() {
            "WaitingForUserVisit" => ClaimSetup::WaitingForUserVisit,
            "WaitingForUser" => ClaimSetup::WaitingForUser,
            "UserAccepted" => ClaimSetup::Accepted,
            "UserRejected" => ClaimSetup::Rejected,
            _ => ClaimSetup::Other(r),
        })
    }

    /// Cambia un código aprobado por la clave del agente (`/claim/exchange`).
    pub async fn claim_exchange(&self, code: &str) -> Result<String, ApiError> {
        #[derive(serde::Deserialize)]
        struct Key {
            secret_key: String,
        }
        let k: Key = self.call("/claim/exchange", &json!({ "code": code })).await?;
        Ok(k.secret_key)
    }

    pub async fn rundata(&self) -> Result<RunData, ApiError> {
        let v: Value = self.call("/agents/rundata", &json!({})).await?;
        Ok(RunData {
            agent_id: str_field(&v, "agent_id").unwrap_or_default(),
            agent_type: str_field(&v, "agent_type").unwrap_or_default(),
            account_status: str_field(&v, "account_status").unwrap_or_default(),
        })
    }

    pub async fn tunnels_list(&self) -> Result<TunnelList, ApiError> {
        let v: Value = self.call("/tunnels/list", &json!({ "tunnel_id": null, "agent_id": null })).await?;
        Ok(parse_tunnel_list(&v))
    }

    /// Crea un túnel hacia `127.0.0.1:<local_port>` de este agente. Devuelve
    /// su id.
    pub async fn tunnels_create(
        &self,
        agent_id: &str,
        tunnel_type: &str,
        local_port: u16,
        name: &str,
    ) -> Result<String, ApiError> {
        if !TUNNEL_TYPES.contains(&tunnel_type) {
            return Err(ApiError::Fail(format!("unsupported tunnel type {tunnel_type}")));
        }
        #[derive(serde::Deserialize)]
        struct Id {
            id: String,
        }
        let r: Id = self
            .call(
                "/tunnels/create",
                &json!({
                    "name": name,
                    "tunnel_type": tunnel_type,
                    "port_type": "tcp",
                    "port_count": 1,
                    "origin": { "type": "agent", "data": {
                        "agent_id": agent_id, "local_ip": "127.0.0.1", "local_port": local_port } },
                    "enabled": true,
                    "alloc": null,
                    "firewall_id": null,
                    "proxy_protocol": null,
                }),
            )
            .await?;
        Ok(r.id)
    }

    /// Prende o apaga un túnel sin borrarlo.
    pub async fn tunnels_enable(&self, tunnel_id: &str, enabled: bool) -> Result<(), ApiError> {
        let _: Value = self.call("/tunnels/enable", &json!({ "tunnel_id": tunnel_id, "enabled": enabled })).await?;
        Ok(())
    }

    pub async fn tunnels_delete(&self, tunnel_id: &str) -> Result<(), ApiError> {
        let _: Value = self.call("/tunnels/delete", &json!({ "tunnel_id": tunnel_id })).await?;
        Ok(())
    }
}

/// Texto de un valor: el string tal cual; si no, JSON compacto.
fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn str_field(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}

fn ports(v: Option<&Value>) -> Ports {
    let n = |k: &str| v.and_then(|v| v.get(k)).and_then(Value::as_u64).unwrap_or(0) as u32;
    Ports { allowed: n("allowed"), claimed: n("claimed") }
}

fn port(v: Option<&Value>) -> Option<u16> {
    v.and_then(Value::as_u64).and_then(|n| u16::try_from(n).ok())
}

fn parse_tunnel_list(v: &Value) -> TunnelList {
    let tunnels = v
        .get("tunnels")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(parse_tunnel).collect())
        .unwrap_or_default();
    TunnelList { tunnels, tcp: ports(v.get("tcp_alloc")), udp: ports(v.get("udp_alloc")) }
}

fn parse_tunnel(t: &Value) -> Option<Tunnel> {
    let alloc = t.get("alloc");
    let alloc_status = alloc.and_then(|a| str_field(a, "status")).unwrap_or_default();
    let ad = alloc.and_then(|a| a.get("data")).filter(|_| alloc_status == "allocated");
    let origin = t.get("origin").filter(|o| o.get("type").and_then(Value::as_str) == Some("agent"));
    let od = origin.and_then(|o| o.get("data"));
    Some(Tunnel {
        id: str_field(t, "id")?,
        name: str_field(t, "name"),
        tunnel_type: str_field(t, "tunnel_type"),
        port_type: str_field(t, "port_type").unwrap_or_default(),
        active: t.get("active").and_then(Value::as_bool).unwrap_or(false),
        disabled_reason: str_field(t, "disabled_reason")
            .or_else(|| alloc.and_then(|a| a.get("data")).and_then(|d| str_field(d, "reason"))),
        host: ad.and_then(|d| str_field(d, "assigned_domain")),
        port: port(ad.and_then(|d| d.get("port_start"))),
        srv: ad.and_then(|d| str_field(d, "assigned_srv")),
        agent_id: od.and_then(|d| str_field(d, "agent_id")),
        local_ip: od.and_then(|d| str_field(d, "local_ip")),
        local_port: port(od.and_then(|d| d.get("local_port"))),
        alloc_status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_la_lista_de_tuneles_como_la_da_playit() {
        // Forma real de `/tunnels/list` (TUNELES §9.3), con un túnel asignado
        // y uno apagado por límite.
        let v = json!({
            "tunnels": [
                { "id": "11111111-1111-1111-1111-111111111111", "name": "terraria", "tunnel_type": "terraria",
                  "port_type": "tcp", "port_count": 1, "active": true, "disabled_reason": null,
                  "alloc": { "status": "allocated", "data": { "assigned_domain": "wap-raider.tun.ply.gg",
                     "port_start": 5022, "port_end": 5022, "assigned_srv": null } },
                  "origin": { "type": "agent", "data": { "agent_id": "a-1", "agent_name": "x",
                     "local_ip": "127.0.0.1", "local_port": 7777 } } },
                { "id": "22222222-2222-2222-2222-222222222222", "name": null, "tunnel_type": null,
                  "port_type": "tcp", "active": false,
                  "alloc": { "status": "disabled", "data": { "reason": "over-port-limit" } } }
            ],
            "tcp_alloc": { "allowed": 4, "claimed": 1, "desired": 1 },
            "udp_alloc": { "allowed": 4, "claimed": 0, "desired": 0 }
        });
        let l = parse_tunnel_list(&v);
        assert_eq!(l.tcp, Ports { allowed: 4, claimed: 1 });
        assert_eq!(l.udp, Ports { allowed: 4, claimed: 0 });
        assert_eq!(l.tunnels.len(), 2);
        let a = &l.tunnels[0];
        assert_eq!(a.host.as_deref(), Some("wap-raider.tun.ply.gg"));
        assert_eq!(a.port, Some(5022));
        assert_eq!(a.local_port, Some(7777));
        assert_eq!(a.agent_id.as_deref(), Some("a-1"));
        assert!(a.active);
        let b = &l.tunnels[1];
        assert!(!b.active);
        assert_eq!(b.alloc_status, "disabled");
        assert_eq!(b.disabled_reason.as_deref(), Some("over-port-limit"));
        assert_eq!(b.host, None);
    }
}
