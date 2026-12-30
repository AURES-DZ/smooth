//! Paired-device state: registration, revocation, scope standing, and
//! connection staleness, parsed from the contract fixtures. Pure logic only;
//! nothing here opens a socket or writes the phone repo.

use crate::date::Date;
use crate::pairing::{Envelope, Error};
use serde::Deserialize;
use serde_json::Value;

fn payload(raw: &str, kind: &str) -> Result<Value, Error> {
    Envelope::parse(raw, kind)
}

/// A contract timestamp `"YYYY-MM-DDTHH:MM:SSZ"` as epoch seconds.
pub(crate) fn epoch_secs(stamp: &str) -> Option<i64> {
    let b = stamp.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let date = Date::parse(&stamp[..10])?;
    let h: i64 = stamp[11..13].parse().ok()?;
    let m: i64 = stamp[14..16].parse().ok()?;
    let s: i64 = stamp[17..19].parse().ok()?;
    Some(date.at(h * 60 + m) + s)
}

/// A revocation stamp still counts as in the future while it is after `now`.
/// An unverifiable timestamp fails closed (treated as revoked / not active).
fn not_yet(revoked: Option<&str>, now: &str) -> bool {
    match revoked {
        None => epoch_secs(now).is_some(),
        Some(r) => match (epoch_secs(r), epoch_secs(now)) {
            (Some(rv), Some(n)) => n < rv,
            _ => false,
        },
    }
}

#[derive(Deserialize, Default)]
struct Constraints {
    #[serde(default)]
    packages: Vec<String>,
    #[serde(default)]
    rate_per_minute: Option<u64>,
    #[serde(default)]
    allowed_actions: Vec<String>,
}

/// One scope of a registration or a standalone authorization.
#[derive(Clone, Debug, PartialEq)]
pub struct Scope {
    pub name: String,
    pub risk: String,
    pub packages: Vec<String>,
    pub allowed_actions: Vec<String>,
    pub rate_per_minute: Option<u64>,
    pub expires_at: String,
    pub revoked_at: Option<String>,
}

impl Scope {
    pub fn parse(raw: &str) -> Result<Scope, Error> {
        let v = payload(raw, "AuthorizationScope")?;
        #[derive(Deserialize)]
        struct ScopePayload {
            name: String,
            risk: String,
            constraints: Constraints,
            expires_at: String,
            revoked_at: Option<String>,
        }
        let p: ScopePayload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(Scope {
            packages: p.constraints.packages,
            allowed_actions: p.constraints.allowed_actions,
            rate_per_minute: p.constraints.rate_per_minute,
            name: p.name,
            risk: p.risk,
            expires_at: p.expires_at,
            revoked_at: p.revoked_at,
        })
    }
    fn from_raw(name: String, risk: String, constraints: Constraints, expires_at: String, revoked_at: Option<String>) -> Scope {
        Scope { name, risk, packages: constraints.packages, allowed_actions: constraints.allowed_actions, rate_per_minute: constraints.rate_per_minute, expires_at, revoked_at }
    }
    /// A scope is standing while it has not been revoked and not expired.
    /// Unparseable timestamps fail closed.
    pub fn standing(&self, now: &str) -> bool {
        match (epoch_secs(&self.expires_at), epoch_secs(now)) {
            (Some(exp), Some(n)) => not_yet(self.revoked_at.as_deref(), now) && n < exp,
            _ => false,
        }
    }
    /// Only a `sensitive` scope's allowlist can name an action.
    pub fn allows_action(&self, action: &str) -> bool {
        self.risk == "sensitive" && self.allowed_actions.iter().any(|a| a == action)
    }
}

/// A device registration from the contract fixtures.
#[derive(Clone, Debug, PartialEq)]
pub struct Registration {
    pub device_id: String,
    pub phone_name: String,
    pub credential_id: Option<String>,
    pub revoked_at: Option<String>,
    pub expires_at: String,
    pub scopes: Vec<Scope>,
}

