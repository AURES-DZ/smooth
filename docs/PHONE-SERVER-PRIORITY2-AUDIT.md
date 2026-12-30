# Priority 2 (REQ-20261229-007) — small-screen audit evidence

Read-only evidence audit for the small-screen / phone-width display fix.
No visual redesign: panel sizes are clamped to the screen they open on,
keeping the same appearance on ordinary screens.

## Fixes on the branch

- `42dbc69c` "Fit every panel to the screen it opens on" (REQ-20261229-007)
  is in the `integration/phone-server` ancestry on `AURES-DZ/smooth`.
- Panel sizing lives in `crates/shell/src/views/mod.rs` (`size()`):
  every `What` panel is clamped to `w - 24 × h - 24` on small screens, and a
  `Ctx` of `1920×1080` keeps the original sizes (Welcome = `welcome::SIZE`,
  Home width 456.0).
- Notification card `crates/shell/src/views/note.rs` fixes width 360 and wraps
  body text within a measured width (`WORDS`, `MOST` four-line cap).

## Sizes asserted by the layout test (`crates/shell/src/views/mod.rs:366`)

| Screen (logical px) | Assertion |
|---|---|
| 320×568 | every panel `pw <= w-24+0.01 && ph <= h-24+0.01` |
| 360×740 | same |
| 390×844 | same |
| 240×320 | same |
| 1920×1080 | Welcome/Home keep their made-at sizes (appearance preserved) |

Panels swept: Settings(General), Welcome(0), Home, Switcher,
Quick(Main), Widget(Memory), Widget(Wallpaper), Weather, Note, Tip, Menu(Bar).

Core layout tests additionally sweep widths in `crates/core/src/layout.rs`
(rows/no-overlap, `above_keyboard`, `follow_room`, multi-monitor rects at
1920×1080 / 2880×1920 / negative origins).

## Verification status

- Host-side (this audit): source assertions above verified by reading the
  test code; contract validator 719/0 and manifest digest unchanged.
- `cargo test` for the shell crate was **not** re-run on this host:
  RULE-031 forbids local cargo/rustc builds. Rust verification is CI-only.
- Real Windows screenshots, touch targets on a real phone display, and
  DPI/RTL behaviour on hardware remain **NOT VERIFIED**.

## Contract re-proof at audit time

- `python3 scripts/validate_contract_fixtures.py` → 719 checks, 0 failures.
- `sha256sum -c MANIFEST.sha256` → 32 OK; sorted digest
  `f0d082f1f942424e52d73eadb0f75c682aa9262270e4f2270e90e7745fe3c6bf`.
- Phone minor gate (read-only): 39/39 byte-identical on
  `AURES-DZ/phone-server:my-main`.
