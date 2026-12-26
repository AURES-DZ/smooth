# Smooth × Phone Server — Phase 0 Smooth-side audit

Date: 2026-12-26 · Owner request: `REQ-20261223-163` · Repository: fork
`AURES-DZ/smooth`, branch `integration/phone-server` · **Docs only: no product
code changed in this phase.**

Method: `source-driven-development` — every capability claim below is grounded
in the pinned repository tree, file/line inspection, and GitHub API reads
(no inference from product names or README promises alone).

## 1. Baseline and provenance (verified)

| Item | Verified value |
|---|---|
| Pinned base SHA | `54532c464760170e32c128003fa35e560bff170e` |
| Pinned base tree SHA | `5fdbcfb6b4ac631f27c3d1c2887453f4b67f1c73` |
| Pinned commit | `Wait for the last update to settle before the next one`, 2026-12-25T22:48:06Z |
| Upstream | `fursonek/smooth` (default `main`, latest release `v0.5.0`, 2026-12-25T22:44:03Z) |
| Fork | `AURES-DZ/smooth`, `fork=true`, parent `fursonek/smooth` (API verified) |
| Integration branch | `AURES-DZ/smooth` `integration/phone-server` = pinned base SHA before this commit (API verified) |
| Local tree | 139 files extracted from fork `main` tarball; **all 139 blob hashes match GitHub's recursive tree for the pinned SHA** (0 missing, 0 extra, 0 mismatched) |

### Git transport blocker (same class as manager-side SOL-142)

In this session's shell, git network transport crashes on the local `qroot`
runtime, so history cannot be fetched with git:

```
$ git fetch origin
free(): invalid pointer

[qroot-CRASH] caught signal
[qroot-CRASH] signal=6 si_addr=0x283300001b7e pc=0x73700f74d8 pid=7038
[qroot-CRASH] lib=/lib/aarch64-linux-gnu/libc.so.6 sym=?
FETCH_EXIT=128
```

`git ls-remote origin` fails identically (`LSREMOTE_EXIT=128`, signal 6,
`free(): invalid pointer`). Local git operations work, but the local repo has
no commit history (`master`, no commits). Therefore:

- The tarball tree was **not** committed as a fresh root history.
- No force-push and no push to `fursonek/smooth` (upstream) was performed.
- The audit document was committed to the fork branch through the GitHub Git
  Data / Contents API with the pinned SHA as parent, preserving upstream
  history, then the remote ref was re-read via API.

## 2. Spec-listed files verified at pinned base

All spec-listed files exist at the pinned base tree and match the local tree
byte-for-byte (blob hash comparison).

