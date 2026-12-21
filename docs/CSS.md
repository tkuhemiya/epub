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

At-rules (`@media`, `@supports`, `@font-face`, `@page`) are skipped for now.

## Properties

| Property | Notes |
|---|---|
| `display` | `none`, `block` (and other block-ish values), `inline`, `inline-block` (as inline), `list-item`, `table-cell` (cells join with " · ") |
| `font-style`, `font-weight`, `font` (style and weight only) | |
| `font-size` | em, %, rem, px, pt, keywords. Clamped to 0.4–4× body. |
| `font-family` | Only the generic family counts: `monospace`, `sans-serif`, `serif`. Anything else uses the reader's font. |
| `font-variant` | `small-caps` (recorded; rendering pending) |
| `text-decoration` | underline, line-through |
| `vertical-align` | super, sub |
| `text-align` | left/start, center, right/end, justify |
| `text-indent` | Clamped to −4 to 6 em |
| `text-transform` | uppercase, lowercase, capitalize |
| `white-space` | `pre*` keeps whitespace |
| `visibility: hidden` | Text is dropped |
| `position: absolute / fixed` | The element is dropped (e.g. Gutenberg's margin page numbers) |
| `page-break-before`, `break-before` | always, page, left, right |
| `margin`, `margin-*` | Vertical margins collapse (largest wins). Clamped to 0–5 em. |

Lengths: em, rem, ex, ch, px (16 px = 1 em), pt, cm, mm, in. Percentages on indents and margins assume a 25 em column.

## Elements with special handling

- `<br>`: a line break inside the paragraph.
- `<hr>`: a rule.
- `<img>`, SVG `<image>`: an image block.
- `<aside epub:type="footnote|endnote|rearnote|note">`: kept out of the flow and stored by id, for popups (DoD N7).
- `<a epub:type="noteref">`: marked as a footnote reference.
- `<li>`: a "• " marker, or "n. " inside `<ol>` (honours `start`).

## Not supported yet

Floats, widths and heights, borders and backgrounds, colours (the reader's theme wins), `@font-face` (embedded fonts), `::first-letter` drop caps, tables as grids, `line-height` from the book (the reader's setting wins).
