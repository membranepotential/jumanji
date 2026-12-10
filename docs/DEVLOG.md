# Development log

Newest entries first. Each entry: what happened, what was decided, what's next.

## 2026-12-10 (latest) — `jumanji check`; the skill moves into the repo

`jumanji check PATH…` lists what in a set of notes would not show as
written, as `FILE:LINE: problem`, exit 1 if anything (D16,
`docs/check/README.md`). `core::check` parses with the reader's options and
asks the reader's renderers through two new seams, `math::diagnose` (the
render path now returns a typed `MathError` instead of `None`) and
`diagram::diagnose`; links resolve as the reader resolves them, anchors
against the ids of the formatted target page. Rules from the paperplane
session's report: double-escaped entities in math, and `[[text]](url)` with
the escaped fix. On the paperplane docs as committed it found the 28
bracketed citations; on jumanji's demo, exactly its deliberate failures.

Found on the way: an inline `%% … %%` around a wikilink or a formula is not
a comment in the reader (comments are found within one plain-text run).
Left as is; noted in D16.

The Claude Code skill (`skills/jumanji/SKILL.md`) now lives here and ships
in the package (`/usr/share/jumanji/skills/jumanji/`);
`~/.claude/skills/jumanji` links to the installed copy, so it always
describes the installed version. It tells agents to run `jumanji check`
before opening a document. Following Anthropic's skill guidance (progressive
disclosure), what a document may contain moved to
`references/authoring.md`, read only when an agent writes a rich document;
`SKILL.md` keeps the launch rules and `check`, and no longer names this
machine's setup.

Next: the inline-comment gap, if it bites.

## 2026-12-10 — `\tag` in display math; control spaces fixed

The paperplane docs number 128 display formulas with `\tag{n}`, and every one
showed "invalid LaTeX math": pulldown-latex 0.8 has no `\tag`. `core::math`
now cuts `\tag{…}`, `\tag*{…}`, `\notag` and `\nonumber` out of the source
before the library sees it (a small control-sequence scanner, so `\\tag` is
a line break and text) and renders the label itself as `\text{(n)}` in the
third column of a `.math-tagged` grid, which keeps the equation centred. A
second tag, a tag without braces, or a tag in inline math degrade as before.

Same session: pulldown-latex writes `\ ` and `~` as the double-escaped text
`&amp;nbsp;`, which showed as "&nbsp;" in 66 paperplane formulas; the output
now gets `&#160;` instead. Checked on the paperplane docs with
`jumanji publish`: 128 tags, 0 math errors, 0 `&amp;nbsp;`.

Next: `jumanji check` — a lint subcommand that reports degraded math and
diagrams, dead links and anchors, and wikilinks followed by `(`, with file
and line, for agents that write long Markdown.

## 2026-11-16 — idle CPU checked; the DMABUF workaround stays

The reader looked busy while idle in btop. Measured: it is not. Three
instances sat at 0.1–0.5 % of a core while untouched; the only steady
activity is the file watcher's 120 ms poll (~8 wakeups/s, negligible). The
spikes in btop are redraws while the window is used: scrolling, re-showing
it after an i3 workspace switch (~0.4 s CPU each headless), hover.

Redraws are CPU-heavy because `main` disables WebKit's DMABUF renderer, so
WebKit rasterises on the CPU. A real-GPU A/B with the renderer on roughly
halved the CPU while scrolling, but held `j`/`k` still drops the
composited scroll-box layers on WebKitGTK 2.54.2; the wheel does not.
Decision: keep the workaround. The re-test is recorded under the risk in
`docs/architecture/README.md`.

Next: nothing scheduled. Revisit only with a `j`/`k` scroll path that does
not trigger the dropouts.

## 2026-11-13 — the window title is the document's header

The window title was always `jumanji`. Now it is the document's header (the
frontmatter `title`, else the first `# H1`, the same header the graph
labels a node with), and without one it is the untruncated trail the
statusbar shows (`index.md > note.md`). `RenderedDocument` carries the
header as `title`, computed from the frontmatter node and the TOC that is
already extracted, so the render adds no extra walk. The controller sets it
through a new `Chrome::set_title` after every render and every trail
repaint; GTK sets it on the window that holds the chrome.

Unrelated: the e2e test `ctrl_wheel_after_a_resize_zooms_about_the_unmoved_pointer`
fails locally on the tree before this change too. Not investigated yet.

## 2026-10-29 — an unknown config key is a warning, shown in the window

Adding `font-ui` (new in v1.15.0) to the config while v1.14.0 was still
installed made the reader start in light mode: every raw config struct had
`deny_unknown_fields`, so one unknown key failed the whole file and the
reader fell back to all defaults. The error went to stderr only, which
nobody reads when the reader is launched in the background (the jumanji
skill does that).

Now `Config::parse` reads through `serde_ignored` and returns a `Loaded`:
the settings plus the skipped keys as dotted paths (`options.font-ui`).
Every known key still applies; a known key with a bad value still fails the
file, as before. `main` turns the skipped keys, or a hard config error,
into one notice, prints it to stderr and passes it to the shell, which
shows it in the statusbar through the new `Controller::notify`. It stays
there until the breadcrumb next replaces it (Esc, a jump, the TOC).
`jumanji publish` prints the warning too. The old regression test for a
top-level `default-recolor` (the pre-`[options]` format) now asserts the key
is reported, not that the file fails.

## 2026-10-28 — `jumanji publish` review fixes

An independent review found the deploy directory guessable and shared:
`$TMPDIR/jumanji-deploy-<pid>` was reused if it existed, and pnpm and
wrangler search its parent directories. It now lives in
`$XDG_CACHE_HOME/jumanji/deploy/`, mode 0700, created exclusively; the next
deploy removes directories left by interrupted runs. Also: errors name the
failed step and, after the upload, say whether the site is locked; a
`whoami` that fails without saying "logged out" is an error, not a login;
a bad `--out` fails before the login. The fake-pnpm tests now run with
PATH holding only the fake, after a probe proves it is found, and cover a
failed deploy, a failed `secret list`, `--password` and a broken `whoami`.

## 2026-10-28 — `jumanji publish`: build and deploy in one command

`jumanji-publish` and `scripts/publish-site.sh` are now one subcommand,
`jumanji publish DIR --name NAME` (deploy) or `--out SITE` (build only).
The code moved to `src/publish/`, a toolkit-free front end over the core;
`main` dispatches to it before any GTK init, so it works over ssh. The
reader's argument parsing is unchanged (unit-tested), and the thesis wiki
builds byte-identical to the old binary.

The deploy runs wrangler through `pnpm --silent dlx wrangler@4.151.3` in a
directory of its own with the embedded `worker.js` and a generated config.
Login is checked with `whoami --json`; the site goes up, then
`secret list` decides whether wrangler's own prompt asks for the password
(first deploy, or `--password`). The URL comes from wrangler's
`WRANGLER_OUTPUT_FILE_PATH` record, so the deploy keeps the terminal for
its prompts. `publish::wrangler` holds all of it as data, unit-tested; an
integration test runs the sequence against a fake `pnpm`.

Decided: the no-network rule now reads "the reader never touches the
network"; `jumanji publish --name` is the one exception, and jumanji itself
still opens no sockets (CLAUDE.md, architecture non-goals, D15).

Next: the owner's first real run. `--name jumanji-site` keeps the live
thesis wiki's URL and password.

## 2026-10-28 — publish review fixes

An independent review of the publisher (2dabd82..3683b93) found, and
reproduced, five problems; each is fixed in its own commit:

- **Raw HTML leaked** unpublished names, `file:` URLs and comments into the
  pages. `sitelink::scrub` now runs over every page's content and keeps only
  web URLs, fragments and URLs to files the site serves, in every URL
  attribute; comments go. Removed URLs are reported.
- **Variable fonts** raced when one file served several faces: fixed with
  `font-ui` (one file, one `@font-face` with a weight range).
- **The output guard** compared a non-canonical output path with the
  canonical vault: `real_path` resolves `..` and symlinks first.
- **Themes on a site** now follow the colour scheme the way they follow
  `.dark` in the reader: `.dark` is rewritten to `:root` (same element, same
  specificity) under the dark media query, for the built-in blocks too.
- **Two notes on one page** (`a.md` + `a.markdown`) are a `PlanError`.

Nits: dead wikilinks show no target on a site, staging is removed on a
failed swap. D15's "As built" says all of this.

## 2026-10-28 — `font-ui`: the site bundles the interface font

Screenshots of the reader and the site matched except in the interface font:
everything set in `system-ui` (headings, callout titles, table heads, the
site's navigation) is the GTK font in the reader (Adwaita Sans) and the
viewer's own font on the site. New option `font-ui`, symmetric with
`font-body` / `font-mono` (`--font-ui` root var, `:set`-able); every
`system-ui` stack in `style.css` and `site.css` is now
`var(--font-ui, <the same stack>)`, so with it unset nothing renders
differently. The publisher bundles it like the other two, and declares a
variable font with its weight range (`fc-scan`), so headings at 650 are not
matched to a bold face or synthesized; it hints when `font-ui` is unset.
Mermaid labels are not `system-ui` (merman sets Trebuchet MS) and stay as
they are. `html_handling` stays at Cloudflare's default: `none` would stop
serving `/` and `/folder/`.

## 2026-10-28 — `jumanji-publish`: a vault as a password-protected website

Built D15 ([publish/](publish/README.md)) in six steps. `LinkStyle` in
`pipeline::Options` spells resolved links as `file://` URIs (the reader,
unchanged byte for byte: every demo note rendered before and after) or as
relative site URLs. In site mode a new pass (`core::sitelink`) rewrites
markdown links and images to the published files or makes them dead, the
CSP allows `'self'` instead of `file:`, and the dark theme follows
`prefers-color-scheme`, read from the same `html.dark` block the reader
toggles. `core::site::plan` walks the links from `index.md` (else
`README.md`); it reads them through `graph::references`, the AST walk
`graph::scan` now uses too, so the site and the document graph follow the
same links. `core::site::page` adds a TOC sidebar, a breadcrumb and
backlinks. `src/bin/jumanji-publish.rs` is the shell: config and themes,
parallel render, fonts found with fontconfig and converted to WOFF2, asset
copy, a marker-guarded swap of the output. `deploy/cloudflare/` holds the
Basic-Auth Worker (tested with `node --test`) and `wrangler.jsonc`;
`scripts/publish-site.sh` builds and deploys with wrangler 4.151.3.

Decided on the way: render options come from the config through one
`From<&config::Options>` (the session uses it too); `config::load_themes`
moved out of the session; the site bundles the body and code fonts because
viewers do not have them; the Worker marks responses `Cache-Control:
private`. Thesis wiki: 21 notes, 18 figures, 19 dead links (the papers PDFs
outside `wiki/`), 22 MB, about 6 s.

Next: the owner's one-time Cloudflare setup and a look at the pages. Then
perhaps a shared stylesheet for the math fonts (each math page carries
0.7 MB of them) and a subset of the code font.

## 2026-10-20 — a git worktree is its own vault

`vault::root_for` honoured `.git` only as a directory. In a git worktree
`.git` is a file (`gitdir: …`), so the walk-up passed the worktree and rooted
at the main checkout. Worktrees usually live inside it (`.worktrees/<name>`,
`.claude/worktrees/<name>`), and the scan skips hidden and ignored folders,
so none of the worktree's notes were indexed: wikilinks, embeds and the graph
resolved to nothing or to the main checkout's copies. Plain markdown links
were unaffected, because WebKit resolves them against the file.

Decided: a `.git` file is a root marker too; a worktree or submodule is a
repository of its own. `.obsidian` stays directory-only, and `.obsidian`
still outranks `.git` over the whole ancestor chain. D11 in
`docs/obsidian/README.md` and the README's root list say so. New unit test:
a `.git/` parent with a worktree-shaped child roots at the child.

## 2026-10-20 — merman 0.9, and `diagram-look` keeps the classic look

merman 0.8.0-alpha.6 → 0.9.1 (with comrak 0.56, commit 1a1bf32) brought
three surprises, all from merman following Mermaid 12.1:

- **ELK by default.** merman's default features compile ELK, which Mermaid
  12 makes the default layout (`layout: "elk"` at the top of the default
  config, and for `state`). jumanji builds merman with
  `default-features = false, features = ["all-diagrams", "complete-svg"]`,
  so ELK and its EPL-2.0 code stay out and diagrams stay on Dagre.
- **A new look.** Mermaid 12's default config keeps theme `default` and
  look `classic` globally, but gives ten families — agentflow, class, ER,
  flowchart, requirement, sequence, state, swimlane, usecase, venn — their
  own theme `redux-color` and look `neo`: black outlines, drop shadows, a
  pink/teal palette. Every diagram a user had changed style.
- **+91 % on the mermaid bench.** callgrind put most of it in
  `merman_core::config::appearance::resolve_appearance`. It resolves the
  diagram family's theme, look and layout and, when the result differs from
  the effective config's, writes it with `MermaidConfig::set_value`, which
  deep-clones the shared config (`Arc::make_mut`) on every parse. A changed
  config then misses the cached theme, so `apply_theme_defaults` runs again.
  The neo SVG is also bigger to emit.

New option `diagram-look` (DESIGN D3, D5): `classic`, the default, passes
merman a site config (`Engine::with_site_config`) that sets theme `default`
and look `classic` at the top level and in every section whose Mermaid
default has its own; the sections are read from
`merman::generated::default_site_config()`, so no list to maintain. `neo`
passes nothing. `:set diagram-look neo` re-renders, like the other options
that feed the pipeline. A diagram's own `%%{init}%%` still wins.

Classic nodes carry `data-look="classic"` and the `#ECECFF` fill again; the
SVG bodies match v1.13.0's, sizing included (below). Setting
the sections, not just the top level, matters twice: merman resolves the
section first, and matching values never reach `set_value`.

The site config made building a renderer cost ~3 M instructions (merman
re-derives the effective config and theme), which the per-document renderer
paid on every render: still +37 % on the mermaid bench. The renderer is now
built once per process per look (`OnceLock`), which is sound because it holds
only immutable config and `render` takes `&self`.

Instructions per render, v1.13.0 → this commit (classic) / neo:

| fixture | v1.13.0 | classic | neo |
|---|---|---|---|
| mermaid | 10,922,633 | 11,089,946 (+1.5 %) | 20,806,203 (+90 %) |
| demo | 30,440,733 | 32,381,740 (+6.4 %) | 42,908,104 (+41 %) |
| prose_10k | 1,456,924 | 1,295,870 (−11 %) | |
| prose_500k | 68,002,065 | 58,550,096 (−14 %) | |
| table_heavy | 32,768,675 | 31,083,060 (−5 %) | |

The demo's remaining +6.4 % is its one mindmap, not the look. Mermaid 12
lays mindmaps out with `cose-bilkent` while the global default layout is
`elk`, so `resolve_appearance` rewrites the top-level `layout` for every
mindmap: one deep clone plus a theme recompute, ~2.1 M instructions per
render, which callgrind shows as the whole merman difference. No site config
avoids it without changing the mindmap's layout; it is merman's to fix.

Sizing: Mermaid 12 also raised `flowchart.minNodeWidth` to 120 and cut
`wrappingWidth` from 200 to 120 (`state` likewise), in either look, so a
short flowchart label sat in a 120 px-wide box where v1.13.0 fit it to the
text. Decided: `classic` restores Mermaid 11's sizing too (`minNodeWidth`
0, `wrappingWidth` 200 for flowchart and state); `neo` keeps Mermaid 12's. (The SVG root also lost its inline
`background-color: white`, which shows nowhere: `.mermaid` paints its own
white canvas.)

## 2026-10-19 — `--no-focus` opens a window without taking focus

An agent that opens a document while the user types elsewhere must not move
the focus. A new window took it twice: i3 focuses every window it maps, and
`window.present()` then sent `_NET_ACTIVE_WINDOW`, which i3's default
`focus_on_window_activation smart` answers by focusing the window again (and
warping the pointer), even after a script has moved it to another workspace.

`--no-focus` closes both paths. On `realize`, after `GtkWindow`'s own realize
handler and before the map, the shell sets `_NET_WM_USER_TIME` to 0 through
`gdk4_x11::X11Surface::set_user_time`; i3 (`manage.c`) does not focus a
window that maps with that value, and GDK's map path leaves a 0 alone. The
window is then shown with `set_visible(true)` instead of `present()`, which
is the same show minus the activation request. On a non-X11 backend only the
second half applies. The flag is shell-only (`shell::gtk::OpenFocus`); the
controller never decides about focus. It survives the `--background`
re-exec because that passes argv through verbatim.

Decided: use `gdk_x11_surface_set_user_time` although GTK deprecated it in
4.18. GTK4 dropped `gtk_window_set_focus_on_map`, so it is the only GTK way
to send the hint; the alternative is writing the property through Xlib
ourselves. New dependency: `gdk4-x11` 0.11.5 (the gtk4 0.11 line, released
2026-09-20).

The e2e test cannot watch focus: a bare Xvfb has no window manager. It
asserts the hint instead (`xprop` reads `_NET_WM_USER_TIME = 0`); CI now
installs `xorg-xprop`. The e2e harness's `launch_in_forward` became
`launch_with`, which takes arbitrary extra arguments.

## 2026-09-28 — class diagram labels no longer clipped

Every Mermaid `classDiagram` lost the last one to three characters of each
title, stereotype and member. merman sizes each HTML label's `foreignObject`
from its own font metrics, which come out narrower than the text WebKit
draws. merman's flowchart renderer marks those boxes `overflow: visible`, so
flowcharts hid the error; its class renderer does not (0.8.0-alpha.6, the
latest release), so WebKit clipped the text. `style.css` now gives every
`.mermaid svg foreignObject` `overflow: visible`. Checked under Xvfb against
the reported repro.

Root cause of the narrow boxes: merman 0.8 ships one measurement profile,
`Deterministic`, which reads no font at all. `text/heuristic.rs` charges
each character a fixed em width by class (lowercase 0.43, uppercase 0.60,
space 0.33), so `none` is 4 × 0.43 × 16 = 27.52 px against Trebuchet's
34.8 px. Every regular sans measured is 5–30 % wider than those estimates;
only condensed fonts come close, and they still overflow on some labels.
A sweep of 15 diagram types showed the same error everywhere: labels past
their box border (requirement, ER, state, block, gitGraph), a pie title
cut at the SVG edge, overlapping timeline lines.

Decided: bundle an open font with its width table, point the diagram CSS
at it, and give merman a `TextMeasurer` that uses the table (merman's
`TextMeasurementPolicy::uniform`). Exact on every machine, no font lookup
at render time. Next: that measurer, after v1.12.1.

Dependencies: patch updates published on or before 2026-09-21 (7-day
seasoning); every direct dependency is on its newest stable release.

## 2026-09-22 — copy-on-select is opt-in; CI installs xclip

`copy-on-select` (bool, default `false`) now decides whether a finished
pointer selection is copied; `selection-clipboard` still decides where it
goes. Two copies happen either way, both WebKit's own: Ctrl-C copies to
CLIPBOARD (the key is unbound and passes through), and every selection
claims X11 PRIMARY. WebKitGTK calls `updateGlobalSelection` on every
selection change with no setting to stop it; an e2e experiment confirmed it.
Opt-in deviates from zathura on purpose: a selection should not overwrite
the Ctrl-V clipboard unless asked. Recorded in `docs/keys/README.md`.