| File | Lines | Verified role / content |
|---|---:|---|
| `README.md` | 202 | Product overview, Windows 11 x64 requirement, `--try`/`--restore`/`--install`, privacy claims, licence statement (GPL-3.0-only; `motion`/`shapes`/`compose` MIT or Apache-2.0) |
| `CONTRIBUTING.md` | 50 | Build/test/clippy/fmt commands, taskbar kill-safety rule, release process, licence split |
| `docs/DESIGN.md` | 285 | Architecture rules, crates, compositor/glass/motion, taskbar restore design, notifications/agents/limits, update flow, files |
| `CHANGELOG.md` | 125 | `0.5.0` current release notes and history; release workflow reads this file |
| `Cargo.toml` | 68 | Workspace `0.5.0`, `license = "GPL-3.0-only"`, members `crates/*`, pinned `windows = "=0.62.2"` Win32/WinRT features |
| `crates/motion/Cargo.toml` | — | `license = "MIT OR Apache-2.0"`, `LICENSE-MIT` + `LICENSE-APACHE` present |
| `crates/shapes/Cargo.toml` | — | `license = "MIT OR Apache-2.0"`, `LICENSE-MIT` + `LICENSE-APACHE` present |
| `crates/compose/Cargo.toml` | — | `license = "MIT OR Apache-2.0"`, `LICENSE-MIT` + `LICENSE-APACHE` present |
| `crates/core/Cargo.toml` | — | `license.workspace = true` → `GPL-3.0-only` |
| `crates/platform/Cargo.toml` | — | `license.workspace = true` → `GPL-3.0-only` |
| `crates/shell/Cargo.toml` | — | `license.workspace = true` → `GPL-3.0-only`; binary `smooth` |
| `crates/platform/src/notify.rs` | 150 | Windows notification read/remove/clear pipeline |
| `crates/platform/src/agents.rs` | 61 | Read-only T3 Code SQLite reader |
| `crates/platform/src/web.rs` | 76 | Outbound HTTPS GET/fetch via WinHTTP only |
| `crates/core/src/config.rs` | 526 | TOML settings model/defaults/repair/tests |
| `crates/core/src/agents.rs` | 173 | Pure agent phase/news logic + unit tests |
| `crates/shell/src/main.rs` | 125 | CLI modes, single-instance mutex, taskbar restore + guard startup, panic hook |
| `crates/shell/src/app.rs` | 2057 | Single-thread event loop, services, ticks, notifications/toasts, agents, updates |
| `crates/shell/src/state.rs` | 685 | UI state model, `Note`/`Toast`/`Pill`, actions, agents, notes, tests |
| `crates/shell/src/acts.rs` | 627 | Action dispatch (notification open/dismiss/clear, agent thread open, settings, apps, etc.) |
| `crates/shell/src/jobs.rs` | 482 | Background jobs (files/weather/calendars/GitHub/limits/agents/updates) returning messages |
| `crates/shell/src/views/home.rs` | 406 | Pill main panel: media, timer, stash/to-do/notifications tabs, calendar |
| `crates/shell/src/views/quick.rs` | 484 | Quick settings: Wi-Fi, Bluetooth, sound/mixer, brightness, power, tray pins |
| `crates/shell/src/views/settings.rs` | 508 | 11 settings pages incl. Notifications, AI limits, Privacy, About |
| `crates/shell/src/views/widgets.rs` | 619 | Island detail panels: memory/CPU/network/disk/AI/GitHub/screen time/wallpaper/apps |

## 3. License report per crate and GPL obligations

| Crate | Declared licence | Licence files in crate | Notes |
|---|---|---|---|
| `smooth-motion` | `MIT OR Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE` | Dual-licensed, usable independently |
| `smooth-shapes` | `MIT OR Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE` | Dual-licensed, usable independently |
| `smooth-compose` | `MIT OR Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE` | Dual-licensed, usable independently |
| `smooth-core` | `GPL-3.0-only` (workspace) | root `LICENSE` (GPLv3 text) | No crate-local LICENSE file; inherits workspace declaration |
| `smooth-platform` | `GPL-3.0-only` (workspace) | root `LICENSE` (GPLv3 text) | No crate-local LICENSE file |
| `smooth-shell` | `GPL-3.0-only` (workspace) | root `LICENSE` (GPLv3 text) | Produces `smooth.exe`; no crate-local LICENSE file |

Root `LICENSE` is the GNU GPL v3 text (674 lines). `README.md` and
`CONTRIBUTING.md` consistently state GPL-3.0 for the program and
MIT-or-Apache-2.0 for `motion`, `shapes`, `compose`. The spec's wording that
per-crate licences are "MIT/Apache-2.0" is only true for those three crates;
**core/platform/shell are GPL-3.0-only**.

### GPL obligations to honour before any binary distribution

1. Any distributed `smooth.exe` (including a fork build with phone-server
   integration) is a GPL-3.0-only combined work because `smooth-shell` links
   GPL `core`/`platform`; distribute it under GPL-3.0-only with the licence
   text and notices.
2. Provide the complete corresponding source for the exact distributed binary
   (including any Phase 2–5 modifications in this fork), plus build
   instructions; mark modified files/versions.
3. Do not add restrictions on recipients' GPL rights (e.g. no proprietary
   EULA, no anti-circumvention/DRM lock on the GPL binary).
4. Preserve MIT/Apache notices and files for `motion`/`shapes`/`compose`; their
   dual licence permits use in the GPL work, and the GPL obligations still
   apply to the combined binary.
