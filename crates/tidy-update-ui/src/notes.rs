//! Release notes: the parts of Markdown that are common in them, in the look
//! of the kit.

use tidy_ui::egui::text::{LayoutJob, TextFormat};
use tidy_ui::egui::{self, Color32, FontId, RichText, Sense, Ui, vec2};
use tidy_ui::{Theme, size, theme};
use tidy_update::Release;

/// Height of a line: more than usual, as this is to be read.
const LINE: f32 = 20.0;

/// A piece of the notes.
#[derive(Debug, PartialEq)]
enum Block {
    Title(String),
    /// Of a list, with how deep it is in it.
    Item(usize, String),
    Text(String),
    /// Its first row has the names of the columns.
    Table(Vec<Vec<String>>),
}

/// Without the list of files for the release's page: here the app chooses the
/// right one itself. [`tidy-pack`](https://github.com/clawntl/tidy-kit) and
/// others call it this.
const FILES: &str = "downloads";

fn blocks(markdown: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let (mut files, mut gap) = (false, true);
    for line in markdown.lines() {
        let text = line.trim();
        if let Some(title) = text.strip_prefix('#') {
            let title = plain(title.trim_start_matches('#').trim());
            files = title.eq_ignore_ascii_case(FILES);
            if !files {
                blocks.push(Block::Title(title));
            }
            gap = true;
        } else if files || text.is_empty() || text.starts_with("<!--") {
            gap = true;
        } else if let Some(item) = ["- ", "* ", "+ "].iter().find_map(|sign| text.strip_prefix(sign)) {
            let deep = (line.len() - line.trim_start().len()).min(8) / 2;
            blocks.push(Block::Item(deep, item.into()));
            gap = false;
        } else if let Some(row) = text.strip_prefix('|') {
            let row = row.strip_suffix('|').unwrap_or(row);
            let cells: Vec<String> = row.split('|').map(|c| c.trim().to_owned()).collect();
            let line = cells.iter().all(|c| !c.is_empty() && c.chars().all(|c| matches!(c, '-' | ':')));
            match blocks.last_mut() {
                _ if line => {}
                Some(Block::Table(rows)) if !gap => rows.push(cells),
                _ => blocks.push(Block::Table(vec![cells])),
            }
            gap = false;
        } else {
            // The rest of an item or of a paragraph, on a line of its own.
            match blocks.last_mut() {
                Some(Block::Item(_, before) | Block::Text(before)) if !gap => {
                    before.push(' ');
                    before.push_str(text);
                }
                _ => blocks.push(Block::Text(text.into())),
            }
            gap = false;
        }
    }
    blocks
}

/// The number of a version, large, and the date of its release if there is one.
pub(crate) fn head(ui: &mut Ui, version: &str, release: Option<&Release>) {
    let t = Theme::of(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.label(RichText::new(version).font(theme::semibold(size::DISPLAY)).color(t.text));
        if let Some(date) = release.and_then(|r| date(&r.date)) {
            ui.label(RichText::new(date).color(t.dim));
        }
    });
}

/// Shows the notes of a release.
pub(crate) fn show(ui: &mut Ui, release: &Release) {
    let t = Theme::of(ui.ctx());
    ui.spacing_mut().item_spacing.y = 0.0;
    let blocks = blocks(&release.notes);
    if blocks.is_empty() {
        tidy_ui::note(ui, "This release has no notes.");
    }
    // Of the group that the next items are in.
    let mut mark = t.dim;
    for (i, block) in blocks.iter().enumerate() {
        ui.add_space(match block {
            _ if i == 0 => 0.0,
            Block::Title(_) => 20.0,
            _ => 12.0,
        });
        match block {
            Block::Title(title) => {
                let color = kind(&t, title);
                mark = color.unwrap_or(t.dim);
                let text = RichText::new(title).font(theme::semibold(size::TITLE));
                ui.label(text.color(color.unwrap_or(t.text)));
            }
            Block::Item(deep, item) => {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.add_space(14.0 * *deep as f32);
                    let (dot, _) = ui.allocate_exact_size(vec2(6.0, LINE), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 2.5, mark);
                    ui.vertical(|ui| match titled(item) {
                        Some((title, rest)) => {
                            let title = RichText::new(plain(title)).font(theme::semibold(size::TITLE));
                            ui.label(title.color(t.text).line_height(Some(LINE)));
                            if !rest.is_empty() {
                                line(ui, rest, t.dim);
                            }
                        }
                        None => line(ui, item, t.text),
                    });
                });
            }
            Block::Text(text) => line(ui, text, t.text),
            Block::Table(rows) => table(ui, i, rows),
        }
    }
}

/// The colour of a group of changes, by its title.
fn kind(t: &Theme, title: &str) -> Option<Color32> {
    match title.to_ascii_lowercase().as_str() {
        "new" | "added" | "features" => Some(t.good),
        "improved" | "changed" | "changes" => Some(t.accent),
        "fixed" | "fixes" | "bug fixes" => Some(t.warning),
        _ => None,
    }
}

