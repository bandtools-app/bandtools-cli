use std::io::IsTerminal;

use anyhow::{Context, Result};
use serde_json::Value;
use tui::{
    Terminal,
    backend::TestBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Span, Spans},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap},
};

const TABLE_COLUMN_SPACING: u16 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputFormat {
    Json { pretty: bool },
    Plain,
    Tui { colour: bool },
}

impl OutputFormat {
    pub fn render(self, value: &Value) -> Result<String> {
        match self {
            OutputFormat::Json { pretty: false } => {
                serde_json::to_string(value).context("failed to render JSON")
            }
            OutputFormat::Json { pretty: true } => {
                serde_json::to_string_pretty(value).context("failed to render JSON")
            }
            OutputFormat::Plain => render_plain(value),
            OutputFormat::Tui { colour } => {
                render_tui(value, terminal_width(), colour && stdout_supports_colour())
            }
        }
    }
}

pub fn print_value(format: OutputFormat, value: &Value) -> Result<()> {
    println!("{}", format.render(value)?);
    Ok(())
}

fn render_tui(value: &Value, width: u16, colour: bool) -> Result<String> {
    let model = ResponseModel::from_value(value)?;
    let width = width.clamp(40, 140);
    if model.has_id_wider_than(object_column_widths(width - 2).1) {
        return Ok(model.render_plain());
    }
    // The layout has a one-cell margin and the table has a one-cell border on each side.
    let table_width = width - 4;
    let array_widths = match &model {
        ResponseModel::Array { columns, rows, .. } => {
            if let Some((id_index, label_index)) = key_column_indices(columns) {
                let id_width = observed_column_width(&columns[id_index], rows, id_index);
                let minimum_width =
                    id_width + usize::from(TABLE_COLUMN_SPACING) + columns[label_index].len();
                if minimum_width > usize::from(table_width) {
                    return Ok(model.render_plain());
                }
                key_column_widths(
                    columns,
                    rows,
                    table_width,
                    (id_index, id_width as u16),
                    label_index,
                )
            } else {
                array_column_widths(columns, rows, width - 2)
            }
        }
        _ => Vec::new(),
    };
    let header = HeaderModel::for_width(width);
    let header_height = header.height();
    let content_lines = model.content_line_count();
    let footer_height = model.footer_line_count().saturating_add(2).clamp(3, 8) as u16;
    let height = content_lines
        .saturating_add(header_height as usize)
        .saturating_add(4)
        .saturating_add(footer_height as usize)
        .clamp(12, 60) as u16;

    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).context("failed to create terminal renderer")?;

    terminal
        .draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(1)
                .constraints(
                    [
                        Constraint::Length(header_height),
                        Constraint::Min(5),
                        Constraint::Length(footer_height),
                    ]
                    .as_ref(),
                )
                .split(frame.size());

            let title = Paragraph::new(header.lines()).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Cyan)),
            );
            frame.render_widget(title, chunks[0]);

            model.render(frame, chunks[1], &array_widths);

            let footer = Paragraph::new(model.footer()).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Cyan))
                    .title(Span::styled("Meta", Style::default().fg(Color::Yellow))),
            );
            frame.render_widget(footer, chunks[2]);
        })
        .context("failed to render terminal response")?;

    Ok(buffer_to_string(terminal.backend().buffer(), colour))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HeaderModel {
    Logo,
    Compact,
}

impl HeaderModel {
    fn for_width(width: u16) -> Self {
        if width >= 64 {
            Self::Logo
        } else {
            Self::Compact
        }
    }

    fn height(self) -> u16 {
        match self {
            Self::Logo => 7,
            Self::Compact => 3,
        }
    }

