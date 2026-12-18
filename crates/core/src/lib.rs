//! Pure Rust core for Prayer Times 2.0.0.
//! This crate has no platform dependencies and compiles for desktop Rust and WebAssembly.

pub mod astronomy;
pub mod civil;
pub mod ephemeris;
pub mod format;
pub mod hijri;
pub mod location;
pub mod nut;
pub mod prayer;

pub const VERSION: &str = "2.0.0";
pub const APP_NAME: &str = "Prayer Times";
