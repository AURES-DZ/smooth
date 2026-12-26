# `phoneserver-smooth/v1` golden fixtures

Normative example messages for the contract in
[`docs/PHONE-SERVER-PROTOCOL.md`](../../../PHONE-SERVER-PROTOCOL.md).

**Mirror contract:** these fixture files are shared between repositories. The
phone-server repository (`AURES-DZ/phone-server`, `my-main`) must mirror the
exact same JSON files byte-for-byte at
`docs/fixtures/phoneserver-smooth/v1/` and verify `MANIFEST.sha256`. Any
change to a fixture is a contract change requiring coordinated review and a
regenerated manifest in both repositories.

Files (one per closed envelope `type`):

- `pairing_request.json` — `PairingRequest`
- `pairing_approval.json` — `PairingApproval`
- `device_registration.json` — `DeviceRegistration`
- `heartbeat.json` — `Heartbeat`
- `connection_status.json` — `ConnectionStatus`
- `desktop_snapshot.json` — `DesktopSnapshot`
- `phone_snapshot.json` — `PhoneSnapshot`
- `notification_event.json` — `NotificationEvent`
- `event_ack.json` — `EventAck`
- `desktop_command.json` — `DesktopCommand`
- `command_result.json` — `CommandResult`
- `mcp_identity.json` — `MCPIdentity`
- `authorization_scope.json` — `AuthorizationScope`
- `audit_record.json` — `AuditRecord`
- `error.json` — `Error`

Rules:

- All data is synthetic; no real token, pairing code, credential, personal
  data or notification content. Secret-looking strings are examples only.
- `audit_record.json` is a genesis record (`prev_hash: null`); its
  `record_hash` is SHA-256 over the UTF-8 JSON of the payload excluding
  `record_hash`, with keys sorted lexicographically and no whitespace
  (`separators=(",", ":")`).
- IDs follow `^(msg|pr|pa|reg|dev|hb|cs|snap|evt|ack|cmd|res|mcp|scp|aud|cred|err)_[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`.
- Timestamps are RFC 3339 UTC ending in `Z`.
- `MANIFEST.sha256` lists SHA-256 of every `*.json` fixture in this folder.
  Verify with `sha256sum -c MANIFEST.sha256` from this directory.