    fn lines(self) -> Vec<Spans<'static>> {
        match self {
            Self::Logo => vec![
                Spans::from(Span::styled(
                    r" ____                  _ _____           _     ",
                    logo_style(),
                )),
                Spans::from(Span::styled(
                    r"| __ )  __ _ _ __   __| |_   _|__   ___ | |___ ",
                    logo_style(),
                )),
                Spans::from(Span::styled(
                    r"|  _ \ / _` | '_ \ / _` | | |/ _ \ / _ \| / __|",
                    logo_style(),
                )),
                Spans::from(Span::styled(
                    r"| |_) | (_| | | | | (_| | | | (_) | (_) | \__ \",
                    logo_style(),
                )),
                Spans::from(Span::styled(
                    r"|____/ \__,_|_| |_|\__,_| |_|\___/ \___/|_|___/",
                    logo_style(),
                )),
            ],
            Self::Compact => vec![Spans::from(vec![
                Span::styled(
                    "BandTools",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" response"),
            ])],
        }
    }
}

fn logo_style() -> Style {
    Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD)
}

#[derive(Debug)]
enum ResponseModel {
    Array {
        title: String,
        rows: Vec<Vec<String>>,
        columns: Vec<String>,
        footer: Vec<Spans<'static>>,
    },
    Object {
        title: String,
        rows: Vec<(String, String)>,
        footer: Vec<Spans<'static>>,
    },
    Text {
        title: String,
        lines: Vec<Spans<'static>>,
        footer: Vec<Spans<'static>>,
    },
}

impl ResponseModel {
    fn from_value(value: &Value) -> Result<Self> {
        let footer = footer_lines(value);
        let data = value.get("data").unwrap_or(value);

        match data {
            Value::Array(items) => {
                let columns = array_columns(items);
                if columns.is_empty() {
                    return Ok(Self::Text {
                        title: "Data".to_string(),
                        lines: vec![Spans::from("No items returned")],
                        footer,
                    });
                }

                let rows = items
                    .iter()
                    .map(|item| {
                        columns
                            .iter()
                            .map(|column| {
                                item.get(column)
                                    .map(format_value)
                                    .unwrap_or_else(|| "-".to_string())
                            })
                            .collect()
                    })
                    .collect();

                Ok(Self::Array {
                    title: format!("Data: {} item(s)", items.len()),
                    rows,
                    columns,
                    footer,
                })
            }
            Value::Object(object) => {
                let rows = object
                    .iter()
                    .map(|(key, value)| (key.clone(), format_value(value)))
                    .collect();
                Ok(Self::Object {
                    title: "Data".to_string(),
                    rows,
                    footer,
                })
            }
            _ => Ok(Self::Text {
                title: "Data".to_string(),
                lines: vec![Spans::from(format_value(data))],
                footer,
            }),
        }
    }

    /// Whether an object has an ID that its table would cut short. IDs are copied into scripts and
    /// other commands, so they must be shown in full.
    fn has_id_wider_than(&self, width: u16) -> bool {
        matches!(self, Self::Object { rows, .. } if rows.iter().any(|(key, value)| {
            (key == "id" || key.ends_with("_id"))
                && Span::raw(value.as_str()).width() > usize::from(width)
        }))
    }

    fn content_line_count(&self) -> usize {
        match self {
            Self::Array { rows, .. } => rows.len().saturating_add(3),
            Self::Object { rows, .. } => rows.len().saturating_add(2),
            Self::Text { lines, .. } => lines.len().saturating_add(2),
        }
    }

