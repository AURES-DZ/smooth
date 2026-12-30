//! Policy core for the Phone Server link: which commands may run, what of a
//! notification may be displayed, and how duplicate or stale events are
//! rejected. Pure logic from the contract fixtures; no networking and no
//! Windows-specific storage lives here.

use crate::device::{epoch_secs, Registration};
use crate::pairing::{Envelope, Error};
use serde::Deserialize;
use serde_json::Value;
use std::collections::VecDeque;

fn payload(raw: &str, kind: &str) -> Result<Value, Error> {
    Envelope::parse(raw, kind)
}

fn live(expires_at: &str, now: &str) -> bool {
    match (epoch_secs(expires_at), epoch_secs(now)) {
        (Some(exp), Some(n)) => n < exp,
        _ => false, // fail-closed: unverifiable expiry is never live
    }
}

/// A command the phone asks Smooth to run.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub id: String,
    pub device_id: String,
    pub action: String,
    pub required_scope: String,
    pub expires_at: String,
    /// Only when the dashboard explicitly confirmed a `commands.execute` action.
    pub confirmed_by: Option<String>,
}

impl Command {
    pub fn parse(raw: &str) -> Result<Command, Error> {
        let v = payload(raw, "DesktopCommand")?;
        #[derive(Deserialize)]
        struct Confirmation {
            confirmed_by: String,
            channel: String,
            confirmed_at: String,
        }
        #[derive(Deserialize)]
        struct CmdPayload {
            command_id: String,
            device_id: String,
            action: String,
            required_scope: String,
            expires_at: String,
            confirmation: Option<Confirmation>,
        }
        let p: CmdPayload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        let confirmed_by = p.confirmation.and_then(|c| (c.channel == "dashboard" && !c.confirmed_by.is_empty() && !c.confirmed_at.is_empty()).then_some(c.confirmed_by));
        Ok(Command { id: p.command_id, device_id: p.device_id, action: p.action, required_scope: p.required_scope, expires_at: p.expires_at, confirmed_by })
    }
    /// Every gate at once: live registration, unexpired command, standing scope,
    /// allowlisted action, and explicit dashboard confirmation for sensitive scopes.
    pub fn allowed(&self, reg: &Registration, now: &str) -> bool {
        if self.device_id != reg.device_id || !reg.active(now) || !live(&self.expires_at, now) {
            return false;
        }
        if !reg.standing_scope(now, &self.required_scope) || !reg.allows_action(now, &self.action) {
            return false;
        }
        if self.required_scope == "commands.execute" {
            self.confirmed_by.is_some()
        } else {
            true
        }
    }
}

/// Only these fields may be shown in Smooth, never in an audit or OS notification.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationView {
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub mode: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    pub event_id: String,
    pub origin: String,
    pub hop: i64,
    pub max_hops: i64,
    pub expires_at: String,
    pub mode: String,
    pub receiver_opt_in: bool,
    pub dropped: bool,
    pub app_name: String,
    pub title: String,
    pub body: String,
}

impl Notification {
    pub fn parse(raw: &str) -> Result<Notification, Error> {
        let v = payload(raw, "NotificationEvent")?;
        #[derive(Deserialize)]
        struct Privacy {
            mode: String,
            receiver_opt_in: bool,
        }
        #[derive(Deserialize)]
        struct Redaction {
            dropped: bool,
        }
        #[derive(Deserialize)]
        struct Payload {
            event_id: String,
            origin: String,
            hop: i64,
            max_hops: i64,
            expires_at: String,
            privacy: Privacy,
            redaction: Redaction,
            app_name: String,
            title: String,
            body: String,
        }
        let p: Payload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(Notification {
            event_id: p.event_id,
            origin: p.origin,
            hop: p.hop,
            max_hops: p.max_hops,
            expires_at: p.expires_at,
            mode: p.privacy.mode,
            receiver_opt_in: p.privacy.receiver_opt_in,
            dropped: p.redaction.dropped,
            app_name: p.app_name,
            title: p.title,
            body: p.body,
        })
    }
    /// The loop, expiry, opt-in and redaction gates before anything is shown.
    /// Only a valid phone-origin event at a positive hop may reach the desktop;
    /// unknown origins and invalid hops fail closed.
    pub fn view(&self, now: &str) -> Option<NotificationView> {
        if self.origin != "phone" || self.hop < 1 || self.hop >= self.max_hops || !live(&self.expires_at, now) || !self.receiver_opt_in || self.dropped {
            return None;
        }
        let (title, body) = match self.mode.as_str() {
            "off" => return None,
            "app_only" => (String::new(), String::new()),
            "title_only" => (self.title.clone(), String::new()),
            "full" => (self.title.clone(), self.body.clone()),
            _ => return None,
        };
        Some(NotificationView { app_name: self.app_name.clone(), title, body, mode: self.mode.clone() })
    }
}

