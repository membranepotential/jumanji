---
name: jumanji
description: "Open a Markdown file in jumanji, the user's local Markdown reader (zathura-inspired, GTK window, vim keys), so they can actually read it instead of scrolling terminal output. The realistic use is presenting your own output: a report, plan, comparison, design doc, research summary, or anything long enough that the terminal mangles it — write it to a .md file, then open it. Use whenever the user says \"open this in jumanji\", \"show me that in the reader\", \"open the markdown\", \"/jumanji\", or asks you to display/view/preview a Markdown document; and proactively when you have just written a Markdown file you want them to read. NOT for HTML pages or anything that needs annotation or feedback, and NOT for PDFs."
metadata:
  version: 0.5.0
  openclaw:
    category: "productivity"
    requires:
      bins:
        - jumanji
---

# jumanji

Open a Markdown file in the user's Markdown reader. One command, no setup.

```sh
jumanji --background --no-focus /abs/path/to/file.md
```

The reader opens a window and your shell returns immediately — barring the one
caveat below.

## Check a document before you open it

The reader never fails on a document: a formula it cannot typeset, a mermaid
diagram it cannot draw, a link to nothing all degrade in place (a red box, a
dead link), silently, with exit 0. So after writing any Markdown with math,
diagrams or links, run (jumanji ≥ 1.17):

```sh
jumanji check /abs/path/to/file.md      # or a folder: every note under it
```

It prints one `FILE:LINE: problem` per line and exits with 1 if it found any,
0 if not; no window, no display needed, well under a second. It reports math
that fails (with the LaTeX error), mermaid fences that fail (with
`line:col` inside the fence), dead links and embeds, `#anchors` the target
page lacks, and `[[text]](url)` (a wikilink, not a link; it prints the
escaped fix). Fix what it reports, re-run until it is clean, then open the
file.

## Rules

- **Always pass `--no-focus`** (jumanji ≥ 1.13). Without it the new window
  takes keyboard focus (and, with focus-follows-mouse setups, the pointer). With it, the user's focus and pointer stay where they are.
- **Always pass `--background`.** Without it jumanji holds the terminal until
  the user closes the window, which hangs the Bash tool for as long as they read.
  The user's config may set `background = true`, but pass the flag anyway — it
  does not depend on their config and makes the intent explicit.
- **`--background` is best-effort, not a guarantee.** Detaching works by
  re-executing the binary; if that spawn fails, jumanji prints `jumanji: cannot background …; staying in
  front` on stderr and opens in the *foreground* — which blocks until the
  window is closed. It is rare, but it is the one way a correct invocation can
  still hang, so pass a `timeout` on the Bash call (10000 ms is plenty for a
  launch that normally returns in under 100 ms) rather than assuming.
- **Always pass a file path. Never pipe.** `cat x.md | jumanji` works for a
  human but *never detaches* — the shell keeps feeding stdin, so it blocks
  regardless of `--background`. Write a temp file and open that instead.
- **Absolute paths.** The reader detaches from your working directory.
- Startup errors (missing file, broken config) are reported *before* it
  detaches, so a non-zero exit is a real failure — surface it, don't retry.

## Presenting your own output

The normal flow when you want the user to read something long:

```sh
OUT=/path/to/your/scratch/dir/review.md   # a temp or scratch directory
cat > "$OUT" <<'EOF'
# Findings
...
EOF
jumanji --background --no-focus "$OUT"
```

Then say one line in the terminal about what you opened — don't also paste the
whole document, that defeats the point.

Write into the project only when the document belongs there (a real `docs/`
deliverable); otherwise keep it in a temp or scratch directory.

## Links that work when clicked

jumanji resolves a Markdown link `[text](target)` against the folder of the
`.md` file, not against your working directory or the project. A `[[wikilink]]`
resolves only inside the vault: the nearest ancestor with `.obsidian/`, else
with `.git`, else the document's folder. So:

- **Outside the project (a scratch directory), link with absolute paths:**
  `[spec](/abs/path/to/project/docs/spec.md)`. A project-relative target like
  `docs/spec.md` points into the scratch directory and fails.
- **Inside the project, link relative to the document's folder**, as the
  project's own docs do (`../plans/x.md`).
- **Never put a line number in the target.** `src/main.rs:42` names a file
  called `main.rs:42`. Write the line in the text instead:
  `[src/main.rs:42](/abs/path/src/main.rs)`.
- **Wikilinks only for documents inside the vault.** From a scratch
  directory, `[[Note]]` can see only that directory.
- `.md` targets open in jumanji. Every other file, and every folder, goes to
  `xdg-open`, which opens whatever the user's default app is for that type.

A failed link shows its reason in jumanji's status line (`no such file: …`,
`cannot open …`).

## Living documents

jumanji watches the open file and re-renders when it changes on disk. For a
report that grows while you work (an interim status, a running log of
findings), open it **once** and keep writing to the same path; never relaunch
per update. Rewrite the whole file atomically (Write tool, or `cat > tmp && mv
tmp file`) rather than appending mid-render, and keep the path stable for the
whole session so the user's window stays the same one. A `--forward <LINE>`
call refocuses the existing window if you want to point at the new part.

## Jumping to a line

`--forward <LINE>` opens at the rendered element nearest at-or-before that
1-based **source** line. If an instance already has the file open, the jump is
handed to that window over D-Bus and the new process exits without opening a
second one — so this is also the way to *refocus* a document you already opened:

```sh
jumanji --background --no-focus --forward 120 /abs/path/to/file.md
```

## Requirements

| | |
|---|---|
| Binary | `jumanji` on `PATH` (`jumanji --version`), ≥ 1.13 for `--no-focus`, ≥ 1.17 for `check` |
| Display | needs a graphical session (`$DISPLAY` or `$WAYLAND_DISPLAY`); `jumanji check` needs none |
| Input | Markdown (+ raw HTML, SVG, images); see [references/authoring.md](references/authoring.md) |

If neither `$DISPLAY` nor `$WAYLAND_DISPLAY` is set (a cron job, a detached
session, an SSH shell), there is no desktop to open a window on. Say so and print the path instead of launching.

## Writing a rich document

Before writing a document with math, diagrams, images, raw HTML or inline
SVG, read [references/authoring.md](references/authoring.md): what renders,
what the page blocks (no network, no JavaScript), dark mode, and why a
mermaid fence that mermaid.js accepts can still fail here.

## Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| Bash call hangs | `--background` missing, or you piped stdin | Pass `--background` *and* a file path |
| Bash call hangs despite `--background` | Detach spawn failed; stderr says `cannot background` | Real fallback to foreground — the window *is* open; kill the call, don't relaunch |
| `No such file` | relative path, wrong cwd | Use an absolute path |
| Image shows as broken/empty | remote URL, or path not relative to the `.md` | Save it locally next to the document |
| `<iframe>`/`<object>`/`<script>` renders empty | CSP blocks them by design | Use `<img>` or inline `<svg>`; no JavaScript |
| Inline SVG text invisible | hard-coded dark colour on the dark theme | Use `currentColor` |
| Nothing appears, exit 0 | the window opened on another workspace or behind others (`--no-focus`), or `--forward` refocused a window elsewhere | Normal; tell the user it's open |
| Fails with a display error | `$DISPLAY` unset | Not a graphical session — print the path instead |
| Red `Mermaid render failed` box in the window | merman ≠ mermaid.js ([references/authoring.md](references/authoring.md)) | Reword the label at the reported `line:col` |
| "invalid LaTeX math" box, dead link, `(#…)` after a link | the document, not the reader | Run `jumanji check FILE` and fix what it lists |
