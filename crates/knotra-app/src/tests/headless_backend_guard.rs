//! Task 123 §2: no call to `<R as Headless>::new(...)` or `Headless::new(...)`
//! anywhere in `crates/` passes `None` as its own `backend` argument —
//! `None` lets `iced_wgpu`'s own `Headless` impl try first, starting a real
//! Vulkan instance and touching the host's display even in a test, which
//! many test threads doing that at once segfaults (Review 310 F2). Every
//! real call site must pass `Some("tiny-skia")` instead, same as
//! `knotra-ui/src/test_support.rs::Harness::new` and
//! `knotra-app/src/keyboard_acceptance.rs::Rig::new`.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;
