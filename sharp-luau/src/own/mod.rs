//! What a person sets for one game: which rules to show where, limits, rules of their own, and what libraries promise.
//!
//! All of it is data in one text, see docs/design.md. [`settings`] reads it, and the check uses it last: what the checker
//! finds is the same with and without it.

pub mod apply;
pub mod facts;
pub mod library;
pub mod patterns;
pub mod read;
pub mod rules;
pub mod settings;
