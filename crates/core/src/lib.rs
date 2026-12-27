//! The part of cho that does not know about windows: books, text, positions, highlights.
//!
//! Every place in a book is a [`Pos`]: a section index plus an offset in UTF-16 code units
//! into that section's canonical text. See `docs/ARCHITECTURE.md`.

pub mod api;
pub mod epub;
pub mod layout;
pub mod render;
pub mod store;
pub mod text;

pub use store::Core;
pub use text::Pos;
