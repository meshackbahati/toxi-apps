#!/bin/bash
# Regenerates src/lib.rs from whatever markdown is in docs/. Run it after
# adding a page; CI checks the result is in step with the tree.
set -e
cd "$(dirname "$0")"
out=src/lib.rs
{
cat <<'HDR'
//! Every markdown page under `docs/` is pulled in here, so rustdoc compiles
//! each ```rust fence in it as a doctest. A fence that stops matching the
//! crates fails `cargo test --doc` and so fails CI. Fences that are prose
//! rather than programs, or that teach a crate Toxi does not depend on, are
//! marked `ignore` in the page itself and say why.
//!
//! `gen-lib.sh` writes this file. Do not edit it by hand.
#![allow(rustdoc::broken_intra_doc_links, rustdoc::bare_urls, rustdoc::invalid_html_tags)]

HDR
find ../docs -name '*.md' | LC_ALL=C sort | while read -r f; do
  rel="${f#../}"
  mod=$(echo "${rel#docs/}" | sed 's/\.md$//' | tr './-' '___' | tr 'A-Z' 'a-z')
  printf '#[doc = include_str!("../../%s")]\npub mod page_%s {}\n\n' "$rel" "$mod"
done
} > $out
