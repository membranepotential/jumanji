//! `jumanji check`: what in a note would not show as written in the reader.
//!
//! The reader never fails on a document: a formula it cannot typeset, a
//! diagram merman cannot draw and a link to nothing all degrade in place, so
//! the author learns of them only by reading every page. This pass finds
//! them, with the source line, for an author (or an agent) that writes long
//! Markdown. It parses with the reader's own options and asks the reader's own
//! renderers, so it reports exactly what the reader would show; the file
//! system is behind [`Files`], so this module stays pure.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, format_html, parse_document};

use super::diagram::{self, DiagramLook};
use super::graph::{lexical, markdown_target};
use super::math;
use super::obsidian::{self, RefKind, percent_decode};
use super::pipeline::comrak_options;
use super::textscan;
use super::vault::{Target, VaultIndex};

/// One problem, at a 1-based source line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub line: usize,
    pub problem: Problem,
}

/// What would not show as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A formula the reader shows as an "invalid LaTeX math" box.
    Math { error: math::MathError },
    /// A formula that renders, but shows an HTML entity as text (`&nbsp;`).
    EscapedEntity { entity: String },
    /// A mermaid fence the reader shows as "Mermaid render failed".
    Diagram { error: String },
    /// A link or embed that names no file.
    DeadLink { written: String },
    /// A link to a page that has no element with this id.
    MissingAnchor { written: String },
    /// `[[text]](url)`: meant as a link whose text is in brackets, read as a
    /// wikilink followed by plain text (by Obsidian, too). `fix` is the
    /// escaped spelling, when the URL could be read.
    BracketedWikilink {
        written: String,
        fix: Option<String>,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Math { error } => write!(f, "invalid LaTeX math: {error}"),
            Self::EscapedEntity { entity } => {
                write!(f, "math shows the text {entity} (an escaped HTML entity)")
            }
            Self::Diagram { error } => write!(f, "mermaid diagram fails: {error}"),
            Self::DeadLink { written } => write!(f, "dead link: {written}"),
            Self::MissingAnchor { written } => {
                write!(f, "link to a missing anchor: {written}")
            }
            Self::BracketedWikilink { written, fix } => {
                write!(f, "[[{written}]] followed by ( is a wikilink, not a link")?;
                match fix {
                    Some(fix) => write!(f, "; write {fix}"),
                    None => write!(f, "; escape the inner brackets: [\\[…\\]](…)"),
                }
            }
        }
    }
}

/// The element ids a page has: heading slugs, footnotes, block ids and any
/// `id` in raw HTML. A link's `#fragment` must name one of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ids(BTreeSet<String>);

impl Ids {
    fn contains(&self, id: &str) -> bool {
        self.0.contains(id)
    }
}

/// The ids of the page the reader makes of `md`. Formatted without the
/// renderers (math, diagrams, highlighting), which add no ids a link can
/// name, so this is cheap enough to run on every linked note.
pub fn ids(md: &str) -> Ids {
    let arena = Arena::new();
    let options = comrak_options();
    let root = parse_document(&arena, md, &options);
    textscan::strip_comments(&arena, root);
    textscan::extract_block_ids(&arena, root);
    let mut html = String::new();
    format_html(root, &options, &mut html).expect("formatting into a String cannot fail");
    let mut ids = BTreeSet::new();
    let mut rest = html.as_str();
    while let Some(at) = rest.find(" id=\"") {
        rest = &rest[at + " id=\"".len()..];
        let Some(end) = rest.find('"') else { break };
        ids.insert(unescape_attribute(&rest[..end]));
        rest = &rest[end..];
    }
    Ids(ids)
}