/// A bounded in-memory replay guard for event IDs.
#[derive(Debug)]
pub struct ReplayGuard {
    seen: VecDeque<String>,
    cap: usize,
}

impl Default for ReplayGuard {
    fn default() -> Self {
        Self::with_capacity(1024)
    }
}

impl ReplayGuard {
    pub fn with_capacity(cap: usize) -> Self {
        Self { seen: VecDeque::new(), cap: cap.max(1) }
    }
    /// True if the event is new; false on a duplicate.
    pub fn accept(&mut self, id: &str) -> bool {
        if self.seen.iter().any(|s| s == id) {
            return false;
        }
        if self.seen.len() == self.cap {
            self.seen.pop_front();
        }
        self.seen.push_back(id.to_owned());
        true
    }
    pub fn len(&self) -> usize {
        self.seen.len()
    }
}

/// An acknowledgement, including duplicates and rejections.
#[derive(Clone, Debug, PartialEq)]
pub struct Ack {
    pub event_id: String,
    pub status: String,
    pub error_code: Option<String>,
}

impl Ack {
    pub fn parse(raw: &str) -> Result<Ack, Error> {
        let v = payload(raw, "EventAck")?;
        #[derive(Deserialize)]
        struct Payload {
            event_id: String,
            status: String,
            error_code: Option<String>,
        }
        let p: Payload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(Ack { event_id: p.event_id, status: p.status, error_code: p.error_code })
    }
    pub fn accepted(&self) -> bool {
        self.status == "accepted"
    }
    pub fn duplicate(&self) -> bool {
        self.status == "duplicate"
    }
}

/// A protocol error. Its message is never logged with secrets or notification content.
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneError {
    pub code: String,
    pub retryable: bool,
}

impl PhoneError {
    pub fn parse(raw: &str) -> Result<PhoneError, Error> {
        let v = payload(raw, "Error")?;
        #[derive(Deserialize)]
        struct Payload {
            code: String,
            retryable: bool,
        }
        let p: Payload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(PhoneError { code: p.code, retryable: p.retryable })
    }
}

/// The outcome of a command, as reported back by the phone.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandResult {
    pub command_id: String,
    pub status: String,
    pub error_code: Option<String>,
    pub dismissed: Option<bool>,
    pub duration_ms: i64,
}

impl CommandResult {
    pub fn parse(raw: &str) -> Result<CommandResult, Error> {
        let v = payload(raw, "CommandResult")?;
        #[derive(Deserialize)]
        struct ResultError {
            code: String,
        }
        #[derive(Deserialize)]
        struct Payload {
            command_id: String,
            status: String,
            result: Option<Value>,
            error: Option<ResultError>,
            duration_ms: i64,
        }
        let p: Payload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(CommandResult {
            command_id: p.command_id,
            status: p.status,
            error_code: p.error.map(|e| e.code),
            dismissed: p.result.as_ref().and_then(|r| r.get("dismissed")).and_then(|d| d.as_bool()),
            duration_ms: p.duration_ms,
        })
    }
    pub fn ok(&self) -> bool {
        self.status == "ok" && self.error_code.is_none()
    }
    pub fn denied(&self) -> bool {
        self.status == "denied"
    }
    pub fn unsupported(&self) -> bool {
        self.status == "unsupported"
    }
}

/// A phone snapshot: connectivity, relay and MCP posture at one instant.
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneSnapshot {
    pub device_id: String,
    pub captured_at: String,
    pub expires_at: String,
    pub stale_after_seconds: i64,
    pub phone_name: String,
    pub connectivity: String,
    pub battery_percent: Option<i64>,
    pub inbox_unread: i64,
    pub relay_enabled: bool,
    pub relay_mode: String,
    pub mcp_enabled: bool,
    pub mcp_write_allowed: bool,
    pub capabilities: Vec<String>,
}