    fn footer(&self) -> Vec<Spans<'static>> {
        match self {
            Self::Array { footer, .. }
            | Self::Object { footer, .. }
            | Self::Text { footer, .. } => footer.clone(),
        }
    }

    fn footer_line_count(&self) -> usize {
        match self {
            Self::Array { footer, .. }
            | Self::Object { footer, .. }
            | Self::Text { footer, .. } => footer.len(),
        }
    }

    fn render<B: tui::backend::Backend>(
        &self,
        frame: &mut tui::Frame<B>,
        area: Rect,
        array_widths: &[u16],
    ) {
        match self {
            Self::Array {
                title,
                rows,
                columns,
                ..
            } => {
                let visible_columns = array_widths
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(_, width)| *width > 0);
                let header = Row::new(visible_columns.clone().map(|(index, _)| {
                    Cell::from(columns[index].as_str()).style(
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    )
                }))
                .bottom_margin(1);
                let widths = visible_columns
                    .clone()
                    .map(|(_, width)| Constraint::Length(width))
                    .collect::<Vec<_>>();
                let rows = rows.iter().map(|row| {
                    Row::new(visible_columns.clone().map(|(index, width)| {
                        Cell::from(truncate(&row[index], width as usize))
                            .style(Style::default().fg(Color::LightGreen))
                    }))
                });
                let table = Table::new(rows)
                    .header(header)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_style(Style::default().fg(Color::Cyan))
                            .title(Span::styled(
                                title.as_str(),
                                Style::default().fg(Color::Yellow),
                            )),
                    )
                    .widths(&widths)
                    .column_spacing(TABLE_COLUMN_SPACING);
                frame.render_widget(table, area);
            }
            Self::Object { title, rows, .. } => {
                let rows = rows.iter().map(|(key, value)| {
                    Row::new(vec![
                        Cell::from(key.clone()).style(
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Cell::from(value.clone()).style(Style::default().fg(Color::LightGreen)),
                    ])
                });
                let (key_width, value_width) = object_column_widths(area.width);
                let widths = [
                    Constraint::Length(key_width),
                    Constraint::Length(value_width),
                ];
                let table = Table::new(rows)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_style(Style::default().fg(Color::Cyan))
                            .title(Span::styled(
                                title.as_str(),
                                Style::default().fg(Color::Yellow),
                            )),
                    )
                    .widths(&widths)
                    .column_spacing(2);
                frame.render_widget(table, area);
            }
            Self::Text { title, lines, .. } => {
                let paragraph = Paragraph::new(lines.clone())
                    .style(Style::default().fg(Color::LightGreen))
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_style(Style::default().fg(Color::Cyan))
                            .title(Span::styled(
                                title.as_str(),
                                Style::default().fg(Color::Yellow),
                            )),
                    )
                    .wrap(Wrap { trim: false });
                frame.render_widget(paragraph, area);
            }
        }
    }

    fn render_plain(&self) -> String {
        let mut lines = Vec::new();

        match self {
            Self::Array {
                title,
                rows,
                columns,
                ..
            } => {
                lines.push(title.clone());
                if !columns.is_empty() {
                    let widths = plain_column_widths(columns, rows);
                    lines.push(join_plain_row(columns, &widths));
                    lines.extend(rows.iter().map(|row| join_plain_row(row, &widths)));
                }
            }
            Self::Object { title, rows, .. } => {
                lines.push(title.clone());
                let key_width = rows
                    .iter()
                    .map(|(key, _)| key.chars().count())
                    .max()
                    .unwrap_or(0);
                lines.extend(
                    rows.iter()
                        .map(|(key, value)| format!("{key:key_width$}: {value}")),
                );
            }
            Self::Text {
                title, lines: body, ..
            } => {
                lines.push(title.clone());
                lines.extend(body.iter().map(spans_to_text));
            }
        }

        lines.push(String::new());
        lines.push("Meta".to_string());
        lines.extend(self.footer().iter().map(spans_to_text));

        lines.join("\n")
    }
}

fn render_plain(value: &Value) -> Result<String> {
    Ok(ResponseModel::from_value(value)?.render_plain())
}

fn array_columns(items: &[Value]) -> Vec<String> {
    let preferred = [
        "id",
        "email_address",
        "subject",
        "name",
        "filename",
        "status",
        "state",
        "media_type",
        "byte_size",
        "confirmed",
        "source",
        "created_at",
        "updated_at",
    ];
    let mut columns = Vec::new();

    for key in preferred {
        if items
            .iter()
            .any(|item| item.get(key).is_some_and(is_displayable))
        {
            columns.push(key.to_string());
        }
    }

    for item in items {
        if let Some(object) = item.as_object() {
            for (key, value) in object {
                if columns.len() >= 6 {
                    return columns;
                }
                if is_displayable(value) && !columns.iter().any(|column| column == key) {
                    columns.push(key.clone());
                }
            }
        }
    }

    columns
}

