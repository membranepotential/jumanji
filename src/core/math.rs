//! LaTeX math (`$inline$`, `$$display$$`, and code-math) -> MathML Core.
//!
//! comrak's math extension (`math_dollars` + `math_code`) yields inline
//! `NodeValue::Math` nodes carrying the raw LaTeX. This pass renders each to
//! MathML with pulldown-latex (a pure-Rust LaTeX -> MathML Core renderer, ~95%
//! KaTeX coverage) and replaces the node with an inline raw-HTML node — the same
//! parse -> mutate -> format shape `diagram.rs` uses for mermaid.
//!
//! WebKitGTK renders MathML Core natively, so no JavaScript is involved; the
//! Latin Modern math fonts and pulldown-latex's stylesheet (both vendored under
//! `assets/math/`) are emitted once into the page head by `pipeline::assemble`,
//! with the fonts inlined as base64 `data:` URIs (jumanji serves no external
//! resources — there is no `app://` scheme and the CSP is `default-src 'none'`).
//!
//! Graceful degradation is a binding convention: a LaTeX render failure — a
//! parser error (pulldown-latex emits an inline `<merror>`), or an unbalanced
//! group/environment (which *panics* inside pulldown-latex's writer) — never
//! crashes and never blanks the page. It degrades to the raw source shown as a
//! code span (inline) or a small error box (display), mirroring `diagram.rs`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

use comrak::nodes::{AstNode, NodeMath, NodeValue};
use pulldown_latex::config::DisplayMode;
use pulldown_latex::{Parser, RenderConfig, Storage, push_mathml};

use super::highlight::escape_html;

/// Which MathML display style a math node renders in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Display {
    /// `$...$` (and code-math): inline, `\int`/`\sum` minimised to the line.
    Inline,
    /// `$$...$$`: block, centred on its own line, large operators.
    Block,
}

/// Why a formula did not render. The reader shows none of this (it degrades
/// to the source); `core::check` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MathError {
    /// pulldown-latex rejected the source; its own message.
    Latex(String),
    /// An unbalanced group or environment (pulldown-latex panics on these).
    Unbalanced,
    /// A second `\tag` in one formula.
    SecondTag,
    /// `\tag` without a braced label.
    TagWithoutLabel,
    /// `\tag` in inline math.
    TagInInline,
}

impl std::fmt::Display for MathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Latex(message) => f.write_str(message),
            Self::Unbalanced => f.write_str("unbalanced group or environment"),
            Self::SecondTag => f.write_str("more than one \\tag in one formula"),
            Self::TagWithoutLabel => f.write_str("\\tag without a braced label"),
            Self::TagInInline => f.write_str("\\tag is allowed only in display math ($$…$$)"),
        }
    }
}

/// Render one formula as the reader would: its MathML, or why it fails.
/// What `core::check` asks.
pub fn diagnose(latex: &str, display_math: bool) -> Result<String, MathError> {
    render_tagged(latex, Display::of(display_math))
}

impl Display {
    fn of(display_math: bool) -> Self {
        if display_math {
            Self::Block
        } else {
            Self::Inline
        }
    }
}

/// AST pass: replace every `NodeValue::Math` node with an inline raw-HTML node
/// holding its MathML (or a degraded error span). Returns `true` if the document
/// contained any math, so the pipeline can include the math stylesheet + fonts
/// only when they are actually needed.
pub fn transform_math<'a>(root: &'a AstNode<'a>) -> bool {
    let mut any = false;
    for node in root.descendants() {
        let html = {
            let data = node.data.borrow();
            match &data.value {
                NodeValue::Math(math) => Some(render_or_degrade(math)),
                _ => None,
            }
        };
        if let Some(html) = html {
            any = true;
            // Math is an inline node, so the replacement must be inline-level
            // too (`HtmlInline`, the inline analogue of the `HtmlBlock` that
            // `diagram.rs` uses). `render.unsafe` (set in `pipeline`) lets it
            // through verbatim.
            node.data.borrow_mut().value = NodeValue::HtmlInline(html);
        }
    }
    any
}