CI failed since v1.11.0: `search_leaves_the_primary_selection_alone` skips
without `xclip`, and the e2e job fails on any skip. The job now installs
`xclip`.

## 2026-09-21 — completion past a space; no graph flash; example theme

Tab completion treated the text before the first space as the command
word, so every multi-word action (`scroll down`, `zoom in`) completed to
nothing once the input held a space: `:` Tab, cycle, delete a character,
and Tab stopped working. Names now match by prefix, spaces included.
Shift-Tab now cycles backwards, as in vim.

`t`, Tab, Tab flashed the graph. The TOC was a GtkStack page, which took the
web view off screen; the graph closed while it was away, and the view showed
its last frame on return. The TOC is now a GtkOverlay child over the
document, so the view never leaves the screen. Seen on the owner's GPU
session only; Xvfb's software renderer repaints on return.

`resources/theme.example.css` holds the built-in colours, every variable
for light and dark, as a theme to copy and edit; a unit test keeps its values
equal to `style.css`. The PKGBUILD installs it beside `config.example.toml`
from v1.11.0.

A reported 1 px strip of the page below the status bar was not reproduced,
under Xvfb (scale 1 and 2, Xft.dpi 192, six heights) or by the owner; closed.

## 2026-09-21 — search is page JS, in zathura's two colours

