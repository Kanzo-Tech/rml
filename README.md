# rml-rs

An [RML-Core](https://w3id.org/rml/core/spec) mapping whose logical sources are SQL tables and queries, in Rust. The package is `rml-rs` on crates.io (`rml` is taken there); the library is `rml`:

- `rml::ast`: the mapping as a value, with `Mapping::validate` for what the specification says MUST hold;
- `rml::rdf`: reading and writing it as a mapping graph (`oxrdf::Graph`, or Turtle text);
- `rml::model`: what the mapping says about each table, for a host;
- `rml::sql` (feature `sql`): the mapping rendered as one DuckDB query over the tables, whose rows are its triples.

It depends on `oxrdf` and `oxttl` and nothing else of RDF: no store, no network, no `tokio`. It builds for
`wasm32-unknown-unknown`; there the final build picks getrandom's JavaScript backend with
`--cfg getrandom_backend="wasm_js"`, as this repository's `.cargo/config.toml` does.

The crate was first written inside Kanzo-Tech's fork of rudof (`rml/` there, up to `cbb80d7`); its history came
with it.

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets --features sql -- -D warnings
cargo test --features duckdb      # the cases in tests/cases, run over DuckDB
cargo check --target wasm32-unknown-unknown --features sql
```

## License

MIT or Apache-2.0, at your option.
