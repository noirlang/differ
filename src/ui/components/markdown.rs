//! Safe native Markdown renderer for GPUI using `pulldown-cmark`.

use gpui::{div, prelude::*, px, AnyElement, FontWeight};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

use crate::ui::theme::Theme;

/// Renders Markdown into GPUI elements without HTML injection risks.
pub fn render_markdown(markdown: &str, theme: Theme) -> AnyElement {
    let mut blocks: Vec<AnyElement> = Vec::new();
    let mut current_text = String::new();
    let mut in_code_block = false;
    let mut heading_level: Option<HeadingLevel> = None;
    let mut in_list_item = false;
    let mut in_blockquote = false;

    let flush_text = |blocks: &mut Vec<AnyElement>,
                      buf: &mut String,
                      heading: Option<HeadingLevel>,
                      code_block: bool,
                      list_item: bool,
                      blockquote: bool| {
        let content = std::mem::take(buf);
        let trimmed = content.trim();
        if trimmed.is_empty() {
            return;
        }
        if code_block {
            blocks.push(
                div()
                    .w_full()
                    .p(px(10.0))
                    .rounded(px(6.0))
                    .bg(theme.sunk)
                    .border_1()
                    .border_color(theme.line)
                    .text_xs()
                    .text_color(theme.bright)
                    .child(content.trim_end().to_string())
                    .into_any_element(),
            );
        } else if let Some(lvl) = heading {
            let el = div()
                .w_full()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.bright)
                .pt(px(4.0))
                .child(trimmed.to_string());
            let sized = match lvl {
                HeadingLevel::H1 => el.text_lg(),
                HeadingLevel::H2 => el.text_base(),
                _ => el.text_sm(),
            };
            blocks.push(sized.into_any_element());
        } else if blockquote {
            blocks.push(
                div()
                    .w_full()
                    .pl(px(10.0))
                    .border_l_2()
                    .border_color(theme.muted)
                    .text_sm()
                    .text_color(theme.dim)
                    .child(trimmed.to_string())
                    .into_any_element(),
            );
        } else if list_item {
            blocks.push(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.0))
                    .pl(px(8.0))
                    .text_sm()
                    .text_color(theme.fg)
                    .child(div().text_color(theme.dim).child("•"))
                    .child(div().flex_1().child(trimmed.to_string()))
                    .into_any_element(),
            );
        } else {
            blocks.push(
                div()
                    .w_full()
                    .text_sm()
                    .text_color(theme.fg)
                    .child(trimmed.to_string())
                    .into_any_element(),
            );
        }
    };

    for event in Parser::new(markdown) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
                heading_level = Some(level);
            }
            Event::End(TagEnd::Heading(_)) => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
                heading_level = None;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
                in_code_block = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
                in_code_block = false;
            }
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
            }
            Event::Start(Tag::Item) => {
                in_list_item = true;
            }
            Event::End(TagEnd::Item) => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
                in_list_item = false;
            }
            Event::Start(Tag::BlockQuote(_)) => {
                in_blockquote = true;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
                in_blockquote = false;
            }
            Event::Text(t) => current_text.push_str(&t),
            Event::Code(c) => {
                current_text.push('`');
                current_text.push_str(&c);
                current_text.push('`');
            }
            Event::SoftBreak => current_text.push(' '),
            Event::HardBreak => current_text.push('\n'),
            Event::Rule => {
                flush_text(
                    &mut blocks,
                    &mut current_text,
                    heading_level,
                    in_code_block,
                    in_list_item,
                    in_blockquote,
                );
                blocks.push(
                    div()
                        .w_full()
                        .h(px(1.0))
                        .bg(theme.line)
                        .my(px(4.0))
                        .into_any_element(),
                );
            }
            _ => {}
        }
    }
    flush_text(
        &mut blocks,
        &mut current_text,
        heading_level,
        in_code_block,
        in_list_item,
        in_blockquote,
    );

    if blocks.is_empty() {
        return div()
            .text_sm()
            .text_color(theme.dim)
            .child("Açıklama yok.")
            .into_any_element();
    }

    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .w_full()
        .children(blocks)
        .into_any_element()
}
