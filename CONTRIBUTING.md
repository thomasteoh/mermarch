# Working on Mermarch

You need Rust. `rust/rust-toolchain.toml` picks the version.

```sh
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

| Part | Where |
|---|---|
| Parser, model, checks | `rust/crates/core` |
| Positions and lines | `rust/crates/layout` |
| SVG, PNG, PDF, HTML, Mermaid | `rust/crates/render` |
| Command line | `rust/crates/cli` |
| Browser and Node | `rust/crates/wasm` |
| Pandoc filter | `rust/pandoc` |
| Built-in icons | `icons`. Run `icons/build.py` after a change |
| Documentation | `docs`, built into a website by `site` |
| Release and CI scripts | `ci` |

## Documentation

`site/build.sh` builds the website into `site/out`. It needs pandoc, the debug program (`cargo build`) and, for the playground, `rust/crates/wasm/build.sh`. Every `mermarch` block in `docs` is drawn, so a wrong example fails the build. A block marked `{.part}` is a fragment, and only its syntax is checked. One marked `{.fails}` has a mistake on purpose, and the sentence before it has to say so, such as "a misspelt place is an error:".

## Speed

`rust/bench/guard.sh --save` keeps this build's times, and `rust/bench/guard.sh` fails if a later build is over 10% slower at any step. Run it yourself before you merge something that could slow drawing down, because CI doesn't.

`brand/build.py` draws the logo files, and `brand/social.mjs` draws the picture people see when they share a link. Run them only when the brand changes, and commit what they write. The front page's demo is `site/demo.js`, with its examples in `site/demo`.
