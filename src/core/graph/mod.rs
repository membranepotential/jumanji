//! The document graph (DESIGN D14): the documents reachable by links from where the
//! reading session started, laid out around the route the reader took.
//!
//! Pure. Three stages, each testable alone:
//!
//! 1. [`scan`] — one document's title and outgoing links, from its markdown.
//! 2. [`build`] — the breadth-first walk from the trail's root that turns the
//!    (cyclic) link graph into a spanning tree, with the trail pinned into it
//!    where a link explains a step. File access is the caller's closure, so the
//!    walk is tested over a map.
//! 3. [`Scene`] — what is on screen for one [`View`] and the reader's
//!    [`Folds`]: the route as a straight spine, everything else packed above
//!    and below it ([`scene`]), written out as inline SVG ([`svg`]).
//!    Deterministic: the same files and the same folds always give the same
//!    picture. The interaction is specified in `docs/graph/interaction.md`.

mod scene;
mod svg;

pub use scene::{Fold, Folds, Handle, Item, ItemKey, Scene, Step, View, reveal};

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Component, Path, PathBuf};

use comrak::nodes::NodeValue;
use comrak::{Arena, parse_document};

use super::frontmatter::{self, Value};
use super::obsidian::{self, RefKind, WikiRef, percent_decode};
use super::pipeline::comrak_options;
use super::textscan;
use super::vault::{Target, VaultIndex};

/// How many nodes the walk places at most. Route nodes are always placed, even
/// past the budget; the panel says how many of a node's links were cut.
pub const NODE_BUDGET: usize = 300;

/// How many bytes of a document the walk reads. Links and titles sit in the
/// text a person wrote; a document larger than this is data, not a hub.
pub const READ_CAP: u64 = 1 << 20;

/// What the walk needs to know about one document: [`scan`]'s result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Frontmatter `title`, else the first `# H1`. `None` falls back to the
    /// file stem at placement.
    pub title: Option<String>,
    /// Outgoing links to markdown documents, in source order, without duplicates.
    /// [`scan`] spells them as the reader does: joined onto the document's
    /// directory with `.` and `..` resolved lexically, as a browser resolves a
    /// relative URL — not canonical. The caller that hands scans to [`build`]
    /// canonicalises them and drops missing files.
    pub links: Vec<PathBuf>,
}

/// Read one document's title and outgoing markdown links.
///
/// Links follow the reader's own rendering and routing (`Controller::on_navigate`):
/// a `%%comment%%` is stripped first, as the reader strips it; a markdown link
/// is a path relative to the document's directory (or a `file://` URI, decoded
/// as the reader decodes one); a wikilink — and an embedded note, which the
/// reader renders as a link-card — resolves through the vault index; and only
/// `.md` / `.markdown` targets count — a directory, an image or a web page is
/// not a node.
pub fn scan(md: &str, source: &Path, index: &VaultIndex) -> Scan {
    let document = references(md, source, index);
    let dir = source.parent().unwrap_or(Path::new(""));
    let mut links: Vec<PathBuf> = Vec::new();
    for reference in document.references {
        let target = match reference.link {
            Link::Markdown { url } => markdown_target(&url, dir),
            Link::Vault {
                target: Target::Note { path, .. },
                ..
            } => Some(path),
            Link::Image { .. } | Link::Vault { .. } => None,
        };
        if let Some(path) = target.map(|t| lexical(&t))
            && is_markdown(&path)
            && !links.contains(&path)
        {
            links.push(path);
        }
    }
    Scan {
        title: document.title,
        links,
    }
}

/// A document's title and every link it makes, in source order: what
/// [`scan`] reads its links from, and what the site publisher walks (D15).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct References {
    /// Frontmatter `title`, else the first `# H1`.
    pub title: Option<String>,
    pub references: Vec<Reference>,
}

/// One link as written, and the 1-based source line it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub line: usize,
    pub link: Link,
}