`/` no longer uses WebKit's `FindController`. Search is a document-start
script the controller owns (`controller/assets/search.js`), driven through
`Viewport::eval` like scrolling and hints. It paints every match in
`highlight-color` and the current match in the new `highlight-active-color`
(zathura's option and default, rgba(0, 188, 0, 0.5)) with the CSS Custom
Highlight API. The current match is in the active highlight only, so its
colour is exact, not a blend of the two.

Why: WebKit painted the other matches in its own marker colour, which the
page could not set, and had no colour for the current match. Its find also
selected each match, which copied it into PRIMARY; the shell undid that
from a `found-text` hook. That hook, the shared last-selection record it
needed, and `Viewport`'s four find methods are gone. The mac shell gets the
same search for free. D2a in docs/architecture/README.md records the change.

What the script searches: the rendered text of `main.markdown-body`. It
skips what is not painted (`display: none`, `visibility`, a closed
`<details>` except its summary, SVG text outside `<text>` and
`<foreignObject>`, such as a diagram's `<style>`), collapses whitespace where
CSS does (a phrase across a soft line break matches), and matches across
inline markup but never across blocks. Case-insensitive. The first match at
or below the top of the viewport is current; `n`/`N` wrap and take a count.
A match is revealed inside its own scroller first (a wide code block), then
the page, and only when it is not already in view. Each search carries an
id, so a late result from a replaced or cleared search is dropped.

Zathura's statusbar feedback: `[Search 3/12]` on the right while a search is
active, `Pattern not found: <query>` when it finds nothing. GetState reports
`search_matches` and `search_active`. Three e2e tests cover soft breaks,
inline markup, block boundaries, `n`/`N` wrap and count, `Esc`, and PRIMARY.

The PRIMARY e2e test found a second clobber: the input bar selected its own
text as it took focus, which claimed PRIMARY on every `/` and `:`. It now
takes focus without selecting.

Measured against the native find (WebKitGTK 2.52, a scratch harness running
both on the same page): on a 317 kB concatenation of the docs, eight queries
give identical counts, 27233 matches of `e` included; that search takes
445 ms in the page. On `demo/demo.md`, `e` gives 371 against 381: 8 are in
a closed `<details>`, which the native find counts and this search skips on
purpose; 2 are unexplained, somewhere in the diagrams or MathML.

A known gap: WebKit paints no `::highlight` on SVG `<text>`. A match in a
sequence diagram's label is found, counted and scrolled to, but not coloured
(checked under Xvfb). Flowchart labels are HTML in a `<foreignObject>` and do
paint. Next, if it matters: draw a rect behind SVG text matches.

## 2026-09-21 — selection in zathura's colour, only over the text

The selection was dark blue in dark mode and hard to see. WebKit shows the
current `/` match as the selection, so search hits were just as faint. The
selection now defaults to zathura's `highlight-color`, rgba(159, 251, 0, 0.5),
in both themes. A new option of the same name sets it, from the config or
with `:set`; `Rgba` parses zathura's forms (`#rgb`, `#rrggbb`, `#rrggbbaa`,
`rgb()`, `rgba()`), so a zathurarc value copies over. Named colours are not
accepted.

A selection also no longer spans the window. WebKit fills the "selection
gaps" beside each selected line out to the edges of its selection root, the
whole view. A no-op `transform: translate(0)` on `main` stops that fill.
Checked under Xvfb with a mouse drag and screenshots, before and after; no
automated test covers it (it is paint only).

WebKit draws the non-current matches with its own marker colour, which the
page cannot set; jumanji has no separate current-match colour
(zathura's `highlight-active-color`).
*(Superseded the same day: search is now page JS with both colours; see the
entry above.)*

## 2026-09-19 — every mermaid diagram is checked; the view explains itself

The diagram in docs/graph/README.md failed to render: a node named `graph`,
which is a keyword in merman and mermaid.js alike. It is `model` now. A new
unit test, `every_mermaid_diagram_in_the_repository_renders`, renders every
mermaid fence in the repo's markdown with merman and names file, line and
error; the demo's deliberately broken fence is marked
`<!-- mermaid: expected to fail -->` and must fail. All twelve fences were also
checked with mermaid-cli (the mermaid.js parser GitHub uses).

The graph now says which view is on screen and what it shows: a line above
the help line, bottom right ("**Links view** Each document branches into every
document it links to…"), updated by `v` and `:set graph-view`. docs/graph/
README.md gains "Links view or tree view": what differs, and when to use which.

## 2026-09-19 — the graph's zoom has ends

The graph zoomed from 8 % to 300 %: out until a graph was a speck, in until
one pill filled the window. `graph.js` `zoom()` now clamps to
[`kMin`, `K_MAX` = 2]: `kMin` is the scale at which the whole graph's height
fits the window, at most 1:1 and at least `K_FLOOR` = 0.15, so zooming out
stops where there is nothing more to see. A scale already below `kMin` (a
fold shrank the graph) may stay but not go lower, so nothing jumps. New e2e
`the_graph_zooms_between_the_whole_graph_and_twice_its_size`, red before
(42 → 6.2 px); GetState gains `graph_sel_height`, the vertical scale.

The hover peek now looks like the nodes around it by construction: `showPeek`
builds scene markup (`.jg-nodes .jg-node` with pill, dot, title and file name)
under the scene's own camera transform, and the label fitting is one function
(`fitLabels`) for scene and peek. So every level-of-detail rule — sizes, the
file name only near, no pills far — applies to it unchanged. The one
difference: its rows keep a 22 px floor, since the scene culls colliding far
labels and a fan cannot. This revisits R17 (a scaled fan was unreadable),
which the scene's minimum sizes and culling rules now cover.

The graph also moves with the arrow keys (`Key::{Up, Down, Left, Right}`,
`<Up>` … in key notation), and `Tab` over the graph opens the table of
contents, as the design record already promised.

## 2026-09-19 — the graph's pre-release review

A pre-release review of the document graph ([D14](graph/design.md)) found
fourteen defects: hangs, races with other interactions, and edges that did not
match the rendered page. Each is fixed where it starts, with a controller or
core test that fails without the fix (checked by reverting each fix alone).

- **Large counts froze the UI.** `graph_step` ran all `count` steps even after
  a step went nowhere; `l` unfolded a cycle (`a → b → a`, a self-link) without
  end. Now a move stops at its fixed point, and in the scene an occurrence
  whose node is already on its own branch is a leaf without a handle, so the
  displayed tree is finite ([R21](graph/interaction.md#review-of-the-current-system)).
- **Races.** Link hints and the input bar now drop a walk in flight, and a
  landing requires that nothing else holds the keys. `t` waits for a reload in
  flight too: `loaded` became `Load { Pending, Replacing, Done }`, so D-Bus
  `loaded` and `GotoLine` still work during a live reload. A `Ctrl`+wheel page
  zoom still coalescing is applied before the graph lands. Overlay posts carry
  the walk's generation (`"<generation> <key>"`), so a late click from a
  closed overlay cannot hit a newer graph.
- **Edges now match the page.** `graph::scan` strips `%%comments%%` with the
  pipeline's own pass, counts embedded notes (`![[Note]]`, new
  `textscan::embeds_at`), decodes `file://` links with the reader's decoder
  (moved to `core::obsidian::file_uri_to_path`), and spells links with `.`/`..`
  resolved as the page resolves them. Nodes stay canonical for identity but
  are read and opened by the reader's spelling, so a symlink's relative links
  resolve from the link and opening a node finds its saved position (D12). A
  deleted or renamed current file keeps its place on the route.
- **Smaller.** Arrow keys and PageDown no longer scroll the page behind the
  graph; an editor jump closes the graph first; `v` unfolds the path to a
  selection the new view had folded away (R22); the status line returns to
  `Graph: links|tree` (or the trail) when the prompt closes (R23); a huge zoom
  count is clamped before it formats as `inf` into the script; `Esc` closes
  the innermost layer, so with the `:` prompt over the graph it closes the
  prompt and a second `Esc` the graph.
- **Far zoom stays as it is**, by the owner's decision: it is an overview, and
  label culling may hide a handle there and tree view draws no link outlines.
  Recorded as a deliberate exception to P1 (R24).

The zoom-anchor half of the review (the resize re-probe when the overlay
hides among it) landed just before; see the next entry.

## 2026-09-19 — the reading anchor holds a point on screen

Ctrl+wheel held the element under the pointer at its old CSS top, in a single
page slot. Five faults followed from that:

- A burst's overlapping captures shared the slot.
- The line under a low pointer slid on zoom-in.
- Wide blocks and zoomed diagrams were never corrected sideways.
- A window resize moved the believed pointer, kept as a fraction of the
  viewport.
- The resize anchor went stale behind the graph overlay and across a quickmark
  jump to another zoom level (the zoom's `resize` undid the jump: 600 → 2099).

One document-start script (`reading_anchor_js`) now holds a point of content
(the character, else a point at the same fraction of the element) at a
device-px screen offset. WebKitGTK's `devicePixelRatio` includes page zoom
(measured 2 → 2.6), so the offset survives both zoom and resize. Each capture
gets its own token, and a burst reuses one pointer anchor. Scroll containers
are corrected before the window. The window is placed absolutely, because
`scrollBy` through the whole-px `scrollY` lost about a CSS px per step.
`restore_scroll` and `hide_graph` re-take the anchor. Six new e2e tests, all
red before. Next: a user scroll inside an inner scroller is not seen by the
burst reuse or the resize anchor (rare).

## 2026-09-19 — the document zooms about the real cursor

`Ctrl`+wheel on the document anchored at the wrong place wherever WebKitGTK
lays the page out at a screen scale of its own. The controller took the
shell's pointer (GTK logical px, from a motion controller) and divided it by
the page zoom to get CSS px. Under Xvfb a 1040 px window is 520 CSS px wide at
zoom 1, so the anchor landed at twice the cursor's distance from the corner;
on a 1× desktop the two units coincide, which is why it looked right. The
graph had the same bug and fixed it first (e4aa0b2, entry below).

- **Fix, at the root.** The page tracks the pointer itself: the document-start
  hover script, now `pointer_js` in
  [`scripts.rs`](../src/controller/scripts.rs), records it from
  `pointermove`, `pointerover`, `pointerdown` and `wheel`, and the anchor
  capture reads it. It stores the pointer as a fraction of the viewport, so the
  second apply of a coalesced burst still finds it after the native zoom has
  rescaled the CSS viewport. `ZoomAnchor::Point { x, y }` became
  `ZoomAnchor::Pointer`, which carries no coordinates. Per-diagram zoom
  ([D5a.2](reading/README.md#d5a2-diagram-fit-and-per-diagram-zoom-2026-09-13))
  uses it too.
- **Removed:** `Controller::on_pointer_moved`, the session's `pointer` field,
  `cursor_anchor` and the GTK motion controller (`connect_motion`). Nothing
  else read them.
- **Tests.** `GetState` gained `pointer_text` / `pointer_top` (what is under
  the page's pointer, and where). The new e2e
  `ctrl_wheel_zooms_the_document_about_the_pointer` parks the real pointer on
  a paragraph and zooms in with a real `Ctrl`+wheel; it fails with the old
  conversion (a paragraph two further up ends up under the pointer) and passes
  with the fix (drift about 3 CSS px). Two controller tests pin the contract:
  the capture reads the page pointer and runs before the native zoom.
- Decision text updated in
  [D5a](reading/README.md#d5a-two-axis-zoom); the follow-up note in
  [graph/README.md](graph/README.md) is gone.

## 2026-09-19 (later) — the graph at every zoom level

A code review of the fold pass found the model held at near zoom and frayed
further out; [interaction.md](graph/interaction.md) gained R16–R20, and this
pass follows them.

- **Opening frame, route first (R16).** The graph opens with the whole route
  in view — root at the left margin, the current node's children running off
  the right when they do not fit — and only a route wider than the window
  falls back to the current node a third across.
- **Peek at screen scale (R17).** The peek fan is drawn in its own
  screen-space layer, outside the scene's camera: full pills with title and
  file name, the same size at every zoom level, next to the hovered node.
  Resting on one node no longer restarts the delay while the pointer crosses
  its parts, and the fan's data is a JSON array (`{title, file}`), so a title
  with a tab or a file name with a newline survives.
- **Handles at every zoom (R18).** Far out a node's `+n` / `−` stands beside
  its label, clickable, and culls together with it.
- **Hover is a brighter fill (R19)** — no accent on the pill or its edges.
- **Wording (R20).** A handle counts children *in this view*; a bundle holds
  nodes with nothing to unfold here — in the tree view a node whose links all
  point elsewhere is one of those.
- The page learns the pointer from every pointer event and the wheel, so
  `Ctrl`+wheel zooms at the cursor even before the pointer has moved.

## 2026-09-19 — the graph, one object: nodes that fold

The owner reviewed the graph against one maxim — *a consistent, simple and
intuitive interface* — and wrote the result down as the interaction model,
[docs/graph/interaction.md](graph/interaction.md) (feature doc:
[docs/graph/](graph/README.md);
[D14](DESIGN.md#d14-the-document-graph--a-route-spine-with-its-links-fanned-out-2026-09-18)
defers to it on behaviour). This pass implements its review table (R1–R7,
R11). Also: the graph's elements are **nodes** now, in code, UI and docs (the
owner had said "nodes"; "notes" was a mishearing), so the per-document walk
input is `graph::Scan`.

**One object (R2, R3).** Clusters are gone. Every item is a node with one fold
state and one handle at the right end of its pill: `+n` folded, `−` unfolded,
none without links — muted, behind a hairline, because the accent belongs to
the route. A route node's other links are its children, shown as **siblings**
in the next step's column (above: listed before it; below: after) and
unfolded by default; folding a route node hides them and never the route. In
[`scene.rs`](../src/core/graph/scene.rs) `ItemKind` and the cluster key
segment disappear: an `ItemKey` is a path of node indices, and `Handle` carries
the children a folded node hides (what a peek draws).

**Fold state (R1, R4).** The reader's folds are one map, `Folds =
BTreeMap<ItemKey, Fold>`, holding only the items whose state they chose; every
other item has its view's default (route and current unfolded; links view:
the rest folded; tree view: the rest unfolded). A choice holds in both views.
`Space` (`graph fold`) and a click on the handle toggle; `h` only ever moves;
`l` on a folded node unfolds it and enters its first child. A re-layout keeps
the node acted on still on screen (`update(svg, selected, anchor)`), so after
`l` the parent stays put and the camera follows the child only if it left the
screen.

**Peek (R5).** Resting the pointer on a folded node for 250 ms draws its
children as a temporary fan in a layer above the scene — laid out as unfolding
would lay it out, over a theme-coloured backdrop, clamped to the viewport —
and nothing else moves. Core emits the fan's data (`data-peek`, title and file
per child, capped at 30 plus "and k more").

**The rest.** Links the node budget cut are said in the panel ("12 more links
not walked", R6), no longer as a muted `+n` that could not be opened. `+`/`-`
zoom about the selection, `Ctrl`+wheel about the cursor (R7). Far out, a bundle
is a handle too: a click zooms in on it to where titles show (R11). Bundle
labels now sit in their own translated group: WebKit applied the text's
horizontal counter-scale about the SVG origin rather than the text's box, so a
label far from its group's origin drifted left of its bar. The current node
keeps its tint at every zoom level.

## 2026-09-18 (latest) — a resize no longer moves the reader

Going fullscreen (or any window resize) moved the document: the page re-lays
out at the new width, block heights change, `scrollY` does not. D5a.0's anchor
did not cover it, because the controller only anchors changes it makes itself
and a resize arrives after the engine has already reflowed. A new
document-start script, `resize_anchor_js`, keeps a character-level anchor up to
date on every scroll and restores it on `resize`; `RESTORE_ANCHOR_JS` and the
no-flash reveal re-base it. New e2e
`resizing_the_window_holds_the_reading_position` (red without the script:
the table above the reader re-wraps and the probe lands in it). 384 unit +
56 e2e green. DESIGN D5a.0 gained a paragraph.

## 2026-09-18 (later) — the graph, laid out around the reader (DESIGN D14)

The first cut of `t` was a plain left-to-right tidy tree. The owner's first
look, on the scribetech-assistant `docs/` tree (a README linking 52 documents),
found three things wrong: the route zig-zagged through the tree instead of
reading as a line; a node's links were "all over the place" — dashed curves to
wherever the walk happened to put their targets; and zoomed out, nothing was
readable. The walk was right; the picture was not. So the scene is rewritten
and the walk kept as it was.

**What changed.** `core::graph` is a module directory now: `mod.rs` the walk
(unchanged semantics and tests), `scene.rs` the layout and navigation,
`svg.rs` the rendering.

- *The spine.* The route root → current is one straight row, one column per
  step; everything else is packed above and below it. A route node's other
  links split by source order around the route child — before it above, after
  it below.
- *Two views, `v`* (option `graph-view`). `links` fans the current node's
  links out to its right, one item per link, duplicates allowed, and folds the
  other route nodes' links into a `+n` cluster per side; `l` / `Enter` / a
  click expands a cluster or a node's `+n` in place, `h` collapses — the TOC's
  semantics. `tree` is the whole spanning tree, every node once, with
  cross-links for the selected node only.
- *Selection is an item, not a node* — a node can be on screen twice. An
  `ItemKey` (node indices from the root along the displayed tree) survives
  every re-layout, and the overlay moves the camera so the selected item keeps
  its place on screen.
- *Level of detail.* Scale ≥ 0.7 shows pills with title and file name, 0.4–0.7
  the title only, below that sibling leaves merge into `12 nodes` bundles and
  the remaining labels are counter-scaled by `1/k`; the levels cross-fade.
- *The overlay.* Plain background (the dot grid is gone), the wheel zooms at
  the cursor, drag pans, hover lights an item's edges. The panel shows the
  selected title, its path and the route as a clickable breadcrumb — the "You
  are here / Links to n" line is gone, since the tint and the fan say both.
- `GetState` reports `graph_view`, `graph_selected`, `graph_items`.

**The research it rests on.** TheBrain and ExcaliBrain put the current node at
the centre of the layout and its neighbours around it, which is what "where
does this lead" wants; SpaceTree (Plaisant et al.) collapses branches into
counted items and expands them in place, so exploring never re-lays out the
rest; Obsidian fades labels out below a zoom threshold instead of shrinking
them to noise, which is where the far level's bundles and counter-scaled
labels come from. Force layouts stayed rejected (D14).

**Why no crate.** `dugong`, the dagre port merman already pulls in, is free
but lays out DAGs by crossing minimisation: it cannot pin a spine to one row
and reorders on every change. `tidy-tree` is one stale release that would need
the spine patched in anyway. The packing — tidy forests against a per-column
skyline, deepest route node first — is ~150 lines and unit-tested for its
invariants: the spine is straight, no two items share a row in a column,
selection keys survive expansion and view changes.

**Fix pass after review.** Page posts name items by key, not index, so a
click that lands after a re-layout is dropped instead of hitting whatever took
its index; the TOC closes an open graph (`Mode::Graph` holds exactly while the
graph is open); far-level labels are cut to one column pitch and culled by
priority when they would still collide (current, route, selection, clusters,
branching nodes, leaves); bundles take only nodes with no links of their own;
a node `v` folds away selects the cluster holding it; the graph opens framing
the whole route and the current node's links when they fit.

**Owner's hands-on pass.** The statusbar names the view (`Graph: links` /
`Graph: tree`), since `v` alone gave no sign which was on. The plain wheel pans
again and only `Ctrl`+wheel zooms (at the cursor) — wheel-zoom fought the
reflex to scroll. Hovering a cluster or a `+n` badge lists the titles inside
(core emits `data-members`, capped at 15). Far out, columns shrink less than
rows (horizontal scale floored at 0.55, text counter-scaled so glyphs never
stretch) and labels are 15 px, so a far label keeps noticeably more of its
title. The tree view's dashed cross-link curves are gone ("still all over the
place"): selecting a node outlines its link targets and dims everything else
off the route instead, Obsidian-hover style.

**Zoom about the cursor, for real; text that stays readable.** The owner
found `Ctrl`+wheel "does not zoom towards the cursor but shifts the pan".
Root cause: the controller turned the shell's pointer (GTK logical px) into
CSS px by dividing by the page zoom — but WebKitGTK lays pages out at a screen
scale of its own on top of that (2 logical px per CSS px at zoom 1, reproduced
under Xvfb and in the e2e harness), so the fixed point sat at twice the
cursor's coordinates. The overlay now tracks the pointer itself (`clientX`/
`clientY` are CSS px by definition) and the controller only says "at the
pointer" or "at the centre" (`GraphZoomAt`). An e2e puts the pointer on a pill,
zooms, and asserts the pill stayed under it (red with the old conversion).
The same conversion still feeds the *document's* `Ctrl`+wheel anchor
(`cursor_anchor`) — a follow-up.

Text now has a minimum on-screen size at every zoom level, not just far out
(`max(base, minimum / k)` in CSS): titles 14 px, file names 12 px, counts
13 px, far labels 15 px. A label is cut to its pill (or, far out, its column)
at the size it is actually drawn, by measuring it; with the file name hidden
the title sits on the pill's middle, and badges are centred at the pill's right
edge. A window resize keeps the world point at the centre fixed.

**Also.** `:` is bound in graph mode so `:set graph-view` can reach an open
graph; `resources/config.example.toml` now has a unit test that its key
listing equals `Keymap::default()`.

## 2026-09-18 — the document graph (`t`, DESIGN D14)

A documentation tree (a `docs/` folder, a vault, an eval-case collection) is a
graph of documents linking to each other. The breadcrumb (D10) only ever shows the
one route you took to the document you are reading; nothing showed where else you
could go. `t` opens a **document graph**: the documents reachable by links from
where the reading session started, laid out left to right as a tree, with the
route drawn through it.

**Why a tree, not the graph.** Real link graphs are cyclic — a `README` and an
`ARCHITECTURE.md` that link back and forth — and a force layout over every
edge is exactly the "nodes jump around on every render" picture nobody wants.
So the walk is breadth-first from the jumplist's root, each node placed once
under the first node that reached it; cross-links are drawn only for the
selected node (dashed, with its targets outlined), and the layout has no
randomness, so the same files always draw the same picture. The route
you actually took pins nodes only where a link explains the step — a jump the
graph cannot explain (`:open`, a jump *from* the graph) draws as a dashed edge
instead of rearranging the tree.

**Where it lives.** `core::graph` is pure: `scan` reads one document's title and
links, `build` runs the walk over an injected file reader (unit-tested against
a map, no disk), and `Graph::svg` writes a tidy-tree layout as inline SVG — no
D3, no bundled JS, ~150 lines total against D3.js's ~90 KB. The walk runs on
the `Host` worker thread, like the vault scan (D11): reading and parsing every
document in a tree is not something the main loop can afford to block on.
`controller::session` owns the tree and the selected node and draws the SVG
over the page through `Viewport::eval`, exactly like the hint overlay — no new
`Toolkit` trait method, so a second shell gets this for free (D2a). Opening a
selected node goes through the existing `open_file`, so it lands on the
jumplist and `Backspace` returns from it like any other link.

**Seen on a real tree.** Checked headless against the scribetech-assistant
`docs/` tree (a README linking 52 documents). The first cut drew S-curves, and that
fan-out was a thick bundle of 52 curves; tree edges are now elbows sharing one
trunk per parent. A node whose links were all placed earlier looked like a
leaf while its panel said "Links to 6 notes"; hence the cross-links on selection.

**What's next.** Folder-containment edges, not built: some trees (anzw-data)
have READMEs that name their children as backtick paths, not links, so the
link graph there is a single node.

## 2026-09-13 (later) — "no re-render" is not "nothing moves"

v1.9.0 shipped `s` and `a` with a defect the design notes had confidently ruled
out. Both were built as class flips: the rule they gate is already in the
stylesheet, no pipeline pass runs, the text column does not reflow. All true,
and the wrong conclusion — the user reported both keys moving the document under
them within minutes of the release.

Flipping the class changes the **height** of the blocks it affects. A table
re-wraps at the new measure; a fitted diagram sheds height by whatever factor
its box demands, and an SVG with a `viewBox` takes its height along. Everything
after that block shifts, `scrollY` does not, and the reader's place slides away.
The claim "nothing moves vertically" was about the column; the bug was about
block heights, and nothing in the tests distinguished them.

**The fix** is the anchor D5a has had all along — `capture_anchor_js` → apply →
`RESTORE_ANCHOR_JS`, the same three lines text zoom uses — now wrapped around
`set_wide`, `set_diagram_fit` and `zoom_diagram` (that last at the cursor, since
it is a wheel gesture). On `demo/demo.md`, fitting now moves `scrollY` by 667 px
— the height the document genuinely lost above the reader — while the element
under the eye stays within 1 px. The scroll offset *must* change to hold a
place; that is what made the bug invisible to every existing check.

**The observable that was missing.** `scroll_y` cannot express this invariant:
an anchored toggle is supposed to change it. `scroll_percent`, which the zoom
tests use, is a lossy proxy that let this through. `GetState` now reports
`probe_text` / `probe_top` — *what* is at the top of the reading column and
*where* — mirroring `capture_anchor_js` exactly, so it names the very element
the anchor pins. Two false starts worth recording: probing a single point lands
on `main` whenever the gap between blocks falls at y=8, and `main`'s box starts
at the document top, so `top` degenerates to `-scrollY` and the check silently
inverts into "scrollY did not change" — the opposite of the invariant. And
`elementFromPoint` happily returns an SVG `<path>`, which no text identifies.

**The guard.** `s_holds_the_reading_position` and `a_holds_the_reading_position`
assert the same content sits at the same offset across each toggle, both
verified red with the anchor removed (`"Paragraph 03" -> "Paragraph 06"`). The
`s` test needed a *table* in the fixture to bite at all: a diagram keeps its
intrinsic width and overflows, so its height never changes with the breakout,
and a diagram-only fixture passed unanchored. Unit-level, `assert_anchored`
fails in milliseconds if a toggle is written without capture-before-restore.
D5a.0 states the rule for everything added later.

**Also fixed:** the v1.9.0 CI e2e failure. `a_fits_a_diagram_into_its_box_and_back`
asserted its fixture diagram overflowed its box, which held on a 2x developer
machine (572 px box) and failed in the 1x CI container (1192 px box) because the
diagram was only ~1150 px. The fixture is now ~2275 px, clearing every box either
scale produces. Green locally is not green in CI whenever a test can see the
device scale factor.

## 2026-09-13 — diagrams get the whole window, and merman stops eating them

Two complaints, one root cause between them: the reader was making wide
pictures hard to read. A 1865 px mermaid diagram was being scrolled through a
~910 px porthole while a thousand pixels of window sat empty, and some
diagrams did not render at all.

**Wide blocks (DESIGN D5a.1).** Bounded measure is right for prose and wrong
for pictures. Selected block kinds now break out of the reading column to the
window width less a gutter — `width: calc(100vw - 2 * --wide-gutter)` and
`margin-left: calc(50% - 50vw + --wide-gutter)`.

Three things about that mechanism are load-bearing. It uses **margins, not CSS
grid**: grid items do not collapse margins, so making `main` a grid would have
changed the vertical rhythm of every block in every document to buy a
horizontal effect. It needs **no media query**, because it cancels itself out —
on a window narrower than the column `main` is `width: 100%`, so with
`--wide-gutter == --main-pad-x` the margin computes to exactly 0 and the width
back to exactly the content box, today's geometry to the pixel. And only
**top-level** blocks break out: the whole argument rests on `50%` resolving
against a containing block centred on the viewport, which holds for `main` and
a `<p>` in it but not for a list item, whose 1.6em indent would push a
broken-out table past the gutter and give the page a horizontal scrollbar.

Two class levels on `<html>`, both emitted by the pipeline: one
`jmnj-wide-<kind>` per kind the `wide-blocks` option makes *eligible*, and the
master `jmnj-wide` saying the breakout is *on*. Only the master moves at
runtime (`s`, `Action::ToggleWide`), so the toggle is a class flip with no
re-render and no vertical movement — the contract `html.dark` already has with
recolor. A changed *set* re-renders, which is the honest way to change what the
document declares. Defaults: `wide-blocks = diagrams,fences,tables`, `wide =
true`. Config-only kinds `code` and `math` exist and ship off; code is text,
where bounded measure helps, and centred display math reads wrong full-bleed.

One incidental fix fell out: `load_document` used to splice the recolor class
in as a *second* `class` attribute on `<html>`. With the pipeline now emitting
one of its own, a duplicate would have been dropped by the parser — taking the
breakout with it. The recolor class joins the existing list instead, anchored
on `HTML_OPEN`/`HTML_CLASS_OPEN` so there is one spelling of the tag's shape.

**merman 0.7 → 0.8.0-alpha.6 (DESIGN D3).** Diagrams were failing with
`Diagram parse error (flowchart-v2): LexError { "Unexpected character at 964" }`
on documents that are valid mermaid. Bisected to a lexer bug: merman 0.7 could
not read a `;` — or a `]` — inside a **quoted `subgraph` title**. mermaid.js
accepts both (its lexer pushes a `string` state on `"` and swallows everything
to the closing quote), and the same characters in a *node* label were always
fine, so this was a parity gap, not strictness. A sweep of the rest of ASCII
punctuation found no others: those two were the whole hole.

There is no 0.7.x patch, and 0.8 is still an alpha — but **a parity gap that
eats a user's diagram outranks the stability of a version number**, and the
graceful-degradation rule is what makes an alpha survivable. 0.8.0-alpha.6
renders the reporting document clean. The port is contained to
`core::diagram`: `HeadlessRenderer` → `Renderer` + `RenderRequest::svg`,
feature `render` → `complete-svg`, and the per-fence diagram id moves from a
mutated renderer field into the operation-scoped `SvgRequest`. The SVG root
still carries `max-width:<N>px`, so D5a's `--dw` intrinsic-width model is
untouched. The dependency tree got *smaller*: 400 → 344 packages.

Parse failures now read as `line:col` with the offending line quoted, not as a
raw byte offset — nobody counts bytes. 0.8's `RenderError::Parse` carries a
structured `SourceSpan`, so this is resolved properly rather than scraped out
of a message. Columns count characters, not bytes.

**A fixed cost the bench found.** The first A/B against v1.8.0 read −47 % on
`mermaid` and −46 % on `demo` (merman 0.8 renders a diagram in half the
instructions) but **+4.6 % on `prose_10k`** — a document with no diagram in it.
The pattern across the suite gave it away as a *fixed* per-render cost of
~70 k instructions: 0.1 % of `prose_500k`, 1 % of `math_heavy`, nothing on
`code_heavy`. It was `transform_mermaid` constructing its `Renderer`
eagerly — on every document, diagram or not, in 0.7 as well. Built lazily on the
first mermaid fence instead, `prose_10k` turns from +4.6 % to **−4.3 %**: now
cheaper than the release, because the old eager cost is gone too.

**Evidence.** 383 lib + 2 bin + 53 e2e green. The e2e goes red without the
breakout CSS (`box 252 vs column 300`) — checked by disabling the two
declarations, not assumed. `punctuation_in_quoted_subgraph_title_parses` is red
on 0.7.0. A pipeline test asserts the stylesheet carries a rule for every class
the Rust emits, so the two cannot drift. Each new toggle has a test that goes
red when its rule is disabled — checked by disabling, not assumed. Pipeline
instruction counts vs v1.8.0
after the lazy fix: `mermaid` −46.7 %, `demo` −45.7 %, `prose_10k` −4.3 %,
`wikilinks` −1.2 %, `math_heavy` −0.8 %, `table_heavy` −0.3 %, `code_heavy`
−0.0 %, `prose_500k` +0.3 % — every bench at or under the 105 % gate, most well
under the baseline. Startup on `demo/demo.md` −5 % to −9 % across two runs.

**Diagram fit and per-diagram zoom (DESIGN D5a.2).** Landed the same day. `a`
cycles every diagram between fit-to-width and intrinsic; `Ctrl`+wheel over a
diagram scales *that* diagram, 0.25×…8×, leaving the page alone. The routing had
to be shell-side and synchronous, because GTK takes the scroll capture-phase
before WebKit sees it (D4) and a page `wheel` listener therefore never fires: the
page posts a pointer-over-diagram index through the existing `__jmnj_post`
bridge, the controller caches it, and each tick reads the cache. A stale cache
costs one tick going to the wrong target, never correctness. `=` clears the
scales along with both zoom axes, inside the same anchored capture.

The e2e caught the thing that would otherwise have shipped broken: **every scale
above 1 was silently clamped back to intrinsic.** merman writes the intrinsic
width onto the SVG root as an *inline* `max-width:<N>px` — the same declaration
`--dw` is parsed out of — and an inline declaration outranks every selector. The
first fix was `max-width: none !important`, which works and was wrong: user
themes are emitted last precisely so they win the cascade, and an `!important`
in the base sheet beats them too. Fixed at the source instead — `wrap_svg` now
**moves** the declaration onto `--dw` rather than copying it, deleting the inline
one (root tag only, so a `<foreignObject>` label's own styles survive). The
stylesheet is back to zero `!important`.

**Next.** Nothing outstanding on diagrams. Worth watching: merman 0.8 is an
alpha, so track its releases and move to 0.8.0 stable when it lands.

## 2026-09-02/03 — three layers, CI, and a performance guard that can tell

The day after the macOS proposal was evaluated (entry below), the owner-side
work it asked for landed on `main`: the controller extraction, CI, and a
regression guard for performance.

**Three layers (DESIGN D2a).** `src/shell/app.rs` — 2,300 lines of session
logic over `Rc<RefCell<Shell>>` — became `controller::session::Controller<T:
Toolkit>`, generic over three traits in `controller::toolkit` (`Viewport`,
`Chrome`, `Host`). Viewport behaviour is JS the controller owns
(`controller::page`, over `Viewport::eval`); the document-start user scripts
moved to `controller::scripts` and post back through a shell-defined
`window.__jmnj_post`, since a wry-hosted WKWebView owns `messageHandlers`
itself. Live reload and stdin streaming are generic over `Host`. The GTK
shell is `src/shell/gtk/`: the webkit6 view as `Viewport`, `GtkChrome`,
`GlibHost`, event adapters, D-Bus — wiring only. Done in three stages, each
green on the 50-case e2e suite and reviewed for drift; the trait contract
landed first as its own commit. Zero behaviour change: startup A/B against
v1.8.0 within ±1 %, pipeline instruction counts within 0.7 %.

**CI.** `ci.yml` runs fmt, clippy, the unit tests and the real e2e suite
(Xvfb + WebKit + D-Bus, 50/50 in ~75 s) in an Arch container — the versions
the reader ships on. First runs surfaced three things worth keeping: a
path-scoped `git commit` that swept in an agent's staged `git mv` (main did
not build for eleven minutes; fixed forward with a temp-index commit), `sh`
hiding a build failure behind `tee` (both bench steps now run under bash
with `pipefail`), and Arch's rust 1.98 carrying a clippy lint 1.95 lacks
(`chunks_exact_to_as_chunks`; fixed).

**The performance guard (DESIGN D13).** The first design used criterion wall
clock as the gate. It cannot be one: on the development laptop under
`powersave`, byte-identical pipeline binaries read −10 % to +140 % per bench
in every ordering tried, and shared runners differ ±30 % between instances.
The gate is now instructions retired per render, counted by cachegrind
through a `--once NAME --repeat K` mode on the bench binary (two runs
differing by K renders; start-up and init cancel): deterministic to under
1 %, fails CI at 105 %. Wall clock stays as the felt number — criterion and
the headless startup timing both comment, never fail. Locally,
`scripts/bench-compare.sh` pits any ref against the tree: startup
interleaved run by run, pipeline in instructions.

**Where the trail lives — and where it does not.** The first cut used a
`gh-pages` branch plus GitHub Pages, which promptly deployed to the owner's
personal domain; torn down (deployment, environment, branch, Pages, workflow
run). The second used a data-only `bench-data` branch; rejected as against
the grain of git. The trail is now a workflow-artifact chain (`bench-trail`,
restored from the previous successful `main` run and re-uploaded), with each
run's raw output as its own artifact. `docs/TESTING.md` says how to fetch
them.

**Stage 4 — the controller gets its own tests.** A fake toolkit
(`controller::fake`: a recording viewport, a plain-state chrome, a host with
queued timers and worker landings) and 47 scenario tests in
`controller::tests` covering key dispatch and counts, TOC mode, hints,
jumplist and quickmarks, `:` completion, search, zoom and wheel coalescing,
the deferred initial render in all three outcomes, the message router, the
automation surface and the close-time history flush — in milliseconds, no
display. One seam: `Controller::new` delegates to a crate-private `new_in`
that takes the config/data dirs, so tests own theirs. What stays e2e-only,
and why: live reload and stdin do real I/O through `Host` (a fourth trait, a
file-event source, would be needed to fake them), and TOC tree behaviour is
each shell's widget model.

**Next:** the `mac-support` scaffold once the contributor's spike is green;
a later pass could trim the e2e suite toward what genuinely needs a real
engine, now that the unit tests cover the flows in milliseconds.

## 2026-09-02 — macOS port proposal evaluated (issue #1)

An external contributor filed a thorough analysis proposing a second,
macOS-only shell on tao + wry (WKWebView), with the toolkit-agnostic controller
extracted out of `shell/app.rs` first. `docs/research/05-macos-port.md` records
the proposal, re-verifies its technical claims against current sources, and
evaluates it against the code as it stands.

**Decided (pending owner sign-off):** the direction is sound. The shell is not
the "thin adapter" DESIGN D2 assumed — `app.rs` carries ~1,600 lines of
session logic and `view.rs` ~500 lines of user-script JS — so the extraction is
the port's main cost and lands on the Linux side. It pays for itself
regardless: a controller driven through `Viewport`/`Chrome`/`Scheduler`
traits gets a fake viewport and fast unit tests for the flows that today need
Xvfb. The mac shell stays `cfg(target_os = "macos")`, tier 2, never on the
Linux release path.

Two facts sharpen the issue: the JS find needs the CSS Custom Highlight API,
which puts the mac floor at macOS 14.2 (Safari 17.2); and WKWebView eating key
events is a recurring tao/wry issue cluster, so the mac shell must defend
focus handoff, not just route keys. Editor pairing (D7, D-Bus) has no macOS
story and is recorded as a headline gap, not a footnote.

**Next:** CI workflows first (protects the extraction PR, gives the contributor
checks), then the staged extraction, then a scaffold branch once the
contributor's spike is green.

## 2026-08-12 — the e2e suite can now see a restore flash

Closes STATUS "Next" #1. The v1.7.0 flash fix (the restore gate conceding only
once `scrollHeight` holds steady) shipped with no test that could fail without
it: every fixture reached full height within a frame or two of
`readyState === 'complete'`, so a restore always landed on the first try and a
green suite proved only "no regression".

Two things were missing, and both are now in:

**A fixture that grows after the load completes.** `growing_fixture()` in
`tests/e2e.rs` emits a spacer whose height a CSS `@keyframes` animation drives
0 → 8000 px over `GROW_MS` (200 ms). No JS is involved and none is possible —
the page CSP is `default-src 'none'` with `style-src 'unsafe-inline'`, and
comrak passes a raw `<style>` block through, so an inline stylesheet is the one
lever a fixture has over layout timing. Animating `height` is layout-affecting,
so `scrollHeight` really does climb frame by frame, and `visibility: hidden`
(the gate itself) does not pause animations. Generated into a temp dir, not
checked in: it is a timing fixture, not content.

**An observable for the frame the reader actually sees.**
`first_frame_scroll_y` measures placement, and the gate hides the early frames
— so for a growing document it reads near-top whether or not there was a flash.
The restore script now also records `{y, failsafe}` at the moment it unhides
the body, surfaced through `GetState` as `reveal_scroll_y` and
`reveal_failsafe`. Asserting the failsafe did *not* fire matters as much as the
offset: a reveal by the 400 ms timer is the gate giving up, which is correct as
a last resort (a blank page is worse) but is not a passing restore.

Two tests use them, one per caller: live reload
(`render_and_load(preserve_scroll)`) and the reported flash path, `Ctrl-o` back
into a document last read at the bottom (`load_document` +
`InitialPosition::Offset`, parsed from scratch). Each also self-checks the
fixture — an early frame far short of the target is the proof the document was
genuinely mid-growth, so the test cannot pass vacuously if the animation ever
stops working.

Validated in both directions, which is what round 1 of the flash investigation
failed to do. Green: reveal at the exact target (~11.9k px), first painted
frame at ~34% of it, no failsafe — and still green with every core saturated.
Red: `STABLE_FRAMES` set to 0 (the pre-v1.7.0 concede-on-`complete` behaviour)
reveals at ~4.0k px and both tests fail with the offsets in the message.

Next: nothing outstanding on the gate. The unreleased perf pass plus this ships
as the next minor.

## 2026-08-12 — performance pass: parallel highlighting, mermaid renderer reuse, deferred initial render, scroll fast path

Four targeted fixes driven by the new benchmarks (entry below). Quiet-machine
numbers, before → after:

**Parallel syntect highlighting** (`core/highlight.rs`, rayon). The comrak
arena is `RefCell`-backed and `!Sync`, so the pass is three-phase: a
sequential walk collects each fence's `(info, literal)` as owned strings, a
`par_iter` highlights them (pure string → string; `syntax_set()` is a
thread-safe `OnceLock`), and a sequential pass writes the HTML back into the
nodes. Below 4 fences the identical sequential path runs, so small documents
pay no pool overhead. Output HTML is byte-identical. `code_heavy` 44.7 ms →
**8.3 ms (−81%)**.

**Mermaid renderer reuse** (`core/diagram.rs`). `transform_mermaid` now
builds one `HeadlessRenderer` per document and mutates `svg.diagram_id` per
fence instead of constructing a fresh renderer each time (merman 0.7's
engine holds no per-render state — confirmed against its source). `mermaid`
4.6 ms → **3.5 ms (−23%)**; `demo` (which has both fences and a diagram)
14.1 ms → **9.8 ms (−31%)**.

**Deferred initial render** (`shell/app.rs`; STATUS "Next" #1, the startup
double load). The vault scan lands via `spawn_future_local`, which cannot run
until `build_ui` returns — but the first render ran synchronously *inside*
`build_ui`, so a vault document was structurally guaranteed to render once
against the empty index and again when the scan landed. Now a launch whose
document `may_reference_vault` defers its initial render until the scan lands
(the normal few-ms case) or a 250 ms failsafe fires, whichever first; the
failsafe path degrades exactly to the old render-then-rerender behaviour. The
flag is consumed with `mem::take` before every early return in the landing
closure, so an empty vault (index identical to the startup one) or a panicked
walk still renders. Time-to-`loaded` is unchanged (~618 ms on the wikilink
fixture — the old metric never included the second render anyway); the win is
that the wasted second parse/layout/paint is gone from every vault-document
start.

**Scroll statusbar fast path** (`shell/view.rs` + `app.rs`). The in-page
scroll listener already posted the percent on every rounded-percent change,
but the shell ignored the payload and answered with `refresh_status` — a full
`scroll_state` JS eval (querySelectors, `getBoundingClientRect`s,
`getComputedStyle`; IPC + forced layout) per percent step while scrolling.
The listener now posts `"<percent> <scrollY>"` and the shell paints the
statusbar and refreshes the `last_scroll` cache synchronously from the
payload — zero JS evals on the native-scroll path. `refresh_status` and the
D-Bus `GetState` snapshot are unchanged.

Post-review fix: the deferral flag was consumed only by the scan landing and
the failsafe, so a user render inside the ≤250 ms window (`r`, `:open`, a
link follow) left it standing and the eventual consumer fired a redundant
render that snapped the view to the top. The flag is now cleared at the top
of `do_render_and_load` itself — any first render cancels the deferral by
construction, so no trigger site can forget.

Not pursued, deliberately: a syntect warmup thread (cold cost is ~6–10 ms —
noise next to WebKit's ~600 ms process spawn), merging the textscan AST
passes (sub-millisecond stakes), rendering off the main thread (demo-sized
documents render in ~10 ms ≈ one frame; not worth a generation counter yet),
and the watcher/stdin 120 ms poll timers (idle wakeups, not jank). The
remaining startup cost is GTK/WebKit bring-up itself, which is not ours to
optimize.

**Next:** the e2e blind spot from the v1.7.0 flash work still stands (a
fixture whose height grows after `readyState === 'complete'`).

## 2026-08-12 — benchmark infrastructure: lib/bin split, pipeline criterion benches, headless startup timing

Needed to quantify render and startup performance before chasing hotspots.
Two prerequisites plus the benches themselves:

**Lib/bin split.** The crate was binary-only (`src/main.rs` declared `mod
core; mod shell;`), so nothing outside the binary could reach
`core::pipeline`. Added `src/lib.rs` (`pub mod core; pub mod shell;`) and
slimmed `main.rs` to `use jumanji::core::…` / `use jumanji::shell`. No other
restructuring — `crate::` paths inside `core`/`shell` files stay valid because
those modules now live in the lib crate root instead of the bin's. The
architecture boundary (core never imports shell/GTK) is untouched.

**`benches/pipeline.rs`** (criterion, `harness = false`): renders eight
synthetic document shapes — `prose_10k`/`prose_500k`, `code_heavy` (50 fences
across 5 languages, ~100 KB, exercises syntect), `math_heavy` (100 inline +
20 display formulas), `mermaid` (5 flowcharts, exercises merman),
`wikilinks` (~200 links + 20 callouts), `table_heavy` (50 GFM tables), and
`demo` (the real `demo/demo.md`) — plus one manual cold-vs-warm measurement
before Criterion takes over, since the first render anywhere in the process
pays for syntect's `OnceLock` load and math CSS/font init.

One gotcha: `core::pipeline`'s own tests build their vault with
`Vault::rooted`, but that constructor is `#[cfg(test)]`-only and so invisible
to a bench binary (which links the lib crate's normal, non-test build). The
bench instead builds an empty `VaultIndex` directly via `Vault::new` — same
effect (every `[[…]]` unresolved) without needing a filesystem scan.

Measured (`cargo bench --bench pipeline -- --warm-up-time 1
--measurement-time 2`): cold first render ~9.7 ms, warm ~0.4 ms. Warm
per-case medians: `prose_10k` 176 µs, `prose_500k` 8.8 ms, `code_heavy`
**44.7 ms** (the outlier — syntect over ~100 KB across 5 syntaxes dominates
everything else here), `math_heavy` 1.1 ms, `mermaid` 4.6 ms, `wikilinks`
810 µs, `table_heavy` 4.5 ms, `demo` 14.1 ms. `code_heavy` is the clearest
lead for follow-up optimization work.

**`scripts/bench-startup.sh`**: headless wall-clock time from process spawn
to "driveable", using the same per-run private-Xvfb + private-session-bus
approach as `tests/e2e.rs`, polling `GetState` over D-Bus (`gdbus call`) at a
5 ms interval until `"loaded":true`. Reports per-run ms and the median over
`-n` runs (default 5) for two fixtures: `demo/demo.md` and a generated
wikilink-heavy note (50 sibling notes + 100 `[[wikilinks]]` in a temp vault,
to catch the vault-rescan double-load). Requires a fresh `cargo build
--release` (built automatically if `target/release/jumanji` is missing or
older than anything under `src/`); skips cleanly if `Xvfb`/`dbus-daemon`/
`gdbus` are absent. Never touches the real `DISPLAY` or session bus.

Measured (5 runs each): `demo/demo.md` median 1249 ms, wikilink-heavy median
616 ms. Surprising direction: the wikilink-heavy vault loads in *half* the
time of the demo document, despite the vault rescan's double-load — the
demo's mermaid/math/code content costs more than the second vault-driven
render does. Startup-latency work should look at `demo`-shaped documents
first, not the vault rescan.

**Next:** use both benches to drive the performance pass (`code_heavy`'s
syntect cost and the demo document's ~1.2 s cold startup are the two leads).

## 2026-08-07 — the restore gate stops conceding while the page is still growing

**Reported:** switching documents flashes the new page at scroll 0 before it
scrolls to the linked/stored position — on link follows *and* `Ctrl-o`/`Ctrl-i`.
Confirmed by the user against `board-reader/docs/index.md`.

**What it was not.** Two structural explanations were killed by tracing an
instrumented build (artifacts in `.flash-investigation/`):

- the position is *not* applied after first paint — `do_render_and_load` hands
  `at` to `View::load_document` before the HTML is built, and switches really do
  carry `open=Some("offset:…")`;
- there is *not* a second load per switch — the vault-rescan re-render fires only
  at startup, where the index goes from empty to populated (`equal=true` on every
  later switch, so `rescan_vault`'s guard short-circuits).

**Cause.** `scroll_restore_js`'s loop conceded one frame after
`document.readyState === 'complete'`. But `complete` is not a statement that
layout is final, and `apply` places the position with `scrollTo`, which *clamps
against the height it finds*. So for a deep offset in a document still growing,
the loop gave up, `reveal` ran, and the body became visible at a near-top
offset — then `settle_initial_position` corrected it after the load finished.
That correction is the visible jump. The comment on `settle_initial_position`
assumed the content "was already revealed near the right place", which is
exactly what fails for a deep offset: clamped means ~0, not "near".

Measured directly: forcing `apply` to fail briefly flips the restore from
`why=reached, reveal_y=24000` to `why=gaveup, reveal_y=0` — the reported shape.

**Fix.** Concede only once the document has stopped growing: track
`documentElement.scrollHeight` per tick and require `STABLE_FRAMES` (3)
consecutive unchanged heights *in addition to* `readyState === 'complete'`. A
document genuinely too short still settles in ~3 frames, and the unconditional
400ms failsafe still bounds the gate, so the never-blank-page guarantee
(CLAUDE.md) is untouched.

**Verification.** 300 unit + 48 e2e green on three consecutive full runs, and
**confirmed gone by the user on `board-reader/docs`** — the machine that
reliably showed it. Worth recording that the headless suite never reproduced the
bug (every fixture placed correctly, `why=reached`): the fixtures load too fast
to catch a document mid-growth, so the green suite was only ever evidence of no
regression. The reproduction gap is still open as a testing weakness.

**Next:** the startup double load — real but separate: at launch the vault index
goes empty → populated, so `rescan_vault` fires a second full `render_and_load`
after the first already finished.

## 2026-08-07 — incremental rebuilds: 5.3s → 1.0s

**Reported:** rebuilds feel slow.

**Measured.** A one-line edit to `src/main.rs` took **5.3s**. Almost none of that
was rustc — jumanji is a single crate linking GTK4 + WebKitGTK 6, so a trivial
edit recompiles one crate and then spends the bulk of its wall clock in the
linker. The repo had no `.cargo/config.toml`, so it was linking with GNU `ld`,
the slowest linker on the box, while `mold` and `lld` sat installed and unused.

**Two changes, both config, no code:**

- `.cargo/config.toml` sets `-C link-arg=-fuse-ld=mold`. gcc has supported
  `-fuse-ld=mold` since GCC 12 (16.1.1 here), so this needs no `clang` — the
  only new build requirement is `mold` itself, added to the AUR `makedepends`.
- `[profile.dev] debug = "line-tables-only"` in `Cargo.toml`. Panics and
  backtraces keep file:line (`.debug_line` verified present in the linked
  binary); what goes away is per-variable DWARF, i.e. inspecting locals in
  gdb/lldb. Raise it back to `true` for a debugging session if you need that.

**Result: 5.3s → 1.0s** (1.02 / 1.00 / 1.09 over three runs), a 5.2x cut.
Verified mold actually linked it (`.comment` records `mold 2.41.0`). Full clean
rebuild is 2m35s. 300 unit + 48 e2e tests pass, clippy clean.

Note the config is repo-wide, not dev-only — cargo has no per-profile
`rustflags` — so release and packaging builds link with mold too. The
`-ffat-lto-objects` workaround in the PKGBUILD is still required: mold no more
consumes GCC LTO bitcode from `onig_sys` than lld does.

**Next:** `target/` is 22G and still holds the superseded `ld`-built,
full-debuginfo artifacts. A `cargo clean` reclaims it at the cost of one 2m35s
rebuild — worth doing when convenient, not urgent.

## 2026-08-07 — zoom sticks across navigation

**Reported:** reading at 130% and clicking a wikilink drops you back to 100%.

**Cause.** `load_document` treated zoom as document state: on every switch it
restored the *target* file's saved zoom, and hard-reset both axes to 1.0 when the
target had never been opened. The reset was the common case — you follow links
into notes you have not read before.

**Decided: zoom is a session-level live view setting.** It carries unchanged
across every document switch; the per-file `zoom`/`text_zoom` in `history.toml`
is the *default on open*, read only at a window's cold start — the one moment
with no live session zoom to inherit. That is zathura's own split between
`adjust-open` and the live zoom (`docs/research/02-zathura.md`). Recorded in
DESIGN D5a.

**The change is a deletion.** `Shell.zoom` / `Shell.text_zoom` already *were* the
session value; the only thing making them look per-document was `load_document`
overwriting them. Removing that block leaves `build_ui` as the sole reader of the
saved zoom, so the "cold start vs. session" distinction needs no flag and no
state to keep honest — it is just which function runs. Nothing else moved:
history still records per-file, the format is unchanged, and reopening a note in
a fresh window still lands at the zoom you last read it at.

Two things the deletion depends on, both pre-existing and now load-bearing:
geometric zoom needs no re-apply because the native `zoom_level` is a WebView
property that survives a document load, and text zoom rides into the generated
HTML as the inline `--font-size` (D12) — read from `s.text_zoom` at render time,
which is now the inherited session value, so the new document's *first painted
frame* is already at the right size.

**Tests.** Two e2e cases: `zoom_carries_across_document_switches` (both axes
survive a hint follow into a never-opened file, `Ctrl-o`, `Ctrl-i` and `:open`,
and the target measures taller than the same filler at base size — proof the zoom
was in the HTML, not re-applied after paint) and
`history_restores_zoom_on_a_cold_start` (the other half of the split). 48 e2e +
300 unit tests pass.

**Next:** the flash on document switch is still open (STATUS item 1) and is being
diagnosed separately; this change does not touch the load/paint path.

## 2026-08-07 — the unscrolled page stops flashing; `background = true`

**Reported:** walking the jumplist between documents flashes the top of the
page before it lands where you left off.

**Root cause, and it was never really about the jumplist.** Every reading
position was applied from Rust inside the `LoadEvent::Finished` handler. By the
time that fires, WebKit has parsed, laid out and composited the document at
scroll 0, and the correction takes another UI→web IPC hop — so the unscrolled
top is on screen for that whole window. The jumplist just shows it worst,
because a cross-document hop reloads and the recorded offset is usually deep in
the file. Five other paths had the same bug and nobody had named it: startup
into a file with a saved position, **every live reload** (i.e. every save of the
file you are reading), a landed vault rescan, `r`/`:frontmatter`/`:set`, the
theme watcher, and — up to *three* positions in one load — a link fragment or
`--forward` line, which were applied after the history offset that had already
been applied after the top. A stdin stream re-rendered this way at up to 8 Hz
for the life of the pipe.

**The position is now part of the load.** `InitialPosition` (`Top | Offset |
Anchor | SourceLine`) is armed by whoever starts the load — so the precedence
between the three ways to ask for a position is decided once, in one `match`,
instead of by the order of two statements in the finished handler — and rides
into the HTML as `data-jmnj-open` on `<html>`, through the same one-shot rewrite
that already pre-applied `class="dark"`. Text zoom joins it there: the inline
`--font-size` was also being re-applied after paint, so every reload at a
non-100% text zoom reflowed from base size up. A permanent document-start
user-script applies the attribute on `requestAnimationFrame` — callbacks run
before the frame they belong to is painted — and `html.jmnj-restoring body {
visibility: hidden }` covers the rest, with an unconditional timer-backed
reveal, because a permanently blank page would be the worse bug.

Inert markup rather than an inline `<script>` is not a stylistic call: the page
CSP is `default-src 'none'` with no `script-src`, so a script would be blocked,
and D3 wants HTML that can later feed an export path. Recorded as DESIGN D12.

**On proving it.** The first frame-capture harness passed the *buggy* build —
it marked the top of the document with a `file:` PNG, and an image has no
intrinsic size until it loads, so during the exact window under test the marker
had not painted and the detector saw white. Second version marks the top with
CSS from a user theme (inlined into the page, nothing async) and adds
subresources below the fold so `Finished` lags first paint the way it does in a
real note. That version discriminates: pre-fix, frames 145-146 of the capture
are a full screen of magenta; post-fix, zero magenta frames and two frames of
the page's own white `--bg` instead. Worth remembering — with an all-inline
test document the compositor may never produce a top-of-document frame at all,
and a clean capture then measures nothing.

The e2e observable is `first_frame_scroll_y`: the offset the first painted frame
was placed at, recorded in-page. The old code always *ended* in the right place,
so any assertion on the final position passed throughout — which is precisely
why one existed and the bug shipped anyway.

Two things fixed in passing: `'x` quickmark no longer issues a native zoom
change alongside an async scroll when the mark was set at the current zoom (a
frame at the new zoom and the old offset), and `open_file` now queries the
departure offset live instead of reading the cached `last_scroll`, which the
scroll listener only refreshes when the *rounded percent* changes — so a small
wheel scroll then a link click used to record a stale departure and land
`Ctrl-o` slightly off.

**Also: `background = true`.** Running a GUI reader from a terminal meant typing
a trailing `&` every time. New `[options]` key (off by default — blocking is
what a command is expected to do), with `--background`/`--foreground` overriding
it. It detaches by re-executing the binary rather than forking: this process is
about to bring up GTK, WebKit and D-Bus, and `fork` in a soon-to-be-threaded
program is a footgun that a fresh process simply does not have. The child gets
argv plus a trailing `--foreground` (last flag wins, so it cannot re-detach), its
own process group, and null stdio. It detaches last, after every startup
diagnostic has had its chance at the terminal, and never for a stdin source —
we are the consumer of a pipe the shell is still writing into.

**Next:** the two frames of background during a restore are the hide gate's
cost; if it ever becomes noticeable on a slow document, the reveal could be
gated on layout stability rather than a fixed failsafe.

## 2026-08-06 — the statusbar says how you got here; completion pages

Two chrome complaints, both about the bottom bar not telling the whole truth.

**The left field is a breadcrumb now**, not a filename: `index.md > topic.md >
note.md`. The data was already there — the jumplist spans documents — so this is
`Jumplist::trail`, which walks the entries *behind* the cursor, appends the live
document, and collapses consecutive jumps within one file (a breadcrumb answers
"which files", not "how many jumps"). Following a link extends it; `Ctrl-o`
shortens it and `Ctrl-i` re-extends it, which falls out of the existing `pos`
without any new state. The `Shell::filename` field went away in the process: it
was the last segment of something derivable, and now it is derived.

Overflow is cut on the **left**, as asked: `core::jumplist::breadcrumb` drops
whole segments oldest-first behind a leading `…` until the line fits, and never
drops the last one, so the current filename is always visible. Fitting needs a
width, which is the one genuinely shell-side part: `Bar::status_columns`
measures a run of monospace glyphs against the label's allocated width, and
`refresh_status` re-fits (idempotent, string-compare) so a resize reflows on the
next interaction. `EllipsizeMode::Start` on the label covers the gap in between
— and stops a long trail from forcing a window minimum width.

That measurement is also why `status_left` is now `halign: Fill` rather than
`Start`. A `Start`-aligned label is allocated only its natural width, so
`width()` reported *what it already showed*, not the space available — a budget
that shrank on every re-fit until the breadcrumb collapsed to `… > note.md` in a
1000 px window. Caught in the Xvfb screenshot pass, not by the tests: the e2e
suite asserts the untruncated trail (new `GetState.trail`), which was correct
the whole time. Worth remembering that a headless assertion on the *model* says
nothing about the *layout*.

**Tab completion paginates** instead of showing the first eight candidates and
silently dropping the rest. `core::command::completion_line` packs candidates
into pages that fit the bar and renders the page holding the selection with `▸`
on it; repeated `Tab` walks the pages in order, so all 37 command names are
reachable rather than the same five being echoed forever. Pages are packed from
the start of the list (stable boundaries, so tabbing back and forth doesn't
reshuffle), every candidate reserves the marker column (so the boundaries don't
shift with the selection), and the `(page/pages)` counter is omitted when there
is only one page.

Next: nothing outstanding on the chrome. If the completion echo turns out to be
cramped on narrow windows, the zathura-idiomatic answer is a multi-row list
above the inputbar — deliberately not built here, because pagination was the ask
and a popup list is a widget, not a formatting function.

## 2026-08-06 — the vault index gets small, and gets off the main thread

Follow-up to the entry below, which shipped marker-based rooting and then
admitted in the same breath that the `.git/` fallback walked 21 k files in
~150 ms per load, with the fix deferred to "measurement first — a narrower cap,
or moving the walk off-thread". This is that measurement, and all three fixes.

The measurement first, because it moved the target. On this repo the old path
walked 22 966 files in ~23 ms and then spent **~126 ms building the lookup
tables**. The ~150 ms was mostly the build, not the walk — a shrunken index was
always going to matter more than a faster traversal.

**`.gitignore` is obeyed.** Via the `ignore` crate (ripgrep's): `.gitignore`,
`.ignore`, `.git/info/exclude`, the global gitignore, and the same files in
parent directories. `require_git` is off, so an ignore file counts in a
marker-less or `.obsidian/`-rooted vault too — the file is the user saying "this
is not my content", and whether git is watching is beside the point. Writing a
gitignore matcher by hand was never on the table; negation, `**`, and precedence
are exactly the kind of thing that looks done and isn't.

**Only Obsidian's accepted formats are indexed** — notes, images, audio/video,
PDF, `.canvas`, `.base` (research §2). Nothing else can be named by a `[[…]]`,
so indexing it bought nothing and cost an alias-read each.
`AssetKind::classify` now returns `Option<AssetKind>`, which makes that list the
single place the formats are written down and `is_indexable` one line over it.
The earlier revision's rejection of a `target/`/`node_modules/` blocklist still
stands and is the reason this shape is right: a blocklist is a guess about which
directories don't count, whereas an ignore file is already in the tree and the
user wrote it.

Together: 22 966 files / ~149 ms → **16 files / ~1.4 ms** on this repo.

**And the walk moved off the main loop** anyway, because the remaining cost is
set by the filesystem, not by us — a vault on a slow mount would still stall
every `:open`. `scan` + `VaultIndex::build` run on `gio::spawn_blocking` and the
result is swapped in when it lands. Landing is deliberately quiet: the new index
is compared against the one in hand and an identical one — nearly always —
re-renders nothing, and a changed one re-renders only if the document contains a
`[[` at all. Launch starts with an empty index and the scan overlaps window
creation and WebKit startup, so it lands long before the first load finishes.
`Vault::rooted` is the only blocking constructor left and is now `#[cfg(test)]`,
so "the reader never blocks on a walk" is a compile error rather than a habit.

The e2e suite caught a real bug in this: a rescan landing *mid-load* re-queried
the live scroll position (still 0.0, the restore not yet applied) and clobbered
the pending history restore. It now keeps a queued restore instead of re-reading.
`GetState` gained `vault_files`, which is both how the tests wait for a scan to
land without sleeping and the first thing to check when a `[[…]]` won't
resolve — it tells you whether the vault jumanji found is the one you meant.

Next: nothing outstanding here. If a vault ever does hit the 50 000-file cap the
answer is still measurement, not a cache.

## 2026-08-06 — vault root by marker, a frontmatter toggle, mouse side buttons

Three user-reported gaps after living with D11 for a day.

**The vault root is the document's tree again, not the CWD.** Yesterday's entry
argued the root should be the process working directory, on the grounds that
depending on `.obsidian/` meant depending on a competitor's private directory.
Using it proved the trade backwards. A marker directory sitting in your own
notes tree is a *fact about how those notes are organised*; jumanji reading it
requires Obsidian to exist about as much as reading `.git/` requires GitHub. The
CWD, meanwhile, is state that is not in the tree at all and is invisible in the
launcher, desktop entry, or file manager that most opens actually come through —
so the same note rendered differently depending on which directory a shell
happened to be in. The original objection that *did* hold up was two resolution
modes, and there is still only one.

`vault::root_for(doc)` now walks up from the document's directory: nearest
ancestor with `.obsidian/`, else nearest with `.git/`, else the document's own
directory. Each marker is searched over the whole chain before the next is
tried, so a repo checked out inside a vault reads as part of that vault rather
than rooting at itself. `.git/` is what covers the marker-less notes tree, which
was the case that prompted this.

The root is now **pinned**: resolved once from the launch document and held for
the process, where before every load recomputed it. Without CWD as the anchor
that recomputation would silently narrow the vault as you followed links into
subfolders. Only the index is still rebuilt per load, which is what keeps it
fresh. `demo/vault/.obsidian/` came back — deleted yesterday as unused, it is
now what makes the fixture a vault instead of part of the jumanji repo.

Measured, since `.git/` can root wide: this repo is ~21 000 non-hidden files and
walks in ~150 ms per load. Left alone. A build-output blocklist (`target/`,
`node_modules/`) is the obvious next move and is exactly the wrong one — it is a
heuristic guess about which directories "don't count", which is the invisible
state this change exists to remove. The 32-deep / 50 000-file caps still bound
the tail.

**Frontmatter got a toggle, and a rendering.** Hidden stays the default — a note
should open as prose. `:frontmatter` (or `toggle frontmatter`) flips it live,
`show-frontmatter` sets the startup state. Showing it was nearly free: comrak
already parses frontmatter into a node its formatter skips, so the pass swaps
that node's value for raw HTML the way the fence passes do, keeping its source
position and so its D7 reverse-click target.

What it renders is a `<dl>` properties table, not the YAML source. The reason to
ask for frontmatter is to read the values, and a monospace dump is a worse way to
do that. New `core::frontmatter` parses it with the same deliberately shallow
rules as `parse_aliases` — one level of `key: value`, both list spellings,
verbatim text for anything structured it does not model, and the whole block
verbatim when nothing parses. No YAML crate: a dependency to render metadata
nobody asked to see is a bad trade, and the fallback is honest rather than
lossy.

**Mouse buttons 8/9 walk the jumplist.** They dispatch `JumpBackward` /
`JumpForward` rather than owning a history — after following a wikilink the
jumplist *is* "back through what I was reading", and a thumb click should not be
able to disagree with `Ctrl-o`. Capture-phase `GestureClick` with
`set_button(0)` on the toplevel: a controller on the WebView never sees these
(D5a), and WebKit would otherwise walk its own session history, which is not the
history the reader navigates.

Also fixed a pre-existing `collapsible_if` in `tests/e2e.rs` that clippy 1.95
started flagging.

Tests: 281 core unit tests, 42 e2e (three new: marker rooting from an unrelated
CWD, the frontmatter round trip, and the side buttons under XTEST), all green.

## 2026-08-05 — D11 follow-up: the vault root is the working directory

Reversed the vault-discovery half of D11, hours after landing it. The dialect
support was built around walking up from the document for an `.obsidian/`
marker, with a second `Loose` resolution mode for everything else. That was
wrong in a way worth naming: it made jumanji's rendering depend on a
*competitor's private directory*. A folder of notes got one behaviour with
Obsidian installed and a different one without; the same document meant
different things depending on invisible state; and the majority case — a plain
directory of markdown — was relegated to the fallback path.

**The vault root is now simply the process CWD, always.** We use Obsidian's
*syntax* and none of its machinery. A directory of notes is a vault because you
opened jumanji in it. That is the same agnosticism the "always on, zero config"
decision already argued for, followed to its conclusion.

Consequences, all accepted and recorded in D11: the two-state `Vault` collapsed
to one (`{ source, index }` — a variant nothing constructs is a Tar Pit
invitation), and with it went `resolve_loose`, its case-insensitive `read_dir`
retry, the `..`/absolute-path guard, and the `.md`-variant join. None are
missed: the index is case-folded already, and because resolution is a table
lookup over scanned entries and never a path join, `[[../secrets]]` and
`[[/etc/passwd]]` are simply not keys — the guard was only ever needed by the
path-joining branch. `Vault::discover(source)` became
`Vault::rooted(root, source)`, taking the root as an argument so the core holds
no ambient state; the shell's `vault_for` supplies `current_dir()`.

A document opened from *outside* the CWD tree now resolves only against the CWD
index, so a bare `[[x]]` in it may come out unresolved. That is correct rather
than a defect — the reader was not launched in that note's collection — and the
document still renders, with its same-file `[[#Heading]]` / `[[#^id]]`
references intact, since those never consult the index. stdin needed no change:
D9 already hands it a `<cwd>/stdin.md` sentinel.

**Measured, because the caps now carry real weight** — the root is whatever
directory the user launched from, not one they deliberately marked. A repo root
of 18 662 files walks in ~145 ms. A `$HOME` big enough to hit the 50 000-file
cap takes ~1.0 s, which is a visible stall on the UI thread for anyone who runs
`jumanji ~/notes/x.md` from their home directory. Left as-is per D11's
"measurement, not a speculative cache" rule, but it is now a *known* number
rather than an assumption; a narrower cap or an off-thread walk is the fix if it
becomes a complaint.

Fallout: `demo/vault/.obsidian/.gitkeep` deleted (nothing looks for it), and the
e2e harness gained a working-directory knob — `Harness::launch_file_in_dir`
setting `Command::current_dir` — because a wikilink test that launches from the
repo root now indexes the repo instead of the fixture. All three D11 e2e cases
launch inside their vault.

Tests: 257 core unit tests, 39 e2e, all green.

## 2026-08-05 — Obsidian dialect & vault resolution (D11)

Obsidian is the largest population of markdown jumanji rendered badly:
frontmatter showed as a setext-heading mess, `[[wikilinks]]` as literal text,
22 of the 27 callout spellings as visible `[!question]` garbage, and
`%%comments%%` / `^block-ids` leaked into the prose. DESIGN D11 is now
implemented, always on and with no new config option.

**Four constructs are comrak flags, not code.** `extension.highlight`
(`==x==` → `<mark>`), `extension.inline_footnotes` (`^[…]`, folded into the
existing footnote numbering), `extension.wikilinks_title_after_pipe` (Obsidian
is url-first) and `extension.front_matter_delimiter = Some("---")`.
`parse.relaxed_tasklist_matching` joins them. `extension.alerts` is turned
**off** — `core::callout` subsumes it, so the two `markdown-alert` tests were
deleted and their coverage reinstated as callout tests (with `important` now an
alias of `tip`, a deliberate Obsidian-over-GitHub divergence).

**The vault model.** `core::vault` walks up from the document for `.obsidian/`;
found ⇒ an indexed vault (case-folded maps of full relative path, bare filename
and frontmatter `aliases`, with vault-root-beats-sibling ranking), otherwise a
`Loose` vault resolving under the document's own directory with `.md` optional,
one case-insensitive `read_dir` retry, and `..`/absolute targets refused. It is
a table lookup, never a path join, so a wikilink cannot address anything
outside the vault. `aliases` is read by a ~40-line targeted parser over the
first 4 KiB of each note, not a YAML crate. **Freshness:** rebuilt in
`load_document` and by `r`, deliberately *not* by the watch-driven live reload
— editing a note cannot rename another one.

**Wikilinks emit three nodes**, not one: `HtmlInline("<a …>")`, a real `Text`
node holding the label, `HtmlInline("</a>")`. Folding the label into the raw
HTML would hide it from `comrak::html::collect_text`, which both `core::toc`
and comrak's own heading-id renderer use — a heading containing a wikilink
would silently get a truncated anchor. Unresolved links carry **no `href`**, so
they are non-clickable, non-focusable and invisible to the `f` overlay's
`a[href]` selector: dead by construction rather than by a guard in the router.
One thing measurement corrected: comrak consumes the pipe itself, so an alias
arrives as the node's *children*, not in `NodeWikiLink.url` — the label is
therefore "what the children say, when that differs from the target".

**The text-run scanner** (`core::textscan`) carries the three constructs comrak
never sees as nodes: `![[embeds]]` (the `!` consumes the `[`, so the wikilink
branch never fires), `%%comments%%` and trailing `^block-ids`. It joins each
block's consecutive `Text`/`SoftBreak` siblings, scans that string with a pure
`spans()` function, and splices only when something matched — a run with no
construct is left untouched, so no paragraph's inline `data-sourcepos` churns
for nothing. Fence and inline-code safety is structural: those are `CodeBlock` /
`Code` nodes, never `Text`. A trailing `^block-id` is anchored to the end of
the **block**, not the end of the run: a run ends wherever the next sibling is
an inline node, so `Note the marker ^abc *see below* end.` would otherwise emit
a bogus anchor and eat the whitespace around the pseudo-id. Three honest
limits, all recorded in the module docs: a `%%` region straddling a list
boundary is not handled; a block id inside a table cell is ignored (neither
does Obsidian); and callout titles are plain text — emphasis loses its markers
but keeps its text, while raw inline HTML or a wikilink in a title is dropped
entirely, text and all.
Image embeds become `<img class="internal-embed">` with the `|W`/`|WxH`
dimensions; note/PDF/media/canvas and unresolved targets degrade to an honest
link-card, since transclusion needs recursive rendering with cycle detection.

**`pending_anchor`** closes a gap D11 supersedes: `open_uri` used to drop the
fragment of a *cross-document* link, so `other.md#section` opened the file and
ignored the anchor. It is now carried across the load and applied in the
load-finished handler exactly as `pending_forward` is (which still wins — an
explicit editor request outranks a link fragment). This fixes plain markdown
fragment links too, not just wikilinks. The fragment is percent-decoded on the
way in, because WebKit hands back `%5E` for a block id and `getElementById`
needs the literal `^`. The anchor is armed inside `open_file`, *after* its
existence check, so a dead link cannot leave one armed to hijack the next
document's restored scroll. The same-document short-circuit next to it now
compares **paths**, not URI strings: gio and our own percent-encoder disagree
on `'`, `(`, `)` and `+`, so a byte comparison missed a same-document
`[[#Heading]]` in any file whose path contained one — reloading the document
instead of scrolling within it.

**Three decisions settled during implementation** and recorded as a DESIGN D11
amendment: (1) the `Vault` binds the document path, so `render(md, opts, vault)`
stays three-argument and `Loose` derives its directory from `source.parent()`
rather than storing one; (2) callout titles are plain text; (3) a non-`x` task
marker clears comrak's symbol (which would otherwise render as *checked*) and
prepends a `<span class="task-marker">` badge.

Pass order, extending D3/D6.2: strip comments → callouts → fences → mermaid →
highlight → math → embeds → wikilinks → block ids → task markers → wrap tables
→ annotate html-block lines → TOC → format. Comments go first so a
commented-out fence never runs a renderer; embeds before wikilinks so the two
never race on the same text; block ids after wikilinks so an `^id` inside a
link label is not mistaken for a trailing id.

Tests: 256 core unit tests (up from 201) and 39 e2e (up from 36). The new e2e
cases drive the checked-in `demo/vault/` fixture and two throwaway temp vaults.
`.markdown-alert*` CSS was replaced by `.callout*` (the `--alert-*` accents are
kept and reused across the 13 canonical types), plus rules for
`is-unresolved`, `img.internal-embed`, `.embed-card`, `.block-anchor`, `mark`
and `.task-marker`.

Next: none of this is transclusion. If real note embedding is ever wanted it
needs recursive rendering with cycle detection, which is why the link-card
exists. `#tag` pills, a rendered properties table, Bases and Canvas stay out of
scope.

## 2026-07-07 — Fix: independent processes per file (GApplication NON_UNIQUE)

Opening a second file while one was already open failed:
`failed to export D-Bus object: An object is already exported … at
/org/membranepotential/jumanji` and `could not own D-Bus name …PID-<pid>;
automation disabled` — and the "second" window showed the *first* file.

Root cause: the GTK `Application` ran in the default single-instance mode. A
second `jumanji <file2>` saw the primary already owned `…jumanji`, so
GApplication forwarded *activation* to the first process instead of running the
second process's own `activate`. The primary then re-ran `build_ui` for its
original file, re-exporting the D-Bus object at the same path (error 1) and
re-owning its own PID name (error 2), and popping a duplicate window on the
wrong document.

Fix: build the `Application` with `ApplicationFlags::NON_UNIQUE`, so each
`jumanji <file>` is a fully independent process (zathura semantics) — which is
what the per-PID D-Bus surface (`…jumanji.PID-<pid>`) always assumed.
Verified under Xvfb + a private session bus: two instances now own distinct PID
names and each reports its own file over `GetState`; the neovim `--forward`
routing still finds the running instance and exits without a second window.
DESIGN D7 updated to record the invariant. Next: nothing outstanding.

## 2026-07-07 — Release v1.2.0

Minor bump collecting the two features since v1.1.1: the in-repo Neovim plugin
for two-way editor sync (`lua/jumanji/`) and the wider 960 px default content
column. No behavior change beyond those; released as tag + GitHub release, AUR
PKGBUILD repointed.

## 2026-07-07 — Wider default content column (720 → 960 px)

The default `page-width` was 720 px, which on a 1920-logical-px display (a 4K
panel at 2× scale) reads as roughly a third of the screen. Bumped the default
to 960 px so it lands at ~half the width out of the box. Purely a default
change — the config knob and the intrinsic-width diagram model are untouched.
Updated everywhere the default lives: `Options`/`Defaults` in `pipeline.rs` and
`config.rs`, the `--content-width` CSS fallback, the DESIGN option table, and
the README/demo sample configs.

## 2026-07-07 — Neovim plugin: two-way sync without `--listen` (D7 editor half)

The README's copy-paste Neovim snippets grew into a real plugin, shipped
in-repo at `lua/jumanji/` (fzf-style repo-as-plugin; DESIGN D7 updated). Both
directions reuse the existing D7 surfaces — nothing changed on the Rust side.

- **Forward.** `require("jumanji").open()` (suggested `<leader>cj`,
  ft=markdown) pairs the buffer with a reader: discovers a running instance
  with the file open via session-bus scan + `GetState` (pid from the bus name
  is the liveness handle) or spawns `jumanji --forward <line> <file>` detached.
  `CursorHold`/`BufWritePost` autocmds push the cursor line while that pid is
  alive; a dead pid disarms quietly, so a closed reader is never resurrected
  by a stray autocmd.
- **Reverse.** `editor-command = "nvim -l …/lua/jumanji/reverse.lua %l %f"` —
  vimtex's inverse-search pattern instead of the README's old `nvr` +
  `--listen` recipe: the scripting-mode nvim globs default server sockets
  (`stdpath("run")/nvim.*`, socket-type filtered, own pid skipped — self-RPC
  deadlocks), and the instance with the file loaded claims the jump + raises
  its terminal (`$WINDOWID`/xdotool); otherwise the first reachable instance
  opens the file. Two bugs found by headless tests: `ok and res or nil`
  swallowed the meaningful `false` ("reachable, didn't claim"), and socket
  paths >107 chars get silently truncated by `sun_path` (only bit the test
  harness — real sockets live in `$XDG_RUNTIME_DIR`).
- **Verified headless** (Xvfb + real instance for forward; `--listen`
  listeners for reverse): claim, fallback, no-instance, route-to-existing
  (no second window), spawn-at-line, live push, detach survival.

Next: nothing planned for the plugin; candidates are a `%c` column placeholder
and TOC-aware reverse jumps.

## 2026-07-07 — Statusbar/search UX polish (1.1.1)

Three zathura-fidelity fixes, all in the shell:

- **Live scroll percent.** Wheel / touchpad / scrollbar scrolls are handled by
  WebKit itself, so Rust never learned about them and the statusbar percent went
  stale until the next keypress. Added an injected `scroll` listener (rAF-
  coalesced, fires only when the rounded percent changes) that pings a new
  `scroll` script-message handler → `refresh_status`. Keyboard scrolls already
  refreshed directly, so they're untouched.
- **`Esc` clears more.** `Action::Abort` now unconditionally clears the active
  search (highlight + `n`/`N` state via `find_clear`) and restores the statusbar
  left to the filename, wiping any transient notice — the universal-reset
  semantics zathura's `abort` implies. Previously it only cleared search when the
  input bar happened to be open.
- **Search no longer clobbers the clipboard.** WebKitGTK mirrors the DOM
  selection into X11 PRIMARY, and `FindController` selects each match — so every
  `/`, `n`, `N` was silently overwriting the clipboard with the hit. Two moves:
  copy-on-select now triggers on `mouseup` (a real pointer gesture) instead of
  `selectionchange` (which also fires for the programmatic find selection); and a
  `FindController::found-text` handler restores PRIMARY to the user's last real
  selection right after WebKit writes the match. `found-text` reliably fires
  *after* WebKit's PRIMARY write (verified under Xvfb), so it wins the race —
  clearing the DOM selection does not, since the write is already done. The match
  highlight stays; the clipboard is left alone.

Verified end-to-end under Xvfb (search doesn't copy, a genuine selection survives
a search, `Esc` clears highlight+notice, wheel moves the percent). All 36 tests
green.

**Process note:** every tagged release must also get a GitHub release with notes
(`gh release create`) — see CLAUDE.md. v1.0.0's was created; v1.1.0's was missed
and is being backfilled.

## 2026-07-06 — Cross-document jumplist: go back after following a link (D10)

Following a `.md` link (or `:open`) used to reset the jumplist, so there was no
way back to the previous file. Now the jumplist spans documents:

- `core::jumplist` entries are a `Location { doc: Option<PathBuf>, scroll_y }`
  instead of a bare scroll offset — which document, and where in it (`None` =
  the non-returnable stdin stream). The push/back/forward algorithm is
  unchanged; only the payload widened. Core stays pure (`PathBuf` is std).
- `open_file` now records the departure `Location` on the jumplist before
  loading the new file; the load mechanics split into `load_document`, which
  jump-navigation reuses (no jumplist bookkeeping of its own) and which no
  longer resets the jumplist. `Ctrl-o` scrolls in place for a same-document
  target, else reopens the file at the recorded offset. Marks stay
  per-document.
- `Backspace` is a second default binding for `jump backward` (remappable) — the
  natural "go back" key. Rejected a separate document back-stack: one
  document-aware jumplist serves both keys (vim's jumplist already carries a
  buffer per entry).

Verification: new jumplist unit test (`crosses_documents_carrying_the_source_file`),
keymap default asserts Backspace → JumpBackward, and a headless e2e
(`back_and_forward_cross_documents_after_following_a_link`) drives follow-link →
`Backspace` → `Ctrl-i` across two files (run 8× to confirm it isn't flaky — the
e2e asserts *which document* each step lands on; a location's scroll offset is
covered by the unit test, since the live back-capture is inherently async).
Full suite + clippy `-D warnings` + fmt green. **Next:** nothing pending.

## 2026-07-06 — v1.0.0: Milestone 3 complete

All M3 items are built and the backlog of user-reported issues is fixed, so
this is 1.0:

- **LaTeX math** (D8): comrak `$`/`$$` → pulldown-latex → native MathML Core,
  no JS; fonts embedded as `data:` URIs under unshadowable family names after
  the mathjax2 system-font collision broke layout constants (see the
  font-shadowing entry below).
- **External fence renderers** (D6.2): `[renderers]` maps a fence language to
  a command (`dot = "dot -Tsvg"`), body on stdin, stdout replaces the fence;
  5 s timeout, 4 MiB cap, failures degrade to highlighted code + note.
- **Editor sync** (D7): `--forward <line>` + D-Bus `GotoLine` (running-instance
  handoff included) forward; Ctrl+click → `editor-command` (`$EDITOR +%l %f`)
  reverse, via comrak `data-sourcepos`.
- **stdin streaming** (D9): `tool | jumanji` / `jumanji -`, progressive
  re-render through the live-reload path, scroll preserved.
- **Fixes:** dark-mode syntax CSS scoping (`html:not(.dark)`), WebKit DMABUF
  renderer off by default (scroll layer dropouts; override by presetting the
  env var), press-inside-selection starts a new selection (no text drag), TOC
  selection single-sourced (mouse click + Enter jumps to the clicked row).

Verification: 166 unit + 35 e2e (headless Xvfb), clippy `-D warnings`, fmt —
all green. Release ritual: bump, tag `v1.0.0`, push, point PKGBUILD at the
tag tarball.

Awaiting user feel-test on the live GPU (headless can't show them): scroll
layer dropouts actually gone with the DMABUF default, drag-select feel.

Next: user feedback on 1.0; AUR publishing remains explicitly deferred.

## 2026-07-06 — stdin streaming (M3, DESIGN D9 — the last M3 item)

**What:** `some-tool | jumanji` (and `jumanji -`) reads markdown from stdin and
progressively re-renders as more arrives, until EOF.

- **CLI (`main.rs`).** `file` is now `Option<PathBuf>`. New pure core type
  `core::source::Source::resolve(file, stdin_is_terminal)`: `-` → stdin, a path →
  file, no arg + piped stdin → stdin, no arg + a terminal → a clap usage error
  (nothing to read). `--forward` + stdin is rejected up front with a clap
  `ArgumentConflict` (it targets a saved source line / running-instance handoff —
  meaningless for a pipe). File sources keep the absolute-path + existence check +
  D7 forward-to-running shortcut; stdin skips all of it.
- **Reader (`shell::stdin::StdinReader`).** A background thread reads stdin into a
  growing `Vec<u8>` and posts ticks over an `mpsc` channel; a `glib` 120 ms poll
  (matching `watch.rs`'s cadence) drains a burst into **one** `render_and_load(
  preserve_scroll = true)` — the exact live-reload path, so scroll position is
  preserved across streaming re-renders for free. EOF sends a final tick and the
  thread exits (no error state); `echo x | jumanji -` renders once and settles.
  Content is `from_utf8_lossy`-decoded per render, so a chunk boundary splitting a
  multibyte char self-corrects on the next chunk. Thread/IO is shell-only; core
  stays pure.
- **Stream degradations.** Watcher skipped (nothing to watch); per-file history
  skipped (no identity, zathura parity); statusbar + `GetState.file` report
  `stdin` (the latter keeps the D7 forward-search from mistaking a stream for a
  file); reverse editor sync (`%f`) suppressed with a statusbar notice;
  relative links/images resolve against the CWD via a never-touched
  `<cwd>/stdin.md` base sentinel. `:open`/a link click ends the stream and
  switches to a normal file document (watcher/history/editor sync resume). TOC,
  math, mermaid, external fence renderers, search, marks work unchanged (they run
  on pipeline output).

**Tests:** **160 → 166 unit** (`core::source`: 6 — the resolve matrix,
`is_stdin`, `display_name`). **32 → 35 e2e**: a new `Harness::launch_stdin()`
spawns `jumanji -` with `Stdio::piped()` and returns the child stdin;
`stdin_dash_renders_after_content_then_close` (write + close → TOC fills),
`stdin_streaming_grows_toc_and_preserves_scroll` (write half → render + scroll,
write rest → TOC grows and reading position restored — mirrors the live-reload
test), and `stdin_instant_eof_renders_fine` (`echo |`-style empty EOF still
loads and drives). `cargo test && clippy -D warnings && fmt` all clean. No new
dependencies.

**Note:** the streaming scroll assertion waits for the position to *settle* after
the TOC grows — `toc_len` updates synchronously as the new doc is built, but the
scroll restore lands later in the load-finished handler, so reading `scroll_y`
the instant the TOC grows catches a mid-reload top (flaked under load until the
settle-wait was added).

Next: AUR package is the only remaining M3 item.

## 2026-07-06 — fix: TOC click+Enter jumped to the wrong (stale) entry

**What:** in TOC/index mode, clicking a heading row and pressing `Enter` jumped
to the *first* heading instead of the clicked one. Reproduced via an e2e mouse
probe; present on HEAD and v0.2.2.

**Root cause (two selection states):** `src/shell/toc.rs` kept a shell-internal
`Model::selected` node index that `j`/`k`/`h`/`l` mutated and `Enter`
(`TocSelect`) read — but a mouse click only moved the `ListBox`'s own visual
selection, never `Model::selected`. So click + `Enter` used the stale internal
index (initially the top entry, scroll ≈ 56px).

**Fix (Out-of-the-Tar-Pit — one source of truth):** deleted `Model::selected`;
the `ListBox`'s selected row is now the single selection state. A visible-row
index maps to a tree node via `Model::visible()`, so `selected_node()` reads the
current selection back on demand — no sync glue between two states.
- `move_selection` clamps/moves the ListBox row directly; expand/collapse read
  the selected node, mutate the tree, and `refresh(select_node)` repaints and
  reselects the same node by its new visible position; `selected()` (used by the
  jump) reads whatever row is selected — mouse or keyboard. Counts still work
  (generic in the dispatcher, unchanged).
- Also connected the `ListBox` `row-activated` signal (new
  `TocView::set_activate_handler`, wired in `app.rs::connect_toc_activate`) to
  the same `toc_select` jump path, so **double-clicking** a row jumps directly —
  GTK convention and zathura's index spirit (single click = select only).

**Tests:** 160 unit unchanged; **30 → 32 e2e**: `toc_click_then_return_jumps_to_
clicked_row` (clicks a row below the fold, asserts the jump lands well past the
first-heading offset — fails on the buggy code where click is ignored) and
`toc_double_click_activates_and_jumps`. Both deterministic across repeated runs
(plain `click`/`double_click` harness helpers deliver the button at the pointer,
the proven XTEST pattern). `cargo test && clippy -D warnings && fmt` all clean.

## 2026-07-06 — editor pairing / sync (M3, DESIGN D7 — the SyncTeX analogue)

**What:** forward and reverse editor sync, zathura's `--synctex-forward` /
`synctex-editor-command` mapped onto markdown.

- **Forward (editor → reader).** New `--forward <LINE>` CLI flag + `GotoLine(line:
  u32)` D-Bus method on the per-instance interface. Scrolls to the element whose
  source line is the greatest at-or-before `LINE` (jumplist-pushed, like any
  jump). `jumanji --forward N file.md` first tries to forward to an instance that
  already has `file.md` open — enumerate `…jumanji.PID-` names, read each's
  `GetState` `file` (reused, no bespoke `GetFile`), and on a canonical-path match
  call `GotoLine(N)` and **exit 0 without a window**; otherwise open and jump
  after load (`pending_forward`). The discovery/forward runs before any GTK init
  (`shell::dbus::forward_to_running_instance`), so it needs no display.
- **Reverse (reader → editor).** A capture-phase Ctrl+primary-click user-script
  walks up to the nearest `[data-sourcepos]` ancestor and posts its line over a
  new `editorsync` script-message handler; the shell substitutes it into
  `editor-command` and spawns the editor detached via `gio::Subprocess` (reaped
  by the main loop, never blocking). Only Ctrl+click is intercepted, so plain
  clicks / link routing / selection are untouched; failures are statusbar notices.
- **`editor-command` (config, typed).** Default `$EDITOR +%l %f` (zathura
  placeholder style). Parsed once into `core::editor::EditorCommand` — a typed
  argv template (tokens of literal / `%l` / `%f` segments), so substitution is a
  pure fold and a path with spaces stays one argument (argv-based spawn, not a
  shell). The shell expands a leading `$VAR` per token at spawn time. Config-only,
  like `[renderers]` (not a `:set` target).
- **Source-line map.** Enabled comrak `render.sourcepos` → `data-sourcepos` on
  every native block/inline element: attribute-only, so **zero structural/CSS
  change** (chosen over wrapping blocks in marker divs, which would break the
  stylesheet's child/sibling selectors). The code-fence passes replace their node
  with a raw `HtmlBlock` (which comrak emits without sourcepos) but keep its
  `.sourcepos`, so one core pass (`pipeline::annotate_html_block_lines`) injects a
  matching `data-sourcepos` into each wrapper's opening tag (synthetic table-wrap
  divs marked line 0 → skipped). One uniform attribute; forward and reverse JS
  read the same thing; document order keeps start lines non-decreasing.

**Deviation from the D7 sketch:** the attribute is comrak's `data-sourcepos`
(explicitly the design's first-choice option), not a custom `data-line` — its
native, no-layout-change emission is why it wins. Consequence: inline elements
are annotated too, which only sharpens reverse-click precision.

**Tests:** **146 → 160 unit** (`core::editor`: 8 — placeholder parse/substitution,
spaces-in-path, `%%`, unknown/trailing `%`, empty-template error; `core::config`:
2 — `editor-command` default/parse + empty error; `core::pipeline`: 4 —
`inject_sourcepos`, block+wrapper line emission, monotonic non-decreasing lines,
table-wrap carries no line). **26 → 30 e2e** (`GotoLine` scrolls; `--forward`
fresh-launch jumps after load; second-instance `--forward` drives the running
reader and exits 0 without a window; reverse Ctrl+click spawns `editor-command`
into a recorder script and the argv is asserted — deterministic, not flaky). A
handful of pipeline unit tests loosened exact-tag asserts (`<table>` → `<table`,
etc.) now that `data-sourcepos` is present. `cargo test && clippy -D warnings &&
fmt` all clean. No new dependencies.

Next: AUR package and stdin streaming remain for M3.

## 2026-07-06 — fix: MathML layout broken by mathjax2 font shadowing (D8)

**What:** on this machine MathML rendered with wildly wrong vertical layout —
superscripts flung ~6 line-heights above the base, fractions split across lines.
**Root cause:** the vendored pulldown-latex `@font-face` for the math font listed
`src: local('Latin Modern Math'), local('LatinModernMath-Regular'), url(…woff2)`.
The Arch `mathjax2` package installs MathJax v2's split webfonts system-wide and
registers the family name "Latin Modern Math" (`fc-match "Latin Modern Math"` →
`LatinModernMathJax_Alphabets-Regular.woff`) — subsets with **no OpenType MATH
table** and deliberately huge ascent metrics. WebKit resolves the `local()`
source first, gets that subset, and derives its math layout constants from the
garbage metrics.

**Diagnosis (system MiniBrowser, three-way experiment in the same engine):**
default font list → broken; forcing `DejaVu Math TeX Gyre` → correct; our
vendored woff2 under a UNIQUE family name (`JumanjiMath`) → pixel-perfect. So the
font *file* was fine; the family-name *resolution* was poisoned.

**Fix (minimal, `src/core/assets/math/styles.css`):** removed every `local()`
source and renamed the embedded families to unshadowable names — `Latin Modern
Math` → `Jumanji Math`, `LMRoman12` → `Jumanji Roman` (and dropped the shadowable
`Latin Modern Roman` fallback from `m|mtext`). The page is self-contained by
design (D8), so consulting system fonts was only ever a nondeterminism hazard.
`core::math`'s url()→data: rewrite matches url tokens, not family names, so it was
unaffected (verified). A comment block at the top of the vendored sheet documents
the patch and why.

**Regression tests:** unit — `math_css()` must contain no `local(` and must name
the unique families. e2e (headless Xvfb) — a **geometry** assertion that would
have caught this: for the demo's `$E = mc^2$`, a new `msup_shift_ratio` probe
(`(base.top − sup.top) / base.height` of the first `<msup>`) must be a sane
fraction (0 < r < 1); the broken build measured ~6. Healthy value on this machine:
**0.73**. Wired the probe through `ViewportState`/`GetState`/`state_json` and the
e2e mini-parser, same narrow-probe pattern as `math_width`/`fence_width`.

Tests: **145 → 146 unit**, **25 → 26 e2e**, all green; clippy/fmt clean. DESIGN
D8 gains the no-`local()`/unique-family constraint.

## 2026-07-06 — external fence renderers (M3, DESIGN D6 seam 2)

**What:** any fenced code block whose language has a configured renderer is now
replaced by that command's output. Config gains a `[renderers]` table
(`d2 = "d2 - -"`, `dot = "dot -Tsvg"`, …); jumanji runs the command via `sh -c`
with the fence body on stdin and inlines its stdout (SVG/HTML). Covers graphviz,
d2, typst, … with no plugin API — the same pipeline seam merman occupies
internally.

- **Placement (D6.2): core, injectable.** New pure module `core::fence` sits
  beside `diagram.rs`/`math.rs` and runs as the pipeline's first transform pass.
  It is the first core code to spawn a subprocess, but the functional-core
  boundary holds: the exec is local, `Result`-shaped I/O (no display), and the
  transform is injectable — `transform_fences(root, &renderers, &run)` takes the
  runner as a closure, so unit tests drive it with a fake and `pipeline::render`
  passes the real `fence::run_command`. No-network rule untouched (subprocesses
  are local; the page CSP still blocks all egress).
- **Contract:** `language = "command"`, run via `sh -c`, fence body on **stdin**,
  **stdout** replaces the fence. Minimal by design — no temp files, no `%f`
  substitution. Language keys lowercased and matched case-insensitively. Typed
  as `BTreeMap<String,String>` on both `config::Options` and `pipeline::Options`;
  parsed from a free `[renderers]` table (no `deny_unknown_fields`). Not a `:set`
  target (a table, wired once at render-construction; live reload re-runs the
  pipeline, so renderers re-execute for free).
- **Safety:** hard **5 s** timeout (child killed on expiry, via a reader thread +
  `recv_timeout`), **4 MiB** stdout cap, stderr discarded. Every failure — spawn
  error, non-zero exit, timeout, over-cap, empty/non-UTF-8 output — degrades to
  the fence as a highlighted code block + a `.diagram-error` note (mirrors
  `diagram.rs`). No `catch_unwind` needed here (outcomes are `Result`-shaped, no
  panic to contain).
- **Output container:** a `.rendered-fence` block that is *only* an
  `overflow-x: auto` scroll box, so wide output scrolls in its own box, never the
  page (same invariant as `.mermaid`/`.table-wrap`/`.math-scroll`). Deliberately
  **no `--dw` intrinsic-width parsing** — the output is arbitrary SVG *or* HTML,
  so a plain scroller is the honest primitive.
- **Mermaid override:** a configured `mermaid` renderer wins over the built-in
  merman path — `transform_fences` runs before `transform_mermaid`, so a consumed
  fence is no longer a `CodeBlock` by the time the built-in pass runs. Documented
  and tested both ways.
- **Observability:** `ViewportState`/`GetState` gain `fence_width` (first
  `.rendered-fence svg` width), the same probe pattern as `diagram_width`/
  `math_width`.

Tests: **123 → 145 unit** (`core::fence`: transform with a fake runner +
`run_command` with deterministic commands — `cat`/`printf`/`false`/`true`/`sleep
10`/over-cap/non-UTF-8; `core::pipeline`: replace, untouched, degrade, garbage,
mermaid override; `core::config`: `[renderers]` parse + key lowercasing) + **24
→ 25 e2e** (`external_fence_renderer_produces_output` writes a private config
with an echo-SVG renderer and asserts `fence_width` via `GetState`). `cargo test
&& clippy -D warnings && fmt` all clean. No new dependencies (the runner is std
`Command` + threads + `mpsc::recv_timeout`). DESIGN D6.2 filled in; M3 line
updated; README + config.example.toml document the `[renderers]` table.

Next: editor sync (D7) and stdin streaming remain for M3.

## 2026-07-06 — three user-reported bug fixes: dark-mode syntax colour, GPU layer dropouts, drag-select

Three independent user reports, three small fixes.

- **Dark mode: python function name unreadable (fixed).** The classed syntect
  CSS emitted the light theme (`InspiredGithub`) *unscoped* and the dark theme
  (`Base16OceanDark`) under `html.dark`. `InspiredGithub` ships a deeply-scoped
  `.source.python .entity.name.function { color:#323232 }` (specificity 0,5,0)
  that outranked the dark block's `html.dark`-nested `.entity.name.function`
  (0,4,1), leaking near-black text onto the dark background. Fix: scope the light
  block under `html:not(.dark)` symmetrically with `dark_css`'s `html.dark`, so
  neither theme can apply in the other mode regardless of specificity — tokens
  the dark theme doesn't colour fall back to the `.code` foreground
  (`core::highlight::light_css`). Unit test extended (`light_css` starts with
  `html:not(.dark) {`); new e2e `dark_mode_python_function_name_is_readable`
  drives Ctrl-r and asserts the demo's `def fib` function-name colour is
  `rgb(50, 50, 50)` in light mode (probe-target check) and *not* that near-black
  in dark. Needed a narrow observability probe: `ViewportState`/`GetState` gain
  `fn_color` (computed `color` of `.entity.name.function.python`), the same
  pattern as `math_width` — `ViewportState` drops `Copy` (now holds a `String`).
- **j/k scrolling makes elements vanish on the real GPU (mitigated, not
  headless-reproducible).** Composited `overflow-x: auto` layers (tables, code,
  diagrams) intermittently drop out mid-scroll on the user's Intel UHD 630 / Mesa
  / X11 — the WebKitGTK DMABUF-renderer artifact class (WebKit bug 262607
  family). Fix: `main` sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` *only if unset*
  (an explicit value — even "0"/empty — wins, keeping a no-config escape hatch),
  at the very top of `main` before any GTK/WebKit init (documented `unsafe`
  `set_var`: single-threaded, pre-spawn, so edition-2024-sound). Xvfb has no GPU
  path so this can't be e2e-asserted; verified on evidence + upstream precedent
  (installed webkitgtk-6.0 2.52.4 still honours the var), user feel-tests before
  release. Recorded in DESIGN Risks as a binding default.
- **Drag-of-selected-text disabled; press-in-selection restarts selection.** A
  document-start user-script (via the existing `UserContentManager`, alongside
  copy-on-select and hints) adds two capture-phase listeners: `mousedown` inside
  the current non-collapsed selection (hit-tested against the range's client
  rects) calls `removeAllRanges()` so a fresh drag-selection starts from the
  press; `dragstart` `preventDefault()`s as belt-and-braces. Zathura/plain-text-
  area semantics. Shell viewport glue, not content-pipeline JS (D3 governs the
  *rendering* pipeline). No e2e: a real selection drag under Xvfb is the same
  flaky press-move-release the copy-on-select tests already decline to exercise
  (see the note above `j_and_k_scroll`) — the pieces (script installed, listeners
  capture-phase) are deterministic; the drag interaction is manually verified on
  the real display.

Tests: **123 unit** (count unchanged; the highlight scoping test extended to pin
`html:not(.dark) {`) + 23 → **24 e2e** (new
`dark_mode_python_function_name_is_readable`; the suite's tiny JSON parser
taught to scan quoted string values — `fn_color` contains commas).
`cargo test && clippy -D warnings && fmt` all clean. No new dependencies.

Next: user feel-test on the real GPU — scrolling (DMABUF workaround) and
selection (drag-select) are the two that can only be confirmed there.

## 2026-07-06 — LaTeX math → MathML Core (M3), no JavaScript

Math is the first M3 feature to land. **What:** `$inline$` / `$$display$$` /
`` $`code`$ `` math now renders as native MathML.

- **Pipeline (D8).** comrak's math extension (`math_dollars` + `math_code`)
  yields inline `NodeValue::Math` nodes; a new pure `core::math` module walks the
  AST and replaces each with an inline `<math>` fragment rendered by
  **pulldown-latex 0.7.1** (pure-Rust LaTeX → MathML Core, ~95% KaTeX coverage,
  MIT). Same parse → mutate → format shape as `diagram.rs`. `$…$` renders inline
  style, `$$…$$` block. **Why pulldown-latex, not typst** (a whole document
  compiler for a fragment — huge dep, wrong output model) **or KaTeX/MathJax**
  (JavaScript, which D3 forbids).
- **Fonts served as base64 `data:` URIs, not `app://`.** The brief assumed an
  `app://` scheme existed; it does not — the code inlines everything
  (`style-src 'unsafe-inline'`). So math stays consistent: `core::math` rewrites
  pulldown-latex's `styles.css` font `url()`s to base64 `data:` URIs at runtime
  (cached once; hand-rolled base64, no new dep). CSP gains exactly `font-src
  data:`. The Latin Modern fonts (4 × WOFF2, ~0.5 MB, GUST Font License) and the
  stylesheet are vendored under `src/core/assets/math/`; the math stylesheet is
  emitted **only when the document contains math**, so math-free pages are
  unaffected. D3's `app://` serving note updated to match reality; new D8 added.
- **Recolor + no-page-h-scroll, by construction.** MathML inherits `color`, so
  equations recolor with Ctrl-r for free; the one hardcoded black in the vendored
  sheet (the negation-slash gradient) is patched to `currentColor` (marked
  `jumanji:`). Display math is wrapped in a `.math-scroll` block (`<span>` set to
  `display:block` — valid inside the enclosing `<p>`, unlike a `<div>`) so a wide
  matrix/alignment scrolls in its own box, never the page — same mechanism as
  `.table-wrap`/`.mermaid`. A narrow-viewport e2e caught this: raw block math
  overflowed the page by ~20 px until wrapped.
- **Graceful degradation (binding).** A parser error (pulldown-latex emits inline
  `<merror>`) or an unbalanced environment (which *panics* inside pulldown-latex's
  writer — contained by `catch_unwind`) degrades to the raw source as a code span
  (inline) or a small error box with a note (display). Never a crash, never blank.
- **State + demo.** `GetState`/`ViewportState` gain `math_width` (first `<math>`
  rendered width, mirroring `diagram_width`) so e2e can assert MathML laid out.
  `demo/demo.md` gains a Math section (inline, display sum, matrix + determinant,
  Maxwell `aligned`, and a deliberately-broken fence).

Tests: 108 → **123 unit** (10 new in `core::math`, 5 in `core::pipeline`
including the comrak dollar-rule documentation test) + **23 e2e** (was 21; new
`math_renders_as_mathml_with_width`). `cargo test && clippy -D warnings && fmt`
all clean. Crate added: `pulldown-latex 0.7.1`. Vendored assets: 540 KB.

Next M3: external fence renderers (D6.2 — the same seam merman occupies), D-Bus
editor sync (D7), stdin streaming. Note for those: the pipeline contract is still
"pure core emits one self-contained HTML string"; `has_math`-style conditional
asset inclusion is the pattern to copy for any new heavyweight asset.

## 2026-07-06 — intrinsic diagram size, cursor-anchor fix, leading-edge zoom, one demo

Four related fixes, driven by user feedback that big diagrams were unreadably
small at zoom 1 and that Ctrl+wheel didn't zoom towards the cursor near the
bottom of the page:

- **Diagrams render at intrinsic (natural) size.** The old model shrank every
  diagram to fit the reading column, so a large flowchart was tiny at zoom 1 and
  zooming to read it blew the prose up. New model: `core::diagram` parses the
  intrinsic pixel width from merman's SVG root (`max-width:<N>px`) and emits
  `<div class="mermaid" style="--dw:<N>px">`; `.mermaid svg` is now
  `width: var(--dw, auto)`. A diagram wider than the column renders full-size and
  overflows into its own `.mermaid` scroll box, never the page. Because WebKit's
  native geometric zoom multiplies CSS px → device px, device size = intrinsic ×
  zoom *for free* — so the `--zoom` custom property and the old
  `min(100vw × --zoom − chrome, …)` formula are **gone** (`--diagram-chrome`
  deleted with them). Parse-failure degrades to a plain wrapper (svg `auto`).
  Text-zoom invariance is now by construction (diagrams don't read `--font-size`).
  Sample intrinsic widths: flowchart-LR 1200 px, gantt 1184 px, timeline 1390 px,
  sequence 650 px.
- **Cursor-anchored zoom bug fixed.** `flush_wheel_zoom` set `Shell.zoom` to the
  new level *before* calling `cursor_anchor`, but the capture JS runs while the
  page is still laid out at the OLD zoom; `cursor_anchor` divides the pointer by
  the zoom to get CSS px, so it used the wrong divisor and the error grew with
  distance from the origin — hence "doesn't zoom towards the cursor" near the
  bottom. Now the anchor is captured from the pre-change zoom. New e2e drives a
  real Ctrl+wheel with the pointer ~80 % down and asserts the reflow direction +
  no page h-scroll.
- **Leading-edge wheel-zoom coalescing.** Every Ctrl+wheel tick used to wait the
  full 40 ms before anything happened. Now the first tick of a burst applies
  immediately and the 40 ms timer only batches ticks that arrive during the
  trailing window (no-op if none do); no tick is ever lost. Combined with the
  `--zoom` removal — which drops a root-level custom-property write (a full
  document style invalidation) from *every* zoom step — this is the zoom-latency
  win. (WebKit reflow remains the measured floor; no other speculative perf.)
- **Native zoom survives reload**, so the load-finished handler no longer
  re-applies geometric zoom (only text zoom's `--font-size`, which *is* lost on
  reload). Verified: `zoom_level` is a WebView property, and the live-reload e2e
  now zooms in a narrow window and asserts the CSS viewport stays collapsed
  across the reload.
- **One demo.** `docs/demo.md` (the richer 11-diagram rendering showcase) is now
  the single `demo/demo.md`, with the run command + image path fixed, the
  zathura driving hint expanded (Tab/TOC, f/hints, q), and the old demo's
  unknown-language-fence coverage folded in. The duplicate `Notes` headings
  (anchor disambiguation) are preserved. Old `docs/demo.md` deleted.

e2e: `narrow_viewport_zoom_reflows_without_page_overflow` gains an assertion that
at zoom 1 the diagram width exceeds the narrow viewport (overflow inside its
box); device-growth assertion unchanged. New `ctrl_wheel_zoom_anchors_with_cursor_near_bottom`.
108 unit + e2e.

Next: user feel-test on real GPU (intrinsic diagrams, cursor anchor, leading-edge
snappiness).

## 2026-07-06 — v0.2.1: zoom mechanics reworked — reflow, cursor anchor, coalescing

User feedback on v0.2.0: scrolling fixed, but zoom felt janky, should zoom
towards the cursor, and should *reflow* the text — no horizontal page scroll
after zooming. That reverses the reflow-free design from earlier today, so
D5a was rewritten rather than patched (the original requirements it served —
diagrams must really zoom, position must not drift — still hold and are now
met by construction instead of by rigidity):

- **Text reflows**: the column re-fits the viewport again; the page never
  scrolls horizontally (e2e-asserted: `doc_scroll_width ≤ viewport_width` at
  every zoom × width combination). A pre-existing overflow leak surfaced by
  the new assertion — an unbreakable long-URL link — fixed with
  `overflow-wrap: break-word` on the column.
- **Diagrams keep zooming**: `.mermaid svg` pins its CSS width to the zoom-1
  value (`min(100vw × --zoom − chrome, --content-width − chrome)`; chrome in
  `rem`, invariant under text zoom since `rem` tracks the fixed root font,
  not `--font-size`). Device width scales ∝ zoom — verified empirically over
  zoom {0.7, 1, 1.5, 2} × window {500, 800, 1200}; overflow scrolls inside
  the `.mermaid` box. `.mermaid` padding normalised 1.1em → 1.25rem (0.4 px).
- **Anchored zoom, one mechanism**: capture the element under a probe point +
  its viewport offset, apply the zoom, scroll it back. `Ctrl`+wheel probes
  the cursor (motion-controller-tracked; GTK→CSS coords divide by zoom);
  keys/D-Bus/text zoom probe the viewport top. Race-free by sequencing the
  native `set_zoom_level` inside the capture eval's completion callback.
  `Shell.zoom` is now the source of truth (native level lands async).
- **De-janked**: wheel ticks coalesce into one anchored application per
  ~40 ms (10-tick burst: 10 reflows → 1, settle ~5.5× faster under Xvfb;
  absolute feel needs the user's GPU).

e2e: `narrow_viewport_zoom_does_not_reflow` rewritten as
`narrow_viewport_zoom_reflows_without_page_overflow` (the old invariant is
intentionally dead); new tests for position anchoring (±8 % band), real
synthetic Ctrl+wheel at the pointer (XTEST button 4/5 works under Xvfb), and
burst coalescing. 105 unit + 21 e2e.

Next: user feel-test on real GPU (cursor anchor, jank, 40 ms window).

## 2026-07-06 — v0.2.0: performance investigation — measure, don't guess

User: "startup could be faster, scrolling feels janky." A dedicated
measurement pass (release build, headless Xvfb, medians over runs, ffmpeg
frame capture for what the user actually sees) instead of speculative fixes:

- **Startup ≈ 950–1050 ms is a WebKitGTK floor, not app code.** The Rust
  pipeline renders the full demo (11 mermaid diagrams) in **20 ms**; WebKit
  web-process spawn (253 ms) + one-time engine warmup/layout (436 ms)
  dominate, with a blank window from ~290 ms until content pops. Every
  surgical fix was tested and disproven (pre-warm, load-before-present —
  250 ms *worse*, hwaccel toggles, a11y off, font trims: all ±0). This is
  DESIGN.md D2's documented risk materializing. Real levers are
  architectural and deferred: a daemon/window-reuse mode over the existing
  D-Bus seam (a warm process loads in 35 ms), or D2's egui escape hatch.
- **Scroll jank = smooth scrolling × SVG compositing.** Headless scrolling
  is mechanically flawless (zero lost distance over 60-key storms; the
  per-key status JS round-trip is 0.28 ms — debouncing would be pointless).
  But `enable_smooth_scrolling(true)` makes WebKit animate every wheel tick
  (~100 ms, 4× the composited frames for the same distance). **Applied:**
  smooth scrolling off + explicit `behavior:'instant'` in the scroll JS —
  zathura semantics, and a repeated `j` can never restart an in-flight
  animation. Feel needs confirming on the real GPU (Xvfb has none), along
  with two user-side experiments: `WEBKIT_DISABLE_DMABUF_RENDERER=1` and
  touchpad inertia through the capture-phase scroll controller.
- **Rendering needs no work in release.** Syntax set/theme already
  OnceLock-cached; live reload 57–78 ms end-to-end. Debug builds were
  10–20× slower in the pipeline: **applied** `[profile.dev.package."*"]
  opt-level = 2` (deps optimized once, the crate itself stays fast to
  rebuild). Disproven-and-not-built: status-bar debounce, mermaid
  content-hash cache, syntax-set pre-warm thread.

## 2026-07-06 — v0.2.0: milestone M2 — TOC, hints, command line, marks, persistence

M2 complete, split core-first then shell, both halves by Opus subagents
against a pinned contract; 105 unit + 18 e2e tests, clippy/fmt clean.

Core (pure, unit-tested): `command.rs` (`:` parse + completion; path
completion delegated to the shell via `Completions::Path`), `jumplist.rs`
(vim semantics, cap 100), `marks.rs` (char registers, position+zoom),
`history.rs` (per-file state, TOML array-of-tables for lossless LRU
round-trips, cap 500), keymap char-argument bindings (`m`/`'` capture the
next key as a typed argument — no stringly dispatch), `Mode::Toc` default
table, runtime `Options::set` returning a typed `SetEffect`
(Rerender/Recolor/None), comrak GFM alerts (verified against vendored
source: `extension.alerts`, `.markdown-alert-<kind>` classes) styled via
`--alert-*` accents + `color-mix` tints, and `extra_css` emission for user
themes.

Shell: TOC mode as a `gtk::Stack` page (collapsible outline tree, dispatcher
driven, counts work); `f`/`F` link hints (overlay JS labels visible links,
posts `label\thref` back; shell-local hint input state, *not* a keymap
mode); navigation policy that denies everything except our programmatic
loads — fragment clicks scroll in-place (jumplist push), local `.md` links
open in-window and re-point the watcher, anything else goes to the system
handler (the reader itself stays offline); `:` command line with typed
prompts, Tab completion incl. real filesystem completion; quickmarks +
jumplist wired through async scroll queries; per-file scroll/zoom/text-zoom
persistence at `$XDG_DATA_HOME/jumanji/history.toml` (restored on open,
flushed synchronously on close — two RefCell-reentrancy bugs found by the
new e2e tests and fixed); user CSS themes hot-swapped by a second directory
watcher; `GetState.mode` now truthful (normal/toc/hint/command/search).
The e2e harness gained private `XDG_DATA_HOME` isolation and a
clean-quit + relaunch flow to prove persistence.

Deliberately skipped: window-geometry persistence (core history stores
per-file entries only; a second format wasn't worth it), mouse-click e2e for
fragments (hint-follow exercises the identical routing deterministically).

Next: M3 — editor sync (D-Bus forward/reverse), external fence renderers,
math, stdin streaming; decide on the AUR publish.

## 2026-07-06 — Arch/AUR packaging

Added real Arch Linux packaging so jumanji installs and upgrades like any
other system package instead of living in `~/.local/bin`.

- `resources/jumanji.desktop`: standard desktop entry (`Exec=jumanji %f`,
  resolved via `$PATH` — not a hardcoded install path — since the system
  package puts the binary on `$PATH`), registers as a `text/markdown` /
  `text/x-markdown` handler.
- `resources/config.example.toml`: every `[options]` key documented at its
  built-in default, cross-checked against `RawOptions`' serde renames in
  `src/core/config.rs` rather than guessed from the README, plus a couple of
  commented `[keys.normal]` remap examples.
- `packaging/aur/PKGBUILD` + generated `.SRCINFO`: sources the GitHub release
  tarball for the tagged version, `cargo fetch --locked` in `prepare()`,
  `cargo build --frozen --release` in `build()`, installs the binary, desktop
  file, example config, LICENSE, and README.
- **Real build hazard found and fixed**: a clean `makepkg -f` reliably failed
  to link — `undefined symbol: onig_new` and friends from `onig_sys` (pulled
  in by syntect). Root cause: Arch's default `CFLAGS` carries `-flto=auto`,
  and `onig_sys` compiles bundled oniguruma C sources via the `cc` crate
  using that `$CFLAGS`; the resulting objects are GCC-only LTO bitcode that
  rustc's default `lld` linker can't resolve. Fixed with
  `CFLAGS+=' -ffat-lto-objects -w'` in `build()` — same fix the official
  `bat` package uses for the identical syntect+onig combination. A first
  build succeeding only after a second incremental rebuild would have been
  an easy trap (looks like a flaky race; it's actually deterministic and
  CFLAGS-dependent) — worth remembering for any future dependency that
  vendors C sources.
- Verified end-to-end: `makepkg -f` in a scratch copy produces
  `jumanji-0.1.1-1-x86_64.pkg.tar.zst` containing `/usr/bin/jumanji`
  (dynamically linked, stripped, executable), the desktop file, example
  config, and LICENSE. Not installed (no `pacman -U`) and not pushed to the
  AUR — the PKGBUILD currently points at the already-tagged `v0.1.1` GitHub
  release tarball, which predates `resources/` and `packaging/`, so
  packaging from the public tarball won't have the desktop file/config until
  a new tag (e.g. `v0.1.2`) is cut that includes them.

Next: cut a release that includes `resources/` and `packaging/`, then
publish to the AUR.

## 2026-07-06 — reflow-free geometric zoom (narrow-viewport diagram bug)

User-reported: mermaid diagrams didn't zoom when the window was narrower than
`page-width` (they did on wide windows), and zooming on a narrow viewport
drifted the reading position. One root cause: the column was sized
`max-width: var(--content-width)`, so on a narrow window its width tracked the
viewport — and webkit zoom *shrinks* the CSS viewport, so the column reflowed
to re-fit and `max-width: 100%` re-fit the SVGs. Net visual change: zero.

Fix (one rule): the shell mirrors `zoom_level` into a `--zoom` custom property
(re-applied after each load, like `--font-size`), and the stylesheet sizes the
column `width: min(var(--content-width), calc(100% * var(--zoom, 1)))`. The
layout width in CSS px is now invariant under zoom → no reflow → position
stays put, and content overflows the window edge instead of re-fitting
(pan with `h`/`l`) — zathura semantics. DESIGN.md D5a updated.

Testability: `GetState` now reports `content_width` (the column's layout width,
CSS px); a new e2e test narrows the window to 500 px, zooms ×1.5, and asserts
width invariance + real device-px growth. Asserts poll (the `--zoom` set is an
async JS eval) and the baseline waits for two stable readings after resize.

Next: M2 features, startup/scroll performance.

## 2026-07-06 — v0.1.1: config format bug — `[options]` was silently ignored

Found while verifying the installed release: `default-recolor = true` had no
effect. The parser expected option keys at the TOML **top level**, while the
README/DESIGN (and the user's config) put them in an `[options]` table — and
serde silently ignored the unknown `options` field, so the whole table was
swallowed with no error. The "fonts worked" evidence was a red herring: the
stylesheet defaults happen to match the configured fonts.

- Implementation now matches the documented format: `[options]` +
  `[keys.<mode>]`.
- `deny_unknown_fields` on every raw config struct: a misplaced or misspelled
  key now errors loudly (still non-fatal — stderr + defaults). Regression test
  asserts the old top-level format errors.
- e2e isolation hole closed: the harness inherited `$HOME`, so tests read the
  developer's real `~/.config/jumanji/config.toml`; the app child now gets a
  private empty `XDG_CONFIG_HOME`.

Released as **v0.1.1** (v0.1.0 shipped with the bug).

## 2026-07-06 — v0.1.0: `+`/`-` back to geometric zoom, anchored text zoom

User feedback after trying the two-axis zoom: `+`/`-` should do geometric
zoom (zathura muscle memory), and text zoom made the viewport jump — reflow
moves content, so a fixed pixel offset lands somewhere else in the document.

- Defaults swapped: `+`/`-` → geometric (`zoom in`/`zoom out`); text zoom is
  `Ctrl+Shift+wheel` / config-only.
- Text zoom now anchors the reading position: capture the element at the top
  of the viewport (probing a few points down the content column's center,
  skipping body/main containers), apply the font-size change, then
  `scrollIntoView` the captured element. No-op at the very top.
- Tagged **v0.1.0**; release build installed to `~/.local/bin/jumanji`,
  registered as the `xdg-open` handler for `text/markdown`.

## 2026-07-06 — Feature batch: two-axis zoom, copy-on-select, fonts, dark hardening

Five-feature batch. **54 core + 10 e2e = 64 tests, clippy `-D warnings` clean,
fmt clean.** Manually smoke-tested under Xvfb (copy-on-select, Ctrl+wheel and
Ctrl+Shift+wheel zoom, dark-first-paint).

- **Diagram-zoom diagnosis (done first, empirically).** Question: does webkit
  `zoom_level` scale mermaid SVGs? merman emits `<svg width="100%"
  style="max-width:<intrinsic>px" viewBox=…>`. Measured a diagram's
  `getBoundingClientRect` in a real WebView at zoom 1.0 vs 2.0 against the actual
  stylesheet: the svg's **layout** px stays constant (111.9) across zoom while
  the CSS viewport halves — i.e. it occupies 35 % → 70 % of the viewport from
  1.0× → 2.0×. **Conclusion: geometric zoom already scales diagrams correctly**,
  because `zoom-text-only` defaults off (full-page zoom scales the px unit
  itself, inline `max-width:<px>` included). No CSS fix needed — and a
  `max-width:100% !important` override was tested and *rejected* (it stretches
  small diagrams to fill and breaks proportional scaling).
- **Two-axis zoom.** `Action` split: `ZoomIn`/`ZoomOut` = geometric (webkit
  `zoom_level`), new `TextZoomIn`/`TextZoomOut` = the `--font-size` CSS var on
  `<html>` (reflow, no geometry change, clamped 8 px…3× base), `ZoomReset` resets
  both. Defaults: `+`/`-` → text zoom, `=` → reset both; geometric has no default
  key (config `zoom in`/`zoom out` — zathura spelling — and `Ctrl`+wheel).
  `Ctrl`+wheel = geometric, `Ctrl`+`Shift`+wheel = text; plain wheel scrolls
  untouched. Statusbar shows `150%/120%T` when either axis ≠ 100 %. `GetState`
  gains `text_zoom`.
- **Copy-on-select (zathura parity).** `WebView` now built with a
  `UserContentManager`; an injected user-script posts the debounced (~200 ms),
  non-empty selection to a `selection` message handler; Rust writes it to the
  primary or clipboard selection per new `selection-clipboard` option (default
  `primary`). Empty selections post nothing.
- **Font config.** New `font-body`/`font-mono`/`font-size` options thread into
  the pipeline and emit CSS-escaped, quoted `--font-*` overrides in the generated
  `:root{…}` block (the stylesheet already consumed these vars). `font-size` is
  the text-zoom base.
- **Reload/dark hardening (flicker follow-up).** `View` tracks desired dark state
  internally; `load_document` pre-applies `class="dark"` on `<html>` so reloads
  and `default-recolor = true` starts paint dark from the first frame, and the
  WebView's native background color switches with the theme (white / `#1a1a1a`)
  so unpainted regions never flash.

**Deviation from brief:** the Ctrl+wheel controller is attached to the
**toplevel window** (capture phase), not the WebView. A capture-phase controller
on the WebView never receives the scroll events (verified: 0 events on the
webview, fires on the window) — the window+capture placement is the same
architectural guarantee the key controller already relies on (DESIGN D4).

Copy-on-select is not e2e'd (a real selection drag under Xvfb is flaky); the
clipboard-target parsing is unit-tested and the write path is a thin
`Clipboard::set_text`. Wheel zoom is likewise verified manually, not in the
suite (`xdotool click 4/5` only delivers scroll pointer-based, never via
`--window`).

**Next:** M2 — TOC mode, `:` commands, link hints.

## 2026-07-06 — Flicker root-caused: self-sustaining reload loop

User-reported "flicker after scrolling" reproduced headlessly (Xvfb + 30 fps
ffmpeg frame capture + per-frame brightness analysis): a sustained ~4 Hz
light/dark oscillation. Root cause: `watch.rs` filtered file events by *path*
only, so `Access` (read) events counted as changes — and the reload handler
itself reads the file, so **one external read of the document started an
infinite reload loop** (read → Access event → debounce 150 ms → poll 120 ms →
reload → read → …). Every cycle reset scroll and repainted; in dark mode each
fresh load painted light before recolor re-applied, hence the strobe.

Fix: filter to content-mutating event kinds (`Create`/`Modify`/`Remove`).
Verified with the same frame harness under deliberate external reads:
150 frames, brightness stddev 0.003, zero flashes (buggy build: 0.374
oscillation amplitude). Remaining hardening queued: pre-apply the dark class
at load (no light flash on *legitimate* reloads) and set the WebView native
background to the theme color.

Testing method note: GUI verification now runs on Xvfb — never on the live
X session (the earlier live-session testing caused visible window flicker on
the desktop).

## 2026-07-06 — D-Bus state interface + headless e2e harness

Added a per-instance D-Bus service and a real-app e2e test suite. **53/53 tests
(46 core + 7 e2e), clippy `-D warnings` clean, e2e green across repeated runs
(~9.5 s/run under Xvfb).**

- `shell/dbus.rs`: zathura-style per-instance service — owns
  `org.membranepotential.jumanji.PID-<pid>` on the **session** bus, object
  `/org/membranepotential/jumanji`, interface `org.membranepotential.jumanji`.
  Built on `gtk::gio` (`bus_own_name` + `register_object` with introspection
  XML) — **no new deps, no zbus**. Two methods:
  - `GetState() -> (s)` — JSON snapshot (`file`, `scroll_y`, `scroll_percent`,
    `dark`, `zoom`, `mode`, `section`, `toc_len`, `loaded`). Scroll figures are
    queried live from the webview; the reply is completed from the async JS
    callback (`DBusMethodInvocation` finished later) so the main loop never
    blocks.
  - `ExecuteAction(s, u)` — parses via `core::config::parse_action` and runs the
    same `execute()` path the keyboard uses; unknown action → D-Bus error.
  The module is pure transport: the app injects two closures, so `dbus.rs` never
  sees `Shell` and `app.rs` never sees a `Variant`. This is deliberately the M3
  editor-sync (D7) foundation, not test-only. Name-acquisition failure (no
  session bus) logs to stderr and the reader still runs.
- `app.rs`: added a `loaded` flag (set on the first `LoadEvent::Finished`) so
  clients can wait for a driveable window — keys/actions before load are
  no-ops. Wired `serve_dbus`; `_dbus` owner id kept for process lifetime.
- `tests/e2e.rs`: spins up a private `Xvfb` + private `dbus-daemon` per test,
  launches the real binary on `demo/demo.md`, waits for `loaded`, injects real
  GTK keys via `xdotool`, asserts on `GetState`. RAII teardown even on panic;
  serialized behind a mutex (concurrent WebKit instances are flaky); skips
  cleanly if `Xvfb`/`xdotool`/`dbus-daemon` are absent. Covers j/k, counts,
  gg/G, Ctrl-r, +/=, J/K, and the pure-D-Bus ExecuteAction path.
- **Two Xvfb gotchas found and documented** (`docs/TESTING.md`): with no window
  manager, `xdotool key --window` is dropped unless the window is first given X
  input focus (`windowfocus --sync`; `windowactivate` needs EWMH); and Shift
  must be the explicit `shift+g` form, not the bare `G` keysym. A prior debug
  session's *stale overlapping app processes* — not a code bug — were what made
  section state look like it reset; a clean run is deterministic.

**Next:** M2 — TOC mode, `:` commands, link hints; and the reverse D7 direction
(modifier-click → `$EDITOR +line`).

## 2026-07-06 — M1 MVP: it renders, it scrolls, it recolors

Core pipeline and GTK shell implemented (in parallel, by two agents with
disjoint file ownership) and integrated on the first build: **46/46 tests,
clippy `-D warnings` clean.**

- `core/`: comrak (GFM + footnotes + header IDs) → AST passes (mermaid via
  merman → inline SVG, syntect classed highlighting, table wrapping) → complete
  HTML document with embedded CSS. TOC anchors are byte-identical to emitted
  ids (comrak's own `Anchorizer`). Light theme InspiredGitHub, dark Base16
  Ocean Dark under `html.dark`.
- `shell/`: capture-phase `EventControllerKey` → pure `Matcher`
  (counts, `gg`, `<N>G`), actions executed via webkit6 (`scrollBy` JS, zoom
  level, FindController search, `classList.toggle('dark')` recolor), girara
  bar (filename · pending keys · percent), notify-based live reload with
  scroll restore.
- Gotcha found at integration: merman's `render` cargo feature is required
  for `merman::render` to exist (default features are empty).
- Verified live on X11 (screenshots): typography, tables, syntect fences,
  both mermaid diagrams, footnotes, `j`/`G`/`Ctrl-r` all behave; statusbar
  percent honest (queries actual `scrollY`).
- Known gaps: keys are silent no-ops until the initial load finishes
  (sub-second); section tracking (`J`/`K`) steps the TOC list rather than
  following the viewport; ToC mode and `:` commands are M2.

**Next:** headless e2e testing (Xvfb + D-Bus state interface — doubles as the
M3 editor-sync foundation).

## 2026-07-06 — Project inception

**Research.** Three parallel research passes (full write-ups in
[research/](research/)):

1. [Landscape survey](research/01-landscape.md) — no "zathura for markdown"
   exists; inlyne is closest but keyboard-less and mermaid-less; the "missing
   5%" (mermaid, math, callouts) is why users switch tools.
2. [Zathura architecture & UX](research/02-zathura.md) — girara's inputbar/
   statusbar/dispatch design, the zathurarc idioms, the full keybinding table,
   and the SyncTeX editor-pairing pattern.
3. [Rust stack evaluation](research/03-rust-stack.md) — webview vs native,
   the 2026 pure-Rust mermaid breakthrough (merman), parser/highlighter
   comparison.

**Girara-as-framework considered and rejected** (user suggestion, investigated
seriously): girara's GTK parts were stripped upstream in Feb 2026 and absorbed
into zathura as an internal static lib — no installable headers, no Rust
bindings, no introspection. We reimplement the small girara subset in Rust
instead, with zathura's `girara-gtk/` as design reference.

**Architecture decided** (full record in [DESIGN.md](DESIGN.md)):

- Rust · gtk4-rs + system WebKitGTK 6 (webview for typesetting only)
- 100%-Rust content pipeline: comrak (GFM) + syntect/two-face (highlighting)
  + merman (pure-Rust mermaid → inline SVG). **No JavaScript pipeline.**
- Capture-phase GTK key controller → girara-style mode/count dispatch
- TOML config with zathura idioms; notify-based live reload
- License: MIT. Repo: github.com/membranepotential/jumanji

**Next:** cargo scaffold, then parallel implementation of core pipeline and
GTK shell (Opus subagents), integration, first running MVP.
