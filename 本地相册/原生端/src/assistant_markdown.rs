//! Markdown from the model is display-only. Never execute HTML or fetch remote images.
use super::*;
use egui::text::LayoutJob;
use pulldown_cmark::{CodeBlockKind, Event as Md, Options, Parser, Tag, TagEnd};

#[derive(Default)]
struct Line {
    job: LayoutJob,
    level: usize,
    bold: usize,
    italic: usize,
    strike: usize,
    link: bool,
    prefix: String,
    indent: usize,
    quote: usize,
}

impl Line {
    fn add(&mut self, u: &Ui, s: &str, code: bool) {
        let size = match self.level {
            1 => 23.,
            2 => 20.,
            3.. => 18.,
            _ => 16.,
        };
        let ink = u.visuals().text_color();
        let font_id = if code && s.is_ascii() {
            FontId::monospace(14.)
        } else if self.bold > 0 || self.level > 0 {
            crate::ui::heading(size)
        } else {
            FontId::proportional(size)
        };
        let color = if self.link {
            u.visuals().hyperlink_color
        } else {
            ink
        };
        self.job.append(
            s,
            0.,
            TextFormat {
                font_id,
                color,
                italics: self.italic > 0,
                line_height: Some(size * 1.55),
                strikethrough: if self.strike > 0 {
                    Stroke::new(1_f32, ink)
                } else {
                    Stroke::NONE
                },
                underline: if self.link {
                    Stroke::new(1_f32, color)
                } else {
                    Stroke::NONE
                },
                background: if code {
                    layer(u, Layer::Message)
                } else {
                    Color32::TRANSPARENT
                },
                ..Default::default()
            },
        );
    }
    fn flush(&mut self, u: &mut Ui) {
        if self.job.is_empty() {
            return;
        }
        let job = std::mem::take(&mut self.job);
        let prefix = std::mem::take(&mut self.prefix);
        let indent = self.indent.min(5) as f32 * 18.;
        if self.level != 0 {
            u.add_space(5.);
        }
        u.horizontal_top(|u| {
            u.spacing_mut().item_spacing.x = 0.;
            if self.quote > 0 {
                u.add_space(13.);
            }
            u.add_space(indent);
            if !prefix.is_empty() {
                let w = (prefix.len() as f32 * 8.).max(21.);
                u.add_sized([w, 25.], Label::new(RichText::new(prefix).size(16.)));
            }
            u.add(Label::new(job).wrap().selectable(true));
            if self.quote > 0 {
                let r = u.min_rect();
                u.painter().vline(
                    r.left() + 2.,
                    r.y_range(),
                    Stroke::new(3_f32, accent(u).gamma_multiply(0.6)),
                );
            }
        });
        u.add_space(if self.indent == 0 { 3. } else { 1. });
    }
}

pub(super) fn copy(u: &mut Ui, label: &str, text: &str) {
    let id = u.next_auto_id().with("copied");
    let now = u.input(|i| i.time);
    let copied = u
        .data(|d| d.get_temp::<f64>(id))
        .is_some_and(|t| now - t < 1.4);
    if copied {
        u.ctx().request_repaint_after(Duration::from_millis(1450));
    }
    if u.add(
        Button::new(
            RichText::new(if copied { "已复制" } else { label })
                .size(13.)
                .color(muted(u)),
        )
        .frame(false),
    )
    .on_hover_text("保留原始格式")
    .clicked()
    {
        u.ctx().copy_text(text.to_owned());
        u.data_mut(|d| d.insert_temp(id, now));
    }
}

fn code_block(u: &mut Ui, language: &str, text: &str) {
    Frame::new()
        .fill(layer(u, Layer::Code))
        .stroke(outline(u,layer(u,Layer::Code),false))
        .corner_radius(12)
        .inner_margin(12)
        .show(u, |u| {
            u.set_min_width(u.available_width());
            u.horizontal(|u| {
                u.weak(language.chars().take(24).collect::<String>());
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    copy(u, "复制代码", text)
                });
            });
            u.separator();
            ScrollArea::horizontal()
                .id_salt(u.next_auto_id())
                .show(u, |u| {
                    let mut job = LayoutJob::default();
                    for piece in text
                        .trim_end_matches('\n')
                        .split_inclusive(|c: char| !c.is_ascii())
                    {
                        let split = piece.find(|c: char| !c.is_ascii()).unwrap_or(piece.len());
                        for (part, font_id) in [
                            (&piece[..split], FontId::monospace(14.)),
                            (&piece[split..], FontId::proportional(14.)),
                        ] {
                            if !part.is_empty() {
                                job.append(
                                    part,
                                    0.,
                                    TextFormat {
                                        font_id,
                                        color: u.visuals().text_color(),
                                        line_height: Some(22.),
                                        ..Default::default()
                                    },
                                );
                            }
                        }
                    }
                    u.add(Label::new(job).extend().selectable(true));
                });
        });
}

fn table(u: &mut Ui, rows: Vec<Vec<LayoutJob>>) {
    let cols = rows.first().map_or(1, Vec::len).max(1);
    let width = (u.available_width() / cols as f32 - 22.).clamp(110., 300.);
    ScrollArea::horizontal()
        .id_salt(u.next_auto_id())
        .show(u, |u| {
            u.visuals_mut().faint_bg_color=layer(u,Layer::Panel);
            Grid::new(u.next_auto_id())
                .striped(true)
                .min_col_width(width)
                .max_col_width(width)
                .spacing([18., 8.])
                .show(u, |u| {
                    for row in rows {
                        for cell in row {
                            u.add(Label::new(cell).wrap().selectable(true));
                        }
                        u.end_row();
                    }
                });
        });
    u.add_space(6.);
}

