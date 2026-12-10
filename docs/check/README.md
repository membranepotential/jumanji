# Check

`jumanji check PATH…` lists what in a set of notes would not show as written
in the reader, one `FILE:LINE: problem` per line. It is for authors, and for
agents that write long Markdown: one command tells whether a document reads
cleanly, without opening it and looking at every page.

Decisions on this page:

- [D16: Check — the reader's own parse and renderers, reported by line](#d16-check--the-readers-own-parse-and-renderers-reported-by-line-2026-12-10)

Code: [`src/core/check.rs`](../../src/core/check.rs) (what is a problem),
[`src/check.rs`](../../src/check.rs) (files and output).

## Usage

```sh
jumanji check notes.md        # one note
jumanji check docs/           # every note under docs/ (git-ignored files skipped)
```

Exit status: 0 no problems, 1 problems found, 2 a path could not be read. A
summary (`3 problems in 29 notes`) goes to stderr, the problems to stdout.

What it reports:

| Problem | Example | What the reader shows |
|---|---|---|
| `invalid LaTeX math: …` | `$\nosuch$`, two `\tag`s, `\tag` in `$…$` | the "invalid LaTeX math" box |
| `math shows the text &…;` | a double-escaped entity in the MathML | the entity as letters |
| `mermaid diagram fails: …` | a fence merman cannot parse | the "Mermaid render failed" box |
| `dead link: …` | `[x](gone.md)`, `[[Gone]]`, `![[gone.png]]` | a dead link |
| `link to a missing anchor: …` | `[x](#nowhere)`, `[[Note#No such heading]]` | a link that does not scroll |
| `[[text]] followed by ( …` | `[[Maekawa's theorem]](#sources)` | a dead wikilink and the text "(#sources)" |

The last one is not a reader bug: Obsidian reads `[[text]](url)` the same
way. The fix it prints, `[\[text\]](url)`, is a link whose visible text is
in brackets, the usual citation style.

## D16: Check — the reader's own parse and renderers, reported by line (2026-12-10)

The reader never fails on a document (the graceful-degradation convention),
so a broken formula, diagram or link is visible only to someone who reads
every page. Asked for by an agent writing the paperplane docs, where 128
equations and 28 citations showed wrong and nothing said so.

- **Same answers as the reader.** `core::check` parses with
  `pipeline::comrak_options`, strips `%%comments%%` as the pipeline does,
  and asks the reader's renderers: `math::diagnose` and `diagram::diagnose`
  are the code paths `render` takes, returning the reason instead of the
  degraded HTML. A problem the check reports is one the reader shows; a
  check with its own rules would drift.
  - **Rejected — scan the rendered HTML** for `math-error` and
    `diagram-error`: no source lines for inline math, and no reason.
- **Anchors are the page's ids.** A `#fragment` must name an `id` in the
  target page: `check::ids` formats the note (without the renderers, which
  add no linkable ids) and collects every `id="…"`, so heading slugs,
  footnotes, block ids and raw-HTML anchors all count, with comrak's own
  slugs rather than a copy of its rule.
- **Vaults as the reader roots them.** Each note's wikilinks resolve in
  `vault::root_for(note)`, the vault the reader would use when opening that
  note; markdown links resolve on disk, relative to the note, as the
  reader follows them. (`publish` reports links outside its folder as dead,
  because a site cannot serve them; the reader can, so `check` does not.)
- **Pure core, imperative shell.** The file system is behind the
  `check::Files` trait (exists? a note? its ids?), so the rules are unit
  tests over an in-memory vault. `src/check.rs` is a front end beside
  `publish`, with the same import ban, dispatched from `main` before GTK.
- **Configuration that changes rendering is honoured:** the diagram look,
  and fences an external renderer (D6.2) owns are not checked, since the
  check does not run commands.
- **Not covered:** external fence renderers' output, and an inline
  `%% … %%` around a wikilink or a formula, which the reader does not treat
  as a comment either (a comment is found within one run of plain text).