/// An equation tag cut out of a display formula: `\tag{label}` shows
/// "(label)", `\tag*{label}` shows the label as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tag<'a> {
    Parens(&'a str),
    Bare(&'a str),
}

impl Tag<'_> {
    /// The LaTeX that typesets the label, in text mode as amsmath does.
    fn latex(self) -> String {
        match self {
            Tag::Parens(label) => format!("\\text{{({label})}}"),
            Tag::Bare(label) => format!("\\text{{{label}}}"),
        }
    }
}

/// Cut the equation-numbering commands pulldown-latex does not know out of
/// `latex`: `\tag{…}` / `\tag*{…}` (at most one per formula, as amsmath allows
/// for a single equation) and `\notag` / `\nonumber` (dropped: jumanji numbers
/// nothing on its own). Returns the remaining source and the tag, or the error
/// for a source that is malformed for this purpose (a second tag, a tag
/// without a braced label), which the caller degrades like any other render
/// failure.
///
/// The scan tokenises control sequences, so `\\tag` is a line break followed
/// by the letters "tag", and `\tagx` is a different (unknown) command.
fn split_tag(latex: &str) -> Result<(String, Option<Tag<'_>>), MathError> {
    let mut body = String::with_capacity(latex.len());
    let mut tag = None;
    let mut rest = latex;
    while let Some(at) = rest.find('\\') {
        body.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name_len = after
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(after.len());
        let (name, tail) = if name_len == 0 {
            // A control symbol (`\\`, `\{`, `\,` …): one character, kept.
            let width = after.chars().next().map_or(0, char::len_utf8);
            after.split_at(width)
        } else {
            after.split_at(name_len)
        };
        match name {
            "notag" | "nonumber" => rest = tail,
            "tag" => {
                if tag.is_some() {
                    return Err(MathError::SecondTag);
                }
                let (starred, tail) = match tail.strip_prefix('*') {
                    Some(t) => (true, t),
                    None => (false, tail),
                };
                let (label, tail) = braced(tail.trim_start()).ok_or(MathError::TagWithoutLabel)?;
                let label = label.trim();
                tag = Some(if starred {
                    Tag::Bare(label)
                } else {
                    Tag::Parens(label)
                });
                rest = tail;
            }
            _ => {
                body.push('\\');
                body.push_str(name);
                rest = tail;
            }
        }
    }
    body.push_str(rest);
    Ok((body, tag))
}