5. Keep third-party dependency licences/notices consistent with GPLv3
   compatibility before publishing release artifacts.

**Unverified:** transitive dependency licences from `Cargo.lock` were not
scanned (no vendored crates/network cargo metadata on this Linux host). A
`cargo metadata`/licence scan on a Windows runner is required before release.
No binary was built or published in Phase 0.

## 4. Actual capabilities at pinned base

### 4.1 Notification pipeline, model and actions

- **Source (`crates/platform/src/notify.rs`):** read-only access to Windows
  notifications via `UserNotificationListener` (toast kind) plus direct
  read-only SQLite reads of
  `%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db` to recover
  payload/title/body/sender/arrival time/face/link; falls back to the WinRT
  `UserNotification` API if the DB read fails repeatedly. Polls every 1500 ms
  because the change event only works for packaged apps.
- **Model:** `notify::Note { id, app, aumid, title, body, at, face, link }`;
  `Event::Denied` or `Event::All(Vec<Note>, Vec<new_id>)`;
  `Cmd::Look | Remove(u32) | Clear`.
- **Commands/actions:** remove single notification, clear all, open a
  notification (opens its link if present, else brings sender app forward),
  dismiss, clear everything; `Act::NoteOpen`, `Act::NoteDismiss`,
  `Act::NotesClear` in `acts.rs`; home panel Notifications tab renders list,
  dismiss and clear buttons (`views/home.rs`); pill toast shows a notification
  for `alerts.seconds` (`app.rs::toast`, `views/bar.rs`).
- **Policy/filters:** `alerts.do_not_disturb`, `alerts.in_pill`,
  `alerts.seconds`, `alerts.codes` (login-code detection into stash/pill),
  `alerts.agents`, `alerts.muted` per-app mute; focus timer also suppresses
  toasts (`app.rs::quiet`); deduplicates identical text within 4 s; T3 Code
  agent notifications are suppressed when agents are enabled; tray balloons
  from `Shell_TrayWnd` are converted to the same toast path.
- **Limits:** Smooth **does not send/create** Windows notifications; it only
  observes, displays in its own UI, removes and clears. No export/relay API.

### 4.2 `agents.rs` (platform + core) — T3 Code local reader, not MCP

- `crates/platform/src/agents.rs`: locates T3 Code home
  (`T3CODE_HOME` or `%USERPROFILE%\.t3`), reads
  `userdata\statev2.sqlite` read-only via Windows SQLite wrapper; queries
  active thread id/title/project/parent/run/status/queued/pending request and
  background-task JSON; builds `t3code://threads/<env>/<thread>` links.
- `crates/core/src/agents.rs`: pure mapping to
  `Phase::{Idle, Working, Question, Approval, Done, Failed}` and `news()`
  delta detection, with unit tests.
- `crates/shell/src/app.rs` + `jobs.rs`: when `alerts.agents != Off`, polls
  the DB file stamp every 2 s, loads rows on a worker thread, and surfaces
  waiting/done/failed agents in pill/toast; `Act::Agent` opens the T3 Code
  thread URL. Config `alerts.agents = off|needed|all`.
- This is a **read-only local integration with one app (T3 Code)**; it is not
  an MCP client/server and exposes no remote control.

### 4.3 `web.rs` and existing AI-client surface

- `crates/platform/src/web.rs`: WinHTTP HTTPS **GET only**, rejects non-HTTPS
  (`E_INVALIDARG`), 8 MiB default limit, 5 s/5 s/5 s/10 s timeouts, no
  compression, status must be 200, User-Agent `Smooth/<version>`.
- Callers: Open-Meteo weather/geocoding, user `.ics` calendars, GitHub
  contributions page, user JSON/https AI-limit sources, GitHub releases API,
  and update binary fetch (`update.rs`, with `gh api` fallback on 404 for
  private repos). No POST, no upload, no inbound listener, no socket server.
- Existing AI-adjacent features: AI plan limits read from T3 Code cache files,
  Codex session files, Claude Code status-line helper
  (`--claude-statusline` writes `claude.json` when configured), and
  user-supplied JSON file/`https://` URLs (`core/usage.rs`, `jobs.rs`).
