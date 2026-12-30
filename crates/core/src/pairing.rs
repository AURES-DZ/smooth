//! Pairing with a Phone Server, as pure logic: the messages of
//! `docs/PHONE-SERVER-PROTOCOL.md` (`phoneserver-smooth/v1`) are parsed and checked, and the
//! pairing state machine is decided here. No network lives here, and nothing connects until
//! `config::PhoneCfg::mcp_enabled` is turned on by the user.
//!
//! The exact QR payload format is still an open Phase-2 decision (acceptance §4), so
//! [`parse_scanned`] is deliberately narrow: it accepts only a code and its expiry, and
//! refuses anything carrying a secret.

use crate::config::PhoneCfg;
use crate::device::epoch_secs;
use serde::Deserialize;
use std::fmt;

pub const PROTOCOL: &str = "phoneserver-smooth/v1";
/// A QR code holds at most this many bytes here (`qr.rs`, lowest error correction).
const QR_MAX: usize = 858;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    BadJson,
    BadEnvelope,
    WrongType,
    Missing(&'static str),
    MasterToken,
    ScopeEscalation,
    IdMismatch,
    SecretInQr,
    BadQr,
    AlreadyUsed,
    TicketTooLong,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadJson => write!(f, "not valid JSON"),
            Error::BadEnvelope => write!(f, "not a phoneserver-smooth/v1 envelope"),
            Error::WrongType => write!(f, "unexpected message type"),
            Error::Missing(what) => write!(f, "missing {what}"),
            Error::MasterToken => write!(f, "a master token is never accepted"),
            Error::ScopeEscalation => write!(f, "approved scopes go beyond what was requested"),
            Error::IdMismatch => write!(f, "the approval answers a different request"),
            Error::SecretInQr => write!(f, "a pairing code never carries a secret"),
            Error::BadQr => write!(f, "not a pairing code"),
            Error::AlreadyUsed => write!(f, "a pairing ticket works once"),
            Error::TicketTooLong => write!(f, "a pairing ticket lives at most 300 seconds"),
        }
    }
}
impl std::error::Error for Error {}

