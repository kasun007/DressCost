//! A project's full costing as a PDF, for sending to customers or staff.
//!
//! Shows what the project page shows: every item with its sizes, materials,
//! other costs, and its cost, selling price and profit per piece and for all
//! pieces, plus the project's total cost.

use crate::costing::{self, CostBreakdown};
use crate::error::{AppError, AppResult};
use crate::models::{Project, Workspace, SIZES};
use genpdf::elements::{Break, FrameCellDecorator, LinearLayout, Paragraph, TableLayout};
use genpdf::fonts::{FontData, FontFamily};
use genpdf::style::{Color, Style};
use genpdf::{Alignment, Element, Margins, PaperSize, SimplePageDecorator};
use serde_json::Value;

const REGULAR: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../fonts/Inter-Bold.ttf");

const NAVY: Color = Color::Rgb(23, 37, 84);
const MUTED: Color = Color::Rgb(100, 116, 139);
const GREEN: Color = Color::Rgb(21, 128, 61);

/// "LKR 12,345.60": the currency code, then the amount with thousands separators.
pub fn money(currency: &str, amount: f64) -> String {
    let amount = costing::round2(amount);
    let cents = (amount.abs() * 100.0).round() as u64;
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if amount < 0.0 { "-" } else { "" };
    format!("{sign}{currency} {grouped}.{:02}", cents % 100)
}

