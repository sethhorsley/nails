# Contributing to Nails

Thanks for helping. Nails aims to feel like Rails 8.1 to someone who knows
Rails, so the best changes start from "here's what Rails does" and get as close
as Rust allows.

## Before you start

For anything bigger than a small fix, open an issue first so we can agree on
the shape of the API. The "Not built yet" list in the README is the backlog.

## Setup

You need a recent stable Rust toolchain.

```sh
git clone https://github.com/wesleygrimes/nails
cd nails
cargo build --workspace
cargo install --path crates/nails-cli   # the `nails` command, pointing at this checkout
```

## Tests

```sh
cargo test --workspace --all-features
```

The Postgres tests need a server. The database you name is dropped and
recreated:

```sh
NAILS_TEST_DATABASE_URL=postgres://postgres@localhost/nails_test \
  cargo test -p nails --features postgres --test postgres
```

For generator, CLI or framework changes, also try them on a fresh app:

```sh
nails new /tmp/blog && cd /tmp/blog
nails g scaffold Post title:string body:text
nails db:migrate && nails test && nails server
```

System tests (`nails g system_test`, `nails test:system`) need Chrome. Set
`CHROME_PATH` if it isn't in the usual place.

## Style

- `cargo fmt --all` (see `rustfmt.toml`) and
  `cargo clippy --workspace --all-features --all-targets -- -D warnings` must
  pass; CI runs both.
- Match Rails names where you can (`find_by`, `assert_redirected_to`,
  `db:migrate`), and add a row to the README's Rails → Nails tables for
  anything new.
- Keep app code synchronous, like Rails. Async stays inside the framework.
- Comments explain why, not what.

## Pull requests

Keep each pull request to one change. Say why it's needed and how you tested
it; the template asks for both. CI must pass before merge.

By contributing, you agree that your contributions are dual-licensed under
the MIT and Apache 2.0 licenses, as described in the README.

This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).
