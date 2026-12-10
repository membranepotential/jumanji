//! jumanji — a zathura-inspired markdown reader.
//!
//! Three layers (DESIGN D2a): a functional core (`core`, pure and
//! toolkit-free), a toolkit-agnostic controller (`controller`, the session
//! and every flow, generic over the `Viewport` / `Chrome` / `Host` traits it
//! defines) and a toolkit shell (`shell::gtk`, GTK4 + WebKitGTK, wiring
//! only). `publish` and `check` are further front ends over the core, with no
//! toolkit: `jumanji publish` renders a vault into a website and deploys it
//! (DESIGN D15); `jumanji check` lists what in a set of notes would not show
//! as written. Exposed as a library, in addition to the `jumanji` binary, so
//! integration benches and tests can reach `core::pipeline` directly.

pub mod check;
pub mod controller;
pub mod core;
pub mod publish;
pub mod shell;