/// An item that starts with a bold title, and what comes after that.
fn titled(item: &str) -> Option<(&str, &str)> {
    let (title, rest) = item.strip_prefix("**")?.split_once("**")?;
    // A bold word in a sentence is no title.
    let ends = rest.is_empty() || rest.starts_with([':', '.']) || title.ends_with([':', '.']);
    let clean = |s: &'_ str| -> usize { s.len() - s.trim_start_matches([':', '.', ' ']).len() };
    ends.then(|| (title.trim_end_matches([':', '.']), &rest[clean(rest)..]))
}

/// `2026-12-31` as `31 December 2026`.
fn date(date: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut parts = date.split('-').map(|p| p.parse::<usize>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    Some(format!("{day} {} {year}", MONTHS.get(month.checked_sub(1)?)?))
}

fn table(ui: &mut Ui, id: usize, rows: &[Vec<String>]) {
    let t = Theme::of(ui.ctx());
    egui::Grid::new(("notes-table", id)).spacing([24.0, 6.0]).show(ui, |ui| {
        for (i, row) in rows.iter().enumerate() {
            for cell in row {
                if i == 0 {
                    ui.label(RichText::new(plain(cell)).font(theme::semibold(size::SMALL)).color(t.dim));
                } else {
                    ui.label(job(cell, t.text));
                }
            }
            ui.end_row();
        }
    });
}

fn line(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(job(text, color)).wrap());
}

/// With what is `**bold**` in it bold.
fn job(text: &str, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let format =
        |font_id: FontId| TextFormat { font_id, color, line_height: Some(LINE), ..TextFormat::default() };
    // Signs without a second one are only text.
    let parts: Vec<&str> = text.split("**").collect();
    if parts.len().is_multiple_of(2) {
        job.append(&plain(text), 0.0, format(theme::regular(size::BODY)));
        return job;
    }
    // Links can have bold parts, but hardly any do: each part by itself.
    for (i, part) in parts.iter().enumerate() {
        let font = if i % 2 == 1 { theme::semibold } else { theme::regular };
        job.append(&plain(part), 0.0, format(font(size::BODY)));
    }
    job
}

/// Without the signs for bold and code, and links as their text.
fn plain(text: &str) -> String {
    let mut rest = text.replace("**", "").replace('`', "");
    let mut out = String::new();
    while let Some(open) = rest.find('[') {
        let link = rest[open..].find("](").and_then(|middle| {
            let end = rest[open + middle..].find(')')?;
            Some((open + middle, open + middle + end))
        });
        let Some((middle, end)) = link else { break };
        out += &rest[..open];
        out += &rest[open + 1..middle];
        rest = rest[end + 1..].into();
    }
    out + &rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_without_signs() {
        assert_eq!(plain("**Fixed** `x` in [#12](https://a.b/12), and [this]"), "Fixed x in #12, and [this]");
        assert_eq!(plain("a [b](c"), "a [b](c");
        assert_eq!(job("a **b** c", Color32::WHITE).text, "a b c");
        assert_eq!(job("2 ** 3", Color32::WHITE).text, "2  3");
    }

    #[test]
    fn titles_and_dates() {
        assert_eq!(titled("**Lag**: gone. Really."), Some(("Lag", "gone. Really.")));
        assert_eq!(titled("**Lag.** Gone."), Some(("Lag", "Gone.")));
        assert_eq!(titled("**Lag**"), Some(("Lag", "")));
        assert_eq!(titled("**Lag** is gone."), None);
        assert_eq!(titled("No **lag**"), None);
        assert_eq!(date("2026-12-31").as_deref(), Some("31 December 2026"));
        assert_eq!((date(""), date("2026-13-01")), (None, None));
    }

    #[test]
    fn pieces() {
        let notes = "## New\n\n- **One**, over\n  two lines\n  - deeper\n\nText\nof two lines\n\n\
                     | A | B |\n|---|:-:|\n| `1` | 2 |\n\n### Downloads\n\n| File | For |\n|---|---|\n\
                     | x | y |\n\nTool can also update itself.\n\n# Thanks\nto all";
        let row = |cells: [&str; 2]| cells.map(str::to_owned).to_vec();
        assert_eq!(
            blocks(notes),
            [
                Block::Title("New".into()),
                Block::Item(0, "**One**, over two lines".into()),
                Block::Item(1, "deeper".into()),
                Block::Text("Text of two lines".into()),
                Block::Table(vec![row(["A", "B"]), row(["`1`", "2"])]),
                Block::Title("Thanks".into()),
                Block::Text("to all".into()),
            ]
        );
        assert!(blocks("\n<!-- nothing -->\n").is_empty());
    }
}
