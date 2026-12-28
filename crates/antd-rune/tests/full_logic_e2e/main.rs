//! Comprehensive Sprint 6 interactive control logic E2E test suite (`full_logic_e2e`).
//!
//! Exercises real headless pointer, wheel, drag, keyboard, Escape rollback, and frame-advance
//! state machines across AI workbench widgets, Industrial/SCADA controls, Tier-1 complex
//! components, and Desktop components using `RuneTestHarness`.

#![forbid(unsafe_code)]

mod ai;
mod industrial;
mod tier1_desktop;