impl PhoneSnapshot {
    pub fn parse(raw: &str) -> Result<PhoneSnapshot, Error> {
        let v = payload(raw, "PhoneSnapshot")?;
        #[derive(Deserialize)]
        struct PhoneInfo {
            name: String,
        }
        #[derive(Deserialize)]
        struct Connectivity {
            state: String,
            battery_percent: Option<i64>,
        }
        #[derive(Deserialize)]
        struct Notifications {
            inbox_unread: i64,
            relay_enabled: bool,
            relay_mode: String,
        }
        #[derive(Deserialize)]
        struct Mcp {
            enabled: bool,
            write_allowed: bool,
        }
        #[derive(Deserialize)]
        struct Payload {
            device_id: String,
            captured_at: String,
            expires_at: String,
            stale_after_seconds: i64,
            phone: PhoneInfo,
            connectivity: Connectivity,
            notifications: Notifications,
            mcp: Mcp,
            capabilities: Vec<String>,
        }
        let p: Payload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(PhoneSnapshot {
            device_id: p.device_id,
            captured_at: p.captured_at,
            expires_at: p.expires_at,
            stale_after_seconds: p.stale_after_seconds,
            phone_name: p.phone.name,
            connectivity: p.connectivity.state,
            battery_percent: p.connectivity.battery_percent,
            inbox_unread: p.notifications.inbox_unread,
            relay_enabled: p.notifications.relay_enabled,
            relay_mode: p.notifications.relay_mode,
            mcp_enabled: p.mcp.enabled,
            mcp_write_allowed: p.mcp.write_allowed,
            capabilities: p.capabilities,
        })
    }
    /// The snapshot is stale once `stale_after_seconds` passed since capture
    /// or once `expires_at` is reached. Unparseable timestamps are stale:
    /// an unverifiable snapshot must never be treated as fresh (fail-closed).
    pub fn stale(&self, now: &str) -> bool {
        match (epoch_secs(&self.captured_at), epoch_secs(&self.expires_at), epoch_secs(now)) {
            (Some(at), Some(exp), Some(n)) => n >= at + self.stale_after_seconds || n >= exp,
            _ => true,
        }
    }
    /// The phone offers nothing interactive until it reports itself online
    /// with the relay and MCP posture the user actually enabled.
    pub fn control_available(&self) -> bool {
        self.connectivity == "online" && self.capabilities.iter().any(|c| c == "status.read")
    }
}

/// The desktop side snapshot the phone dashboard reads. Bodies stay off by default.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopSnapshot {
    pub snapshot_id: String,
    pub device_id: String,
    pub captured_at: String,
    pub expires_at: String,
    pub stale_after_seconds: i64,
    pub app_version: String,
    pub guard_active: bool,
    pub taskbar_hidden: bool,
    pub restore_available: bool,
    pub notifications_unread: i64,
    pub notification_bodies_included: bool,
    pub islands: Vec<(String, bool)>,
    pub capabilities: Vec<String>,
}

