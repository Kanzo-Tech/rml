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

## Releases

A release is a GitHub Release, and its body is the release notes: there is no CHANGELOG.

1. Set `version` in `Cargo.toml` in one commit and merge it.
2. Publish a GitHub Release tagged `v<version>` on that commit.
3. `.github/workflows/release.yml` checks the tag against `Cargo.toml`, runs CI on the commit, and
   publishes `rml-rs` to crates.io. It needs the secret `CRATES_IO_TOKEN` (a crates.io token with the
   `publish-new` and `publish-update` scopes). Never publish by hand.
4. Zenodo archives the release by itself and gives it a DOI (see *Citing*).

## Citing

[`CITATION.cff`](CITATION.cff) says how to cite rml-rs, and GitHub shows it as *Cite this
repository*. Every GitHub Release is archived on [Zenodo](https://zenodo.org), which reads its
metadata from [`.zenodo.json`](.zenodo.json) and gives the release a DOI; one concept DOI names
every version, and it is written into both files once the first release is archived.

## License

MIT or Apache-2.0, at your option.
