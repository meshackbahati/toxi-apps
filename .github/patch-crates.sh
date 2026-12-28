#!/bin/sh
# 4.0 is not on crates.io yet, so every app and the docs check take the
# framework crates from git. One config at the repo root covers all of them.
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