/// What a link is, with as much resolved as the vault alone can say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// A markdown link `[x](url)`, its URL as written.
    Markdown { url: String },
    /// A markdown image `![x](url)`, its URL as written.
    Image { url: String },
    /// A `[[wikilink]]` or `![[embed]]`: the decoded target as written, and
    /// what the vault index resolves it to.
    Vault { written: String, target: Target },
}

/// Read one document's title and every link it makes, after stripping
/// `%%comments%%` as the reader does.
pub fn references(md: &str, source: &Path, index: &VaultIndex) -> References {
    let arena = Arena::new();
    let root = parse_document(&arena, md, &comrak_options());
    textscan::strip_comments(&arena, root);
    let vault = |reference: WikiRef, written: String| Link::Vault {
        target: index.resolve(&reference, source),
        written,
    };

    let mut front_title = None;
    let mut h1 = None;
    let mut references = Vec::new();
    for node in root.descendants() {
        let line = node.data.borrow().sourcepos.start.line;
        let link = match &node.data.borrow().value {
            NodeValue::FrontMatter(block) => {
                front_title = title_property(block);
                None
            }
            NodeValue::Heading(h) if h.level == 1 && h1.is_none() => {
                h1 = Some(node.collect_text());
                None
            }
            NodeValue::Link(link) => Some(Link::Markdown {
                url: link.url.clone(),
            }),
            NodeValue::Image(link) => Some(Link::Image {
                url: link.url.clone(),
            }),
            NodeValue::WikiLink(link) => {
                let written = percent_decode(&link.url);
                Some(vault(obsidian::parse(&written, RefKind::Link), written))
            }
            _ => None,
        };
        references.extend(link.map(|link| Reference { line, link }));
        // `![[…]]` stays literal text in the AST: the embeds a text run holds.
        references.extend(textscan::embeds_at(node).into_iter().map(|reference| {
            let written = reference.note.clone().unwrap_or_default();
            Reference {
                line,
                link: vault(reference, written),
            }
        }));
    }
    let title = front_title
        .or(h1)
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    References { title, references }
}

/// The frontmatter `title`, if it is a plain non-empty value.
pub(crate) fn title_property(block: &str) -> Option<String> {
    frontmatter::parse(block)
        .into_iter()
        .find(|p| p.key.eq_ignore_ascii_case("title"))
        .and_then(|p| match p.value {
            Value::Scalar(s) if !s.trim().is_empty() => Some(s),
            _ => None,
        })
}

/// The file a markdown link's `url` names, or `None` for a web link, a
/// same-document fragment or anything else that is not a local path.
pub(crate) fn markdown_target(url: &str, dir: &Path) -> Option<PathBuf> {
    let url = url.split(['#', '?']).next().unwrap_or("");
    if url.is_empty() {
        return None;
    }
    if let Some(path) = obsidian::file_uri_to_path(url) {
        return Some(path);
    }
    if has_scheme(url) {
        return None;
    }
    let path = PathBuf::from(percent_decode(url));
    Some(if path.is_absolute() {
        path
    } else {
        dir.join(path)
    })
}

/// Whether `url` starts with a URI scheme (`https:`, `mailto:`). A single
/// letter before the colon is not one — that is a Windows drive, never a
/// scheme anyone links with.
pub(crate) fn has_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// `path` with `.` and `..` resolved lexically, without asking the
/// filesystem: `/v/docs/../b.md` is `/v/b.md` even when `docs` is a symlink.
/// That is how the page resolves a relative link, so it is the spelling the
/// reader opens.
pub(crate) fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                // Above the root is the root.
                Some(Component::RootDir | Component::Prefix(_)) => {}
                Some(Component::CurDir | Component::ParentDir) | None => out.push(part),
            },
            _ => out.push(part),
        }
    }
    out
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

// ---------------------------------------------------------------------------
// The walk
// ---------------------------------------------------------------------------

/// How a node hangs under its parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// The parent links to the node.
    Link,
    /// No link explains the edge: a route node the walk could not reach, hung
    /// under the node the reader came from.
    Jump,
}