- **MCP surface today: none.** Repository grep found no MCP/JSON-RPC/SSE/
  WebSocket/TCP/UDP/localhost listener code; `Cargo.lock` contains no
  networking/server/MCP crates (only serde/toml/windows stack/winresource).

### 4.4 Taskbar guard and emergency restore

- `taskbar::hide()` atomically writes the taskbar's `ABM_GETSTATE` to
  `taskbar.txt` **before** hiding, sets `ABS_AUTOHIDE`, and hides Explorer's
  `Shell_TrayWnd`/`Shell_SecondaryTrayWnd` windows via `ShowWindowAsync`
  (never touching our own tray-host window).
- `guard::start()` spawns `--guard <pid>`; `--guard` spawns detached
  `--watch <pid>` in a new process group/`DETACHED_PROCESS` so Task Manager's
  "End process tree" does not reach it. The watcher waits on the main process
  handle; if the main process is gone and no copy is running, it calls
  `taskbar::restore()` (and keeps retrying up to 10 minutes if Explorer is
  down), settles the taskbar, and restarts Smooth after a panic/crash exit if
  it had lived > 60 s.
- Startup `main.rs`: unless `--try`, calls `taskbar::give_back(2s)` (recovers
  `taskbar.txt` left by a crash) then starts the guard; panic hook writes
  `crash.txt`; `--restore` directly restores; `TaskbarCreated` re-covers the
  taskbar if Explorer restarts; `--strip`/shared memory passes the app-bar
  strip rectangle to a second copy.
- `--try` does not hide the taskbar and takes no keys; `--quit` ends via
  window call and waits for exit. This matches README/DESIGN claims at the
  code level; runtime kill-safety was **not** executed here (Windows-only).

### 4.5 Connection mechanisms today

- **Outbound:** HTTPS GET through WinHTTP (`web.rs`) for weather, calendars,
  GitHub contributions/releases, custom limits and update download; `gh api`
  subprocess fallback for private-repo release metadata/download.
- **Local OS/process IPC:** window messages (`PostMessageW` wakeups), tray
  window subclassing/forwarding, clipboard listener, Windows SQLite reads,
  named mutex `Local\SmoothShell-<hash>` for single instance, shared memory
  for `--strip`, child processes (`--guard`, `--watch`, `--handover`,
  `--claude-statusline`).
- **Inbound network/pairing:** none. No listening port, no HTTP server, no
  WebSocket/SSE, no named-pipe protocol, no QR/pairing, no device registry, no
  authentication/token storage for remote clients.

### 4.6 Island / panel / settings / config

- 12 islands in `core/config.rs`: `Status, Pill, Apps, Memory, Cpu, Disk,
  Network, Ai, Github, ScreenTime, Wallpaper, Tray`; fixed `Pill/Apps/Status`.
  `views/widgets.rs` renders detail panels for the measurable islands.
- `views/home.rs` is the pill main panel (media, timer, stash/to-do/notes
  tabs, calendar); `views/quick.rs` quick settings; `views/settings.rs` 11
  pages (`General, Look, Bar, Home, Search, Alerts, Keys, Ai, Feeds, Privacy,
  About`) — **no phone/device/server/network pairing page**.
- `Config` sections: `general, look, bar, home, weather, search, alerts,
  games, feeds, ai` — **no phone-server/MCP/bridge settings**.
- `shell` is a single-threaded event loop (`app.rs`) with worker threads
  posting `Msg` via `jobs.rs`; adding a network client/server requires new
  services and message variants.

### 4.7 CI / workflow reality

- `.github/workflows/ci.yml`: triggers on `push` to `main` and `pull_request`;
  `windows-latest`; `cargo fmt --all --check`, `cargo clippy --workspace
  --all-targets --locked --keep-going`, `cargo test --workspace --locked`;
  second job builds release `smooth.exe` and uploads artifact `smooth-x64`.
  `RUSTFLAGS: -Dwarnings`.
