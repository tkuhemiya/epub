# Supported CSS (DoD L2)

Folio renders EPUBs with its own engine, so it supports a written-down subset of CSS. Anything not listed is ignored, never fatal. If a book's CSS still breaks the layout, "plain" mode (DoD L3) drops the book's CSS and keeps only ours.

Code: `crates/folio-doc` (`css.rs`, `selector.rs`, `style.rs`, `ua.css`).

## Where styles come from

In cascade order, lowest first:

1. Folio's user-agent sheet (`crates/folio-doc/src/ua.css`): HTML defaults.
2. The book's `<link rel="stylesheet">` and `<style>` sheets.
3. `style="..."` attributes.
4. `!important` declarations, in the same origin order.
5. The reader's settings, applied at layout (DoD T14). For body paragraphs they override font, size, line height, alignment, indent and paragraph spacing. Headings, centred text, verse, lists and tables keep the publisher's alignment and spacing.

## Selectors

Type, `*`, `.class`, `#id`, `[attr]`, `[attr=v]`, `~=`, `^=`, `$=`, `*=`, `|=` (namespace prefixes like `epub|type` are ignored). Combinators: descendant, `>`, `+`, `~`. Pseudo-classes: `:first-child`, `:last-child`, `:only-child`, `:first-of-type`, `:last-of-type`, `:nth-child(an+b)`, `:root`, `:not(simple)`.

A selector using anything else (`::before`, `:hover`, `:lang()`, ...) is dropped, so its rule doesn't apply.

At-rules: `@font-face` loads the book's own fonts (below), and `@media` rules for screens apply. `@media print`, `@import`, `@supports`, `@page` and the rest are skipped.

## Sizes

The size a book gives its `body` is the reader's text size (DoD T1), and every other size is worked out against it. A book that sets `html { font-size: 62.5% }` and counts in `rem`, or likes its text at 0.8em, looks the same as one that sets nothing.

## Properties

Each has a page in `apps/folio/fixtures/css` and a line in `apps/folio/tests/snapshots.txt` (DoD L2, Q6).

| Property | Notes |
|---|---|
| `display` | `none`, `block` (and other block-ish values), `inline`, `inline-block` (as inline), `list-item`, `table-cell` |
| `font-style`, `font-weight`, `font` (style and weight only) | |
| `font-size` | em, %, rem, px, pt, keywords. Clamped to 0.4–4× body. |
| `font-family` | The book's own fonts and the generic families (`monospace`, `sans-serif`, `serif`), for whole paragraphs. A run inside a paragraph changes family only to monospace. The reader's font wins except for monospace, unless the publisher's formatting is on. |
| `@font-face` | `.ttf` and `.otf` files in the book. Obfuscated and WOFF fonts fall back to the reader's. |
| `font-variant` | `small-caps`. Inside a line they are capitals set at 0.8×; a whole paragraph uses the font's own. |
| `line-height` | Only with the publisher's formatting on. Clamped to 1–2.5. |
| `text-decoration` | underline, line-through |
| `vertical-align` | super, sub |
| `text-align` | left/start, center, right/end, justify |
| `text-indent` | Up to 6 em. A negative indent hangs as far as the left margin goes. |
| `text-transform` | uppercase, lowercase, capitalize |
| `white-space` | `pre*` keeps whitespace |
| `visibility: hidden` | Text is dropped |
| `position: absolute / fixed` | The element is dropped (e.g. Gutenberg's margin page numbers) |
| `float: left / right` | Images, and figures that hold one. Text runs beside them when at least a few words fit. |
| `width` | Of images: a length or a percentage of the column. |
| `page-break-before / -after`, `break-before / -after` | always, page, left, right |
| `page-break-inside`, `break-inside` | avoid |
| `margin`, `margin-*`, `padding`, `padding-*` | The two add up: Folio draws no borders or backgrounds, so they look the same. Vertical margins collapse (largest wins). Clamped to 0–5 em. |

Lengths: em, rem, ex, ch, px (16 px = 1 em of an unstyled page), pt, cm, mm, in. Percentages on indents and margins assume a 25 em column.

## Elements with special handling

- `<br>`: a line break inside the paragraph.
- `<hr>`: a rule.
- `<img>`, SVG `<image>`: an image block. An inline `<svg>` drawing is drawn as a picture.
- `<table>`: rows on one grid, each column at least as wide as its longest word. When the words don't fit side by side, each row's cells stack. A table with one column flows as ordinary text.
- `<aside epub:type="footnote|endnote|rearnote|note">`: kept out of the flow and stored by id, for popups (DoD N7).
- `<a epub:type="noteref">`: marked as a footnote reference.
- `<li>`: a "• " marker, or "n. " inside `<ol>` (honours `start`).

## Not supported

Borders, backgrounds and colours (the reader's theme wins), widths and heights of anything but images, floats other than images, `letter-spacing` and `word-spacing` (the reader's settings), `::first-letter` drop caps, flex and grid (their boxes stack).