/// A node's place in the tree: its parent's index and the kind of edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent {
    pub index: usize,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub path: PathBuf,
    pub title: String,
    /// `None` only for the root, index 0.
    pub parent: Option<Parent>,
    pub children: Vec<usize>,
    /// Link distance from the root along the tree.
    pub depth: usize,
    /// Links cut by [`NODE_BUDGET`]. Every other link is in `targets`.
    pub hidden: usize,
    /// Every placed node this node links to, in source order — its tree
    /// children and the cross-links the tree does not draw. The links view
    /// fans these out; the tree view highlights them for the selected node.
    pub targets: Vec<usize>,
}

/// The document tree: node 0 is the root, and `route` indexes the trail from
/// the root to the current document.
#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    nodes: Vec<Node>,
    route: Vec<usize>,
}

/// Build the tree for `trail` (root first, current document last; paths in
/// the same canonical form `read` returns links in). `None` for an empty trail.
///
/// `read` is called at most once per document and must return links already
/// canonical and existing (see [`Scan::links`]).
pub fn build(trail: &[PathBuf], budget: usize, read: impl FnMut(&Path) -> Scan) -> Option<Graph> {
    let route = loop_free(trail);
    let root = route.first()?.clone();
    let mut walk = Walk {
        read,
        scans: HashMap::new(),
        nodes: Vec::new(),
        index: HashMap::new(),
        on_route: route.iter().cloned().collect(),
        budget,
    };

    let first = walk.place(root, None);
    walk.expand(first);
    // Route nodes the walk could not reach hang under the node the reader
    // came from — in trail order, so that predecessor is always placed.
    for pair in route.windows(2) {
        if walk.index.contains_key(&pair[1]) {
            continue;
        }
        let from = walk.index[&pair[0]];
        let kind = if walk.scan(&pair[0]).links.contains(&pair[1]) {
            EdgeKind::Link
        } else {
            EdgeKind::Jump
        };
        let placed = walk.place(pair[1].clone(), Some(Parent { index: from, kind }));
        walk.expand(placed);
    }

    // Pin the route where a link explains a step: a node the reader reached by
    // following a link hangs under the node they followed it from, taking its
    // subtree along. Done on the finished tree rather than during the walk, so
    // a pin can never make a node unreachable — and one that would make a node
    // its own ancestor (the reader went back up a chain) is simply skipped.
    for pair in route.windows(2) {
        let (from, to) = (walk.index[&pair[0]], walk.index[&pair[1]]);
        let linked = walk.scan(&pair[0]).links.contains(&pair[1]);
        if linked && walk.nodes[to].parent.map(|p| p.index) != Some(from) {
            walk.reparent(to, from);
        }
    }
    walk.assign_depths();

    // Every placed node was expanded, so its links are in hand.
    for node in &mut walk.nodes {
        node.targets = walk.scans[&node.path]
            .links
            .iter()
            .filter_map(|link| walk.index.get(link).copied())
            .collect();
    }
    let route = route.iter().map(|p| walk.index[p]).collect();
    Some(Graph {
        nodes: walk.nodes,
        route,
    })
}

/// Cut every revisit back to the first visit, so the route is a path:
/// `A > B > C > B` is `A > B`.
fn loop_free(trail: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for doc in trail {
        match out.iter().position(|d| d == doc) {
            Some(i) => out.truncate(i + 1),
            None => out.push(doc.clone()),
        }
    }
    out
}

struct Walk<R> {
    read: R,
    scans: HashMap<PathBuf, Scan>,
    nodes: Vec<Node>,
    index: HashMap<PathBuf, usize>,
    on_route: HashSet<PathBuf>,
    budget: usize,
}

impl<R: FnMut(&Path) -> Scan> Walk<R> {
    fn scan(&mut self, path: &Path) -> &Scan {
        if !self.scans.contains_key(path) {
            let scan = (self.read)(path);
            self.scans.insert(path.to_path_buf(), scan);
        }
        &self.scans[path]
    }