/// Split `{group}rest` into the group's content and `rest`, honouring nested
/// braces and the escapes `\{` / `\}`. `None` without a balanced group.
fn braced(s: &str) -> Option<(&str, &str)> {
    let inner = s.strip_prefix('{')?;
    let mut depth = 0usize;
    let mut chars = inner.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' if depth == 0 => return Some((&inner[..i], &inner[i + 1..])),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Render one math node to MathML, or degrade to its source on any failure.
fn render_or_degrade(math: &NodeMath) -> String {
    let display = Display::of(math.display_math);
    render_tagged(&math.literal, display).unwrap_or_else(|_| degrade(&math.literal, display))
}

/// Render a formula that may carry a `\tag`, or why it fails. A tag
/// is valid only in display math (as in amsmath and KaTeX); there the label
/// goes into its own column of a `.math-tagged` grid, so the equation stays
/// centred and the label sits at the right edge.
fn render_tagged(latex: &str, display: Display) -> Result<String, MathError> {
    let (body, tag) = split_tag(latex)?;
    match (tag, display) {
        (None, _) => render_untagged(&body, display),
        (Some(_), Display::Inline) => Err(MathError::TagInInline),
        (Some(tag), Display::Block) => {
            let mathml = render_mathml(&body, Display::Block)?;
            let label = render_mathml(&tag.latex(), Display::Inline)?;
            Ok(format!(
                "<span class=\"math-scroll math-tagged\">\
                   <span class=\"math-tagged__body\">{mathml}</span>\
                   <span class=\"math-tag\">{label}</span>\
                 </span>"
            ))
        }
    }
}

/// Render a formula without a tag, or why it fails.
fn render_untagged(latex: &str, display: Display) -> Result<String, MathError> {
    match render_mathml(latex, display)? {
        // Wrap display math in a block-level scroll container so a wide equation
        // (big matrix, long alignment) scrolls inside its own box rather than
        // pushing the page horizontally — the same no-page-h-scroll invariant
        // tables (`.table-wrap`) and diagrams (`.mermaid`) honour. A `<span>`
        // set to `display:block` in CSS is a valid inline child of the enclosing
        // `<p>` (a `<div>` would force the browser to split the paragraph) while
        // still establishing the scroll box.
        mathml if display == Display::Block => {
            Ok(format!("<span class=\"math-scroll\">{mathml}</span>"))
        }
        mathml => Ok(mathml),
    }
}

/// Render LaTeX to a `<math>` fragment, or why it fails.
///
/// Two failure modes are handled:
/// - **panic** — an unbalanced `\begin`/group makes pulldown-latex's writer
///   `panic!` on its end-of-input stack check; `catch_unwind` contains it.
/// - **inline `<merror>`** — a recoverable parser error (an unknown command,
///   say) is emitted by pulldown-latex as an inline `<merror>` element. We treat
///   its presence as a failure so degradation is uniform with `diagram.rs`
///   (source shown as code + note) rather than a half-rendered equation.
fn render_mathml(latex: &str, display: Display) -> Result<String, MathError> {
    let mode = match display {
        Display::Inline => DisplayMode::Inline,
        Display::Block => DisplayMode::Block,
    };
    let rendered = catch_unwind(AssertUnwindSafe(|| {
        let storage = Storage::new();
        let parser = Parser::new(latex, &storage);
        let config = RenderConfig {
            display_mode: mode,
            ..RenderConfig::default()
        };
        let mut out = String::new();
        // push_mathml only fails on a writer I/O error; a `String` sink cannot
        // produce one, so this is effectively infallible here.
        push_mathml(&mut out, parser, config).map(|()| out)
    }))
    .map_err(|_| MathError::Unbalanced)?
    .expect("writing MathML into a String cannot fail");

    match merror_message(&rendered) {
        Some(message) => Err(MathError::Latex(message)),
        None => Ok(fix_space_entity(rendered)),
    }
}

/// The message of the first `<merror>` pulldown-latex wrote, unescaped, or
/// `None` if the output has none. The library writes it as
/// `<merror …><mtext>message</mtext></merror>`.
fn merror_message(mathml: &str) -> Option<String> {
    let at = mathml.find("<merror")?;
    let text = mathml[at..]
        .split_once("<mtext>")
        .and_then(|(_, rest)| rest.split_once("</mtext>"))
        .map_or("", |(text, _)| text);
    let text = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");
    Some(one_line(&text))
}

/// pulldown-latex's message on one line. It draws the context in a box:
///
/// ```text
/// parsing error: unknown primitive command found
/// ╭─► context:
/// │
/// │ \nosuch
/// │ ^^^^^^^
/// ╰────────
/// ```
///
/// which becomes `parsing error: unknown primitive command found at
/// "\nosuch"`: the first line, and the context line the carets point at.
fn one_line(message: &str) -> String {
    let mut lines = message.lines();
    let first = lines.next().unwrap_or("").trim().to_string();
    let boxed: Vec<&str> = lines
        .filter_map(|line| line.strip_prefix('│'))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let context = boxed
        .iter()
        .zip(boxed.iter().skip(1))
        .find(|(_, next)| next.chars().all(|c| c == '^'))
        .map(|(context, _)| *context);
    match context {
        Some(context) => format!("{first} at \"{context}\""),
        None => first,
    }
}

/// Undo a double escape in pulldown-latex 0.8: it turns the control space `\ `
/// and `~` into the text `&nbsp;` and then escapes that text, so the page
/// would show the letters "&nbsp;". The library escapes every `&` in text
/// (an `&` in LaTeX source is an alignment tab, never text), so `&amp;nbsp;`
/// can only come from this bug; it becomes a real no-break space.
fn fix_space_entity(mathml: String) -> String {
    const DOUBLE_ESCAPED: &str = "&amp;nbsp;";
    if mathml.contains(DOUBLE_ESCAPED) {
        mathml.replace(DOUBLE_ESCAPED, "&#160;")
    } else {
        mathml
    }
}

/// Graceful degradation: show the raw LaTeX (with its delimiters) as a styled
/// code span. Inline math degrades inline; display math degrades to a
/// block-level box with a small error note. Both stay inline-level HTML so they
/// remain valid inside the enclosing paragraph (a `<pre>`/`<div>` block would
/// force the browser to split the `<p>`).
fn degrade(latex: &str, display: Display) -> String {
    match display {
        Display::Inline => format!(
            "<code class=\"math-error\" title=\"invalid LaTeX math\">${}$</code>",
            escape_html(latex)
        ),
        Display::Block => format!(
            "<span class=\"math-error math-error--block\">\
               <span class=\"math-error__note\">\u{26a0} invalid LaTeX math</span>\
               <code>$${}$$</code>\
             </span>",
            escape_html(latex)
        ),
    }
}

/// The math stylesheet: pulldown-latex's `styles.css` with each vendored font
/// `url('font/…woff2')` rewritten to a base64 `data:` URI, so the page stays
/// self-contained (no external fetch, no `app://` scheme). Built once, cached —
/// the base64 of ~0.5 MB of fonts is computed a single time per process.
pub fn math_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(build_math_css)
}

