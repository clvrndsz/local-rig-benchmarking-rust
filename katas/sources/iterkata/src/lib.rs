//! iterkata — a ramp from "iterators are magic" to "I write my own".
//!
//! The mental model, in five lines:
//!   1. An iterator is just a struct with a `next()` method you can call yourself.
//!   2. Adapters (`map`, `filter`, ...) are structs wrapping structs — all inert.
//!   3. Consumers (`for`, `collect`, `sum`, ...) are the only thing that pulls.
//!   4. Laziness = the wrapping is free; nothing runs until the pull.
//!   5. Writing `impl Iterator` yourself is the whole trick — there is no magic left.
//!
//! Run one exercise: `cargo test ex04`. Spoilers: `git diff answers -- src/ex04*.rs`.

pub mod ex01_pull;
pub mod ex02_drive;
pub mod ex03_chain;
pub mod ex04_laziness;
pub mod ex05_result;
pub mod ex06_countdown;
pub mod ex07_bigrams_struct;
pub mod ex08_adapter;
pub mod ex09_tree;
pub mod ex10_lending;