#[derive(Deserialize)]
pub(crate) struct Envelope {
    protocol: String,
    #[serde(rename = "type")]
    kind: String,
    message_id: String,
    sent_at: String,
    correlation_id: String,
    idempotency_key: String,
    payload: serde_json::Value,
}
impl Envelope {
    pub(crate) fn parse(text: &str, kind: &str) -> Result<serde_json::Value, Error> {
        let e: Envelope = serde_json::from_str(text).map_err(|_| Error::BadJson)?;
        if e.protocol != PROTOCOL || e.kind != kind || e.message_id.is_empty() || e.sent_at.is_empty() || e.correlation_id.is_empty() || e.idempotency_key.is_empty() {
            return Err(Error::BadEnvelope);
        }
        Ok(e.payload)
    }
}
fn field<'a>(v: &'a serde_json::Value, key: &'static str) -> Result<&'a serde_json::Value, Error> {
    v.get(key).filter(|x| !x.is_null()).ok_or(Error::Missing(key))
}
fn text(v: &serde_json::Value, key: &'static str) -> Result<String, Error> {
    field(v, key).and_then(|x| x.as_str().map(str::to_owned).ok_or(Error::Missing(key)))
}
fn texts(v: &serde_json::Value, key: &'static str) -> Result<Vec<String>, Error> {
    field(v, key)?.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).filter(|a: &Vec<String>| !a.is_empty()).ok_or(Error::Missing(key))
}
/// Both stamps are UTC `…Z` of the same shape; treat an unverifiable stamp as
/// expired (fail-closed) so a malformed expiry never keeps a ticket alive.
fn past(stamp: &str, now: &str) -> bool {
    match (epoch_secs(stamp), epoch_secs(now)) {
        (Some(s), Some(n)) => n >= s,
        _ => true,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PairingRequest {
    pub id: String,
    pub code: String,
    pub scopes: Vec<String>,
    pub expires_at: String,
}
impl PairingRequest {
    pub fn parse(raw: &str) -> Result<PairingRequest, Error> {
        let p = Envelope::parse(raw, "PairingRequest")?;
        let desktop = field(&p, "desktop")?;
        for key in ["name", "platform", "app_id", "device_fingerprint"] {
            text(desktop, key)?;
        }
        text(&p, "client_nonce")?;
        Ok(PairingRequest { id: text(&p, "pairing_request_id")?, code: text(&p, "pairing_code")?, scopes: texts(&p, "requested_scopes")?, expires_at: text(&p, "expires_at")? })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Credential {
    pub id: String,
    pub expires_at: String,
    pub rotation_due_at: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PairingState {
    Approved { device_id: String, credential: Credential, scopes: Vec<String> },
    Denied,
    Expired,
}

/// The answer to a request: only an approval scoped inside what was asked for, carrying a
/// device credential that is not the master token, is ever accepted.
pub fn decide(request: &PairingRequest, approval_text: &str, now: &str) -> Result<PairingState, Error> {
    let p = Envelope::parse(approval_text, "PairingApproval")?;
    if text(&p, "pairing_request_id")? != request.id {
        return Err(Error::IdMismatch);
    }
    text(&p, "pairing_approval_id")?;
    let expires_at = text(&p, "expires_at")?;
    if past(request.expires_at.as_str(), now) || past(expires_at.as_str(), now) {
        return Ok(PairingState::Expired);
    }
    match text(&p, "decision")?.as_str() {
        "denied" => {
            if p.get("credential").is_some_and(|c| !c.is_null()) || p.get("device_id").is_some_and(|d| !d.is_null()) {
                return Err(Error::BadEnvelope);
            }
            Ok(PairingState::Denied)
        }
        "approved" => {
            let scopes = texts(&p, "approved_scopes")?;
            if !scopes.iter().all(|s| request.scopes.contains(s)) {
                return Err(Error::ScopeEscalation);
            }
            let cred = field(&p, "credential")?;
            if cred.get("is_master_token").and_then(|x| x.as_bool()) != Some(false) {
                return Err(Error::MasterToken);
            }
            Ok(PairingState::Approved {
                device_id: text(&p, "device_id")?,
                credential: Credential { id: text(cred, "credential_id")?, expires_at: text(cred, "expires_at")?, rotation_due_at: text(cred, "rotation_due_at")? },
                scopes,
            })
        }
        _ => Err(Error::BadEnvelope),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct McpIdentity {
    pub write_allowed: bool,
    pub revoked: bool,
    /// (name, risk) of the scopes that stand.
    pub scopes: Vec<(String, String)>,
}
impl McpIdentity {
    pub fn parse(raw: &str) -> Result<McpIdentity, Error> {
        let p = Envelope::parse(raw, "MCPIdentity")?;
        if p.get("is_master_token").and_then(|x| x.as_bool()) != Some(false) || text(&p, "credential_kind")? != "device_scoped" {
            return Err(Error::MasterToken);
        }
        if text(&p, "issuer")? != "phoneserver" || text(&p, "audience")? != "phoneserver-mcp" {
            return Err(Error::BadEnvelope);
        }
        let device_id = text(&p, "device_id")?;
        if text(&p, "subject")? != format!("desktop:{device_id}") {
            return Err(Error::BadEnvelope);
        }
        let scopes = field(&p, "scopes")?
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|s| s.get("revoked_at").is_none_or(|r| r.is_null()))
                    .filter_map(|s| Some((s.get("name")?.as_str()?.to_owned(), s.get("risk")?.as_str()?.to_owned())))
                    .collect::<Vec<_>>()
            })
            .filter(|a: &Vec<_>| !a.is_empty())
            .ok_or(Error::Missing("scopes"))?;
        Ok(McpIdentity { write_allowed: p.get("write_allowed").and_then(|x| x.as_bool()).unwrap_or(false), revoked: p.get("revoked_at").is_some_and(|r| !r.is_null()), scopes })
    }
    /// A write needs every gate open at once: the user turned MCP on, the user allowed
    /// writes, the phone granted them, and the requested scope is the single known
    /// write scope (`mcp.write`). Unknown or read scopes never grant a write.
    pub fn write_scope(&self, cfg: &PhoneCfg, scope: &str) -> bool {
        scope == "mcp.write"
            && cfg.mcp_enabled
            && cfg.mcp_allow_write
            && self.write_allowed
            && !self.revoked
            && self.scopes.iter().any(|(n, risk)| n == "mcp.write" && risk == "write")
    }
}

/// What a scanned pairing code carries, and no more.
#[derive(Clone, Debug, PartialEq)]
pub struct ScannedCode {
    pub pairing_code: String,
    pub expires_at: Option<String>,
}
pub fn parse_scanned(text: &str) -> Result<ScannedCode, Error> {
    if text.len() > QR_MAX {
        return Err(Error::BadQr);
    }
    let v: serde_json::Value = serde_json::from_str(text.trim()).map_err(|_| Error::BadQr)?;
    let obj = v.as_object().ok_or(Error::BadQr)?;
    if obj.keys().any(|k| {
        let k = k.to_lowercase();
        k.contains("secret") || k.contains("token") || k.contains("credential") || k.contains("password")
    }) {
        return Err(Error::SecretInQr);
    }
    let code = obj.get("pairing_code").and_then(|x| x.as_str()).filter(|c| c.starts_with("psc_")).ok_or(Error::BadQr)?;
    Ok(ScannedCode { pairing_code: code.to_owned(), expires_at: obj.get("expires_at").and_then(|x| x.as_str()).map(str::to_owned) })
}

/// The payload the desktop puts inside its QR code (D-QR): the short-lived
/// pairing ticket and its expiry, never a secret or master token.
pub fn display_qr(request: &PairingRequest) -> Result<String, Error> {
    if !request.code.starts_with("psc_") {
        return Err(Error::BadQr);
    }
    let payload = serde_json::json!({
        "pairing_code": request.code,
        "expires_at": request.expires_at,
    })
    .to_string();
    if payload.len() > QR_MAX || crate::qr::code(&payload).is_none() {
        return Err(Error::BadQr);
    }
    Ok(payload)
}

/// Paste-code entry is the desktop's primary path (D-QR). It accepts either
/// the QR JSON payload or a bare `psc_` ticket code, and nothing else.
pub fn parse_pasted(text: &str) -> Result<ScannedCode, Error> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(Error::BadQr);
    }
    if trimmed.starts_with('{') {
        return parse_scanned(trimmed);
    }
    if trimmed.len() > 128 || !trimmed.starts_with("psc_") || !trimmed.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err(Error::BadQr);
    }
    let lower = trimmed.to_ascii_lowercase();
    if ["secret", "master", "password", "credential"].iter().any(|k| lower.contains(k)) {
        return Err(Error::SecretInQr);
    }
    Ok(ScannedCode { pairing_code: trimmed.to_owned(), expires_at: None })
}

/// What the desktop shows while a pairing ticket is open.
#[derive(Clone, Debug, PartialEq)]
pub enum PairingStatus {
    Pending,
    Approved { device_id: String, credential: Credential, scopes: Vec<String> },
    Denied,
    Expired,
}

/// Desktop-side pairing session: displays/accepts the ticket, never
/// self-approves, and spends the code on the first answer, denial or expiry.
#[derive(Clone, Debug, PartialEq)]
pub struct PairingSession {
    pub request: PairingRequest,
    pub status: PairingStatus,
    code_spent: bool,
}

impl PairingSession {
    /// A fresh ticket must expire within 300 seconds (acceptance §3) and is
    /// already expired once `now` reaches `expires_at`.
    pub fn start(request: PairingRequest, now: &str) -> Result<PairingSession, Error> {
        let expires = epoch_secs(&request.expires_at).ok_or(Error::BadEnvelope)?;
        let current = epoch_secs(now).ok_or(Error::BadEnvelope)?;
        if !request.code.starts_with("psc_") {
            return Err(Error::BadQr);
        }
        if expires <= current {
            return Ok(PairingSession { request, status: PairingStatus::Expired, code_spent: true });
        }
        if expires - current > 300 {
            return Err(Error::TicketTooLong);
        }
        display_qr(&request)?;
        Ok(PairingSession { request, status: PairingStatus::Pending, code_spent: false })
    }

    /// Advances the clock: an unanswered ticket expires and its code is void.
    pub fn tick(&mut self, now: &str) {
        if self.status == PairingStatus::Pending && past(&self.request.expires_at, now) {
            self.status = PairingStatus::Expired;
            self.code_spent = true;
        }
    }

    /// Records the phone's explicit answer. A second answer, or any answer to
    /// an expired/denied ticket, is refused with [`Error::AlreadyUsed`].
    pub fn answer(&mut self, approval_text: &str, now: &str) -> Result<&PairingStatus, Error> {
        self.tick(now);
        if self.code_spent || self.status != PairingStatus::Pending {
            return Err(Error::AlreadyUsed);
        }
        let next = match decide(&self.request, approval_text, now)? {
            PairingState::Approved { device_id, credential, scopes } => PairingStatus::Approved { device_id, credential, scopes },
            PairingState::Denied => PairingStatus::Denied,
            PairingState::Expired => PairingStatus::Expired,
        };
        self.status = next;
        self.code_spent = true;
        Ok(&self.status)
    }

    /// True only while the ticket is still open for an explicit answer.
    pub fn can_pair(&self, now: &str) -> bool {
        self.status == PairingStatus::Pending && !past(&self.request.expires_at, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const REQUEST: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/pairing_request.json");
    const APPROVAL: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/pairing_approval.json");
    const DENIED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/pairing_denied.json");
    const IDENTITY: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/mcp_identity.json");
    const NOW: &str = "2026-12-26T14:01:00Z";

    fn mutated(fixture: &str, change: &str, to: &str) -> String {
        assert!(fixture.contains(change), "fixture drifted: {change}");
        fixture.replace(change, to)
    }

    #[test]
    fn the_golden_pairing_flow_decides() {
        let request = PairingRequest::parse(REQUEST).unwrap();
        assert_eq!(request.scopes.len(), 4);
        match decide(&request, APPROVAL, NOW).unwrap() {
            PairingState::Approved { device_id, credential, scopes } => {
                assert!(device_id.starts_with("dev_"));
                assert_eq!(credential.rotation_due_at, "2027-02-24T14:00:10Z");
                assert_eq!(scopes, ["status.read", "notifications.receive", "commands.execute"]);
            }
            other => panic!("{other:?}"),
        }
        // The denial fixture answers its own request, not the golden one.
        let denied_request = PairingRequest {
            id: "pr_00000000-0000-4000-8000-000000000078".into(),
            code: "psc_EXAMPLE_ONLY_code_0010".into(),
            scopes: vec!["status.read".into()],
            expires_at: "2026-12-26T14:08:00Z".into(),
        };
        assert_eq!(decide(&denied_request, DENIED, NOW), Ok(PairingState::Denied));
        // The same approval, answered after both messages ran out, is only an expiry.
        assert_eq!(decide(&request, APPROVAL, "2026-12-27T00:00:00Z"), Ok(PairingState::Expired));
    }

    #[test]
    fn nothing_beyond_the_request_is_ever_granted() {
        let request = PairingRequest::parse(REQUEST).unwrap();
        // An approved scope that was never requested.
        let more = mutated(APPROVAL, "\"notifications.receive\"", "\"mcp.invoke.write\"");
        assert_eq!(decide(&request, &more, NOW), Err(Error::ScopeEscalation));
        // The master token, dressed as a device credential.
        let master = mutated(APPROVAL, "\"is_master_token\": false", "\"is_master_token\": true");
        assert_eq!(decide(&request, &master, NOW), Err(Error::MasterToken));
        // Unproven is not a device credential either: missing/non-bool fails closed.
        let unproven = mutated(APPROVAL, "\"is_master_token\": false", "\"is_master_token\": null");
        assert_eq!(decide(&request, &unproven, NOW), Err(Error::MasterToken));
        // An answer to somebody else's request.
        let other = mutated(APPROVAL, "000000000065", "000000000099");
        assert_eq!(decide(&request, &other, NOW), Err(Error::IdMismatch));
    }

    #[test]
    fn a_denial_carries_no_credential() {
        let request = PairingRequest {
            id: "pr_00000000-0000-4000-8000-000000000078".into(),
            code: "psc_EXAMPLE_ONLY_code_0010".into(),
            scopes: vec!["status.read".into()],
            expires_at: "2026-12-26T14:08:00Z".into(),
        };
        let dressed = mutated(DENIED, "\"device_id\": null", "\"device_id\": \"dev_x\"");
        assert_eq!(decide(&request, &dressed, NOW), Err(Error::BadEnvelope));
    }

    #[test]
    fn writes_need_every_gate() {
        let identity = McpIdentity::parse(IDENTITY).unwrap();
        assert!(!identity.write_allowed && !identity.revoked);
        assert!(identity.scopes.iter().any(|(n, r)| n == "mcp.invoke.read" && r == "read"));
        let cfg = Config::default().phone;
        assert!(!cfg.mcp_enabled && !cfg.mcp_allow_write, "off until the user pairs a phone");
        let open = PhoneCfg { mcp_enabled: true, mcp_allow_write: true };
        // This identity grants no write, so even with both settings on nothing writes.
        assert!(!identity.write_scope(&open, "mcp.write"));
        let writing = McpIdentity { write_allowed: true, scopes: vec![("mcp.write".into(), "write".into())], ..identity.clone() };
        assert!(writing.write_scope(&open, "mcp.write"));
        assert!(!writing.write_scope(&cfg, "mcp.write"));
        // Unknown or non-write scopes never grant a write, even with a write scope present.
        assert!(!writing.write_scope(&open, "mcp.invoke.write"));
        assert!(!writing.write_scope(&open, "status.read"));
        // A revoked, or master-token, identity is never parsed into a writer at all.
        let master = mutated(IDENTITY, "\"is_master_token\": false", "\"is_master_token\": true");
        assert_eq!(McpIdentity::parse(&master), Err(Error::MasterToken));
        let unproven = mutated(IDENTITY, "\"is_master_token\": false", "\"is_master_token\": null");
        assert_eq!(McpIdentity::parse(&unproven), Err(Error::MasterToken));
        // The identity must stay bound to its desktop device.
        let wrong_subject = mutated(IDENTITY, "\"subject\": \"desktop:dev_00000000-0000-4000-8000-0000000000c9\"", "\"subject\": \"desktop:dev_other\"");
        assert_eq!(McpIdentity::parse(&wrong_subject), Err(Error::BadEnvelope));
    }

    #[test]
    fn dqr_desktop_displays_a_secret_free_qr_and_accepts_paste() {
        let request = PairingRequest::parse(REQUEST).unwrap();
        let payload = display_qr(&request).unwrap();
        assert!(payload.len() <= 858);
        assert!(crate::qr::code(&payload).is_some());
        let scanned = parse_scanned(&payload).unwrap();
        assert_eq!(scanned.pairing_code, request.code);
        assert_eq!(scanned.expires_at.as_deref(), Some("2026-12-26T14:05:00Z"));
        // Paste entry works with the bare ticket code as well as the QR JSON.
        assert_eq!(parse_pasted(&request.code).unwrap().pairing_code, request.code);
        assert_eq!(parse_pasted(&payload).unwrap().pairing_code, request.code);
        assert_eq!(parse_pasted("pscred_secret"), Err(Error::BadQr));
        assert_eq!(parse_pasted("psc_master_token"), Err(Error::SecretInQr));
        assert_eq!(parse_pasted(""), Err(Error::BadQr));
    }

    #[test]
    fn dqr_session_is_single_use_and_expires_the_code() {
        let request = PairingRequest::parse(REQUEST).unwrap();
        // 240 seconds left: inside the 300-second ticket ceiling.
        let mut session = PairingSession::start(request.clone(), NOW).unwrap();
        assert!(session.can_pair(NOW));
        assert_eq!(
            session.answer(APPROVAL, NOW).unwrap(),
            &PairingStatus::Approved {
                device_id: "dev_00000000-0000-4000-8000-0000000000c9".into(),
                credential: Credential { id: "cred_00000000-0000-4000-8000-0000000000ca".into(), expires_at: "2027-03-26T14:00:10Z".into(), rotation_due_at: "2027-02-24T14:00:10Z".into() },
                scopes: vec!["status.read".into(), "notifications.receive".into(), "commands.execute".into()],
            }
        );
        // No retry with the same code, even if the same approval is replayed.
        assert_eq!(session.answer(APPROVAL, NOW), Err(Error::AlreadyUsed));
        assert!(!session.can_pair(NOW));
        // Nothing auto-approves: a fresh session stays pending until answered.
        let pending = PairingSession::start(request.clone(), NOW).unwrap();
        assert_eq!(pending.status, PairingStatus::Pending);
        // A ticket longer than 300 seconds, or already expired, never opens.
        assert_eq!(PairingSession::start(request.clone(), "2026-12-26T13:59:00Z"), Err(Error::TicketTooLong));
        let mut late = PairingSession::start(request, NOW).unwrap();
        late.tick("2026-12-26T14:05:01Z");
        assert_eq!(late.status, PairingStatus::Expired);
        assert_eq!(late.answer(APPROVAL, "2026-12-26T14:05:01Z"), Err(Error::AlreadyUsed));
        // A denial is final for the ticket as well.
        let denied_request = PairingRequest {
            id: "pr_00000000-0000-4000-8000-000000000078".into(),
            code: "psc_EXAMPLE_ONLY_code_0010".into(),
            scopes: vec!["status.read".into()],
            expires_at: "2026-12-26T14:08:00Z".into(),
        };
        let mut denied = PairingSession::start(denied_request, "2026-12-26T14:04:00Z").unwrap();
        assert_eq!(denied.answer(DENIED, "2026-12-26T14:04:30Z").unwrap(), &PairingStatus::Denied);
        assert_eq!(denied.answer(DENIED, "2026-12-26T14:04:30Z"), Err(Error::AlreadyUsed));
    }

    #[test]
    fn a_scanned_code_carries_no_secret() {
        let ok = parse_scanned(r#"{"pairing_code":"psc_EXAMPLE_ONLY_code_0001","expires_at":"2026-12-26T14:05:00Z"}"#).unwrap();
        assert_eq!(ok.pairing_code, "psc_EXAMPLE_ONLY_code_0001");
        assert_eq!(parse_scanned(r#"{"pairing_code":"psc_x","secret":"nope"}"#), Err(Error::SecretInQr));
        assert_eq!(parse_scanned(r#"{"pairing_code":"psc_x","master_token":"nope"}"#), Err(Error::SecretInQr));
        assert_eq!(parse_scanned("psc_EXAMPLE_ONLY_code_0001"), Err(Error::BadQr));
        assert_eq!(parse_scanned(r#"{"other":"psc_x"}"#), Err(Error::BadQr));
    }

    #[test]
    fn malformed_expiry_fails_closed() {
        let request = PairingRequest {
            id: "pr_00000000-0000-4000-8000-000000000078".into(),
            code: "psc_EXAMPLE_ONLY_code_0010".into(),
            scopes: vec!["status.read".into()],
            expires_at: "not-a-timestamp".into(),
        };
        // A malformed expiry must never keep a ticket alive.
        assert!(!PairingSession { request: request.clone(), status: PairingStatus::Pending, code_spent: false }.can_pair(NOW));
        let mut s = PairingSession { request: request.clone(), status: PairingStatus::Pending, code_spent: false };
        s.tick(NOW);
        assert_eq!(s.status, PairingStatus::Expired);
        // decide() also fails closed on malformed expiry.
        let denied = DENIED;
        assert_eq!(decide(&request, denied, NOW), Ok(PairingState::Expired));
    }
}