fn footer_lines(value: &Value) -> Vec<Spans<'static>> {
    let mut lines = Vec::new();
    if let Some(request_id) = value.pointer("/meta/request_id").and_then(Value::as_str) {
        lines.push(Spans::from(vec![
            Span::styled(
                "request_id: ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                request_id.to_string(),
                Style::default().fg(Color::LightGreen),
            ),
        ]));
    }

    if let Some(pagination) = value.pointer("/meta/pagination").and_then(Value::as_object) {
        let page = pagination
            .get("page")
            .map(format_value)
            .unwrap_or_else(|| "-".to_string());
        let total = pagination
            .get("total")
            .map(format_value)
            .unwrap_or_else(|| "-".to_string());
        let total_pages = pagination
            .get("total_pages")
            .map(format_value)
            .unwrap_or_else(|| "-".to_string());
        lines.push(Spans::from(vec![
            Span::styled("page ", Style::default().fg(Color::Yellow)),
            Span::styled(page, Style::default().fg(Color::LightGreen)),
            Span::raw(" of "),
            Span::styled(total_pages, Style::default().fg(Color::LightGreen)),
            Span::raw(", "),
            Span::styled(total, Style::default().fg(Color::LightGreen)),
            Span::raw(" total"),
        ]));
        if let Some(tags) = pagination.get("unknown_tags").and_then(Value::as_array)
            && !tags.is_empty()
        {
            lines.push(Spans::from(vec![
                Span::styled("unknown tags: ", Style::default().fg(Color::Yellow)),
                Span::raw(
                    tags.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            ]));
        }
    }

    if let Some(location) = value.get("location").and_then(Value::as_str) {
        lines.push(Spans::from(vec![
            Span::styled(
                "location: ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(location.to_string(), Style::default().fg(Color::LightGreen)),
        ]));
    }

    if lines.is_empty() {
        lines.push(Spans::from(Span::styled(
            "No metadata returned",
            Style::default().fg(Color::LightGreen),
        )));
    }

    lines
}

fn is_displayable(value: &Value) -> bool {
    matches!(
        value,
        Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null
    )
}

fn format_value(value: &Value) -> String {
    match value {
        Value::Null => "-".to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => value.clone(),
        Value::Array(values) => format!("{} item(s)", values.len()),
        Value::Object(_) => serde_json::to_string(value).unwrap_or_else(|_| "{...}".to_string()),
    }
}

fn plain_column_widths(columns: &[String], rows: &[Vec<String>]) -> Vec<usize> {
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let content_width = rows
                .iter()
                .filter_map(|row| row.get(index))
                .map(|value| value.chars().count())
                .max()
                .unwrap_or(0);
            column.chars().count().max(content_width)
        })
        .collect()
}

fn join_plain_row(row: &[String], widths: &[usize]) -> String {
    row.iter()
        .enumerate()
        .map(|(index, value)| {
            let width = widths.get(index).copied().unwrap_or(0);
            format!("{value:width$}")
        })
        .collect::<Vec<_>>()
        .join("  ")
        .trim_end()
        .to_string()
}

fn spans_to_text(spans: &Spans<'_>) -> String {
    spans
        .0
        .iter()
        .map(|span| span.content.as_ref())
        .collect::<String>()
}

fn terminal_width() -> u16 {
    if !std::io::stdout().is_terminal() {
        return 100;
    }

    terminal_size::terminal_size()
        .map(|(width, _)| width.0)
        .unwrap_or(100)
}

fn stdout_supports_colour() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

/// Find the ID and label columns of media and newsletter lists. Their IDs are passed to other
/// commands, so they must be shown in full.
fn key_column_indices(columns: &[String]) -> Option<(usize, usize)> {
    let position = |name: &str| columns.iter().position(|column| column == name);
    let label_index = position("filename").or_else(|| position("subject"))?;
    let id_index = position("id").or_else(|| position("newsletter_id"))?;
    Some((id_index, label_index))
}

