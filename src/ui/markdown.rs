//! Minimal CommonMark renderer that produces GPUI block elements.
//!
//! Used by the setup screen to render the bundled `privacy-policy.md` and
//! `terms-conditions.md` documents instead of dumping the raw source.

use gpui_kit::*;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::core::types::Theme;
use crate::ui::palette;

/// Inline-run style modifiers accumulated while walking the event stream.
#[derive(Clone, Default)]
struct RunStyle {
    bold: bool,
    italic: bool,
    code: bool,
    link: bool,
}

/// A single inline run of text carrying its accumulated style.
struct InlineRun {
    text: String,
    style: RunStyle,
}

/// The kind of block currently being assembled.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Paragraph,
    Heading(u8),
    ListItem,
    CodeBlock,
}

/// Render a markdown document into a vertical stack of GPUI block elements.
pub fn render_markdown(md: &str, theme: Theme, window: &mut Window) -> Vec<AnyElement> {
    let p = palette(theme);
    let base = window.text_style();

    let mut blocks: Vec<AnyElement> = Vec::new();
    let mut runs: Vec<InlineRun> = Vec::new();
    let mut style = RunStyle::default();
    let mut block: Option<BlockKind> = None;
    // Ordered-list counter for the current list.
    let mut ordered: Option<u64> = None;

    let flush = |runs: &mut Vec<InlineRun>,
                 block: BlockKind,
                 p: &crate::ui::Palette,
                 base: &TextStyle,
                 ordered: &mut Option<u64>|
     -> Option<AnyElement> {
        if runs.is_empty() && !matches!(block, BlockKind::CodeBlock) {
            return None;
        }
        match block {
            BlockKind::Paragraph => Some(paragraph(runs, base, p).into_any_element()),
            BlockKind::Heading(level) => {
                Some(heading(runs, level, base, p).into_any_element())
            }
            BlockKind::ListItem => {
                let marker = match ordered {
                    Some(n) => {
                        let s = format!("{}. ", *n);
                        *n += 1;
                        s
                    }
                    None => "•  ".to_string(),
                };
                Some(list_item(runs, marker, base, p).into_any_element())
            }
            BlockKind::CodeBlock => {
                let raw: String = runs.iter().map(|r| r.text.as_str()).collect();
                Some(code_block(&raw, p).into_any_element())
            }
        }
    };

    for event in Parser::new(md) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    block = Some(BlockKind::Paragraph);
                    runs.clear();
                }
                Tag::Heading { level, .. } => {
                    block = Some(BlockKind::Heading(level as u8));
                    runs.clear();
                }
                Tag::List(start) => {
                    ordered = start;
                }
                Tag::Item => {
                    block = Some(BlockKind::ListItem);
                    runs.clear();
                }
                Tag::CodeBlock(_) => {
                    block = Some(BlockKind::CodeBlock);
                    runs.clear();
                }
                Tag::Strong => style.bold = true,
                Tag::Emphasis => style.italic = true,
                Tag::Strikethrough => {}
                Tag::Link { .. } => style.link = true,
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock => {
                    if let Some(bk) = block.take() {
                        if let Some(el) = flush(&mut runs, bk, &p, &base, &mut ordered) {
                            blocks.push(el);
                        }
                    }
                    runs.clear();
                }
                TagEnd::List(_) => {
                    ordered = None;
                }
                TagEnd::Strong => style.bold = false,
                TagEnd::Emphasis => style.italic = false,
                TagEnd::Strikethrough => {}
                TagEnd::Link => style.link = false,
                _ => {}
            },
            Event::Text(t) => {
                runs.push(InlineRun {
                    text: t.to_string(),
                    style: style.clone(),
                });
            }
            Event::Code(t) => {
                runs.push(InlineRun {
                    text: t.to_string(),
                    style: RunStyle {
                        code: true,
                        ..style.clone()
                    },
                });
            }
            Event::SoftBreak => {
                runs.push(InlineRun {
                    text: " ".to_string(),
                    style: style.clone(),
                });
            }
            Event::HardBreak => {
                runs.push(InlineRun {
                    text: "\n".to_string(),
                    style: style.clone(),
                });
            }
            _ => {}
        }
    }

    blocks
}

// ---------------------------------------------------------------------------
// Block builders
// ---------------------------------------------------------------------------

/// Concatenate runs into a single string and produce matching `TextRun`s.
fn build_runs(runs: &[InlineRun], base: &TextStyle, p: &crate::ui::Palette) -> (String, Vec<TextRun>) {
    let mut text = String::new();
    let mut out = Vec::with_capacity(runs.len());
    for run in runs {
        let start = text.len();
        text.push_str(&run.text);
        let len = text.len() - start;

        let mut ts = base.clone();
        if run.style.bold {
            ts.font_weight = FontWeight::BOLD;
        }
        if run.style.italic {
            ts.font_style = FontStyle::Italic;
        }
        if run.style.code {
            ts.font_family = SharedString::from("monospace");
            ts.color = rgb(p.muted);
            ts.background_color = Some(rgb(p.card_hover));
        }
        if run.style.link {
            ts.color = rgb(p.accent);
            ts.underline = Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(rgb(p.accent)),
                wavy: false,
            });
        }
        out.push(ts.to_run(len));
    }
    (text, out)
}

fn paragraph(runs: &[InlineRun], base: &TextStyle, p: &crate::ui::Palette) -> Div {
    let (text, text_runs) = build_runs(runs, base, p);
    div()
        .w_full()
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(rgb(p.text))
        .child(Text::new(ElementId::Name(SharedString::from("md-p")), text.into()).with_runs(text_runs))
}

fn heading(runs: &[InlineRun], level: u8, base: &TextStyle, p: &crate::ui::Palette) -> Div {
    let (text, text_runs) = build_runs(runs, base, p);
    let (size, top) = match level {
        1 => (20.0, 10.0),
        2 => (16.0, 8.0),
        3 => (14.0, 6.0),
        _ => (13.0, 4.0),
    };
    div()
        .w_full()
        .pt(px(top))
        .pb(px(2.0))
        .text_size(px(size))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(p.text))
        .child(Text::new(ElementId::Name(SharedString::from("md-h")), text.into()).with_runs(text_runs))
}

fn list_item(
    runs: &[InlineRun],
    marker: String,
    base: &TextStyle,
    p: &crate::ui::Palette,
) -> Div {
    let (text, text_runs) = build_runs(runs, base, p);
    div()
        .flex()
        .flex_row()
        .items_start()
        .w_full()
        .pl(px(4.0))
        .gap_2()
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(rgb(p.text))
        .child(
            div()
                .w(px(20.0))
                .flex_shrink_0()
                .text_color(rgb(p.muted))
                .child(marker),
        )
        .child(
            div()
                .flex_1()
                .child(Text::new(ElementId::Name(SharedString::from("md-li")), text.into()).with_runs(text_runs)),
        )
}

fn code_block(raw: &str, p: &crate::ui::Palette) -> Div {
    div()
        .w_full()
        .p_3()
        .rounded_md()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
        .text_size(px(12.0))
        .line_height(px(18.0))
        .font_family("monospace")
        .text_color(rgb(p.text))
        .child(raw.to_string())
}
