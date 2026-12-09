//! A mapping as an RDF graph: the mapping graph of RML-Core §3.2.
//!
//! [`parse`] reads a [`Mapping`](crate::Mapping) from an [`oxrdf::Graph`] and
//! [`write`] builds one. [`parse_turtle`] and [`write_turtle`] do the same over
//! Turtle text, the syntax a conforming processor SHOULD accept (§3.3).
//!
//! `parse(write(m)) == m.canonical()` for every valid mapping, and
//! `write(parse(g))` is `g` for a graph that uses the constant shortcuts of
//! §8.1.1 and carries no documentation triples beyond the mapping's
//! annotations.

mod parse;
mod write;

pub use parse::{parse, parse_turtle};
pub use write::{write, write_turtle};