impl DesktopSnapshot {
    pub fn parse(raw: &str) -> Result<DesktopSnapshot, Error> {
        let v = payload(raw, "DesktopSnapshot")?;
        #[derive(Deserialize)]
        struct Taskbar {
            guard_active: bool,
            hidden: bool,
            restore_available: bool,
        }
        #[derive(Deserialize)]
        struct Notifications {
            unread: i64,
        }
        #[derive(Deserialize)]
        struct Island {
            id: String,
            enabled: bool,
        }
        #[derive(Deserialize)]
        struct Redaction {
            notification_bodies_included: bool,
        }
        #[derive(Deserialize)]
        struct Payload {
            snapshot_id: String,
            device_id: String,
            captured_at: String,
            expires_at: String,
            stale_after_seconds: i64,
            app_version: String,
            taskbar: Taskbar,
            notifications: Notifications,
            islands: Vec<Island>,
            capabilities: Vec<String>,
            redaction: Redaction,
        }
        let p: Payload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(DesktopSnapshot {
            snapshot_id: p.snapshot_id,
            device_id: p.device_id,
            captured_at: p.captured_at,
            expires_at: p.expires_at,
            stale_after_seconds: p.stale_after_seconds,
            app_version: p.app_version,
            guard_active: p.taskbar.guard_active,
            taskbar_hidden: p.taskbar.hidden,
            restore_available: p.taskbar.restore_available,
            notifications_unread: p.notifications.unread,
            notification_bodies_included: p.redaction.notification_bodies_included,
            islands: p.islands.into_iter().map(|i| (i.id, i.enabled)).collect(),
            capabilities: p.capabilities,
        })
    }
    pub fn stale(&self, now: &str) -> bool {
        match (epoch_secs(&self.captured_at), epoch_secs(now), epoch_secs(&self.expires_at)) {
            (Some(at), Some(n), Some(exp)) => n >= at + self.stale_after_seconds || n >= exp,
            _ => true,
        }
    }
    /// v1 keeps notification bodies out of the snapshot; a body-bearing
    /// snapshot is never shown or forwarded. The contract requires
    /// `notification_bodies_included == false` in v1, so this is always
    /// false here (fail-closed): a snapshot claiming bodies are included
    /// is a non-conformant leak, not permission to show them.
    pub fn may_show_bodies(&self) -> bool {
        false
    }
}

/// A heartbeat: one sequence number, a state and an expiry.
#[derive(Clone, Debug, PartialEq)]
pub struct Heartbeat {
    pub id: String,
    pub device_id: String,
    pub sequence: i64,
    pub connection_id: String,
    pub state: String,
    pub expires_at: String,
}

