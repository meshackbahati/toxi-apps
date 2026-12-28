# Toxi Documentation

This directory contains the complete documentation for the Toxi web framework, including a comprehensive book with tutorials and guides.

## Documentation Structure

- `book/`: source files for the Toxi book (Markdown, with `book.toml` and `SUMMARY.md`)
- `book/book/`: generated HTML (created by mdBook, the `build-dir` set in `book.toml`)
- the other `.md` files here: standalone guides, readable on GitHub as they are

## Generating HTML Documentation

The documentation is written in Markdown format and can be converted to a static HTML website using `mdBook`.

### Prerequisites

You need to have Rust and Cargo installed. Then install mdBook:

```bash
cargo install mdbook --version 0.4.40
```

0.4.40 is the version CI builds the book with.

### Building the Documentation

Run the following command to build the HTML documentation:

```bash
cd docs/book
mdbook build
```

The generated HTML documentation will be available in `docs/book/book/`.

From the repository root, `mdbook build docs/book` does the same, and
`--dest-dir <dir>` puts the output somewhere else.

### Serving Documentation Locally

To serve the documentation locally for preview:

```bash
cd docs/book
mdbook serve --open
```

This will start a local server and open the documentation in your browser.

## Book Contents

The documentation book covers:

- Getting started: installation, hello world, routing
- Core concepts: requests, responses, extractors, middleware, configuration, architecture, error handling
- Advanced features: the ORM, authentication, templates, uploads and storage, background jobs, real-time, gRPC, the HTTP client, serverless, observability, API versioning
- Ecosystem: the CLI, testing, OpenAPI, plugins, and a reference for each subcrate
- Deployment: upgrading to 4.0, migration guides, production and Docker setup

`book/SUMMARY.md` is the full table of contents.

## Contributing to Documentation

To contribute to the documentation:

1. Edit the Markdown files in the `book/` directory (or the guides beside it)
2. Preview your changes by running `mdbook serve`
3. Check that the Rust examples still compile: every page is a doctest of the `docs-check` crate, so run `cargo test --doc` in `docs-check/`
4. Submit a pull request with your changes

## License

The documentation is licensed under Apache-2.0, like the rest of the repository.