impl Registration {
    pub fn parse(raw: &str) -> Result<Registration, Error> {
        let v = payload(raw, "DeviceRegistration")?;
        #[derive(Deserialize)]
        struct PhoneInfo {
            name: String,
        }
        #[derive(Deserialize)]
        struct RegPayload {
            device_id: String,
            phone: PhoneInfo,
            scopes: Vec<RawScope>,
            credential_id: Option<String>,
            revoked_at: Option<String>,
            expires_at: String,
        }
        #[derive(Deserialize)]
        struct RawScope {
            name: String,
            risk: String,
            constraints: Constraints,
            expires_at: String,
            revoked_at: Option<String>,
        }
        let p: RegPayload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(Registration {
            device_id: p.device_id,
            phone_name: p.phone.name,
            credential_id: p.credential_id,
            revoked_at: p.revoked_at,
            expires_at: p.expires_at,
            scopes: p.scopes.into_iter().map(|s| Scope::from_raw(s.name, s.risk, s.constraints, s.expires_at, s.revoked_at)).collect(),
        })
    }
    /// The registration is live while it has not been revoked and not expired.
    /// Unparseable timestamps fail closed.
    pub fn active(&self, now: &str) -> bool {
        match (epoch_secs(&self.expires_at), epoch_secs(now)) {
            (Some(exp), Some(n)) => not_yet(self.revoked_at.as_deref(), now) && n < exp,
            _ => false,
        }
    }
    pub fn standing_scope(&self, now: &str, name: &str) -> bool {
        self.scopes.iter().any(|s| s.name == name && s.standing(now))
    }
    /// An action is allowed while the registration is live and a standing
    /// `sensitive` scope allowlists it.
    pub fn allows_action(&self, now: &str, action: &str) -> bool {
        if !self.active(now) {
            return false;
        }
        self.scopes.iter().any(|s| s.allows_action(action) && s.standing(now))
    }
}

/// A connection status from the contract fixtures.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub device_id: String,
    pub state: String,
    pub last_heartbeat_at: String,
    pub stale_after_seconds: u64,
    pub expires_at: String,
    pub endpoint_hint: String,
}

impl Connection {
    pub fn parse(raw: &str) -> Result<Connection, Error> {
        let v = payload(raw, "ConnectionStatus")?;
        #[derive(Deserialize)]
        struct StreamInfo {
            endpoint_hint: String,
        }
        #[derive(Deserialize)]
        struct ConnPayload {
            device_id: String,
            state: String,
            last_heartbeat_at: String,
            stale_after_seconds: u64,
            expires_at: String,
            stream: StreamInfo,
        }
        let p: ConnPayload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(Connection {
            device_id: p.device_id,
            state: p.state,
            last_heartbeat_at: p.last_heartbeat_at,
            stale_after_seconds: p.stale_after_seconds,
            expires_at: p.expires_at,
            endpoint_hint: p.stream.endpoint_hint,
        })
    }
    /// The connection is stale once the last heartbeat is older than
    /// `stale_after_seconds` or once `expires_at` is reached.
    /// Unparseable timestamps fail closed.
    pub fn stale(&self, now: &str) -> bool {
        match (epoch_secs(&self.last_heartbeat_at), epoch_secs(&self.expires_at), epoch_secs(now)) {
            (Some(hb), Some(exp), Some(at)) => at >= hb + self.stale_after_seconds as i64 || at >= exp,
            // Fail-closed: an unverifiable timestamp is never fresh.
            _ => true,
        }
    }
}

/// A heartbeat from the contract fixtures.
#[derive(Clone, Debug, PartialEq)]
pub struct Heartbeat {
    pub device_id: String,
    pub sequence: i64,
    pub state: String,
    pub expires_at: String,
}

