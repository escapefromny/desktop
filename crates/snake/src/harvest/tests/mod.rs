//! Tests for the harvester. Fixtures (writers for GVDB bundles and ELF
//! files, `.ui` files written for these tests) live in
//! `tests/harvest_support` and `tests/fixtures/harvest`.

#[path = "../../../tests/harvest_support/mod.rs"]
pub mod support;

mod attach;
mod attach_primary;
mod bindings;
mod shortcuts;
mod bounds;
mod bounds_decode;
mod bounds_sections;
mod bounds_work;
mod builder;
mod cache;
mod desktop;
mod dump;
mod elf;
mod exec;
mod gvdb;
mod host;
mod libs;
mod scan;
mod sections_shared_offset;
mod toolkit;
mod xml;