pub(super) fn show(u: &mut Ui, source: &str) {
    u.scope(|u| {
        u.set_max_width(u.available_width());
        u.spacing_mut().item_spacing.y = 3.;
        let mut line = Line::default();
        let mut lists: Vec<Option<u64>> = vec![];
        let mut block = None;
        let mut code = String::new();
        let mut rows: Vec<Vec<LayoutJob>> = vec![];
        let mut link = String::new();
        let options =
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
        for event in Parser::new_ext(source, options) {
            match event {
                Md::Start(Tag::Strong) => line.bold += 1,
                Md::End(TagEnd::Strong) => line.bold = line.bold.saturating_sub(1),
                Md::Start(Tag::Emphasis) => line.italic += 1,
                Md::End(TagEnd::Emphasis) => line.italic = line.italic.saturating_sub(1),
                Md::Start(Tag::Strikethrough) => line.strike += 1,
                Md::End(TagEnd::Strikethrough) => line.strike = line.strike.saturating_sub(1),
                Md::Start(Tag::Heading { level, .. }) => {
                    line.flush(u);
                    line.level = level as usize;
                }
                Md::End(TagEnd::Heading(_)) => {
                    line.flush(u);
                    line.level = 0;
                }
                Md::Start(Tag::BlockQuote(_)) => {
                    line.flush(u);
                    line.quote += 1;
                }
                Md::End(TagEnd::BlockQuote(_)) => {
                    line.flush(u);
                    line.quote = line.quote.saturating_sub(1);
                }
                Md::Start(Tag::List(start)) => {
                    line.flush(u);
                    lists.push(start);
                }
                Md::End(TagEnd::List(_)) => {
                    line.flush(u);
                    lists.pop();
                    line.indent = lists.len();
                    u.add_space(4.);
                }
                Md::Start(Tag::Item) => {
                    line.flush(u);
                    line.indent = lists.len().saturating_sub(1);
                    line.prefix = if let Some(Some(n)) = lists.last_mut() {
                        let s = format!("{n}.");
                        *n += 1;
                        s
                    } else {
                        "•".into()
                    };
                }
                Md::End(TagEnd::Item | TagEnd::Paragraph) => {
                    line.flush(u);
                    line.indent = lists.len();
                }
                Md::Start(Tag::CodeBlock(kind)) => {
                    line.flush(u);
                    block = Some(match kind {
                        CodeBlockKind::Fenced(s) if !s.is_empty() => s.to_string(),
                        _ => "代码".into(),
                    });
                }
                Md::End(TagEnd::CodeBlock) => {
                    code_block(u, &block.take().unwrap_or_default(), &code);
                    code.clear();
                }
                Md::Text(s) if block.is_some() => code.push_str(&s),
                Md::Text(s) | Md::Html(s) | Md::InlineHtml(s) => line.add(u, &s, false),
                Md::Code(s) => line.add(u, &s, true),
                Md::Start(Tag::Table(_)) => {
                    line.flush(u);
                    rows.clear();
                }
                Md::Start(Tag::TableHead) => {
                    rows.push(vec![]);
                    line.bold += 1;
                }
                Md::End(TagEnd::TableHead) => line.bold = line.bold.saturating_sub(1),
                Md::Start(Tag::TableRow) => rows.push(vec![]),
                Md::End(TagEnd::TableCell) => {
                    if let Some(row) = rows.last_mut() {
                        row.push(std::mem::take(&mut line.job));
                    }
                }
                Md::End(TagEnd::Table) => table(u, std::mem::take(&mut rows)),
                Md::TaskListMarker(on) => {
                    line.prefix = if on { "✓".into() } else { "□".into() }
                }
                Md::HardBreak | Md::SoftBreak => line.add(u, "\n", false),
                Md::Rule => {
                    line.flush(u);
                    u.separator();
                }
                Md::Start(Tag::Link { dest_url, .. }) => {
                    if dest_url.starts_with("https://") || dest_url.starts_with("http://") {
                        link = dest_url.to_string();
                        line.link = true;
                    }
                }
                Md::End(TagEnd::Link) => {
                    if !link.is_empty() && !line.job.text.ends_with(&link) {
                        line.add(u, &format!(" ({link})"), false);
                    }
                    line.link = false;
                    link.clear();
                }
                Md::Start(Tag::Image { .. }) => line.add(u, "[图片] ", false),
                _ => {}
            }
        }
        line.flush(u);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markdown_keeps_literal_code_and_renders_strong() {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        fonts.families.insert(
            FontFamily::Name("heading".into()),
            fonts.families[&FontFamily::Proportional].clone(),
        );
        ctx.set_fonts(fonts);
        let source="## Title\n\n1. **one** and *two*\n2. ~~three~~\n\n> Quote\n\n~~~rust\n**literal**\n~~~\n\n|Col|Value|\n|---|---|\n|foo|bar|\n\n![alt](file:///private)";
        let mut text = String::new();
        let mut heading = false;
        for _ in 0..2 {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(370., 830.))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| show(u, source));
                },
            );
            for s in out.shapes {
                if let epaint::Shape::Text(t) = s.shape {
                    let job = &t.galley.job;
                    text.push_str(&job.text);
                    heading |= job.sections.iter().any(|section| {
                        section.format.font_id.family == FontFamily::Name("heading".into())
                            && job.text[section.byte_range.clone()].contains("one")
                    });
                }
            }
        }
        assert!(
            heading
                && text.contains("**literal**")
                && !text.contains("**one**")
                && !text.contains("private")
        );
        assert!(text.contains("foo") && text.contains("bar") && text.contains("Quote"));
    }
}