- `.github/workflows/release.yml`: triggers on `v*` tags; `windows-latest`;
  checks tag/version/CHANGELOG agreement, runs tests, builds release binary,
  checks `--version` output, creates GitHub release with `smooth.exe`.
- Windows-only stack (`windows = =0.62.2`, Win32/WinRT). No Linux/macOS jobs.
- GitHub API on fork `AURES-DZ/smooth`: `/actions/workflows` returned `[]` and
  `/actions/runs` returned `[]` at audit time; **no CI run IDs available** for
  this branch. Pushing `integration/phone-server` does not match `ci.yml`'s
  `push: branches: [main]` trigger (would need a PR or workflow change).

## 5. Compatibility matrix vs `phoneserver-smooth/v1`

Phone-side status is taken from the phone-side Phase 0 audit
(`docs/SMOOTH-PHASE0-AUDIT.md`, same request) and not re-implemented here.

| Capability needed by `phoneserver-smooth/v1` | Smooth today (pinned base) | Phone Server today (per phone audit) | Gap / verdict |
|---|---|---|---|
| Pairing (QR bootstrap, short-lived ticket, explicit confirmation, credential mint/rotate/revoke) | None: no QR scan, no pairing UI, no credential store | None for Smooth: MCP tokens manual; cluster pairing is Android mTLS only | **Missing both sides** (Phase 2) |
| Desktop identity/device registry + revocation | None | None separate from MCP tokens/cluster peers | **Missing both sides** (Phase 2) |
| Authenticated transport / connection (versioned `phoneserver-smooth/v1`) | None: outbound HTTPS GET only, no client session/auth | MCP Streamable HTTP + legacy SSE exists, but no Smooth contract/capability manifest | **Missing contract + client** (Phase 1–2) |
| Event stream phone → Smooth (SSE/WebSocket with replay/ack) | None: no inbound listener/stream client | No authenticated stream to Smooth; notifications go to inbox/ntfy/Telegram/cluster | **Missing** (Phase 3) |
| Notifications phone → Smooth display | Local Windows notification display + pill/home UI exists; no external ingest | Inbox/relay core exists (default-deny/redaction, default OFF) | **Integration missing** (Phase 3) |
| Notifications Smooth → phone (Windows notification mirroring) | Reads local Windows notifications read-only; no forwarding/export | Notification listener/inbox/relay exists | **Missing Smooth forwarder + phone receiver policy** (Phase 3) |
| MCP client + local bridge in Smooth | None: no MCP code, no local bridge, no config | MCP server exists (POST `/mcp`, SSE `/mcp/sse`, tools, default OFF, scoped/write gates) | **Missing desktop MCP client/bridge** (Phase 5) |
| Island/panel for phone status & controls (live, honest stale) | Island/panel framework exists (12 islands, widget panels, pill/home); **no phone island/panel** | Dashboard/status APIs exist; no Smooth-specific surface | **Missing phone island/panel** (Phase 4) |
| Pairing/settings UI in Smooth | 11 settings pages, none for phone/connection | No Smooth devices/QR page | **Missing both sides** (Phase 2) |
| Protocol schema + golden fixtures shared by both repos | None | None (`phoneserver-smooth/v1` absent) | **Phase 1 prerequisite** |
| Threat model + security gates before remote commands | None for remote; local `--try`, no admin, no injection | Privacy relay core exists; no Smooth threat model | **Phase 1–2 gate** |
| License compliance for distribution | GPL-3.0-only binary; per-crate report above; transitive deps unverified | Phone side separate repo | **Needs dependency scan before release** (Phase 6) |
| Windows verification (build/tests/screenshots) | Windows-only Rust/WinRT stack; host is aarch64 Linux; fork Actions API empty | Android/phone environment separate | **Blocked** (Phase 6 gate) |

## 6. Missing capabilities on the Smooth side

1. No `phoneserver-smooth/v1` protocol client, version negotiation, capability
   manifest or golden fixtures.
2. No pairing flow (QR/code), credential storage/rotation/revocation, device
   identity or connection settings page.
3. No outbound authenticated stream/WebSocket/SSE client and no reconnect/
   replay/ack logic.
