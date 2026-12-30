# Phone Server Phase 2 entry gates — evidence audit

Read-only status of the nine Phase 2 entry gates in
`docs/PHONE-SERVER-PHASE1-ACCEPTANCE.md` §3 against the current
`integration/phone-server` branch. This document records evidence only; it
does not check the boxes in the Phase 1 acceptance file (that file is mirrored
byte-for-byte to `AURES-DZ/phone-server`).

Date: 2026-12-30 · Branch tip audited: `0301700481807e3d85b0c50d76bd2596b35ad122`
(tree `d1d11f63cc15df6e84df341da70019a21865b475`).

| # | Gate | Status | Evidence / remaining work |
|---|------|--------|---------------------------|
| 1 | Contract docs + fixtures mirrored and hash-verified on both repos | PASS | 32 JSON + `MANIFEST.sha256` + `README.md` + 4 Phase-1 docs + validator: 39/39 byte-identical, `sha256sum -c` 32 OK, digest `f0d082f1…` |
| 2 | Shared validation tests green on both repos (when code tests exist) | PARTIAL | Validator 719 checks / 0 failures on both trees; Smooth core fixture tests were 424 passed locally before RULE-031; Windows CI still NOT VERIFIED |
| 3 | Pairing ticket design accepted | PARTIAL | D-QR recorded; `PairingSession` enforces TTL ≤ 300 s, single-use, denial/expiry invalidation, approval ⊆ requested, explicit confirmation. Authenticated dashboard session binding, rate limiting and phone-side acceptance remain open |
| 4 | Device-scoped credential design accepted | PARTIAL | Core `Registration`/`Scope`/`Connection` states + revocations; DPAPI seal exists in `crates/platform/src/vault.rs`. Storage choice (DPAPI vs Credential Manager), rotation and Windows test plan not yet accepted |
| 5 | Notification privacy gates mapped, receiver opt-in default off | PARTIAL | `relay.rs` models default-deny, secret drop, redaction, 60 s dedup, 10/min rate limit, content-free audit; config default OFF. One-to-one mapping review still pending |
| 6 | Loop-prevention/expiry/replay validated against edge fixtures | PASS (core) | All 32 golden fixtures are referenced by core tests, including `pairing_denied`, `device_registration_revoked`, `heartbeat_degraded`, `notification_event_desktop`, `desktop_command_taskbar_restore`, `command_result_denied`, `event_ack_rejected`, `error_unsupported_protocol`; Windows CI still NOT VERIFIED |
| 7 | Command allowlist/confirmation reviewed | PARTIAL | Core policy allows only status.get, notification dismiss/clear, media transport and `taskbar.restore`; sensitive commands need explicit confirmation. Formal allowlist/confirmation review sign-off pending |
| 8 | No public inbound port on Smooth; local bridge loopback-only, opt-in; TLS/no cleartext | PASS (by absence) | No listener or networking code added; `crates/platform/src/web.rs` remains HTTPS-only GET. Future outbound client must keep this property |
| 9 | Windows build/CI/screenshot plan exists; unexecuted checks NOT VERIFIED | OPEN | `workflow_dispatch` is on the branch only; `main` untouched so dispatch API returns 404 and `actions/runs` total is 0. Windows build/clippy/test/screenshots NOT VERIFIED |

## Conclusion

Gate G0 (Phase-side mirror proof) passes and bounded pure-core slices P3-1
through P3-6 are on the branch with `mcpEnabled` OFF and `mcpAllowWrite` false.
Networking / MCP client / QR UI / secret storage stay deferred until gates 3,
4, 5, 7 and 9 are accepted or verified.
