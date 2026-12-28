# PDF Export Guide

To produce a long-form PDF handbook from this book:

1. Build HTML:

```bash
mdbook build docs/book
```

2. Convert to PDF using your preferred engine.

mdBook writes every chapter, in order, to one page at `docs/book/book/print.html`. Convert that page. Example with `wkhtmltopdf`:

```bash
wkhtmltopdf docs/book/book/print.html Toxi-Complete-Handbook.pdf
```

Or open `print.html` in a browser and print to PDF; the page carries mdBook's print styles.

## Notes for very large manuals

- Split by sections if a single file becomes too large for your PDF engine.
- Keep image assets local in the book directory.
- Use consistent heading hierarchy so table of contents is generated correctly.