const STYLES: &str = include_str!("assets/math/styles.css");
const FONT_MATH: &[u8] = include_bytes!("assets/math/font/latinmodern-math.woff2");
const FONT_REGULAR: &[u8] = include_bytes!("assets/math/font/lmroman12-regular.woff2");
const FONT_BOLD: &[u8] = include_bytes!("assets/math/font/lmroman12-bold.woff2");
const FONT_ITALIC: &[u8] = include_bytes!("assets/math/font/lmroman12-italic.woff2");

fn build_math_css() -> String {
    STYLES
        .replace(
            "url('font/latinmodern-math.woff2')",
            &font_data_url(FONT_MATH),
        )
        .replace(
            "url('font/lmroman12-regular.woff2')",
            &font_data_url(FONT_REGULAR),
        )
        .replace(
            "url('font/lmroman12-bold.woff2')",
            &font_data_url(FONT_BOLD),
        )
        .replace(
            "url('font/lmroman12-italic.woff2')",
            &font_data_url(FONT_ITALIC),
        )
}

/// A CSS `url('data:…')` token wrapping a WOFF2 font as base64.
fn font_data_url(bytes: &[u8]) -> String {
    format!("url('data:font/woff2;base64,{}')", base64_encode(bytes))
}

/// Standard base64 (RFC 4648, with `=` padding). Hand-rolled to avoid a
/// dependency for one small, timeless, well-specified transform.
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[(n >> 18 & 0x3f) as usize] as char);
        out.push(ALPHABET[(n >> 12 & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6 & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_inline(latex: &str) -> Option<String> {
        render_mathml(latex, Display::Inline).ok()
    }

    #[test]
    fn inline_math_renders_math_element_inline() {
        let html = render_inline("x^2 + y^2").expect("valid latex renders");
        assert!(html.starts_with("<math"));
        assert!(html.contains("display=\"inline\""));
        assert!(html.contains("</math>"));
        // The superscript became a real MathML element, not literal text.
        assert!(html.contains("<msup"));
    }

    #[test]
    fn display_math_is_block_style() {
        let html = render_mathml("\\int_0^1 x\\,dx", Display::Block).expect("valid latex");
        assert!(html.contains("display=\"block\""));
        assert!(html.contains("</math>"));
    }

    #[test]
    fn matrix_environment_renders_a_table() {
        let html = render_mathml(
            "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
            Display::Block,
        )
        .expect("matrix renders");
        assert!(html.contains("<mtable"));
        assert!(html.contains("<mtr"));
    }

    #[test]
    fn an_unknown_command_reports_the_librarys_message() {
        let Err(MathError::Latex(message)) =
            render_mathml("\\thiscommanddoesnotexist", Display::Inline)
        else {
            panic!("an unknown command must fail with the library's message");
        };
        assert_eq!(
            message,
            "parsing error: unknown primitive command found at \"…doesnotexist\""
        );
    }

    #[test]
    fn unknown_command_degrades_to_none_not_partial_render() {
        // pulldown-latex emits an inline <merror> for an unknown command; we
        // report that as a render failure so degradation is uniform.
        assert_eq!(render_inline("\\thiscommanddoesnotexist"), None);
    }

    #[test]
    fn unbalanced_environment_does_not_panic_and_degrades() {
        // A `\begin` with no `\end` makes pulldown-latex's writer panic on its
        // end-of-input stack check; catch_unwind must contain it -> None.
        // (pulldown-latex 0.8 reports this one as a parse error; the panic
        // path is still guarded for the shapes it does not.)
        assert!(render_mathml("\\begin{pmatrix} a & b", Display::Block).is_err());
    }

    fn render_display(latex: &str) -> Option<String> {
        render_tagged(latex, Display::Block).ok()
    }

    #[test]
    fn tag_at_the_end_of_a_display_formula_becomes_a_right_label() {
        let html = render_display(
            "n = \\begin{pmatrix} -d_y \\\\ d_x \\end{pmatrix}, \\qquad s(p) = n \\cdot (p - q). \\tag{1}",
        )
        .expect("a tagged formula renders");
        assert!(html.contains("math-tagged"));
        assert!(html.contains("<span class=\"math-tag\"><math"));
        assert!(html.contains("(1)"));
        // The equation itself is unchanged by the tag: no stray "tag" text.
        assert!(!html.contains(">tag<"));
        assert!(html.contains("<mtable"));
    }

    #[test]
    fn tag_with_a_letter_after_a_multi_line_environment() {
        let html = render_display(
            "\\begin{pmatrix} u \\\\ v \\\\ h \\end{pmatrix} = \\begin{pmatrix} x \\\\[2pt] z \\\\[2pt] \\mathbf{x} \\cdot \\mathbf{l} \\end{pmatrix} \\tag{19a}",
        )
        .expect("renders");
        assert!(html.contains("(19a)"));
    }

    #[test]
    fn tag_inside_a_cases_row_still_labels_the_formula() {
        let html = render_display(
            "f = \\begin{cases} 1 & x > 0 \\\\ 0 & \\text{else} \\tag{2} \\end{cases}",
        )
        .expect("renders");
        assert!(html.contains("(2)"));
    }

    #[test]
    fn starred_tag_has_no_parentheses() {
        let html = render_display("E = mc^2 \\tag*{A.1}").expect("renders");
        assert!(html.contains("A.1"));
        assert!(!html.contains("(A.1)"));
    }

    #[test]
    fn notag_and_nonumber_are_accepted_and_dropped() {
        let html = render_display("a = b \\notag").expect("renders");
        assert!(!html.contains("math-tagged"));
        assert!(render_display("a = b \\nonumber").is_some());
    }

    #[test]
    fn malformed_tags_degrade() {
        // Two tags on one formula, a tag without a braced label, a tag in
        // inline math (amsmath and KaTeX reject all three).
        let block = |latex| render_tagged(latex, Display::Block);
        assert_eq!(block("a \\tag{1} \\tag{2}"), Err(MathError::SecondTag));
        assert_eq!(block("a \\tag 1"), Err(MathError::TagWithoutLabel));
        assert_eq!(block("a \\tag{1"), Err(MathError::TagWithoutLabel));
        assert_eq!(
            render_tagged("a \\tag{1}", Display::Inline),
            Err(MathError::TagInInline)
        );
    }

    #[test]
    fn split_tag_tokenises_control_sequences() {
        // `\\tag` is a line break then the letters "tag", not a tag command;
        // `\tagx` is some other command and stays.
        assert_eq!(
            split_tag("a \\\\tag b \\tagx"),
            Ok(("a \\\\tag b \\tagx".to_owned(), None))
        );
        assert_eq!(
            split_tag("x \\tag { 3 } + \\{y\\}"),
            Ok(("x  + \\{y\\}".to_owned(), Some(Tag::Parens("3"))))
        );
        assert_eq!(
            split_tag("\\tag{a{b}c}"),
            Ok((String::new(), Some(Tag::Parens("a{b}c"))))
        );
    }

    #[test]
    fn control_space_and_tilde_render_as_a_space_not_the_entity_text() {
        let html = render_inline("0.08\\ \\text{kg/m}^2 \\cdot a~b").expect("renders");
        assert!(!html.contains("&amp;"), "double-escaped entity in {html}");
        assert!(html.contains("&#160;"));
    }

    #[test]
    fn degrade_inline_is_a_code_span_with_delimiters() {
        let html = degrade("x_", Display::Inline);
        assert!(html.starts_with("<code class=\"math-error\""));
        assert!(html.contains("$x_$"));
        assert!(!html.contains("<span")); // stays inline, no block box
    }

    #[test]
    fn degrade_display_is_a_block_box_with_note() {
        let html = degrade("\\frac{1}{", Display::Block);
        assert!(html.contains("math-error--block"));
        assert!(html.contains("math-error__note"));
        assert!(html.contains("invalid LaTeX math"));
        assert!(html.contains("$$\\frac{1}{$$"));
    }

    #[test]
    fn degrade_escapes_html_in_source() {
        // The raw source is HTML-escaped so a `<` in the LaTeX can't inject markup.
        let html = degrade("a < b & c", Display::Inline);
        assert!(html.contains("a &lt; b &amp; c"));
        assert!(!html.contains("a < b"));
    }

    #[test]
    fn math_css_inlines_fonts_as_data_uris_and_has_no_external_refs() {
        let css = math_css();
        assert!(css.contains("data:font/woff2;base64,"));
        // Every vendored font url must be rewritten — nothing points at `font/`.
        assert!(!css.contains("url('font/"));
        // The dark-mode color patch: the negation slash tracks currentColor.
        assert!(css.contains("currentColor"));
    }

    #[test]
    fn math_css_has_no_local_font_sources_and_unique_family_names() {
        // jumanji edit (3): family names must be unique+unshadowable and no
        // `local()` source may consult system fonts. Otherwise Arch's `mathjax2`
        // package shadows "Latin Modern Math" with MATH-table-less, huge-ascent
        // subsets and WebKit derives broken math layout constants from them.
        let css = math_css();
        // No `local(` source anywhere — the page must stay self-contained.
        assert!(
            !css.contains("local("),
            "math CSS must not consult system fonts via local()"
        );
        // The embedded families use the unshadowable unique names.
        assert!(css.contains("Jumanji Math"));
        assert!(css.contains("Jumanji Roman"));
        // No `font-family` declaration may still name the shadowable upstream
        // families (the patch comment references them, so check the declaration
        // form, not a bare substring).
        assert!(!css.contains("font-family: Latin Modern"));
        assert!(!css.contains("font-family: LMRoman12"));
    }

    #[test]
    fn base64_matches_known_vectors() {
        // RFC 4648 test vectors.
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }
}
