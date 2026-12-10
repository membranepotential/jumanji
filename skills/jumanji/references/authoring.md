# Writing a document for jumanji

What jumanji renders, what it blocks, and how to keep a rich document
readable in it. Run `jumanji check FILE` after writing; it reports what would
not show as written.

Contents:

- What you can put in a document: Markdown and dialect, math, images and
  SVG, raw HTML, dark mode, wide content, external fence renderers
- Mermaid: the renderer is merman, not mermaid.js

## What you can put in a document

jumanji renders GFM plus an Obsidian dialect, and passes raw HTML through
unchanged. Use this list instead of
avoiding anything that isn't plain Markdown.

**Markdown and dialect**

- GFM: tables, task lists, strikethrough, autolinks, footnotes, fenced code
  (syntect highlighting), GFM alerts (`> [!NOTE]`, `[!WARNING]`, …) as callouts.
- Math: `$…$` inline and `$$…$$` display (matrices, `aligned`, `cases`),
  typeset as MathML. `\tag{n}` numbers a display formula ("(n)" at the right
  edge; `\tag*{n}` without parentheses; jumanji ≥ 1.16). One tag per
  formula, display math only; no `\label`/`\eqref`, so refer to equations
  by number in the text.
- A link whose text is in brackets needs them escaped:
  `[\[Smith 2020\]](#sources)`. Unescaped, `[[Smith 2020]](#sources)` is a
  wikilink followed by the text "(#sources)".
- Mermaid fences: rendered to inline SVG by merman (see below).
- Obsidian: `[[wikilinks]]`, `![[embeds]]` (with `#Heading`, `#^block-id`,
  `|alias`, `|WxH`), all callout spellings with `+`/`-` folding,
  `==highlight==`, `%%comments%%`, `- [?]` task markers. YAML frontmatter is
  hidden by default.

**Images, SVG included**

- Local images work in every form: `![alt](chart.svg)`, `<img src="chart.svg"
  width="400">`, `![[chart.svg|400]]`. Formats: svg, png, jpg, gif, webp, avif,
  bmp. Paths resolve relative to the document, so write the image next to the
  `.md` file (for example both in your scratch directory) and use a relative path.
- **Remote images do not load.** The page has no network access by design
  (CSP `img-src file: data:`). Download the image first, or use a `data:` URI.
- Inline `<svg>…</svg>` in the Markdown renders directly. This is the simplest
  way to add a small custom diagram or chart without a separate file. Keep a
  blank line before and after the `<svg>` block.

**Raw HTML**

- Works: any static HTML element, for example `<details><summary>`, `<kbd>`,
  `<sub>`/`<sup>`, `<br>`, HTML `<table>` with `colspan`, `<div style="…">`,
  and `<style>` blocks.
- Blocked by the CSP (they render empty or show their fallback text):
  `<script>` and inline event handlers (no JavaScript runs), `<iframe>`,
  `<object>`/`<embed>`, and anything loaded over the network. For an SVG, use
  `<img>` or inline `<svg>` instead of `<object>`/`<iframe>`.
- Inside an HTML block, Markdown is not parsed. Leave a blank line after the
  opening tag if you need Markdown inside, as in CommonMark.

**Dark mode.** The reader may show the page dark (`Ctrl-r`, or
`default-recolor = true` in the user's config); it recolors by swapping the
page's CSS colour variables, so assume either. Colours you
hard-code in inline HTML or SVG do *not* change, so black text or strokes
disappear on the dark background. In inline SVG use `currentColor` for text
and strokes (it follows the page text colour); pick fills that read on both
light and dark backgrounds. Image files are not recolored either: give an SVG
file a transparent background and mid-tone colours, or a solid background of
its own.

**Wide content.** Diagrams, rendered fences and tables wider than the reading
column scroll inside their own box; the user can press `s` to break them out
to window width. You don't need to shrink them.

**External fence renderers** (`d2`, `dot`, …) exist but run only if the user's
config has a `[renderers]` table for that language; without one, a `dot`
fence renders as highlighted code. Unless you know the user's config has
one, use mermaid, inline SVG or an image file instead.

## Mermaid: the renderer is merman, not mermaid.js

Diagram fences are rendered by [merman](https://github.com/Latias94/merman), a
pure-Rust reimplementation — **not** mermaid.js. It covers the common diagrams
well, but it is a reimplementation, so a fence that `mmdc` (or a repo's own
mermaid checker) accepts can still fail here with a red
`Mermaid render failed: Diagram parse error (flowchart-v2)` box in the window.
Opening the file prints nothing about it, so a clean exit does **not** mean
it rendered; `jumanji check` reports it.

Since v1.9.0 (merman 0.8) the error names a `line:col` inside that fence's
text, so you can find the offending label directly. Columns count characters, not bytes.

The known divergence from 2026-09-13 (a `;` inside a quoted `subgraph` title
broke the lexer) is fixed in merman 0.8. Still avoid unusual punctuation in
labels when a diagram fails: reword the label and re-check.

When a diagram fails, prefer rewording the label over dropping the diagram —
and tell the user, since the divergence is a merman bug worth filing upstream.
