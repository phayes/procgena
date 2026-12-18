//! Tests. Those that need a GPU are ignored by default: run them with
//! `cargo test -p procgena_impostor_bake -- --include-ignored`.

mod bench;
mod config;
mod drawing;
mod finish;
mod layout;
mod lighting;
mod march;
mod material;
mod measure;
mod place;
mod reference;
mod resolve;
mod support;