/// The text of an HTML attribute value as comrak escapes it.
fn unescape_attribute(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

/// What a path is, as far as a link needs to know.
pub enum Lookup<'a> {
    Missing,
    /// A file that is not a note (an image, a PDF): any fragment is the
    /// viewer's, not an anchor.
    File,
    /// A note, with the ids of its page.
    Note(&'a Ids),
}

/// The file system, as the check sees it.
pub trait Files {
    /// What is at `path` (absolute).
    fn lookup(&mut self, path: &Path) -> Lookup<'_>;
}

/// Every problem in the note `md` at `source` (absolute), in source order.
/// `index` is the vault the reader would resolve its wikilinks in; `look` and
/// `rendered_externally` (fence languages a configured command renders,
/// which this check does not run) are the reader's options.
pub fn check(
    md: &str,
    source: &Path,
    index: &VaultIndex,
    look: DiagramLook,
    rendered_externally: &dyn Fn(&str) -> bool,
    files: &mut dyn Files,
) -> Vec<Finding> {
    let own = ids(md);
    let dir = source.parent().unwrap_or(Path::new("/"));
    let arena = Arena::new();
    let root = parse_document(&arena, md, &comrak_options());
    textscan::strip_comments(&arena, root);

    let mut findings = Vec::new();
    for node in root.descendants() {
        let line = line_of(node);
        let mut push = |problem| findings.push(Finding { line, problem });
        match &node.data.borrow().value {
            NodeValue::Math(m) => match math::diagnose(&m.literal, m.display_math) {
                Err(error) => push(Problem::Math { error }),
                Ok(mathml) => {
                    if let Some(entity) = escaped_entity(&mathml) {
                        push(Problem::EscapedEntity { entity });
                    }
                }
            },
            NodeValue::CodeBlock(block)
                if block.fenced
                    && diagram::is_mermaid_fence(&block.info)
                    && !rendered_externally("mermaid") =>
            {
                if let Some(error) = diagram::diagnose(&block.literal, look) {
                    push(Problem::Diagram { error });
                }
            }
            NodeValue::Link(link) | NodeValue::Image(link) => {
                if let Some(problem) = check_url(&link.url, dir, &own, files) {
                    push(problem);
                }
            }
            NodeValue::WikiLink(link) => {
                let written = percent_decode(&link.url);
                if let Some(problem) = bracketed(node, &written) {
                    push(problem);
                    continue;
                }
                let target = index.resolve(&obsidian::parse(&written, RefKind::Link), source);
                if let Some(problem) = check_target(&target, written, source, &own, files) {
                    push(problem);
                }
            }
            _ => {}
        }
        for embed in textscan::embeds_at(node) {
            let written = embed.note.clone().unwrap_or_default();
            let target = index.resolve(&embed, source);
            if let Some(problem) = check_target(&target, written, source, &own, files) {
                findings.push(Finding { line, problem });
            }
        }
    }
    findings
}

/// The node's source line, else its nearest ancestor's (comrak leaves some
/// inline nodes at line 0).
fn line_of<'a>(node: &'a AstNode<'a>) -> usize {
    node.ancestors()
        .map(|n| n.data.borrow().sourcepos.start.line)
        .find(|&line| line > 0)
        .unwrap_or(0)
}

/// The first escaped entity in rendered math (`&amp;nbsp;` shows as
/// "&nbsp;"), as the reader shows it.
fn escaped_entity(mathml: &str) -> Option<String> {
    const ESCAPED: &str = "&amp;";
    let mut rest = mathml;
    while let Some(at) = rest.find(ESCAPED) {
        rest = &rest[at + ESCAPED.len()..];
        let name_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
            .unwrap_or(rest.len());
        if name_len > 0 && rest[name_len..].starts_with(';') {
            return Some(format!("&{};", &rest[..name_len]));
        }
    }
    None
}

/// A markdown link or image URL, written in a note in `dir`.
fn check_url(url: &str, dir: &Path, own: &Ids, files: &mut dyn Files) -> Option<Problem> {
    let fragment = url
        .split_once('#')
        .map(|(_, f)| percent_decode(f))
        .filter(|f| !f.is_empty());
    let Some(path) = markdown_target(url, dir) else {
        // A web link, or a fragment of this page.
        return match fragment {
            Some(id) if url.starts_with('#') && !own.contains(&id) => {
                Some(Problem::MissingAnchor {
                    written: url.to_string(),
                })
            }
            _ => None,
        };
    };
    let written = || url.to_string();
    match files.lookup(&lexical(&path)) {
        Lookup::Missing => Some(Problem::DeadLink { written: written() }),
        Lookup::File => None,
        Lookup::Note(ids) => match fragment {
            Some(id) if !ids.contains(&id) => Some(Problem::MissingAnchor { written: written() }),
            _ => None,
        },
    }
}

