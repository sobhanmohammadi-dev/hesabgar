//! Window-free desktop logic and the egui shell for hesabgar.
//!
//! `controller` owns all application state and workflows, `i18n` provides
//! English and Persian strings, and `app` renders the egui interface over the
//! controller. Tests can exercise the controller without creating a window.

#![forbid(unsafe_code)]

pub mod app;
pub mod controller;
pub mod i18n;
