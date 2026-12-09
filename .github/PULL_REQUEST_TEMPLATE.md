## What it does

<!-- What changes for someone using say, or for the code. Link the issue it closes. -->

## Why

<!-- What it's for. For a feature, link its part of DESIGN.md. -->

## Checked

<!-- What you ran and tried, on which systems, and what wasn't built there:
     "cargo test with FLOW_SAY_MODEL and clippy on macOS 27; not built on Windows". -->

- [ ] `cargo test` passes on: <!-- macOS / Windows / Linux -->
- [ ] With `FLOW_SAY_MODEL`, for a change to what's spoken, and listened to
- [ ] `cargo clippy --all-targets` adds no warnings
- [ ] Not run through `cargo fmt`; the code matches its surroundings by hand
- [ ] New tests are named as sentences, and comments say why
- [ ] README.md and `man/flow-say.1` are updated, for a flag or what `say` does
- [ ] No user or host name in code, tests, docs or output