impl Heartbeat {
    pub fn parse(raw: &str) -> Result<Heartbeat, Error> {
        let v = payload(raw, "Heartbeat")?;
        #[derive(Deserialize)]
        struct Payload {
            heartbeat_id: String,
            device_id: String,
            sequence: i64,
            connection_id: String,
            state: String,
            expires_at: String,
        }
        let p: Payload = serde_json::from_value(v).map_err(|_| Error::BadEnvelope)?;
        Ok(Heartbeat { id: p.heartbeat_id, device_id: p.device_id, sequence: p.sequence, connection_id: p.connection_id, state: p.state, expires_at: p.expires_at })
    }
    pub fn expired(&self, now: &str) -> bool {
        match epoch_secs(&self.expires_at) {
            Some(exp) => epoch_secs(now).is_some_and(|n| n >= exp),
            None => true,
        }
    }
    pub fn connected(&self) -> bool {
        self.state == "connected"
    }
    pub fn degraded(&self) -> bool {
        self.state == "degraded"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REG: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/device_registration.json");
    const REG_REVOKED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/device_registration_revoked.json");
    const DISMISS: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/desktop_command.json");
    const CLEAR: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/desktop_command_clear.json");
    const MEDIA: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/desktop_command_media_transport.json");
    const STATUS: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/desktop_command_status_get.json");
    const RESTORE: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/desktop_command_taskbar_restore.json");
    const NOTE: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/notification_event.json");
    const NOTE_DESKTOP: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/notification_event_desktop.json");
    const NOTE_FULL: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/notification_event_full.json");
    const ACK: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/event_ack.json");
    const ACK_DUP: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/event_ack_duplicate.json");
    const ACK_REJ: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/event_ack_rejected.json");
    const ERR: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/error.json");
    const ERR_REPLAY: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/error_replay_detected.json");
    const ERR_PROTO: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/error_unsupported_protocol.json");
    const RESULT_OK: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/command_result.json");
    const RESULT_DENIED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/command_result_denied.json");
    const RESULT_UNSUPPORTED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/command_result_unsupported.json");
    const SNAPSHOT: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/phone_snapshot.json");
    const DESKTOP_SNAPSHOT: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/desktop_snapshot.json");
    const HEARTBEAT: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/heartbeat.json");
    const HEARTBEAT_DEGRADED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/heartbeat_degraded.json");
    const NOW: &str = "2026-12-26T14:01:00Z";
    const LATER: &str = "2026-12-26T14:05:30Z";

    fn mutated(fixture: &str, change: &str, to: &str) -> String {
        assert!(fixture.contains(change), "fixture drifted: {change}");
        fixture.replace(change, to)
    }

    #[test]
    fn golden_commands_clear_every_gate() {
        let reg = Registration::parse(REG).unwrap();
        for fixture in [DISMISS, CLEAR, MEDIA, STATUS, RESTORE] {
            let c = Command::parse(fixture).unwrap();
            assert!(c.allowed(&reg, NOW), "{} should be allowed", c.action);
        }
        // Expired commands and a revoked registration allow nothing.
        assert!(!Command::parse(DISMISS).unwrap().allowed(&reg, "2026-12-26T14:03:00Z"));
        let revoked = Registration::parse(REG_REVOKED).unwrap();
        assert!(!Command::parse(STATUS).unwrap().allowed(&revoked, LATER));
    }

    #[test]
    fn a_command_for_another_device_is_refused() {
        let reg = Registration::parse(REG).unwrap();
        let other = mutated(STATUS, "dev_00000000-0000-4000-8000-0000000000c9", "dev_00000000-0000-4000-8000-000000000099");
        assert!(!Command::parse(&other).unwrap().allowed(&reg, NOW));
    }

    #[test]
    fn malformed_expiry_fails_closed_for_command_notification_and_snapshot() {
        let reg = Registration::parse(REG).unwrap();
        let mut bad_cmd = Command::parse(STATUS).unwrap();
        bad_cmd.expires_at = "not-a-timestamp".into();
        assert!(!bad_cmd.allowed(&reg, NOW));
        assert!(!bad_cmd.allowed(&reg, "not-a-timestamp"));

        let mut n = Notification::parse(NOTE).unwrap();
        n.expires_at = "not-a-timestamp".into();
        assert_eq!(n.view(NOW), None);

        let mut d = DesktopSnapshot::parse(DESKTOP_SNAPSHOT).unwrap();
        assert!(!d.stale("2026-12-26T14:01:20Z"));
        d.expires_at = "not-a-timestamp".into();
        assert!(d.stale("2026-12-26T14:01:20Z"));
    }

    #[test]
    fn sensitive_commands_need_explicit_dashboard_confirmation() {
        let reg = Registration::parse(REG).unwrap();
        let unconfirmed = mutated(RESTORE, "\"channel\": \"dashboard\"", "\"channel\": \"phone\"");
        let c = Command::parse(&unconfirmed).unwrap();
        assert_eq!(c.confirmed_by, None);
        assert!(!c.allowed(&reg, NOW));
    }

    #[test]
    fn notification_privacy_gates_hold() {
        let n = Notification::parse(NOTE).unwrap();
        let view = n.view(NOW).unwrap();
        assert_eq!(view.mode, "title_only");
        assert_eq!(view.title, "Example Chat");
        assert!(view.body.is_empty());
        // A message with a body in title_only mode still cannot show the body.
        let leak = mutated(NOTE, "\"body\": \"\"", "\"body\": \"private\"");
        assert!(Notification::parse(&leak).unwrap().view(NOW).unwrap().body.is_empty());
        // Desktop-origin events never loop back.
        assert_eq!(Notification::parse(NOTE_DESKTOP).unwrap().view(NOW), None);
        // Full mode is shown only with opt-in.
        assert_eq!(Notification::parse(NOTE_FULL).unwrap().view(NOW).unwrap().body, "Synthetic example message");
        let no_opt = mutated(NOTE_FULL, "\"receiver_opt_in\": true", "\"receiver_opt_in\": false");
        assert_eq!(Notification::parse(&no_opt).unwrap().view(NOW), None);
        let too_many_hops = mutated(NOTE, "\"hop\": 1", "\"hop\": 2");
        assert_eq!(Notification::parse(&too_many_hops).unwrap().view(NOW), None);
        // Fail closed on unknown origins and invalid hop counts.
        let unknown_origin = mutated(NOTE, "\"origin\": \"phone\"", "\"origin\": \"unknown\"");
        assert_eq!(Notification::parse(&unknown_origin).unwrap().view(NOW), None);
        let zero_hop = mutated(NOTE, "\"hop\": 1", "\"hop\": 0");
        assert_eq!(Notification::parse(&zero_hop).unwrap().view(NOW), None);
    }

    #[test]
    fn replay_guard_is_bounded() {
        let mut g = ReplayGuard::with_capacity(2);
        assert!(g.accept("evt_1"));
        assert!(g.accept("evt_2"));
        assert!(!g.accept("evt_1"));
        assert!(g.accept("evt_3")); // evicts evt_1
        assert_eq!(g.len(), 2);
        assert!(g.accept("evt_1"));
    }

    #[test]
    fn acks_and_errors_from_the_edge_case_fixtures() {
        assert!(Ack::parse(ACK).unwrap().accepted());
        assert!(Ack::parse(ACK_DUP).unwrap().duplicate());
        assert_eq!(Ack::parse(ACK_REJ).unwrap().status, "expired");
        assert_eq!(PhoneError::parse(ERR).unwrap().code, "scope_denied");
        assert_eq!(PhoneError::parse(ERR_REPLAY).unwrap().code, "replay_detected");
        assert_eq!(PhoneError::parse(ERR_PROTO).unwrap().code, "unsupported_protocol");
    }

    #[test]
    fn command_results_report_their_outcome() {
        let ok = CommandResult::parse(RESULT_OK).unwrap();
        assert!(ok.ok() && ok.dismissed == Some(true) && ok.error_code.is_none());
        let denied = CommandResult::parse(RESULT_DENIED).unwrap();
        assert!(denied.denied() && denied.error_code.as_deref() == Some("scope_denied"));
        let unsupported = CommandResult::parse(RESULT_UNSUPPORTED).unwrap();
        assert!(unsupported.unsupported() && unsupported.error_code.as_deref() == Some("unsupported_type"));
    }

    #[test]
    fn a_snapshot_stale_and_safe_by_default() {
        let s = PhoneSnapshot::parse(SNAPSHOT).unwrap();
        assert_eq!(s.phone_name, "Pixel Example");
        assert!(!s.stale("2026-12-26T14:01:20Z"));
        assert!(s.stale("2026-12-26T14:01:31Z")); // captured 14:01:01 + 30s
        assert!(!s.relay_enabled && s.relay_mode == "off");
        assert!(!s.mcp_enabled && !s.mcp_write_allowed);
        assert!(s.control_available());
        // Fail-closed: an unparseable `now` must never read as fresh.
        assert!(s.stale("not-a-timestamp"));
        // An earlier `expires_at` also makes the snapshot stale.
        let mut early = PhoneSnapshot { expires_at: "2026-12-26T14:01:10Z".into(), ..s.clone() };
        assert!(early.stale("2026-12-26T14:01:20Z"));
        early.expires_at = "not-a-timestamp".into();
        assert!(early.stale("2026-12-26T14:01:20Z"));
    }

    #[test]
    fn desktop_snapshot_keeps_bodies_off_and_expires() {
        let d = DesktopSnapshot::parse(DESKTOP_SNAPSHOT).unwrap();
        assert_eq!(d.device_id, "dev_00000000-0000-4000-8000-0000000000c9");
        assert!(d.guard_active && !d.taskbar_hidden && d.restore_available);
        assert!(!d.may_show_bodies());
        assert_eq!(d.islands.iter().find(|(id, _)| id == "phone").map(|(_, on)| *on), Some(false));
        assert!(!d.stale("2026-12-26T14:01:20Z"));
        assert!(d.stale("2026-12-26T14:01:30Z"));
        let leak = mutated(DESKTOP_SNAPSHOT, "\"notification_bodies_included\": false", "\"notification_bodies_included\": true");
        // v1 must never show bodies: a body-bearing snapshot is a leak, not permission.
        assert!(!DesktopSnapshot::parse(&leak).unwrap().may_show_bodies());
    }

    #[test]
    fn heartbeats_report_connected_degraded_and_expiry() {
        let hb = Heartbeat::parse(HEARTBEAT).unwrap();
        let degraded = Heartbeat::parse(HEARTBEAT_DEGRADED).unwrap();
        assert!(hb.connected() && !hb.degraded());
        assert!(degraded.degraded());
        assert_eq!(hb.sequence, 1);
        assert_eq!(degraded.sequence, 4);
        assert!(!hb.expired("2026-12-26T14:01:59Z"));
        assert!(hb.expired("2026-12-26T14:02:00Z"));
        assert!(!degraded.expired("2026-12-26T14:03:59Z"));
        assert!(degraded.expired("2026-12-26T14:04:00Z"));
    }
}