fn key_column_widths(
    columns: &[String],
    rows: &[Vec<String>],
    table_width: u16,
    (id_index, id_width): (usize, u16),
    label_index: usize,
) -> Vec<u16> {
    let mut widths = vec![0; columns.len()];
    widths[id_index] = id_width;
    let mut remaining = table_width - id_width;

    // Allocate space in priority order, then render the columns in their original order.
    let indices = std::iter::once(label_index)
        .chain((0..columns.len()).filter(|&index| index != id_index && index != label_index));
    for index in indices {
        let column = &columns[index];
        let available = remaining.saturating_sub(TABLE_COLUMN_SPACING);
        if usize::from(available) < Span::raw(column.as_str()).width() {
            continue;
        }
        let width = if index == label_index {
            observed_column_width(column, rows, index).min(usize::from(available)) as u16
        } else {
            desired_column_width(column, rows, index).min(available)
        };
        widths[index] = width;
        remaining -= width + TABLE_COLUMN_SPACING;
    }

    widths
}

fn array_column_widths(columns: &[String], rows: &[Vec<String>], area_width: u16) -> Vec<u16> {
    let count = columns.len();
    if count == 0 {
        return vec![area_width.saturating_sub(2)];
    }

    let usable = area_width
        .saturating_sub(2)
        .saturating_sub(count.saturating_sub(1) as u16 * TABLE_COLUMN_SPACING);
    let mut widths = columns
        .iter()
        .enumerate()
        .map(|(index, column)| desired_column_width(column, rows, index))
        .collect::<Vec<_>>();

    while widths.iter().sum::<u16>() > usable {
        let shrinkable = widths
            .iter()
            .enumerate()
            .filter(|(index, width)| **width > column_min_width(&columns[*index]))
            .max_by_key(|(_, width)| **width)
            .or_else(|| {
                widths
                    .iter()
                    .enumerate()
                    .filter(|(_, width)| **width > 1)
                    .max_by_key(|(_, width)| **width)
            });

        let Some((index, _)) = shrinkable else { break };

        widths[index] = widths[index].saturating_sub(1);
    }

    widths
}

fn desired_column_width(column: &str, rows: &[Vec<String>], index: usize) -> u16 {
    observed_column_width(column, rows, index).clamp(
        usize::from(column_min_width(column)),
        usize::from(column_width_cap(column)),
    ) as u16
}

fn observed_column_width(column: &str, rows: &[Vec<String>], index: usize) -> usize {
    rows.iter()
        .filter_map(|row| row.get(index))
        .map(|value| Span::raw(value.as_str()).width())
        .fold(Span::raw(column).width(), usize::max)
}

fn column_width_cap(column: &str) -> u16 {
    match column {
        "id" => 24,
        "status" | "source" => 14,
        "email_address" => 28,
        "subject" => 34,
        "name" => 24,
        "confirmed" => 10,
        "created_at" | "updated_at" => 20,
        _ => 16,
    }
}

fn column_min_width(column: &str) -> u16 {
    match column {
        "id" => 16,
        "subject" => 22,
        "email_address" | "name" => 18,
        "created_at" | "updated_at" => 14,
        "status" | "source" | "lock_version" => 8,
        "confirmed" => 6,
        _ => 8,
    }
}

fn object_column_widths(area_width: u16) -> (u16, u16) {
    let usable = area_width.saturating_sub(4);
    let key_width = usable.saturating_mul(35).saturating_div(100).clamp(12, 28);
    let value_width = usable.saturating_sub(key_width).max(10);

    (key_width, value_width)
}