/// A quantity without needless trailing zeros: 2.5, 1, 0.125.
fn quantity(value: f64) -> String {
    let text = format!("{:.3}", costing::round3(value));
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "2026-11-20" → "20 Nov 2026".
fn long_date(date: &str) -> String {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").map_or_else(|_| date.to_string(), |d| d.format("%-d %b %Y").to_string())
}

/// A material's unit for a quantity: "1 yard", "35 yards", "2.5 kg".
fn units(unit: &str, quantity: f64) -> String {
    if quantity == 1.0 || unit == "kg" { unit.to_string() } else { format!("{unit}s") }
}

/// "dress" → "Dress".
pub fn label(value: &str) -> String {
    let mut chars = value.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn fonts() -> AppResult<FontFamily<FontData>> {
    let font = |bytes: &[u8]| {
        FontData::new(bytes.to_vec(), None).map_err(|e| AppError::Rule(format!("Could not load the PDF font: {e}")))
    };
    Ok(FontFamily { regular: font(REGULAR)?, bold: font(BOLD)?, italic: font(REGULAR)?, bold_italic: font(BOLD)? })
}

fn text(value: impl Into<String>, style: Style) -> Paragraph {
    Paragraph::new(genpdf::style::StyledString::new(value.into(), style))
}

fn right(value: impl Into<String>, style: Style) -> Paragraph {
    text(value, style).aligned(Alignment::Right)
}

/// A table with fine lines between cells.
fn table(weights: Vec<usize>) -> TableLayout {
    let mut table = TableLayout::new(weights);
    table.set_cell_decorator(FrameCellDecorator::new(false, false, false));
    table
}

/// Add a row of cells, each padded a little.
fn row(table: &mut TableLayout, cells: Vec<Paragraph>) -> AppResult<()> {
    let mut row = table.row();
    for cell in cells {
        row.push_element(cell.padded(Margins::vh(1, 1)));
    }
    row.push().map_err(|e| AppError::Rule(format!("Could not lay out the PDF: {e}")))
}

/// The cost lines for one piece and for all pieces, side by side.
fn totals_table(
    per_piece: &CostBreakdown,
    all: &CostBreakdown,
    pieces: i64,
    currency: &str,
    show_profit: bool,
) -> AppResult<TableLayout> {
    let bold = Style::new().bold();
    let muted = Style::new().with_color(MUTED);
    let mut totals = table(vec![3, 2, 2]);
    row(&mut totals, vec![text("", muted), right("Per piece", muted), right(if pieces == 1 { "1 piece".to_string() } else { format!("All {pieces} pieces") }, muted)])?;

    let lines: [(&str, f64, f64, Style); 5] = [
        ("Materials", per_piece.material_cost, all.material_cost, Style::new()),
        ("Other costs", per_piece.other_cost, all.other_cost, Style::new()),
        ("Total cost", per_piece.total_cost, all.total_cost, bold),
        ("Profit", per_piece.profit, all.profit, Style::new().with_color(GREEN)),
        ("Selling price", per_piece.selling_price, all.selling_price, bold),
    ];
    for (name, one, every, style) in lines {
        if !show_profit && (name == "Profit" || name == "Selling price") {
            continue;
        }
        row(&mut totals, vec![text(name, style), right(money(currency, one), style), right(money(currency, every), style)])?;
    }
    Ok(totals)
}

/// Render the project's costing to PDF bytes. Without `show_profit`, margins,
/// selling prices and profit are left out.
pub fn render_project(
    workspace: &Workspace,
    project: &Project,
    currency: &str,
    today: &str,
    show_profit: bool,
) -> AppResult<Vec<u8>> {
    let mut doc = genpdf::Document::new(fonts()?);
    doc.set_title(format!("{} costing", project.name));
    doc.set_paper_size(PaperSize::A4);
    doc.set_font_size(9);
    let mut decorator = SimplePageDecorator::new();
    decorator.set_margins(16);
    doc.set_page_decorator(decorator);

    let muted = Style::new().with_color(MUTED);

    // Header: project, where it lives, and its total cost.
    doc.push(text("DressCost · project costing", muted.with_font_size(8)));
    doc.push(Break::new(1.2));
    doc.push(text(&project.name, Style::new().bold().with_font_size(20).with_color(NAVY)));
    doc.push(text(format!("{} · costing as of {today}", workspace.name), muted));
    if let Some(description) = &project.description {
        doc.push(Break::new(0.5));
        doc.push(text(description, Style::new()));
    }

    let all = costing::total(&project.items);
    let pieces: i64 = project.items.iter().map(|item| item.quantity()).sum();
    doc.push(Break::new(1));
    let mut summary = table(vec![1, 1, 1, 1]);
    let mut labels = vec![text("Items", muted), text("Pieces", muted), text("Total cost", muted)];
    let big = Style::new().bold().with_font_size(12);
    let mut values = vec![
        text(project.items.len().to_string(), big),
        text(pieces.to_string(), big),
        text(money(currency, all.total_cost), big),
    ];
    if show_profit {
        labels.push(text("Selling value", muted));
        values.push(text(money(currency, all.selling_price), big));
    } else {
        labels.push(text("", muted));
        values.push(text("", big));
    }
    row(&mut summary, labels)?;
    row(&mut summary, values)?;
    doc.push(summary);

    if project.items.is_empty() {
        doc.push(Break::new(1));
        doc.push(text("This project has no items yet.", muted));
    }

    // Every item at a glance.
    if !project.items.is_empty() {
        section(&mut doc, "Items at a glance", "Cost of one piece and of all pieces; each item has its own page after this.");
        let mut columns = vec![("Item", 4, false), ("Pieces", 1, true), ("Cost each", 2, true)];
        if show_profit {
            columns.push(("Sells at", 2, true));
            columns.push(("Profit each", 2, true));
        }
        columns.push(("Total cost", 2, true));
        let mut body: Vec<Vec<String>> = project
            .items
            .iter()
            .map(|item| {
                let one = costing::per_piece(item);
                let mut cells = vec![item.name.clone(), item.quantity().to_string(), money(currency, one.total_cost)];
                if show_profit {
                    cells.push(money(currency, one.selling_price));
                    cells.push(money(currency, one.profit));
                }
                cells.push(money(currency, costing::all_pieces(item).total_cost));
                cells
            })
            .collect();
        let mut total = vec!["Total".to_string(), pieces.to_string(), String::new()];
        if show_profit {
            total.push(String::new());
            total.push(String::new());
        }
        total.push(money(currency, all.total_cost));
        body.push(total);
        doc.push(grid(&columns, body, true)?);
    }

    // One page per item, laid out like its panel in the app.
    for item in &project.items {
        doc.push(genpdf::elements::PageBreak::new());
        item_page(&mut doc, item, currency, show_profit)?;
    }

    finish(doc)
}

/// The colours of the item panel's sections in the app (`lib/tones.ts`).
const BLUE: Color = Color::Rgb(42, 120, 214);
const ORANGE: Color = Color::Rgb(214, 89, 38);
const VIOLET: Color = Color::Rgb(98, 80, 214);

/// A panel heading: the title in the section's colour, and what the
/// amounts are for.
fn panel_heading(title: &str, note: &str, color: Color) -> LinearLayout {
    let mut heading = LinearLayout::vertical();
    heading.push(Break::new(1.1));
    let mut line = Paragraph::default();
    line.push_styled(title.to_uppercase(), Style::new().bold().with_color(color).with_font_size(11));
    if !note.is_empty() {
        line.push_styled(format!("   {note}"), Style::new().with_color(MUTED));
    }
    heading.push(line);
    heading.push(Break::new(0.3));
    heading
}

/// One item's page: what it is, its price, then Materials, Other costs,
/// Cost summary and Sales, as in the app's item panel.
fn item_page(doc: &mut genpdf::Document, item: &crate::models::Item, currency: &str, show_profit: bool) -> AppResult<()> {
    let muted = Style::new().with_color(MUTED);
    let bold = Style::new().bold();
    let m = |amount: f64| money(currency, amount);
    let one = costing::per_piece(item);
    let all = costing::all_pieces(item);
    let pieces = item.quantity();
    let basis = if item.amounts_for_all { format!("for all {pieces} pieces") } else { "per piece".to_string() };

    // What it is.
    doc.push(text(&item.name, Style::new().bold().with_font_size(18).with_color(NAVY)));
    let sizes: Vec<String> = SIZES
        .iter()
        .zip(item.quantities)
        .filter(|(_, q)| *q > 0)
        .map(|((_, size), q)| format!("{size} {q}"))
        .collect();
    doc.push(text(
        format!("{} · saved {} · {pieces} pieces ({})", label(&item.item_type), long_date(item.saved_on()), sizes.join(" · ")),
        muted,
    ));

    // The price, big.
    doc.push(Break::new(0.8));
    let mut price = table(vec![1, 1, 1]);
    let big = Style::new().bold().with_font_size(14);
    if show_profit {
        row(&mut price, vec![text("Selling price each", muted), text("Cost each", muted), text("Profit each", muted)])?;
        row(
            &mut price,
            vec![
                text(m(one.selling_price), big.with_color(NAVY)),
                text(m(one.total_cost), big),
                text(m(one.profit), big.with_color(GREEN)),
            ],
        )?;
    } else {
        row(&mut price, vec![text("Cost each", muted), text(format!("Cost of all {pieces}"), muted), text("", muted)])?;
        row(&mut price, vec![text(m(one.total_cost), big), text(m(all.total_cost), big), text("", big)])?;
    }
    doc.push(price);
    if show_profit {
        doc.push(text(
            match item.fixed_price {
                Some(_) => format!("Fixed selling price · {}% on top of cost", quantity(costing::margin(item))),
                None => format!("Priced at a {}% margin on top of cost", quantity(item.profit_margin)),
            },
            muted,
        ));
    }

    // Materials.
    doc.push(panel_heading("Materials", &basis, BLUE));
    if item.materials.is_empty() {
        doc.push(text("No materials.", muted));
    } else {
        let mut materials = table(vec![5, 4, 2]);
        for line in &item.materials {
            row(
                &mut materials,
                vec![
                    text(&line.material.name, Style::new()),
                    text(
                        format!("{} {} × {}", quantity(line.quantity), units(&line.material.unit, line.quantity), m(line.material.unit_price)),
                        muted,
                    ),
                    right(m(line.quantity * line.material.unit_price), Style::new()),
                ],
            )?;
        }
        let entered = if item.amounts_for_all { all.material_cost } else { one.material_cost };
        row(&mut materials, vec![text("Materials total", bold), text("", muted), right(m(entered), bold)])?;
        doc.push(materials);
    }

    // Other costs.
    doc.push(panel_heading("Other costs", &basis, ORANGE));
    if item.costs.is_empty() {
        doc.push(text("No other costs.", muted));
    } else {
        let mut costs = table(vec![9, 2]);
        for cost in &item.costs {
            row(&mut costs, vec![text(&cost.name, Style::new()), right(m(cost.amount), Style::new())])?;
        }
        let entered = if item.amounts_for_all { all.other_cost } else { one.other_cost };
        row(&mut costs, vec![text("Other costs total", bold), right(m(entered), bold)])?;
        doc.push(costs);
    }

    // Cost summary: one piece and all pieces side by side.
    doc.push(panel_heading("Cost summary", "", VIOLET));
    doc.push(totals_table(&one, &all, pieces, currency, show_profit)?);

    // Sales: what is made, sold and left.
    let stock = crate::sales::Stock::of(item);
    doc.push(panel_heading("Sales", "", GREEN));
    let mut figures = table(vec![1, 1, 1, 2]);
    row(
        &mut figures,
        vec![text("Made", muted), text("Sold", muted), text("Left", muted), text(if show_profit { "Sold for" } else { "" }, muted)],
    )?;
    let sold_percent = stock.sold_percent().map_or_else(String::new, |p| format!(" ({}%)", quantity(p)));
    row(
        &mut figures,
        vec![
            text(stock.made_total().to_string(), Style::new().bold().with_font_size(12)),
            text(format!("{}{sold_percent}", stock.sold_total()), Style::new().bold().with_font_size(12).with_color(GREEN)),
            text(stock.left_total().to_string(), Style::new().bold().with_font_size(12)),
            text(if show_profit { m(stock.sales_value) } else { String::new() }, Style::new().bold().with_font_size(12)),
        ],
    )?;
    doc.push(figures);
    if stock.sold_total() > 0 {
        doc.push(Break::new(0.4));
        let mut by_size = table(vec![2, 1, 1, 1]);
        row(&mut by_size, vec![text("Size", muted), right("Made", muted), right("Sold", muted), right("Left", muted)])?;
        for (index, (_, size)) in SIZES.iter().enumerate() {
            if stock.made[index] == 0 && stock.sold[index] == 0 {
                continue;
            }
            row(
                &mut by_size,
                vec![
                    text(*size, Style::new()),
                    right(stock.made[index].to_string(), Style::new()),
                    right(stock.sold[index].to_string(), Style::new()),
                    right(stock.left(index).to_string(), Style::new()),
                ],
            )?;
        }
        if stock.sold_no_size > 0 {
            row(
                &mut by_size,
                vec![
                    text("No size given", Style::new()),
                    right("—", muted),
                    right(stock.sold_no_size.to_string(), Style::new()),
                    right("—", muted),
                ],
            )?;
        }
        doc.push(by_size);
    } else {
        doc.push(text("No sales recorded yet.", muted));
    }
    Ok(())
}

/// A project's stock and sales as a PDF: what is made, sold and left of
/// each item, in total and by size, then every sale. Without `show_profit`
/// the sales value is left out.
pub fn render_stock(
    workspace: &Workspace,
    project: &Project,
    currency: &str,
    today: &str,
    show_profit: bool,
) -> AppResult<Vec<u8>> {
    use crate::sales::Stock;

    let mut doc = genpdf::Document::new(fonts()?);
    doc.set_title(format!("{} stock and sales", project.name));
    doc.set_paper_size(PaperSize::A4);
    doc.set_font_size(9);
    let mut decorator = SimplePageDecorator::new();
    decorator.set_margins(16);
    doc.set_page_decorator(decorator);
    let muted = Style::new().with_color(MUTED);
    let percent = |value: Option<f64>| value.map_or_else(|| "—".to_string(), |v| format!("{}%", quantity(v)));

    doc.push(text("DressCost · stock & sales", muted.with_font_size(8)));
    doc.push(Break::new(1.2));
    doc.push(text(&project.name, Style::new().bold().with_font_size(20).with_color(NAVY)));
    doc.push(text(format!("{} · stock as of {today}", workspace.name), muted));

    let stocks: Vec<(&crate::models::Item, Stock)> = project.items.iter().map(|item| (item, Stock::of(item))).collect();
    let made: i64 = stocks.iter().map(|(_, s)| s.made_total()).sum();
    let sold: i64 = stocks.iter().map(|(_, s)| s.sold_total()).sum();
    let value: f64 = stocks.iter().map(|(_, s)| s.sales_value).sum();
    let sold_percent = (made > 0).then(|| (sold as f64 / made as f64 * 1000.0).round() / 10.0);

    // The totals, big.
    doc.push(Break::new(1));
    let big = Style::new().bold().with_font_size(14);
    let mut summary = table(vec![1, 1, 1, 1, 2]);
    row(&mut summary, vec![text("Made", muted), text("Sold", muted), text("Left", muted), text("Sold %", muted), text(if show_profit { "Sales value" } else { "" }, muted)])?;
    row(
        &mut summary,
        vec![
            text(made.to_string(), big),
            text(sold.to_string(), big),
            text((made - sold).to_string(), big),
            text(percent(sold_percent), big),
            text(if show_profit { money(currency, value) } else { String::new() }, big),
        ],
    )?;
    doc.push(summary);

    if project.items.is_empty() {
        doc.push(Break::new(1));
        doc.push(text("This project has no items yet.", muted));
        return finish(doc);
    }

    // Each item.
    section(&mut doc, "By item", "Pieces made, sold and left, and how much of what was made is sold.");
    let mut columns = vec![("Item", 4, false), ("Made", 1, true), ("Sold", 1, true), ("Left", 1, true), ("Sold %", 1, true)];
    if show_profit {
        columns.push(("Sales value", 2, true));
    }
    let mut body: Vec<Vec<String>> = stocks
        .iter()
        .map(|(item, s)| {
            let mut cells = vec![
                item.name.clone(),
                s.made_total().to_string(),
                s.sold_total().to_string(),
                s.left_total().to_string(),
                percent(s.sold_percent()),
            ];
            if show_profit {
                cells.push(money(currency, s.sales_value));
            }
            cells
        })
        .collect();
    let mut total = vec!["Total".to_string(), made.to_string(), sold.to_string(), (made - sold).to_string(), percent(sold_percent)];
    if show_profit {
        total.push(money(currency, value));
    }
    body.push(total);
    doc.push(grid(&columns, body, true)?);

    // Each size: what is left of what was made.
    section(&mut doc, "Left by size", "Pieces left of those made, in each size.");
    let body: Vec<Vec<String>> = stocks
        .iter()
        .map(|(item, s)| {
            let mut cells = vec![item.name.clone()];
            for size in 0..4 {
                cells.push(if s.made[size] == 0 && s.sold[size] == 0 {
                    "—".to_string()
                } else {
                    format!("{} of {}", s.left(size), s.made[size])
                });
            }
            cells.push(format!("{} of {}", s.left_total(), s.made_total()));
            cells
        })
        .collect();
    doc.push(grid(
        &[("Item", 4, false), ("Small", 1, true), ("Medium", 1, true), ("Large", 1, true), ("XL", 1, true), ("All sizes", 1, true)],
        body,
        false,
    )?);

    // Every sale, newest first.
    section(&mut doc, "Sales", "Each sale recorded, newest first.");
    let mut sales: Vec<(&crate::models::Item, &crate::models::Sale)> =
        project.items.iter().flat_map(|item| item.sales.iter().map(move |sale| (item, sale))).collect();
    sales.sort_by(|a, b| b.1.sold_on.cmp(&a.1.sold_on).then(b.1.id.cmp(&a.1.id)));
    if sales.is_empty() {
        doc.push(text("No sales recorded yet.", muted));
    } else {
        let mut columns = vec![("Date", 2, false), ("Item", 3, false), ("Pieces", 1, true), ("Sizes", 2, false), ("Note", 3, false)];
        if show_profit {
            columns.push(("Value", 2, true));
        }
        let price = |item: &crate::models::Item| costing::per_piece(item).selling_price;
        let body = sales
            .iter()
            .map(|(item, sale)| {
                let mut sizes: Vec<String> = SIZES
                    .iter()
                    .zip(sale.quantities)
                    .filter(|(_, q)| *q > 0)
                    .map(|((_, label), q)| format!("{} {q}", if *label == "XL" { "XL" } else { &label[..1] }))
                    .collect();
                if sale.no_size > 0 {
                    sizes.push(if sizes.is_empty() { "No size".to_string() } else { format!("no size {}", sale.no_size) });
                }
                let mut cells = vec![
                    long_date(&sale.sold_on),
                    item.name.clone(),
                    sale.pieces().to_string(),
                    sizes.join(" · "),
                    sale.note.clone().unwrap_or_default(),
                ];
                if show_profit {
                    cells.push(money(currency, price(item) * sale.pieces() as f64));
                }
                cells
            })
            .collect();
        doc.push(grid(&columns, body, false)?);
    }

    finish(doc)
}

/// "Summer collection stock and sales.pdf".
pub fn stock_file_name(project: &Project, extension: &str) -> String {
    format!("{} stock and sales.{extension}", safe(&project.name))
}

/// Replace characters that can't be in a file name.
fn safe(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || " -_'().,&".contains(c) { c } else { '-' }).collect();
    name.trim().to_string()
}

/// A safe file name, e.g. "Summer collection costing.pdf" for extension "pdf".
pub fn file_name(project: &Project, extension: &str) -> String {
    format!("{} costing.{extension}", safe(&project.name))
}

// The cost report ---------------------------------------------------------------

/// The report's file name, e.g. "DressCost report - 2026 Fashion.pdf".
pub fn report_file_name(report: &Value, extension: &str) -> String {
    format!("DressCost report - {}.{extension}", safe(&report_title(report)))
}

/// What the report is focused on: "All workspaces", a workspace or a project.
pub fn report_title(report: &Value) -> String {
    report["scope"]["name"].as_str().unwrap_or("All workspaces").to_string()
}

/// "2026 Fashion › Summer · Labour costs only · 1 Jan 2026 – 31 Mar 2026 · as of 20 Nov 2026".
pub fn report_details(report: &Value, today: &str) -> String {
    let mut parts = Vec::new();
    if let Some(path) = report["scope"]["path"].as_array() {
        parts.push(path.iter().filter_map(|step| step["name"].as_str()).collect::<Vec<_>>().join(" › "));
    }
    let filters = &report["filters"];
    if let Some(cost_type) = filters["cost_type"].as_str() {
        parts.push(format!("{cost_type} costs only"));
    }
    match (filters["from"].as_str(), filters["to"].as_str()) {
        (Some(from), Some(to)) => parts.push(format!("{} – {}", long_date(from), long_date(to))),
        (Some(from), None) => parts.push(format!("from {}", long_date(from))),
        (None, Some(to)) => parts.push(format!("up to {}", long_date(to))),
        (None, None) => parts.push("all dates".into()),
    }
    parts.push(format!("as of {today}"));
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub(crate) fn num(value: &Value) -> f64 {
    value.as_f64().unwrap_or_default()
}

pub(crate) fn txt(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub(crate) fn rows(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], |a| a.as_slice())
}

fn percent(value: &Value) -> String {
    value.as_f64().map_or_else(|| "—".to_string(), |v| format!("{}%", quantity(v)))
}

/// A section heading with a line of explanation.
fn section(doc: &mut genpdf::Document, title: &str, description: &str) {
    let mut block = LinearLayout::vertical();
    block.push(Break::new(1.4));
    block.push(text(title, Style::new().bold().with_font_size(13).with_color(NAVY)));
    block.push(text(description, Style::new().with_color(MUTED)));
    block.push(Break::new(0.4));
    doc.push(block);
}

/// A table with a header row; columns are (title, width weight, right-aligned).
/// With `total`, the last row is bold.
fn grid(columns: &[(&str, usize, bool)], body: Vec<Vec<String>>, total: bool) -> AppResult<TableLayout> {
    let muted = Style::new().with_color(MUTED);
    let mut table = table(columns.iter().map(|c| c.1).collect());
    let cell = |value: String, right_aligned: bool, style: Style| {
        if right_aligned { right(value, style) } else { text(value, style) }
    };
    row(&mut table, columns.iter().map(|(title, _, r)| cell(title.to_string(), *r, muted)).collect())?;
    let count = body.len();
    for (i, values) in body.into_iter().enumerate() {
        let style = if total && i + 1 == count { Style::new().bold() } else { Style::new() };
        row(&mut table, values.into_iter().zip(columns).map(|(v, (_, _, r))| cell(v, *r, style)).collect())?;
    }
    Ok(table)
}

/// Render the reports page (as built by `report::build`) to PDF bytes.
/// Without `show_profit`, selling value and the Profit section are left out.
pub fn render_report(report: &Value, currency: &str, today: &str, show_profit: bool) -> AppResult<Vec<u8>> {
    let m = |value: &Value| money(currency, num(value));
    let mut doc = genpdf::Document::new(fonts()?);
    doc.set_title(format!("DressCost report – {}", report_title(report)));
    doc.set_paper_size(PaperSize::A4);
    doc.set_font_size(9);
    let mut decorator = SimplePageDecorator::new();
    decorator.set_margins(16);
    doc.set_page_decorator(decorator);
    let muted = Style::new().with_color(MUTED);

    doc.push(text("DressCost · cost report", muted.with_font_size(8)));
    doc.push(Break::new(1.2));
    doc.push(text(report_title(report), Style::new().bold().with_font_size(20).with_color(NAVY)));
    doc.push(text(report_details(report, today), muted));

    let summary = &report["summary"];
    let profit = &report["profit"]["total"];
    if summary["items_count"].as_u64().unwrap_or(0) == 0 {
        doc.push(Break::new(1));
        doc.push(text("No items match these filters.", muted));
        sales_section(&mut doc, report, currency, show_profit)?;
        return finish(doc);
    }

    doc.push(Break::new(1));
    let big = Style::new().bold().with_font_size(11);
    let mut tiles = table(vec![2, 2, 2, 5, 5, 5]);
    let profit_label = format!("Profit ({} margin)", percent(&profit["margin"]));
    let mut labels = vec!["Items", "Projects", "Pieces", "Total cost"];
    let mut values = vec![
        text(txt(&summary["items_count"]), big),
        text(txt(&summary["projects_count"]), big),
        text(txt(&summary["pieces"]), big),
        text(m(&summary["total_cost"]), big),
    ];
    if show_profit {
        labels.extend(["Selling value", profit_label.as_str()]);
        values.push(text(m(&profit["selling_price"]), big));
        values.push(text(m(&profit["profit"]), big.with_color(GREEN)));
    } else {
        labels.extend(["", ""]);
        values.extend([text("", big), text("", big)]);
    }
    row(&mut tiles, labels.iter().map(|t| text(*t, muted)).collect())?;
    row(&mut tiles, values)?;
    doc.push(tiles);
    if show_profit && report["filters"]["cost_type"].is_string() {
        doc.push(text("Selling value and profit always count every costing type.", muted.with_font_size(8)));
    }

    // Where the money goes.
    let tree = rows(&report["tree"]);
    let level_total: f64 = tree.iter().map(|n| num(&n["total_cost"])).sum();
    section(&mut doc, "Where the money goes", "Each row's cost for all its pieces, its share and its largest costing type.");
    let mut body: Vec<Vec<String>> = tree
        .iter()
        .map(|n| {
            let largest = rows(&n["categories"]).first();
            vec![
                txt(&n["name"]),
                txt(&n["items_count"]),
                m(&n["total_cost"]),
                format!("{}%", quantity(crate::report::round1(num(&n["total_cost"]) / level_total.max(f64::MIN_POSITIVE) * 100.0))),
                largest.map_or_else(String::new, |c| format!("{} {}", txt(&c["name"]), m(&c["amount"]))),
            ]
        })
        .collect();
    body.push(vec!["Total".into(), txt(&summary["items_count"]), money(currency, level_total), "100%".into(), String::new()]);
    doc.push(grid(&[("Name", 4, false), ("Items", 1, true), ("Total cost", 3, true), ("Share", 1, true), ("Largest costing type", 4, false)], body, true)?);

    // Costing types.
    let categories = rows(&report["categories"]);
    let category_total: f64 = categories.iter().map(|c| num(&c["amount"])).sum();
    section(&mut doc, "What the money is spent on", "Each costing type's total and share.");
    let body = categories
        .iter()
        .map(|c| vec![txt(&c["name"]), m(&c["amount"]), percent(&json_share(num(&c["amount"]), category_total))])
        .collect();
    doc.push(grid(&[("Costing type", 4, false), ("Amount", 2, true), ("Share", 1, true)], body, false)?);

    // Profit.
    if show_profit {
    section(&mut doc, "Profit", "Expected profit if everything sells at its selling price. Margin is profit as a share of cost.");
    let mut body: Vec<Vec<String>> = rows(&report["profit"]["rows"])
        .iter()
        .map(|r| vec![txt(&r["name"]), m(&r["total_cost"]), m(&r["selling_price"]), m(&r["profit"]), percent(&r["margin"])])
        .collect();
    body.push(vec!["Total".into(), m(&profit["total_cost"]), m(&profit["selling_price"]), m(&profit["profit"]), percent(&profit["margin"])]);
    doc.push(grid(&[("Name", 4, false), ("Total cost", 2, true), ("Selling value", 2, true), ("Profit", 2, true), ("Margin", 1, true)], body, true)?);

    doc.push(Break::new(0.6));
    doc.push(text("Least profitable items", Style::new().bold()));
    let body = rows(&report["profit"]["least_profitable"])
        .iter()
        .map(|i| vec![txt(&i["name"]), txt(&i["project_name"]), percent(&i["margin"]), m(&i["profit_per_piece"]), m(&i["profit"])])
        .collect();
    doc.push(grid(&[("Item", 3, false), ("Project", 4, false), ("Margin", 1, true), ("Profit per piece", 2, true), ("Profit", 2, true)], body, false)?);

    doc.push(Break::new(0.6));
    doc.push(text("Margin spread", Style::new().bold()));
    let body = rows(&report["profit"]["bands"])
        .iter()
        .map(|b| vec![txt(&b["label"]), txt(&b["items_count"]), txt(&b["pieces"]), m(&b["total_cost"]), m(&b["profit"])])
        .collect();
    doc.push(grid(&[("Margin", 3, false), ("Items", 1, true), ("Pieces", 1, true), ("Total cost", 2, true), ("Profit", 2, true)], body, false)?);
    }

    // Over time.
    section(&mut doc, "Cost by year", "By the year items were saved, with the average cost per piece.");
    let years = rows(&report["years"]);
    let body = years
        .iter()
        .enumerate()
        .map(|(i, y)| {
            let change = if i == 0 {
                "First year".to_string()
            } else {
                let (now, before) = (num(&y["total_cost"]), num(&years[i - 1]["total_cost"]));
                let sign = if now >= before { "+" } else { "-" };
                let pct = if before > 0.0 { format!(" ({sign}{}%)", ((now - before).abs() / before * 100.0).round()) } else { String::new() };
                format!("{sign}{}{pct}", money(currency, (now - before).abs()))
            };
            vec![txt(&y["year"]), txt(&y["items_count"]), txt(&y["pieces"]), m(&y["total_cost"]), m(&y["cost_per_piece"]), change]
        })
        .collect();
    doc.push(grid(&[("Year", 1, false), ("Items", 1, true), ("Pieces", 1, true), ("Total cost", 2, true), ("Per piece", 2, true), ("Change", 3, true)], body, false)?);

    section(&mut doc, "Cost by quarter", "Quarters between the first and last item, split by costing type.");
    let names: Vec<String> = categories.iter().map(|c| txt(&c["name"])).take(4).collect();
    let mut columns: Vec<(&str, usize, bool)> = vec![("Quarter", 2, false), ("Items", 1, true), ("Total cost", 2, true)];
    columns.extend(names.iter().map(|n| (n.as_str(), 2, true)));
    let body = rows(&report["quarters"])
        .iter()
        .map(|q| {
            let mut cells = vec![txt(&q["label"]), txt(&q["items_count"]), m(&q["total_cost"])];
            for name in &names {
                let amount = rows(&q["categories"]).iter().find(|c| txt(&c["name"]) == *name).map_or(0.0, |c| num(&c["amount"]));
                cells.push(money(currency, amount));
            }
            cells
        })
        .collect();
    doc.push(grid(&columns, body, false)?);

    // Production.
    let production = &report["production"];
    section(&mut doc, "Cost per piece by item type", "The average, lowest and highest cost of one piece.");
    let body = rows(&production["cost_by_type"])
        .iter()
        .map(|t| {
            vec![
                txt(&t["label"]),
                txt(&t["items_count"]),
                txt(&t["pieces"]),
                m(&t["average"]),
                format!("{} ({})", m(&t["lowest"]["amount"]), txt(&t["lowest"]["name"])),
                format!("{} ({})", m(&t["highest"]["amount"]), txt(&t["highest"]["name"])),
            ]
        })
        .collect();
    doc.push(grid(&[("Type", 2, false), ("Items", 1, true), ("Pieces", 1, true), ("Average", 2, true), ("Lowest", 4, true), ("Highest", 4, true)], body, false)?);

    section(&mut doc, "Pieces by size", "How many pieces are made in each size.");
    let body = rows(&production["sizes"]).iter().map(|s| vec![txt(&s["label"]), txt(&s["pieces"]), percent(&s["share"])]).collect();
    doc.push(grid(&[("Size", 3, false), ("Pieces", 1, true), ("Share", 1, true)], body, false)?);

    section(&mut doc, "Biggest items", "The ten items that cost the most.");
    let body = rows(&production["biggest_by_cost"])
        .iter()
        .map(|i| vec![txt(&i["name"]), txt(&i["project_name"]), txt(&i["pieces"]), m(&i["cost_per_piece"]), m(&i["total_cost"])])
        .collect();
    doc.push(grid(&[("Item", 3, false), ("Project", 4, false), ("Pieces", 1, true), ("Per piece", 2, true), ("Total cost", 2, true)], body, false)?);

    // Materials.
    let materials = rows(&report["materials"]);
    if !materials.is_empty() {
        section(&mut doc, "Materials used", "How much of each material these items use, most expensive first.");
        let body = materials
            .iter()
            .map(|r| {
                vec![txt(&r["name"]), format!("{} {}", quantity(num(&r["quantity"])), txt(&r["unit"])), m(&r["unit_price"]), m(&r["cost"]), percent(&r["share"])]
            })
            .collect();
        doc.push(grid(&[("Material", 4, false), ("Quantity", 2, true), ("Price per unit", 2, true), ("Total spend", 2, true), ("Share", 1, true)], body, false)?);
    }

    sales_section(&mut doc, report, currency, show_profit)?;
    finish(doc)
}

/// Sales week by week, and by item. Sales value only with `show_profit`.
fn sales_section(doc: &mut genpdf::Document, report: &Value, currency: &str, show_profit: bool) -> AppResult<()> {
    let m = |value: &Value| money(currency, num(value));
    let sales = &report["sales"];
    let summary = &sales["summary"];
    let muted = Style::new().with_color(MUTED);

    section(doc, "Sales by week", "Pieces sold each week (Monday to Sunday), by the day they were sold.");
    if summary["pieces"].as_i64().unwrap_or(0) == 0 {
        doc.push(text("No sales recorded for these filters.", muted));
        return Ok(());
    }

    let mut line = format!(
        "{} pieces sold over {} weeks, {} a week on average.",
        txt(&summary["pieces"]),
        txt(&summary["weeks"]),
        quantity(num(&summary["average_per_week"]))
    );
    if let Some(best) = summary["best_week"]["label"].as_str() {
        line.push_str(&format!(" Best week: {best} ({} pieces).", txt(&summary["best_week"]["pieces"])));
    }
    if let Some(best) = summary["best_item"]["name"].as_str() {
        line.push_str(&format!(" Best seller: {best} ({} pieces).", txt(&summary["best_item"]["pieces"])));
    }
    if show_profit {
        line.push_str(&format!(" Sales value at selling prices: {}.", m(&summary["sales_value"])));
    }
    doc.push(text(line, Style::new()));
    doc.push(Break::new(0.4));

    let change = |value: &Value| match value.as_i64() {
        Some(c) if c > 0 => format!("+{c}"),
        Some(c) => c.to_string(),
        None => "—".into(),
    };
    let body = rows(&sales["weeks"])
        .iter()
        .map(|w| {
            let mut cells = vec![txt(&w["label"]), txt(&w["pieces"]), change(&w["change"])];
            if show_profit {
                cells.push(m(&w["sales_value"]));
            }
            cells
        })
        .collect();
    let mut columns = vec![("Week", 4, false), ("Pieces", 1, true), ("Change", 1, true)];
    if show_profit {
        columns.push(("Sales value", 2, true));
    }
    doc.push(grid(&columns, body, false)?);

    section(doc, "Sales by item", "Pieces made and sold, what is left (counting every sale), and how many sell each week.");
    let body = rows(&sales["items"])
        .iter()
        .map(|i| {
            let mut cells = vec![
                txt(&i["name"]),
                txt(&i["project_name"]),
                txt(&i["made"]),
                txt(&i["sold"]),
                txt(&i["left"]),
                percent(&i["sell_through"]),
                quantity(num(&i["per_week"])),
            ];
            if show_profit {
                cells.push(m(&i["sales_value"]));
            }
            cells
        })
        .collect();
    let mut columns = vec![
        ("Item", 3, false),
        ("Project", 3, false),
        ("Made", 1, true),
        ("Sold", 1, true),
        ("Left", 1, true),
        ("Sold %", 1, true),
        ("A week", 1, true),
    ];
    if show_profit {
        columns.push(("Sales value", 2, true));
    }
    doc.push(grid(&columns, body, false)?);
    Ok(())
}

fn json_share(part: f64, whole: f64) -> Value {
    if whole > 0.0 {
        serde_json::json!(crate::report::round1(part / whole * 100.0))
    } else {
        Value::Null
    }
}

fn finish(doc: genpdf::Document) -> AppResult<Vec<u8>> {
    let mut bytes = Vec::new();
    doc.render(&mut bytes).map_err(|e| AppError::Rule(format!("Could not create the PDF: {e}")))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::costing::tests::item;

    #[test]
    fn formats_money_with_thousands_separators() {
        assert_eq!(money("LKR", 1234567.5), "LKR 1,234,567.50");
        assert_eq!(money("USD", 0.0), "USD 0.00");
        assert_eq!(money("LKR", 999.999), "LKR 1,000.00");
    }

    #[test]
    fn renders_a_project_pdf() {
        let workspace = Workspace { id: 1, name: "2026 Fashion".into(), description: None, projects: vec![] };
        let project = Project {
            id: 1,
            workspace_id: 1,
            name: "Summer / collection".into(),
            description: Some("Resort wear.".into()),
            items: vec![item(&[(800.0, 2.5)], &[("Labour", 1500.0)], 25.0, [2, 3, 0, 1])],
        };

        let bytes = render_project(&workspace, &project, "LKR", "20 Nov 2026", true).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(render_project(&workspace, &project, "LKR", "20 Nov 2026", false).unwrap().starts_with(b"%PDF"));
        assert_eq!(file_name(&project, "pdf"), "Summer - collection costing.pdf");
    }

    #[test]
    fn renders_the_cost_report() {
        let mut db = crate::db::open_in_memory();
        crate::demo::load(&mut db).unwrap();
        let filters = crate::report::Filters { cost_type: Some("Labour".into()), from: Some("2026-01-01".into()), ..Default::default() };
        let report = crate::pages::reports(&db, filters).unwrap();

        assert!(render_report(&report, "LKR", "20 Nov 2026", true).unwrap().starts_with(b"%PDF"));
        assert!(crate::xlsx::render_report(&report, "LKR", "20 Nov 2026", true).unwrap().starts_with(b"PK"));
        let mut hidden = report.clone();
        crate::auth::hide_profit(&mut hidden);
        assert!(render_report(&hidden, "LKR", "20 Nov 2026", false).unwrap().starts_with(b"%PDF"));
        assert!(crate::xlsx::render_report(&hidden, "LKR", "20 Nov 2026", false).unwrap().starts_with(b"PK"));
        assert_eq!(report_file_name(&report, "pdf"), "DressCost report - All workspaces.pdf");
        assert!(report_details(&report, "20 Nov 2026").contains("Labour costs only · from 1 Jan 2026"));
    }
}

/// `cargo test preview_demo_pdf -- --ignored` writes a demo project's PDF and Excel file to
/// the temp folder, to check the layout by eye.
#[cfg(test)]
mod preview {
    #[test]
    #[ignore]
    fn preview_demo_pdf() {
        let mut db = crate::db::open_in_memory();
        crate::demo::load(&mut db).unwrap();
        let id: i64 = db.query_row("SELECT id FROM projects WHERE name = 'Perera wedding party'", [], |r| r.get(0)).unwrap();
        let (workspace, project) = crate::models::project(&db, id).unwrap();
        let bytes = super::render_project(&workspace, &project, "LKR", "20 Nov 2026", true).unwrap();
        let path = std::env::temp_dir().join("dresscost-preview.pdf");
        std::fs::write(&path, bytes).unwrap();
        println!("{}", path.display());

        let bytes = crate::xlsx::render_project(&workspace, &project, "LKR", "20 Nov 2026", true).unwrap();
        let path = std::env::temp_dir().join("dresscost-preview.xlsx");
        std::fs::write(&path, bytes).unwrap();
        println!("{}", path.display());

        let report = crate::pages::reports(&db, crate::report::Filters::default()).unwrap();
        let bytes = super::render_report(&report, "LKR", "20 Nov 2026", true).unwrap();
        let path = std::env::temp_dir().join("dresscost-report-preview.pdf");
        std::fs::write(&path, bytes).unwrap();
        println!("{}", path.display());
        let bytes = crate::xlsx::render_report(&report, "LKR", "20 Nov 2026", true).unwrap();
        let path = std::env::temp_dir().join("dresscost-report-preview.xlsx");
        std::fs::write(&path, bytes).unwrap();
        println!("{}", path.display());
    }
}