4. No notification ingest from phone into Smooth's model/UI, and no exporter
   of Windows notifications to phone (only local read/display/remove/clear).
5. No MCP client or local bridge (HTTP/stdio/other), no scoped action allowlist
   for phone-triggered actions (status, notifications, media, taskbar, etc.).
6. No phone island or panel in the bar/pill/home, no stale/offline indicator,
   no honest live metrics from phone.
7. No network-facing server/listener or loopback bridge in Smooth (today only
   outbound WinHTTP GET and Windows IPC).
8. No phone-related config keys/settings or i18n strings; no tests for any
   phone integration.
9. No Windows CI runs proven on the fork branch; no Windows build or
   screenshots produced in this phase.

## 7. Blockers and unverified items (honest)

- **Windows build/run blocker:** this host is aarch64 Linux; Smooth depends on
  `windows = =0.62.2` Win32/WinRT and cannot be compiled or run here. Build,
  clippy, tests and `smooth.exe --version` remain unverified on this host.
- **CI runners:** workflows require `windows-latest`; fork API currently
  reports zero workflows/runs, and branch push does not trigger `ci.yml`
  (`push` only on `main`). No CI run IDs to report.
- **Screenshots:** `--render` still requires a Windows build; real Windows
  screenshots (dark/light/pl, real build) were not produced. Never simulated
  as verified.
- **Git transport:** `git fetch`/`ls-remote` crash (`free(): invalid pointer`,
  signal 6) in this shell; commit/push used GitHub API. Local `.git` has no
  upstream history objects.
- **Runtime behavior unverified:** Windows notification DB/listener behavior,
  taskbar kill-safety, tray/agents/UI interactions, and performance were
  inspected in source only, not executed.
- **Transitive dependency licences unverified** (no cargo metadata/vendor on
  this host); release binary is unsigned per README.
- **Phone-side live integration unverified:** phone audit states no Smooth
  pairing/stream/MCP contract exists; no end-to-end phone↔Smooth test was
  possible in Phase 0.
- **Upstream untouched:** no changes or pushes to `fursonek/smooth`.

## 8. Phase 0 conclusion and next steps

Smooth at pinned base `54532c464760170e32c128003fa35e560bff170e` is a
Windows-only, GPL-3.0-only shell with a working local notification
observer/display pipeline, read-only T3 Code agent/limit readers, outbound
HTTPS GET, and a taskbar hide/guard/restore mechanism. It has **no MCP
surface, no inbound server, no pairing, no stream client, no phone island or
panel, and no phone config/UI**. The phone side likewise lacks the Smooth
pairing contract, desktop device registry, stream delivery and scoped Smooth
credential. Phase 1 should define `phoneserver-smooth/v1` (schema, threat
model, golden fixtures, shared tests) before any Phase 2 pairing/connection
work; no product code changes were made in this audit.

## 9. Evidence summary

- GitHub API: fork `AURES-DZ/smooth`, parent `fursonek/smooth`, branch
  `integration/phone-server` = `54532c464760170e32c128003fa35e560bff170e`;
  commit/tree match upstream; recursive tree has 139 blobs; local 139 files
  match all blob SHAs (0 mismatch).
- Local git: `git fetch origin` exit 128 with `free(): invalid pointer` /
  `qroot-CRASH signal=6`; local branch `master` has no commits (tarball tree
  not committed as fresh history).
- Fork Actions API: workflows `[]`, runs `[]`; upstream latest release
  `v0.5.0` published `2026-12-25T22:44:03Z`.
- Source inspection: `crates/platform/src/{notify,agents,web,taskbar}.rs`,
  `crates/core/src/{config,agents}.rs`, `crates/shell/src/{main,guard,app,state,acts,jobs}.rs`,
  `crates/shell/src/views/{home,quick,settings,widgets}.rs`, per-crate
  `Cargo.toml` + licence files, `.github/workflows/{ci,release}.yml`,
  `Cargo.lock`.
- This commit changes only `docs/PHONE-SERVER-PHASE0-AUDIT.md` on
  `AURES-DZ/smooth` `integration/phone-server`; no product code touched.