    fn place(&mut self, path: PathBuf, parent: Option<Parent>) -> usize {
        let title = self
            .scan(&path)
            .title
            .clone()
            .unwrap_or_else(|| stem(&path));
        let at = self.nodes.len();
        let depth = parent.map_or(0, |p| self.nodes[p.index].depth + 1);
        if let Some(p) = parent {
            self.nodes[p.index].children.push(at);
        }
        self.index.insert(path.clone(), at);
        self.nodes.push(Node {
            path,
            title,
            parent,
            children: Vec::new(),
            depth,
            hidden: 0,
            targets: Vec::new(),
        });
        at
    }

    /// Breadth-first from `start`: each unplaced link target becomes a child of
    /// the first node that reaches it.
    fn expand(&mut self, start: usize) {
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            let path = self.nodes[at].path.clone();
            let links = self.scan(&path).links.clone();
            for target in links {
                if self.index.contains_key(&target) {
                    continue;
                }
                if self.nodes.len() >= self.budget && !self.on_route.contains(&target) {
                    self.nodes[at].hidden += 1;
                    continue;
                }
                let child = self.place(
                    target,
                    Some(Parent {
                        index: at,
                        kind: EdgeKind::Link,
                    }),
                );
                queue.push_back(child);
            }
        }
    }
}

impl<R: FnMut(&Path) -> Scan> Walk<R> {
    /// Move `node` (with its subtree) under `parent`, in `parent`'s link order.
    /// A no-op when `node` is `parent` or one of its ancestors.
    fn reparent(&mut self, node: usize, parent: usize) {
        let mut at = Some(parent);
        while let Some(i) = at {
            if i == node {
                return;
            }
            at = self.nodes[i].parent.map(|p| p.index);
        }
        if let Some(old) = self.nodes[node].parent {
            self.nodes[old.index].children.retain(|&c| c != node);
        }
        self.nodes[node].parent = Some(Parent {
            index: parent,
            kind: EdgeKind::Link,
        });
        let links = &self.scans[&self.nodes[parent].path].links;
        let rank = |i: usize| {
            links
                .iter()
                .position(|l| *l == self.nodes[i].path)
                .unwrap_or(usize::MAX)
        };
        let children = &self.nodes[parent].children;
        let slot = children
            .iter()
            .position(|&c| rank(c) > rank(node))
            .unwrap_or(children.len());
        self.nodes[parent].children.insert(slot, node);
    }

    /// Depths from the root down, after re-parenting moved subtrees.
    fn assign_depths(&mut self) {
        let mut stack = vec![(0usize, 0usize)];
        while let Some((at, depth)) = stack.pop() {
            self.nodes[at].depth = depth;
            stack.extend(self.nodes[at].children.iter().map(|&c| (c, depth + 1)));
        }
    }
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

impl Graph {
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn node(&self, index: usize) -> &Node {
        &self.nodes[index]
    }

    /// Node indices from the root to the current document.
    pub fn route(&self) -> &[usize] {
        &self.route
    }

