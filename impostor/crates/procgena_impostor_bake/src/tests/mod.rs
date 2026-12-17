//! Tests. Those that need a GPU are ignored by default: run them with
//! `cargo test -p procgena_impostor_bake -- --include-ignored`.

mod bench;
mod config;
mod finish;
mod layout;
mod measure;
mod reference;
mod resolve;
mod support;
