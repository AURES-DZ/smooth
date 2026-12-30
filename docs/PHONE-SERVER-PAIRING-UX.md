# Phone Server pairing UX (D-QR)

Decision D-QR (orchestrator, 2026-12-29): Smooth (desktop) **displays** the
short-lived pairing QR/ticket and accepts paste-code entry as the primary
path; the phone scans or pastes the ticket and **approves** on the phone.
Desktop camera QR scanning is **deferred** until a proven desktop camera path
exists; no camera API is used in v1.

## Flow (pure core in `crates/core/src/pairing.rs`)

1. The desktop opens a pairing request (`PairingRequest`, fixtures
   `pairing_request.json`) whose ticket is single-use and expires within
   300 seconds (`PairingSession::start` refuses longer tickets with
   `TicketTooLong`).
2. The desktop shows the ticket as QR (`display_qr` builds
   `{"pairing_code":"psc_…","expires_at":"…"}` and encodes it with the existing
   `core::qr` encoder, ≤858 bytes) or lets the user paste the code/ticket
   (`parse_pasted`). Neither carries a secret, credential or master token.
3. The phone approves or denies with `PairingApproval` (`pairing_approval.json`
   / `pairing_denied.json`). `PairingSession::answer` accepts an approval only
   inside the requested scopes, rejects master tokens, and spends the code on
   the first answer, denial or timeout (`AlreadyUsed` on any retry).
4. Nothing auto-approves; `PairingStatus::Pending` stays pending until an
   explicit answer. The desktop credential is still stored only through the
   existing DPAPI seal path, never in `config.toml`.

## Defaults and gates

- `PhoneCfg { mcp_enabled: false, mcp_allow_write: false }` stays the default.
- No networking code lives here; Phase-2 entry gates (`docs/PHONE-SERVER-PHASE1-ACCEPTANCE.md` §3) still apply before any transport.
- Windows runtime, camera path and real-device pairing remain **NOT VERIFIED**
  on this Linux host.