fn truncate(value: &str, max_width: usize) -> String {
    let span = Span::raw(value);
    if span.width() <= max_width {
        return value.to_string();
    }

    let mut remaining = max_width - 1;
    let mut truncated = String::new();
    for grapheme in span.styled_graphemes(Style::default()) {
        let width = Span::raw(grapheme.symbol).width();
        if width > remaining {
            break;
        }
        truncated.push_str(grapheme.symbol);
        remaining -= width;
    }
    truncated.push('…');
    truncated
}

fn buffer_to_string(buffer: &tui::buffer::Buffer, colour: bool) -> String {
    let area = buffer.area;
    let mut lines = Vec::new();

    for y in area.y..area.y + area.height {
        let mut line = String::new();
        let last_content_x = (area.x..area.x + area.width)
            .rev()
            .find(|x| !buffer.get(*x, y).symbol.trim().is_empty());

        if let Some(last_content_x) = last_content_x {
            let mut current_style = CellStyle::default();
            let mut x = area.x;
            while x <= last_content_x {
                let cell = buffer.get(x, y);
                if colour {
                    let style = CellStyle::from_cell(cell);
                    if style != current_style {
                        line.push_str(style.ansi_transition());
                        current_style = style;
                    }
                }
                line.push_str(cell.symbol.as_str());
                x += Span::raw(cell.symbol.as_str()).width().max(1) as u16;
            }

            if colour && current_style.is_styled() {
                line.push_str("\x1b[0m");
            }
        }
        lines.push(line);
    }

    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }

    lines.join("\n")
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct CellStyle {
    fg: Option<Color>,
    bold: bool,
}

impl CellStyle {
    fn from_cell(cell: &tui::buffer::Cell) -> Self {
        Self {
            fg: match cell.fg {
                Color::Reset => None,
                colour => Some(colour),
            },
            bold: cell.modifier.contains(Modifier::BOLD),
        }
    }

    fn is_styled(self) -> bool {
        self.fg.is_some() || self.bold
    }

