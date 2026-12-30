#!/bin/sh
# Point every app and the docs check at the framework's git main instead of
# crates.io, to try unreleased changes. One config at the repo root covers
# all of them; delete .cargo/config.toml to go back.
set -e
mkdir -p .cargo
{
  echo '[patch.crates-io]'
  echo 'toxi = { git = "https://github.com/toxi-rs/toxi.git", branch = "main" }'
  for c in core config macros utils middleware db auth security queue cache realtime storage template testing openapi graphql plugin mail; do
    echo "toxi-$c = { git = \"https://github.com/toxi-rs/toxi-$c.git\", branch = \"main\" }"
  done
} > .cargo/config.toml
cat .cargo/config.toml