/// A wikilink or embed, resolved in the vault.
fn check_target(
    target: &Target,
    written: String,
    source: &Path,
    own: &Ids,
    files: &mut dyn Files,
) -> Option<Problem> {
    match target {
        Target::Unresolved => Some(Problem::DeadLink { written }),
        Target::Asset { .. } | Target::Note { anchor: None, .. } => None,
        Target::Note {
            path,
            anchor: Some(anchor),
        } => {
            let found = if path == source {
                own.contains(anchor)
            } else {
                match files.lookup(path) {
                    Lookup::Note(ids) => ids.contains(anchor),
                    // The index found it a moment ago; a race is not the
                    // author's problem.
                    Lookup::Missing | Lookup::File => true,
                }
            };
            (!found).then_some(Problem::MissingAnchor {
                written: format!("[[{written}]]"),
            })
        }
    }
}

/// `[[text]](url)`: a wikilink directly followed by `(`.
fn bracketed<'a>(node: &'a AstNode<'a>, written: &str) -> Option<Problem> {
    let next = node.next_sibling()?;
    let NodeValue::Text(text) = &next.data.borrow().value else {
        return None;
    };
    let after = text.strip_prefix('(')?;
    let label = node.collect_text();
    let fix = after
        .split_once(')')
        .map(|(url, _)| format!("[\\[{label}\\]]({url})"));
    Some(Problem::BracketedWikilink {
        written: written.to_string(),
        fix,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::*;

    /// An in-memory vault at `/v`: notes with their markdown, other files.
    #[derive(Default)]
    struct Fake {
        notes: HashMap<PathBuf, Ids>,
        others: BTreeSet<PathBuf>,
    }

    impl Fake {
        fn note(mut self, rel: &str, md: &str) -> Self {
            self.notes.insert(Path::new("/v").join(rel), ids(md));
            self
        }
        fn file(mut self, rel: &str) -> Self {
            self.others.insert(Path::new("/v").join(rel));
            self
        }
        fn index(&self) -> VaultIndex {
            let entries = self
                .notes
                .keys()
                .chain(&self.others)
                .map(|p| crate::core::vault::Entry {
                    rel_path: p.strip_prefix("/v").unwrap().to_path_buf(),
                    aliases: Vec::new(),
                })
                .collect();
            VaultIndex::build(PathBuf::from("/v"), entries)
        }
    }

    impl Files for Fake {
        fn lookup(&mut self, path: &Path) -> Lookup<'_> {
            match self.notes.get(path) {
                Some(ids) => Lookup::Note(ids),
                None if self.others.contains(path) => Lookup::File,
                None => Lookup::Missing,
            }
        }
    }

    fn run(md: &str, mut files: Fake) -> Vec<Finding> {
        let index = files.index();
        check(
            md,
            Path::new("/v/note.md"),
            &index,
            DiagramLook::Classic,
            &|_| false,
            &mut files,
        )
    }

    fn problems(md: &str, files: Fake) -> Vec<(usize, String)> {
        run(md, files)
            .into_iter()
            .map(|f| (f.line, f.problem.to_string()))
            .collect()
    }

    #[test]
    fn a_clean_note_has_no_findings() {
        let md = "# Top\n\n## Sources\n\nSee [the list](#sources), [[other#Part]], \
                  [x](other.md#part), ![fig](fig.png) and $x^2$.\n\n\
                  $$a = b \\tag{1}$$\n";
        let files = Fake::default()
            .note("other.md", "# Other\n\n## Part\n")
            .file("fig.png");
        assert_eq!(problems(md, files), vec![]);
    }

    #[test]
    fn broken_math_is_reported_with_its_line_and_reason() {
        let md = "Intro.\n\nThen $\\nosuchcommand$ here.\n\n$$a \\tag{1} \\tag{2}$$\n";
        let found = run(md, Fake::default());
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].line, 3);
        assert!(matches!(
            found[0].problem,
            Problem::Math {
                error: math::MathError::Latex(_)
            }
        ));
        assert_eq!(
            found[1],
            Finding {
                line: 5,
                problem: Problem::Math {
                    error: math::MathError::SecondTag
                }
            }
        );
    }

    #[test]
    fn an_escaped_entity_in_math_output_is_found() {
        assert_eq!(
            escaped_entity("<mtext>&amp;nbsp;</mtext>").as_deref(),
            Some("&nbsp;")
        );
        assert_eq!(
            escaped_entity("<mtext>&amp;#160;</mtext>").as_deref(),
            Some("&#160;")
        );
        assert_eq!(escaped_entity("<mo>&amp;</mo> a &amp; b;"), None);
        assert_eq!(escaped_entity("<mtext>&#160;</mtext>"), None);
    }

    #[test]
    fn a_broken_diagram_is_reported() {
        let md = "Text.\n\n```mermaid\nflowchart LR\n  A --> \n  ]]]\n```\n";
        let found = run(md, Fake::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].line, 3);
        assert!(matches!(found[0].problem, Problem::Diagram { .. }));
    }

    #[test]
    fn a_diagram_a_configured_command_renders_is_not_checked() {
        let md = "```mermaid\nnot a diagram\n```\n";
        let mut files = Fake::default();
        let index = files.index();
        let found = check(
            md,
            Path::new("/v/note.md"),
            &index,
            DiagramLook::Classic,
            &|lang| lang == "mermaid",
            &mut files,
        );
        assert_eq!(found, vec![]);
    }

    #[test]
    fn dead_links_and_missing_anchors_are_reported() {
        let md = "# Top\n\n[a](#nowhere) [b](gone.md) [[Gone]] ![[gone.png]]\n\n\
                  [c](other.md#nope) [[other#Nope]] [[#Nope]]\n";
        let files = Fake::default().note("other.md", "# Other\n");
        assert_eq!(
            problems(md, files),
            vec![
                (3, "link to a missing anchor: #nowhere".to_string()),
                (3, "dead link: gone.md".to_string()),
                (3, "dead link: Gone".to_string()),
                (3, "dead link: gone.png".to_string()),
                (5, "link to a missing anchor: other.md#nope".to_string()),
                (5, "link to a missing anchor: [[other#Nope]]".to_string()),
                (5, "link to a missing anchor: [[#Nope]]".to_string()),
            ]
        );
    }

    #[test]
    fn anchors_count_footnotes_block_ids_and_raw_html_ids() {
        let md = "Text[^n] and a block ^blk\n\n<a id=\"raw\"></a>\n\n\
                  [1](#raw) [2](#fn-n) [[#^blk]]\n\n[^n]: The note.\n";
        assert_eq!(problems(md, Fake::default()), vec![]);
    }

    #[test]
    fn a_wikilink_followed_by_a_parenthesis_is_reported_with_the_fix() {
        let md = "As [[Maekawa's theorem]](#sources) says.\n\n## Sources\n";
        assert_eq!(
            problems(md, Fake::default()),
            vec![(
                1,
                "[[Maekawa's theorem]] followed by ( is a wikilink, not a link; \
                 write [\\[Maekawa's theorem\\]](#sources)"
                    .to_string()
            )]
        );
    }

    #[test]
    fn the_escaped_form_is_a_clean_link() {
        let md = "As [\\[Maekawa's theorem\\]](#sources) says.\n\n## Sources\n";
        assert_eq!(problems(md, Fake::default()), vec![]);
    }

    #[test]
    fn commented_out_problems_are_not_reported() {
        // The block form. An inline `%% … %%` around a wikilink or a formula
        // is not a comment to the reader either (a comment is found within
        // one run of plain text), so the check reports what is inside it.
        let md = "%%\n\n[[Gone]] $\\nosuch$\n\n%%\n\nText.\n";
        assert_eq!(problems(md, Fake::default()), vec![]);
    }

    #[test]
    fn web_links_are_not_checked() {
        let md = "[w](https://example.com/x#y) [m](mailto:a@b.c)\n";
        assert_eq!(problems(md, Fake::default()), vec![]);
    }
}