    fn ansi_transition(self) -> &'static str {
        match (self.fg, self.bold) {
            (None, false) => "\x1b[0m",
            (Some(Color::Cyan), false) => "\x1b[36m",
            (Some(Color::Cyan), true) => "\x1b[1;36m",
            (Some(Color::LightGreen), false) => "\x1b[92m",
            (Some(Color::LightGreen), true) => "\x1b[1;92m",
            (Some(Color::Yellow), false) => "\x1b[33m",
            (Some(Color::Yellow), true) => "\x1b[1;33m",
            (_, false) => "\x1b[0m",
            (_, true) => "\x1b[1m",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_array_response_as_terminal_ui() {
        let value = json!({
            "data": [
                {
                    "id": "sub_1",
                    "email_address": "fan@example.com",
                    "confirmed": true
                }
            ],
            "meta": {
                "request_id": "req_test",
                "pagination": {
                    "page": 1,
                    "per_page": 25,
                    "total": 1,
                    "total_pages": 1,
                    "next_page": null,
                    "prev_page": null
                }
            }
        });

        let rendered = render_tui(&value, 100, false).unwrap();

        assert!(rendered.contains(r"| __ )  __ _ _ __   __| |_   _|__   ___ | |___ "));
        assert!(rendered.contains("fan@example.com"));
        assert!(rendered.contains("req_test"));
        assert!(rendered.contains("page 1 of 1, 1 total"));
    }

    #[test]
    fn renders_media_filenames_and_unknown_tags() {
        let value = json!({
            "data": [{
                "id": "med_1",
                "filename": "press.jpg",
                "attachment_id": "att_1",
                "byte_size": 13,
                "can_purge": false,
                "content_type": "image/jpeg",
                "created_at": "2026-11-29T12:00:00Z",
                "delivery_state": "private",
                "media_type": "image",
                "state": "ready"
            }],
            "meta": {
                "pagination": { "page": 1, "total": 1, "total_pages": 1, "unknown_tags": ["live"] }
            }
        });

        let rendered = OutputFormat::Plain.render(&value).unwrap();

        assert!(rendered.contains("press.jpg"));
        assert!(rendered.contains("unknown tags: live"));
    }

    #[test]
    fn narrow_media_table_preserves_ids_and_truncates_filenames_to_fit() {
        let id = "med_01JY3JGQ62WQ9MGQNJ5X1KHKES";
        let value = json!({"data": [{
            "id": id,
            "filename": "東京公演 - rehearsals and soundcheck.wav",
            "state": "ready",
            "media_type": "audio",
            "byte_size": 12345678,
            "created_at": "2026-11-29T12:00:00Z"
        }]});

        let rendered = render_tui(&value, 60, false).unwrap();

        assert!(rendered.contains(id));
        assert!(rendered.contains("東京公演 - rehearsals a…"));
        assert!(rendered.lines().all(|line| Span::raw(line).width() <= 60));
    }

    #[test]
    fn media_list_uses_plain_output_if_the_key_columns_cannot_fit() {
        let id = "med_01JY3JGQ62WQ9MGQNJ5X1KHKES";
        let filename = "rehearsal.wav";
        let value = json!({"data": [{"id": id, "filename": filename}]});

        let rendered = render_tui(&value, 40, false).unwrap();

        assert_eq!(rendered, render_plain(&value).unwrap());
        assert!(rendered.contains(id));
        assert!(rendered.contains(filename));
    }

    #[test]
    fn newsletter_tables_show_permanent_ids_in_full() {
        let id = "NL_7f476d6ca03e42afb91b7e6cca82a04a";
        let value = json!({"data": [{
            "id": id,
            "subject": "Tour announcement for the spring dates in Europe",
            "status": "draft",
            "created_at": "2026-12-29T09:00:00Z",
            "updated_at": "2026-12-29T10:00:00Z",
            "lock_version": 3,
            "lock": null
        }]});

        for width in [60, 80, 100, 140] {
            let rendered = render_tui(&value, width, false).unwrap();

            assert!(rendered.contains(id), "ID cut off at width {width}");
            assert!(rendered.contains("Tour ann"));
            assert!(
                rendered
                    .lines()
                    .all(|line| Span::raw(line).width() <= usize::from(width))
            );
        }
        assert_eq!(
            render_tui(&value, 40, false).unwrap(),
            render_plain(&value).unwrap()
        );
    }

    #[test]
    fn subscriber_deliveries_show_newsletter_ids_in_full() {
        let id = "NL_7f476d6ca03e42afb91b7e6cca82a04a";
        let value = json!({"data": [{
            "newsletter_id": id,
            "subject": "Tour announcement",
            "sent_at": "2026-12-01T10:00:00Z",
            "delivered_at": "2026-12-01T10:01:00Z",
            "status": "delivered"
        }]});

        let rendered = render_tui(&value, 80, false).unwrap();

        assert!(rendered.contains(id));
        assert!(rendered.contains("Tour announcement"));
    }

    #[test]
    fn account_ids_are_shown_in_full() {
        let id = "acct_3f9c1b7e2a5d4c8096e1f0a7b2d43c58";
        let value = json!({"data": {
            "id": "testusertwo",
            "account_id": id,
            "name": "Test User Two",
            "username": "testusertwo"
        }});

        for width in 40..=140 {
            let rendered = render_tui(&value, width, false).unwrap();

            assert!(rendered.contains(id), "ID cut off at width {width}");
        }
        assert_eq!(
            render_tui(&value, 60, false).unwrap(),
            render_plain(&value).unwrap()
        );
        assert!(render_tui(&value, 80, false).unwrap().contains('┌'));
    }

    #[test]
    fn tui_output_respects_narrow_terminal_width() {
        let value = json!({
            "data": {
                "api_url": "http://localhost:3000/api/v1",
                "config_path": "/tmp/bandtools/config.toml"
            }
        });

        let rendered = render_tui(&value, 60, false).unwrap();

        assert!(rendered.lines().all(|line| line.chars().count() <= 60));
    }

    #[test]
    fn json_output_pretty_prints_by_default() {
        let value = json!({"data": {"ok": true}});

        assert_eq!(
            OutputFormat::Json { pretty: true }.render(&value).unwrap(),
            "{\n  \"data\": {\n    \"ok\": true\n  }\n}"
        );
    }

    #[test]
    fn compact_json_output_stays_machine_readable() {
        let value = json!({"data": {"ok": true}});

        assert_eq!(
            OutputFormat::Json { pretty: false }.render(&value).unwrap(),
            r#"{"data":{"ok":true}}"#
        );
    }

    #[test]
    fn plain_output_omits_tui_ornamentation_and_colour() {
        let value = json!({
            "data": [
                {
                    "id": "sub_1",
                    "email_address": "fan@example.com",
                    "confirmed": true
                }
            ],
            "meta": {
                "request_id": "req_test"
            }
        });

        let rendered = OutputFormat::Plain.render(&value).unwrap();

        assert!(rendered.contains("Data: 1 item(s)"));
        assert!(rendered.contains("fan@example.com"));
        assert!(rendered.contains("request_id: req_test"));
        assert!(!rendered.contains("\x1b["));
        assert!(!rendered.contains("┌"));
        assert!(!rendered.contains("│"));
        assert!(!rendered.contains("└"));
    }

    #[test]
    fn tui_output_can_be_rendered_without_colour() {
        let value = json!({
            "data": {
                "name": "Release party",
                "status": "confirmed"
            },
            "meta": {
                "request_id": "req_test"
            }
        });

        let rendered = render_tui(&value, 100, false).unwrap();

        assert!(rendered.contains("Release party"));
        assert!(!rendered.contains("\x1b["));
    }

    #[test]
    fn array_widths_prioritise_id_and_subject() {
        let columns = vec![
            "id".to_string(),
            "subject".to_string(),
            "status".to_string(),
            "created_at".to_string(),
            "updated_at".to_string(),
            "lock_version".to_string(),
        ];
        let rows = vec![vec![
            "returning-to-mountain-biking".to_string(),
            "Returning To Mountain Biking After A Long Break".to_string(),
            "draft".to_string(),
            "2026-04-21T06:02:18Z".to_string(),
            "2026-04-21T06:33:52Z".to_string(),
            "0".to_string(),
        ]];

        let widths = array_column_widths(&columns, &rows, 100);

        assert!(widths[0] > widths[2]);
        assert!(widths[1] > widths[0]);
        assert!(widths[1] > widths[2]);
        assert!(widths[2] <= 8);
    }

    #[test]
    fn array_widths_fit_narrow_tables() {
        let columns = vec![
            "id".to_string(),
            "subject".to_string(),
            "status".to_string(),
            "created_at".to_string(),
            "updated_at".to_string(),
            "lock_version".to_string(),
        ];
        let rows = vec![vec![
            "returning-to-mountain-biking".to_string(),
            "Returning To Mountain Biking After A Long Break".to_string(),
            "draft".to_string(),
            "2026-04-21T06:02:18Z".to_string(),
            "2026-04-21T06:33:52Z".to_string(),
            "0".to_string(),
        ]];
        let area_width = 60_u16;
        let spacing = (columns.len().saturating_sub(1) * 2) as u16;
        let usable = area_width.saturating_sub(2).saturating_sub(spacing);

        let width_sum = array_column_widths(&columns, &rows, area_width)
            .into_iter()
            .sum::<u16>();

        assert!(width_sum <= usable);
    }

    #[test]
    fn tui_output_can_include_terminal_colour() {
        let value = json!({
            "data": {
                "name": "Release party",
                "status": "confirmed"
            },
            "meta": {
                "request_id": "req_test"
            }
        });

        let rendered = render_tui(&value, 100, true).unwrap();

        assert!(rendered.contains(r" ____                  _ _____           _     "));
        assert!(rendered.contains("\x1b[36m"));
        assert!(rendered.contains("\x1b[92m"));
        assert!(rendered.contains("\x1b[1;33m"));
    }
}
