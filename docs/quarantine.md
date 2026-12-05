# Quarantined tests

Flaky tests are quarantined, not retried (`AGENTS.md`). A test here passes and fails without code
changes. It carries `#[ignore = "quarantined: …"]`, so normal runs skip it, and its issue has the
`flaky-test` label. Run one by hand with `cargo test -p <crate> <name> -- --ignored`. When its
issue is fixed, remove the `ignore` and its row.

| Test | Crate | Issue | Since | Why |
|---|---|---|---|---|
| `many_boxes_are_drawn_quickly` | `curva-kernel` (`src/hidden.rs`) | #865 | 5 December 2026 | Its 20-second limit fails at times in full workspace runs, when other tests share the machine; it passes alone. |