impl Heartbeat {
    pub fn parse(raw: &str) -> Result<Heartbeat, Error> {
        let v = payload(raw, "Heartbeat")?;
        #[derive(Deserialize)]
        struct HbPayload {
            device_id: String,
            sequence: i64,
            state: String,
            expires_at: String,
        }
        let p: HbPayload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(Heartbeat { device_id: p.device_id, sequence: p.sequence, state: p.state, expires_at: p.expires_at })
    }
    /// A heartbeat is live while it has not expired.
    /// Unparseable timestamps fail closed.
    pub fn active(&self, now: &str) -> bool {
        match (epoch_secs(&self.expires_at), epoch_secs(now)) {
            (Some(exp), Some(n)) => n < exp,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REG: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/device_registration.json");
    const REG_REVOKED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/device_registration_revoked.json");
    const SCOPE: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/authorization_scope.json");
    const SCOPE_REVOKED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/authorization_scope_revoked.json");
    const CONN: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/connection_status.json");
    const HB_DEGRADED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/heartbeat_degraded.json");
    const NOW: &str = "2026-12-26T14:01:00Z";
    const LATER: &str = "2026-12-26T14:05:00Z";

    #[test]
    fn the_golden_registration_grants_standing_scopes_and_actions() {
        let r = Registration::parse(REG).unwrap();
        assert!(r.active(NOW));
        assert!(r.standing_scope(NOW, "status.read"));
        assert!(r.standing_scope(NOW, "notifications.receive"));
        assert!(r.standing_scope(NOW, "commands.execute"));
        assert!(r.allows_action(NOW, "status.get"));
        assert!(r.allows_action(NOW, "taskbar.restore"));
        assert!(!r.allows_action(NOW, "remote.hide"));
        assert!(!r.allows_action(NOW, "shell.run"));
    }

    #[test]
    fn a_revoked_registration_grants_nothing() {
        let r = Registration::parse(REG_REVOKED).unwrap();
        // Before the revocation stamp the registration is still live and the
        // remaining scope (status.read) still stands.
        assert!(r.active(NOW));
        assert!(r.standing_scope(NOW, "status.read"));
        assert!(!r.allows_action(NOW, "taskbar.restore")); // commands.execute not present
                                                           // After it, nothing is standing or allowed.
        assert!(!r.active(LATER));
        assert!(!r.standing_scope(LATER, "status.read"));
        assert!(!r.standing_scope(LATER, "commands.execute"));
        assert!(!r.allows_action(LATER, "taskbar.restore"));
    }

    #[test]
    fn a_revoked_scope_is_dead_only_after_its_revocation_stamp() {
        let s = Scope::parse(SCOPE).unwrap();
        assert!(s.standing(NOW));
        let s2 = Scope::parse(SCOPE_REVOKED).unwrap();
        assert!(s2.standing(NOW)); // the revocation stamp is later
        assert!(!s2.standing(LATER));
    }

    #[test]
    fn connection_staleness_uses_the_heartbeat_age() {
        let c = Connection::parse(CONN).unwrap();
        assert_eq!(c.state, "connected");
        assert!(!c.stale(NOW));
        assert!(c.stale("2026-12-26T14:02:00Z")); // last heartbeat 14:00:30 + 90s
        // Fail-closed: an unparseable `now` must never read as fresh.
        assert!(c.stale("not-a-timestamp"));
        // Expiry also makes the connection stale, even with a fresh heartbeat.
        let mut early = c.clone();
        early.expires_at = "2026-12-26T14:01:10Z".into();
        assert!(early.stale("2026-12-26T14:01:10Z"));
        early.expires_at = "not-a-timestamp".into();
        assert!(early.stale("2026-12-26T14:01:00Z"));
    }

    #[test]
    fn a_degraded_heartbeat_reports_its_state_and_expiry() {
        let h = Heartbeat::parse(HB_DEGRADED).unwrap();
        assert_eq!(h.state, "degraded");
        assert!(h.active(NOW));
        assert!(!h.active(LATER)); // expires at 14:04
    }

    #[test]
    fn malformed_timestamps_fail_closed_for_active_and_standing() {
        let reg = Registration::parse(REG).unwrap();
        assert!(!reg.active("not-a-timestamp"));
        assert!(!reg.standing_scope("not-a-timestamp", "status.read"));
        assert!(!reg.allows_action("not-a-timestamp", "status.get"));

        let scope = Scope::parse(SCOPE).unwrap();
        assert!(!scope.standing("not-a-timestamp"));

        let mut bad_exp = reg.clone();
        bad_exp.expires_at = "bad".into();
        assert!(!bad_exp.active(NOW));

        let mut bad_rev = reg.clone();
        bad_rev.revoked_at = Some("bad".into());
        assert!(!bad_rev.active(NOW)); // unverifiable revocation => fail closed

        let mut bad_scope_exp = scope.clone();
        bad_scope_exp.expires_at = "bad".into();
        assert!(!bad_scope_exp.standing(NOW));

        let hb = Heartbeat::parse(HB_DEGRADED).unwrap();
        assert!(!hb.active("not-a-timestamp"));
        let mut bad_hb = hb.clone();
        bad_hb.expires_at = "bad".into();
        assert!(!bad_hb.active(NOW));
    }
}