    /// The node of the document being read: the end of the route.
    pub fn current(&self) -> usize {
        *self.route.last().expect("a graph has at least its root")
    }
}

/// `path` as the reader should see it: relative to `base` when inside it.
pub fn display_path(path: &Path, base: &Path) -> String {
    path.strip_prefix(base)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn p(s: &str) -> PathBuf {
        PathBuf::from(format!("/v/{s}.md"))
    }

    /// A reader over a fixed link table: `("a", &["b", "c"])` means `a.md`
    /// links to `b.md` then `c.md`.
    pub(super) fn table(links: &[(&str, &[&str])]) -> impl FnMut(&Path) -> Scan + use<> {
        let map: HashMap<PathBuf, Scan> = links
            .iter()
            .map(|(from, to)| {
                (
                    p(from),
                    Scan {
                        title: None,
                        links: to.iter().map(|t| p(t)).collect(),
                    },
                )
            })
            .collect();
        move |path| map.get(path).cloned().unwrap_or_default()
    }

    fn titles(g: &Graph, of: &[usize]) -> Vec<String> {
        of.iter().map(|&i| g.node(i).title.clone()).collect()
    }

    fn parent_of(g: &Graph, name: &str) -> Option<(String, EdgeKind)> {
        let node = g.nodes().iter().find(|n| n.title == name)?;
        node.parent.map(|p| (g.node(p.index).title.clone(), p.kind))
    }

    #[test]
    fn a_node_hangs_under_the_first_node_that_reaches_it() {
        let read = table(&[("a", &["b", "c"]), ("b", &["c", "d"]), ("c", &["a", "d"])]);
        let g = build(&[p("a")], NODE_BUDGET, read).unwrap();
        assert_eq!(titles(&g, &g.node(0).children), ["b", "c"]);
        assert_eq!(parent_of(&g, "d"), Some(("b".into(), EdgeKind::Link)));
        assert_eq!(g.nodes().len(), 4, "a cycle back to the root adds nothing");
        let c = g.nodes().iter().position(|n| n.title == "c").unwrap();
        assert_eq!(
            titles(&g, &g.node(c).targets),
            ["a", "d"],
            "cross-links are kept"
        );
        assert_eq!(g.node(0).targets.len(), 2);
    }

    #[test]
    fn a_followed_link_pins_the_node_a_layer_deeper() {
        // a links to c directly, but the reader went a → b → c.
        let read = table(&[("a", &["b", "c"]), ("b", &["c"])]);
        let g = build(&[p("a"), p("b"), p("c")], NODE_BUDGET, read).unwrap();
        assert_eq!(parent_of(&g, "c"), Some(("b".into(), EdgeKind::Link)));
        assert_eq!(titles(&g, g.route()), ["a", "b", "c"]);
        assert_eq!(g.node(g.current()).title, "c");
    }

    #[test]
    fn a_pin_never_makes_a_node_its_own_ancestor() {
        // x → b → a, and a links back to b. The reader jumped x ⇢ a (from the
        // graph), then followed a → b: pinning b under a would need a under b.
        let read = table(&[("x", &["b"]), ("b", &["a"]), ("a", &["b"])]);
        let g = build(&[p("x"), p("a"), p("b")], NODE_BUDGET, read).unwrap();
        assert_eq!(parent_of(&g, "b"), Some(("x".into(), EdgeKind::Link)));
        assert_eq!(parent_of(&g, "a"), Some(("b".into(), EdgeKind::Link)));
    }

    #[test]
    fn a_moved_subtree_keeps_its_depths_and_link_order() {
        // a → [b, c], b → [d, c], c → [e]. The reader went a → b → c.
        let read = table(&[("a", &["b", "c"]), ("b", &["d", "c"]), ("c", &["e"])]);
        let g = build(&[p("a"), p("b"), p("c")], NODE_BUDGET, read).unwrap();
        let b = g.nodes().iter().position(|n| n.title == "b").unwrap();
        assert_eq!(titles(&g, &g.node(b).children), ["d", "c"]);
        let e = g.nodes().iter().find(|n| n.title == "e").unwrap();
        assert_eq!(e.depth, 3);
    }

    #[test]
    fn a_jump_no_link_explains_leaves_the_tree_alone() {
        // The reader jumped from c to b (say, from the graph); c does not link b.
        let read = table(&[("a", &["b", "c"])]);
        let g = build(&[p("a"), p("c"), p("b")], NODE_BUDGET, read).unwrap();
        assert_eq!(parent_of(&g, "b"), Some(("a".into(), EdgeKind::Link)));
    }

    #[test]
    fn an_unreachable_route_node_hangs_under_where_the_reader_came_from() {
        let read = table(&[("a", &["b"])]);
        let g = build(&[p("a"), p("b"), p("z")], NODE_BUDGET, read).unwrap();
        assert_eq!(parent_of(&g, "z"), Some(("b".into(), EdgeKind::Jump)));
        assert_eq!(g.node(g.current()).depth, 2);
    }

    #[test]
    fn a_revisit_cuts_the_route_back() {
        let trail = [p("a"), p("b"), p("c"), p("b")];
        assert_eq!(loop_free(&trail), [p("a"), p("b")]);
    }

    #[test]
    fn the_budget_cuts_links_but_never_the_route() {
        let read = table(&[("a", &["b", "c", "d", "e"])]);
        let g = build(&[p("a"), p("e")], 3, read).unwrap();
        assert_eq!(titles(&g, &g.node(0).children), ["b", "c", "e"]);
        assert_eq!(g.node(0).hidden, 1);
    }

    #[test]
    fn scan_reads_markdown_links_relative_to_the_document() {
        let md = "# Guide\n\n[a](./sub/a.md) [b](../b.markdown#part) [web](https://x.org/c.md) \
                  [pic](img.png) [self](#top) [dup](sub/a.md) [dir](sub/)\n";
        let scanned = scan(
            md,
            Path::new("/v/docs/guide.md"),
            &VaultIndex::build(PathBuf::from("/v"), Vec::new()),
        );
        assert_eq!(scanned.title.as_deref(), Some("Guide"));
        assert_eq!(
            scanned.links,
            [
                PathBuf::from("/v/docs/sub/a.md"),
                PathBuf::from("/v/b.markdown"),
            ],
            "spelled as the page resolves them; `sub/a.md` is `./sub/a.md` again"
        );
    }

    #[test]
    fn scan_resolves_wikilinks_through_the_vault() {
        let index = VaultIndex::build(
            PathBuf::from("/v"),
            vec![super::super::vault::Entry {
                rel_path: PathBuf::from("notes/Other.md"),
                aliases: Vec::new(),
            }],
        );
        let scanned = scan(
            "see [[Other]] and [[Missing]]",
            Path::new("/v/a.md"),
            &index,
        );
        assert_eq!(scanned.links, [PathBuf::from("/v/notes/Other.md")]);
        assert_eq!(scanned.title, None);
    }

    fn vault_of(notes: &[&str]) -> VaultIndex {
        VaultIndex::build(
            PathBuf::from("/v"),
            notes
                .iter()
                .map(|n| super::super::vault::Entry {
                    rel_path: PathBuf::from(n),
                    aliases: Vec::new(),
                })
                .collect(),
        )
    }

    #[test]
    fn an_embedded_note_is_a_link_in_source_order() {
        // The reader renders `![[Note]]` as a link-card; an embedded image is
        // not a document.
        let index = vault_of(&["A.md", "B.md", "C.md", "pic.png"]);
        let md = "[[A]] then ![[B]] and ![[pic.png]]\n\n![[C#Part]] [[A]]\n";
        let scanned = scan(md, Path::new("/v/doc.md"), &index);
        assert_eq!(
            scanned.links,
            ["/v/A.md", "/v/B.md", "/v/C.md"].map(PathBuf::from)
        );
    }

    #[test]
    fn links_inside_comments_do_not_count() {
        // What the reader strips (`textscan::strip_comments`): an inline
        // comment within one text run, and the block form.
        let index = vault_of(&["A.md", "B.md", "C.md"]);
        let md = "Keep [[A]] %%not ![[B]]%%\n\n%%\n\n[[C]] [c](C.md)\n\n%%\n";
        let scanned = scan(md, Path::new("/v/doc.md"), &index);
        assert_eq!(scanned.links, [PathBuf::from("/v/A.md")]);
    }

    #[test]
    fn a_file_uri_link_is_read_as_the_reader_reads_it() {
        let md = "[a](file://localhost/w/a%20b.md) [b](file:///w/b.md) [c](file://localhost)\n";
        let scanned = scan(md, Path::new("/v/doc.md"), &vault_of(&[]));
        assert_eq!(scanned.links, ["/w/a b.md", "/w/b.md"].map(PathBuf::from));
    }

    #[test]
    fn a_frontmatter_title_outranks_the_first_heading() {
        let md = "---\ntitle: \"Case 12\"\n---\n# Heading\n";
        let scanned = scan(
            md,
            Path::new("/v/a.md"),
            &VaultIndex::build(PathBuf::from("/v"), Vec::new()),
        );
        assert_eq!(scanned.title.as_deref(), Some("Case 12"));
    }
}
