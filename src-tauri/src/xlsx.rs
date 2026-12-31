//! A project's full costing as an Excel workbook.
//!
//! Three sheets: Items (sizes, pieces and the item's cost, profit and selling
//! price per piece and for all pieces, with totals), Materials and Other
//! costs. Amounts are real numbers in the app's currency, so they can be
//! summed and sorted in Excel.

use crate::costing;
use crate::error::{AppError, AppResult};
use crate::models::{Project, Workspace};
use rust_xlsxwriter::{Color, Format, FormatBorder, Workbook, Worksheet, XlsxError};
use serde_json::Value;

fn failed(error: XlsxError) -> AppError {
    AppError::Rule(format!("Could not create the Excel file: {error}"))
}

struct Formats {
    title: Format,
    muted: Format,
    header: Format,
    text: Format,
    number: Format,
    money: Format,
    total_label: Format,
    total_number: Format,
    total_money: Format,
    percent: Format,
    total_percent: Format,
}

impl Formats {
    fn new() -> Self {
        let money = "#,##0.00";
        let total = Format::new().set_bold().set_border_top(FormatBorder::Thin);

        Formats {
            title: Format::new().set_bold().set_font_size(16).set_font_color(Color::RGB(0x172554)),
            muted: Format::new().set_font_color(Color::RGB(0x64748B)),
            header: Format::new()
                .set_bold()
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(0x172554))
                .set_text_wrap(),
            text: Format::new(),
            number: Format::new().set_num_format("#,##0.###"),
            money: Format::new().set_num_format(money),
            total_label: total.clone(),
            total_number: total.clone().set_num_format("#,##0"),
            total_money: total.clone().set_num_format(money),
            percent: Format::new().set_num_format("0.0\"%\""),
            total_percent: total.set_num_format("0.0\"%\""),
        }
    }
}

/// Write a title block (project, workspace, date) and return the next free row.
fn title(sheet: &mut Worksheet, f: &Formats, heading: &str, subtitle: &str) -> AppResult<u32> {
    sheet.write_string_with_format(0, 0, heading, &f.title).map_err(failed)?;
    sheet.write_string_with_format(1, 0, subtitle, &f.muted).map_err(failed)?;
    Ok(3)
}

/// Write a header row and freeze the rows above and including it.
fn header(sheet: &mut Worksheet, f: &Formats, row: u32, columns: &[(&str, f64)]) -> AppResult<()> {
    for (col, (name, width)) in columns.iter().enumerate() {
        sheet.write_string_with_format(row, col as u16, *name, &f.header).map_err(failed)?;
        sheet.set_column_width(col as u16, *width).map_err(failed)?;
    }
    sheet.set_freeze_panes(row + 1, 0).map_err(failed)?;
    Ok(())
}

/// Render the project's costing to .xlsx bytes. Without `show_profit`,
/// margins, selling prices and profit are left out.
pub fn render_project(
    workspace: &Workspace,
    project: &Project,
    currency: &str,
    today: &str,
    show_profit: bool,
) -> AppResult<Vec<u8>> {
    let f = Formats::new();
    let mut book = Workbook::new();
    let subtitle = format!("{} · costing as of {today} · amounts in {currency}", workspace.name);

    // Items -----------------------------------------------------------------
    // Each column: header, width, whether it shows profit, and its cell.
    type Column = (&'static str, f64, bool, fn(&crate::models::Item) -> Cell);
    let columns: [Column; 16] = [
        ("Item", 32.0, false, |i| Cell::Text(i.name.clone())),
        ("Type", 11.0, false, |i| Cell::Text(crate::pdf::label(&i.item_type))),
        ("Saved", 12.0, false, |i| Cell::Text(i.saved_on().to_string())),
        ("Small", 8.0, false, |i| Cell::Number(i.quantities[0] as f64)),
        ("Medium", 8.0, false, |i| Cell::Number(i.quantities[1] as f64)),
        ("Large", 8.0, false, |i| Cell::Number(i.quantities[2] as f64)),
        ("XL", 8.0, false, |i| Cell::Number(i.quantities[3] as f64)),
        ("Pieces", 8.0, false, |i| Cell::Number(i.quantity() as f64)),
        ("Margin %", 9.0, true, |i| Cell::Number(costing::margin(i))),
        ("Materials per piece", 13.0, false, |i| Cell::Money(costing::per_piece(i).material_cost)),
        ("Other costs per piece", 13.0, false, |i| Cell::Money(costing::per_piece(i).other_cost)),
        ("Cost per piece", 13.0, false, |i| Cell::Money(costing::per_piece(i).total_cost)),
        ("Selling price per piece", 13.0, true, |i| Cell::Money(costing::per_piece(i).selling_price)),
        ("Total cost", 14.0, false, |i| Cell::Money(costing::all_pieces(i).total_cost)),
        ("Profit", 14.0, true, |i| Cell::Money(costing::all_pieces(i).profit)),
        ("Selling value", 14.0, true, |i| Cell::Money(costing::all_pieces(i).selling_price)),
    ];
    let shown: Vec<&Column> = columns.iter().filter(|c| show_profit || !c.2).collect();

    let total = costing::total(&project.items);
    let pieces: i64 = project.items.iter().map(|item| item.quantity()).sum();
    let mut body: Vec<Vec<Cell>> =
        project.items.iter().map(|item| shown.iter().map(|c| (c.3)(item)).collect()).collect();
    body.push(
        shown
            .iter()
            .map(|c| match c.0 {
                "Item" => Cell::Text("Total".into()),
                "Pieces" => Cell::Number(pieces as f64),
                "Total cost" => Cell::Money(total.total_cost),
                "Profit" => Cell::Money(total.profit),
                "Selling value" => Cell::Money(total.selling_price),
                _ => Cell::Text(String::new()),
            })
            .collect(),
    );
    let headers: Vec<(&str, f64)> = shown.iter().map(|c| (c.0, c.1)).collect();
    report_sheet(&mut book, &f, "Items", &project.name, &subtitle, &headers, body, true)?;

    // Materials -------------------------------------------------------------
    let sheet = book.add_worksheet().set_name("Materials").map_err(failed)?;
    let start = title(sheet, &f, &format!("{} — materials", project.name), &subtitle)?;
    header(
        sheet,
        &f,
        start,
        &[
            ("Item", 32.0),
            ("Material", 24.0),
            ("Unit", 8.0),
            ("Unit price", 12.0),
            ("Quantity per piece", 11.0),
            ("Cost per piece", 13.0),
            ("Pieces", 8.0),
            ("Total quantity", 11.0),
            ("Total cost", 14.0),
        ],
    )?;
    let mut row = start + 1;
    let mut materials_total = 0.0;
    for item in &project.items {
        for line in &item.materials {
            let pieces = item.quantity() as f64;
            let per_piece = costing::round2(line.quantity * line.material.unit_price * costing::to_piece(item));
            let all = if item.amounts_for_all {
                costing::round2(line.quantity * line.material.unit_price)
            } else {
                costing::round2(per_piece * pieces)
            };
            materials_total += all;
            sheet.write_string(row, 0, &item.name).map_err(failed)?;
            sheet.write_string(row, 1, &line.material.name).map_err(failed)?;
            sheet.write_string(row, 2, &line.material.unit).map_err(failed)?;
            sheet.write_number_with_format(row, 3, line.material.unit_price, &f.money).map_err(failed)?;
            sheet.write_number_with_format(row, 4, costing::round3(line.quantity * costing::to_piece(item)), &f.number).map_err(failed)?;
            sheet.write_number_with_format(row, 5, per_piece, &f.money).map_err(failed)?;
            sheet.write_number_with_format(row, 6, pieces, &f.number).map_err(failed)?;
            sheet.write_number_with_format(row, 7, costing::round3(line.quantity * costing::to_all(item)), &f.number).map_err(failed)?;
            sheet.write_number_with_format(row, 8, all, &f.money).map_err(failed)?;
            row += 1;
        }
    }
    sheet.write_string_with_format(row, 0, "Total", &f.total_label).map_err(failed)?;
    for col in 1..8 {
        sheet.write_blank(row, col, &f.total_label).map_err(failed)?;
    }
    sheet.write_number_with_format(row, 8, costing::round2(materials_total), &f.total_money).map_err(failed)?;

    // Other costs -----------------------------------------------------------
    let sheet = book.add_worksheet().set_name("Other costs").map_err(failed)?;
    let start = title(sheet, &f, &format!("{} — other costs", project.name), &subtitle)?;
    header(
        sheet,
        &f,
        start,
        &[("Item", 32.0), ("Costing type", 20.0), ("Amount per piece", 13.0), ("Pieces", 8.0), ("Total", 14.0)],
    )?;
    let mut row = start + 1;
    let mut costs_total = 0.0;
    for item in &project.items {
        for cost in &item.costs {
            let pieces = item.quantity() as f64;
            let all = costing::round2(cost.amount * costing::to_all(item));
            costs_total += all;
            sheet.write_string(row, 0, &item.name).map_err(failed)?;
            sheet.write_string(row, 1, &cost.name).map_err(failed)?;
            sheet.write_number_with_format(row, 2, costing::round2(cost.amount * costing::to_piece(item)), &f.money).map_err(failed)?;
            sheet.write_number_with_format(row, 3, pieces, &f.number).map_err(failed)?;
            sheet.write_number_with_format(row, 4, all, &f.money).map_err(failed)?;
            row += 1;
        }
    }
    sheet.write_string_with_format(row, 0, "Total", &f.total_label).map_err(failed)?;
    for col in 1..4 {
        sheet.write_blank(row, col, &f.total_label).map_err(failed)?;
    }
    sheet.write_number_with_format(row, 4, costing::round2(costs_total), &f.total_money).map_err(failed)?;

    book.save_to_buffer().map_err(failed)
}

// The cost report ---------------------------------------------------------------

/// A cell in a report sheet.
enum Cell {
    Text(String),
    Number(f64),
    Money(f64),
    Percent(Option<f64>),
}

use crate::pdf::{num, rows, txt};

/// A project's stock and sales as an Excel file: a Stock sheet (made, sold
/// and left per item and size) and a Sales sheet (every sale).
pub fn render_stock(
    workspace: &Workspace,
    project: &Project,
    currency: &str,
    today: &str,
    show_profit: bool,
) -> AppResult<Vec<u8>> {
    use crate::sales::Stock;

    let f = Formats::new();
    let mut book = Workbook::new();
    let subtitle = format!("{} · stock as of {today} · amounts in {currency}", workspace.name);
    let heading = format!("{} — stock & sales", project.name);

    let mut columns: Vec<(&str, f64)> = vec![("Item", 30.0), ("Made", 8.0), ("Sold", 8.0), ("Left", 8.0), ("Sold %", 8.0)];
    for size in ["Small", "Medium", "Large", "XL"] {
        columns.push((size, 0.0));
    }
    let columns: Vec<(String, f64)> = columns
        .into_iter()
        .flat_map(|(name, width)| {
            if width > 0.0 {
                vec![(name.to_string(), width)]
            } else {
                vec![(format!("{name} made"), 10.0), (format!("{name} sold"), 10.0), (format!("{name} left"), 10.0)]
            }
        })
        .chain(show_profit.then(|| ("Sales value".to_string(), 14.0)))
        .collect();
    let column_refs: Vec<(&str, f64)> = columns.iter().map(|(n, w)| (n.as_str(), *w)).collect();

    let mut body: Vec<Vec<Cell>> = Vec::new();
    let (mut made, mut sold, mut value) = (0i64, 0i64, 0.0);
    for item in &project.items {
        let s = Stock::of(item);
        made += s.made_total();
        sold += s.sold_total();
        value += s.sales_value;
        let mut cells = vec![
            Cell::Text(item.name.clone()),
            Cell::Number(s.made_total() as f64),
            Cell::Number(s.sold_total() as f64),
            Cell::Number(s.left_total() as f64),
            Cell::Percent(s.sold_percent()),
        ];
        for size in 0..4 {
            cells.push(Cell::Number(s.made[size] as f64));
            cells.push(Cell::Number(s.sold[size] as f64));
            cells.push(Cell::Number(s.left(size) as f64));
        }
        if show_profit {
            cells.push(Cell::Money(s.sales_value));
        }
        body.push(cells);
    }
    let mut total = vec![
        Cell::Text("Total".into()),
        Cell::Number(made as f64),
        Cell::Number(sold as f64),
        Cell::Number((made - sold) as f64),
        Cell::Percent((made > 0).then(|| (sold as f64 / made as f64 * 1000.0).round() / 10.0)),
    ];
    for size in 0..4 {
        let made: i64 = project.items.iter().map(|i| Stock::of(i).made[size]).sum();
        let sold: i64 = project.items.iter().map(|i| Stock::of(i).sold[size]).sum();
        total.extend([Cell::Number(made as f64), Cell::Number(sold as f64), Cell::Number((made - sold) as f64)]);
    }
    if show_profit {
        total.push(Cell::Money(costing::round2(value)));
    }
    body.push(total);
    report_sheet(&mut book, &f, "Stock", &heading, &subtitle, &column_refs, body, true)?;

    let mut sales: Vec<(&crate::models::Item, &crate::models::Sale)> =
        project.items.iter().flat_map(|item| item.sales.iter().map(move |sale| (item, sale))).collect();
    sales.sort_by(|a, b| b.1.sold_on.cmp(&a.1.sold_on).then(b.1.id.cmp(&a.1.id)));
    let mut columns = vec![
        ("Date", 12.0),
        ("Item", 30.0),
        ("Small", 8.0),
        ("Medium", 8.0),
        ("Large", 8.0),
        ("XL", 8.0),
        ("No size", 8.0),
        ("Pieces", 8.0),
        ("Note", 28.0),
    ];
    if show_profit {
        columns.push(("Value", 14.0));
    }
    let body = sales
        .iter()
        .map(|(item, sale)| {
            let mut cells = vec![Cell::Text(sale.sold_on.clone()), Cell::Text(item.name.clone())];
            cells.extend(sale.quantities.iter().map(|q| Cell::Number(*q as f64)));
            cells.push(Cell::Number(sale.no_size as f64));
            cells.push(Cell::Number(sale.pieces() as f64));
            cells.push(Cell::Text(sale.note.clone().unwrap_or_default()));
            if show_profit {
                cells.push(Cell::Money(costing::round2(costing::per_piece(item).selling_price * sale.pieces() as f64)));
            }
            cells
        })
        .collect();
    report_sheet(&mut book, &f, "Sales", &format!("{} — sales", project.name), &subtitle, &columns, body, false)?;

    book.save_to_buffer().map_err(failed)
}

fn money_cell(value: &Value) -> Cell {
    Cell::Money(num(value))
}

fn percent_cell(value: &Value) -> Cell {
    Cell::Percent(value.as_f64())
}

fn count_cell(value: &Value) -> Cell {
    Cell::Number(num(value))
}

/// Add a sheet with a title block, a header row and the rows; with `total`,
/// the last row is styled as a total.
fn report_sheet(
    book: &mut Workbook,
    f: &Formats,
    name: &str,
    heading: &str,
    subtitle: &str,
    columns: &[(&str, f64)],
    body: Vec<Vec<Cell>>,
    total: bool,
) -> AppResult<()> {
    let sheet = book.add_worksheet().set_name(name).map_err(failed)?;
    let start = title(sheet, f, heading, subtitle)?;
    header(sheet, f, start, columns)?;
    let count = body.len();
    for (i, cells) in body.into_iter().enumerate() {
        let row = start + 1 + i as u32;
        let is_total = total && i + 1 == count;
        for (col, cell) in cells.into_iter().enumerate() {
            let col = col as u16;
            match cell {
                Cell::Text(value) => {
                    let format = if is_total { &f.total_label } else { &f.text };
                    sheet.write_string_with_format(row, col, value, format)
                }
                Cell::Number(value) => {
                    let format = if is_total { &f.total_number } else { &f.number };
                    sheet.write_number_with_format(row, col, value, format)
                }
                Cell::Money(value) => {
                    let format = if is_total { &f.total_money } else { &f.money };
                    sheet.write_number_with_format(row, col, value, format)
                }
                Cell::Percent(Some(value)) => {
                    let format = if is_total { &f.total_percent } else { &f.percent };
                    sheet.write_number_with_format(row, col, value, format)
                }
                Cell::Percent(None) => sheet.write_blank(row, col, if is_total { &f.total_label } else { &f.text }),
            }
            .map_err(failed)?;
        }
    }
    Ok(())
}

fn share(part: f64, whole: f64) -> Cell {
    Cell::Percent((whole > 0.0).then(|| crate::report::round1(part / whole * 100.0)))
}

/// Render the reports page (as built by `report::build`) to .xlsx bytes, one
/// sheet per section. Without `show_profit`, selling value and profit are left out.
pub fn render_report(report: &Value, currency: &str, today: &str, show_profit: bool) -> AppResult<Vec<u8>> {
    let f = Formats::new();
    let mut book = Workbook::new();
    let heading = crate::pdf::report_title(report);
    let subtitle = format!("{} · amounts in {currency}", crate::pdf::report_details(report, today));
    let summary = &report["summary"];
    let profit = &report["profit"]["total"];

    report_sheet(
        &mut book,
        &f,
        "Summary",
        &heading,
        &subtitle,
        &[("Measure", 28.0), ("Value", 16.0)],
        {
            let mut rows = vec![
                vec![Cell::Text("Items".into()), count_cell(&summary["items_count"])],
                vec![Cell::Text("Projects".into()), count_cell(&summary["projects_count"])],
                vec![Cell::Text("Pieces".into()), count_cell(&summary["pieces"])],
                vec![Cell::Text("Total cost".into()), money_cell(&summary["total_cost"])],
            ];
            if show_profit {
                rows.push(vec![Cell::Text("Selling value (every costing type)".into()), money_cell(&profit["selling_price"])]);
                rows.push(vec![Cell::Text("Profit (every costing type)".into()), money_cell(&profit["profit"])]);
                rows.push(vec![Cell::Text("Margin (profit / cost)".into()), percent_cell(&profit["margin"])]);
            }
            rows
        },
        false,
    )?;

    let tree = rows(&report["tree"]);
    let level_total: f64 = tree.iter().map(|n| num(&n["total_cost"])).sum();
    let mut body: Vec<Vec<Cell>> = tree
        .iter()
        .map(|n| {
            let largest = rows(&n["categories"]).first();
            vec![
                Cell::Text(txt(&n["name"])),
                count_cell(&n["items_count"]),
                money_cell(&n["total_cost"]),
                share(num(&n["total_cost"]), level_total),
                Cell::Text(largest.map_or_else(String::new, |c| txt(&c["name"]))),
                Cell::Money(largest.map_or(0.0, |c| num(&c["amount"]))),
            ]
        })
        .collect();
    body.push(vec![
        Cell::Text("Total".into()),
        count_cell(&summary["items_count"]),
        Cell::Money(level_total),
        Cell::Percent(Some(100.0)),
        Cell::Text(String::new()),
        Cell::Text(String::new()),
    ]);
    report_sheet(
        &mut book,
        &f,
        "Where the money goes",
        "Where the money goes",
        &subtitle,
        &[("Name", 32.0), ("Items", 8.0), ("Total cost", 14.0), ("Share", 8.0), ("Largest costing type", 20.0), ("Its amount", 14.0)],
        body,
        true,
    )?;

    let categories = rows(&report["categories"]);
    let category_total: f64 = categories.iter().map(|c| num(&c["amount"])).sum();
    report_sheet(
        &mut book,
        &f,
        "Costing types",
        "What the money is spent on",
        &subtitle,
        &[("Costing type", 28.0), ("Amount", 14.0), ("Share", 8.0)],
        categories
            .iter()
            .map(|c| vec![Cell::Text(txt(&c["name"])), money_cell(&c["amount"]), share(num(&c["amount"]), category_total)])
            .collect(),
        false,
    )?;

    if show_profit {
    let mut body: Vec<Vec<Cell>> = rows(&report["profit"]["rows"])
        .iter()
        .map(|r| {
            vec![
                Cell::Text(txt(&r["name"])),
                count_cell(&r["pieces"]),
                money_cell(&r["material_cost"]),
                money_cell(&r["other_cost"]),
                money_cell(&r["total_cost"]),
                money_cell(&r["selling_price"]),
                money_cell(&r["profit"]),
                percent_cell(&r["margin"]),
                percent_cell(&r["material_share"]),
            ]
        })
        .collect();
    body.push(vec![
        Cell::Text("Total".into()),
        count_cell(&profit["pieces"]),
        money_cell(&profit["material_cost"]),
        money_cell(&profit["other_cost"]),
        money_cell(&profit["total_cost"]),
        money_cell(&profit["selling_price"]),
        money_cell(&profit["profit"]),
        percent_cell(&profit["margin"]),
        share(num(&profit["material_cost"]), num(&profit["total_cost"])),
    ]);
    report_sheet(
        &mut book,
        &f,
        "Profit",
        "Profit",
        &subtitle,
        &[
            ("Name", 32.0),
            ("Pieces", 8.0),
            ("Materials", 14.0),
            ("Other costs", 14.0),
            ("Total cost", 14.0),
            ("Selling value", 14.0),
            ("Profit", 14.0),
            ("Margin", 8.0),
            ("Materials share", 10.0),
        ],
        body,
        true,
    )?;

    report_sheet(
        &mut book,
        &f,
        "Item margins",
        "Item margins, lowest first",
        &subtitle,
        &[
            ("Item", 28.0),
            ("Project", 32.0),
            ("Saved", 12.0),
            ("Pieces", 8.0),
            ("Margin", 8.0),
            ("Cost per piece", 13.0),
            ("Selling price per piece", 13.0),
            ("Profit per piece", 13.0),
            ("Profit", 14.0),
            ("Materials share", 10.0),
        ],
        {
            let mut items: Vec<&Value> = rows(&report["profit"]["material_heavy"]).iter().collect();
            items.sort_by(|a, b| num(&a["margin"]).total_cmp(&num(&b["margin"])));
            items
                .into_iter()
                .map(|i| {
                    vec![
                        Cell::Text(txt(&i["name"])),
                        Cell::Text(txt(&i["project_name"])),
                        Cell::Text(txt(&i["saved_on"])),
                        count_cell(&i["pieces"]),
                        percent_cell(&i["margin"]),
                        money_cell(&i["cost_per_piece"]),
                        money_cell(&i["selling_price_per_piece"]),
                        money_cell(&i["profit_per_piece"]),
                        money_cell(&i["profit"]),
                        percent_cell(&i["material_share"]),
                    ]
                })
                .collect()
        },
        false,
    )?;
    }

    // Over time, with a column per costing type.
    let names: Vec<String> = categories.iter().map(|c| txt(&c["name"])).collect();
    let period_sheet = |book: &mut Workbook, sheet: &str, heading: &str, key: &str, periods: &[Value], split: bool| {
        let mut columns: Vec<(&str, f64)> =
            vec![(key, 12.0), ("Items", 8.0), ("Pieces", 8.0), ("Total cost", 14.0), ("Cost per piece", 13.0)];
        if split {
            columns.extend(names.iter().map(|n| (n.as_str(), 13.0)));
        }
        let body = periods
            .iter()
            .map(|p| {
                let mut cells = vec![
                    Cell::Text(txt(&p["label"])),
                    count_cell(&p["items_count"]),
                    count_cell(&p["pieces"]),
                    money_cell(&p["total_cost"]),
                    money_cell(&p["cost_per_piece"]),
                ];
                for name in names.iter().filter(|_| split) {
                    let amount = rows(&p["categories"]).iter().find(|c| txt(&c["name"]) == *name).map_or(0.0, |c| num(&c["amount"]));
                    cells.push(Cell::Money(amount));
                }
                cells
            })
            .collect();
        report_sheet(book, &f, sheet, heading, &subtitle, &columns, body, false)
    };
    let years: Vec<Value> = rows(&report["years"])
        .iter()
        .map(|y| {
            let mut y = y.clone();
            y["label"] = y["year"].clone();
            y
        })
        .collect();
    period_sheet(&mut book, "Years", "Cost by year", "Year", &years, false)?;
    period_sheet(&mut book, "Quarters", "Cost by quarter", "Quarter", rows(&report["quarters"]), true)?;
    period_sheet(&mut book, "Months", "Cost by month", "Month", rows(&report["months"]), true)?;

    let production = &report["production"];
    report_sheet(
        &mut book,
        &f,
        "Item types",
        "Cost per piece by item type",
        &subtitle,
        &[
            ("Type", 14.0),
            ("Items", 8.0),
            ("Pieces", 8.0),
            ("Total cost", 14.0),
            ("Average per piece", 13.0),
            ("Lowest per piece", 13.0),
            ("Lowest item", 26.0),
            ("Highest per piece", 13.0),
            ("Highest item", 26.0),
        ],
        rows(&production["cost_by_type"])
            .iter()
            .map(|t| {
                vec![
                    Cell::Text(txt(&t["label"])),
                    count_cell(&t["items_count"]),
                    count_cell(&t["pieces"]),
                    money_cell(&t["total_cost"]),
                    money_cell(&t["average"]),
                    money_cell(&t["lowest"]["amount"]),
                    Cell::Text(txt(&t["lowest"]["name"])),
                    money_cell(&t["highest"]["amount"]),
                    Cell::Text(txt(&t["highest"]["name"])),
                ]
            })
            .collect(),
        false,
    )?;

    let size_rows = |list: &[Value]| -> Vec<Vec<Cell>> {
        list.iter()
            .map(|r| {
                let mut cells = vec![Cell::Text(txt(&r["name"]))];
                cells.extend(rows(&r["quantities"]).iter().map(count_cell));
                cells.push(count_cell(&r["pieces"]));
                cells
            })
            .collect()
    };
    let mut body = size_rows(rows(&production["sizes_by_unit"]));
    body.push(vec![Cell::Text(String::new())]);
    body.extend(size_rows(rows(&production["sizes_by_type"])));
    let mut total = vec![Cell::Text("Total".into())];
    total.extend(rows(&production["sizes"]).iter().map(|s| count_cell(&s["pieces"])));
    total.push(count_cell(&summary["pieces"]));
    body.push(total);
    report_sheet(
        &mut book,
        &f,
        "Sizes",
        "Pieces by size",
        &subtitle,
        &[("Name", 32.0), ("Small", 8.0), ("Medium", 8.0), ("Large", 8.0), ("XL", 8.0), ("Pieces", 8.0)],
        body,
        true,
    )?;

    let biggest = |list: &[Value]| -> Vec<Vec<Cell>> {
        list.iter()
            .map(|i| {
                vec![
                    Cell::Text(txt(&i["name"])),
                    Cell::Text(txt(&i["project_name"])),
                    Cell::Text(crate::pdf::label(&txt(&i["type"]))),
                    count_cell(&i["pieces"]),
                    money_cell(&i["cost_per_piece"]),
                    money_cell(&i["total_cost"]),
                ]
            })
            .collect()
    };
    report_sheet(
        &mut book,
        &f,
        "Biggest items",
        "The ten items that cost the most",
        &subtitle,
        &[("Item", 28.0), ("Project", 32.0), ("Type", 11.0), ("Pieces", 8.0), ("Cost per piece", 13.0), ("Total cost", 14.0)],
        biggest(rows(&production["biggest_by_cost"])),
        false,
    )?;

    let materials = rows(&report["materials"]);
    if !materials.is_empty() {
        report_sheet(
            &mut book,
            &f,
            "Materials",
            "Materials used",
            &subtitle,
            &[("Material", 28.0), ("Unit", 8.0), ("Quantity", 11.0), ("Price per unit", 13.0), ("Total spend", 14.0), ("Share", 8.0)],
            materials
                .iter()
                .map(|r| {
                    vec![
                        Cell::Text(txt(&r["name"])),
                        Cell::Text(txt(&r["unit"])),
                        count_cell(&r["quantity"]),
                        money_cell(&r["unit_price"]),
                        money_cell(&r["cost"]),
                        percent_cell(&r["share"]),
                    ]
                })
                .collect(),
            false,
        )?;
    }

    let sales = &report["sales"];
    let mut columns = vec![("Week", 26.0), ("Starts", 12.0), ("Pieces", 9.0), ("Change", 9.0)];
    if show_profit {
        columns.push(("Sales value", 14.0));
    }
    report_sheet(
        &mut book,
        &f,
        "Sales by week",
        "Sales by week",
        &subtitle,
        &columns,
        rows(&sales["weeks"])
            .iter()
            .map(|w| {
                let mut cells = vec![
                    Cell::Text(txt(&w["label"])),
                    Cell::Text(txt(&w["week"])),
                    count_cell(&w["pieces"]),
                    w["change"].as_f64().map_or(Cell::Text(String::new()), Cell::Number),
                ];
                if show_profit {
                    cells.push(money_cell(&w["sales_value"]));
                }
                cells
            })
            .collect(),
        false,
    )?;

    let mut columns = vec![
        ("Item", 28.0),
        ("Project", 22.0),
        ("Made", 8.0),
        ("Sold", 8.0),
        ("Left", 8.0),
        ("Sold %", 8.0),
        ("A week", 8.0),
        ("Small sold", 10.0),
        ("Medium sold", 11.0),
        ("Large sold", 10.0),
        ("XL sold", 9.0),
        ("First sold", 12.0),
        ("Last sold", 12.0),
    ];
    if show_profit {
        columns.push(("Sales value", 14.0));
    }
    report_sheet(
        &mut book,
        &f,
        "Sales by item",
        "Sales by item",
        &subtitle,
        &columns,
        rows(&sales["items"])
            .iter()
            .map(|i| {
                let mut cells = vec![
                    Cell::Text(txt(&i["name"])),
                    Cell::Text(txt(&i["project_name"])),
                    count_cell(&i["made"]),
                    count_cell(&i["sold"]),
                    count_cell(&i["left"]),
                    percent_cell(&i["sell_through"]),
                    count_cell(&i["per_week"]),
                ];
                cells.extend(rows(&i["sizes"]).iter().map(|size| count_cell(&size["sold"])));
                cells.push(Cell::Text(txt(&i["first_sold_on"])));
                cells.push(Cell::Text(txt(&i["last_sold_on"])));
                if show_profit {
                    cells.push(money_cell(&i["sales_value"]));
                }
                cells
            })
            .collect(),
        false,
    )?;

    book.save_to_buffer().map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::costing::tests::item;

    #[test]
    fn renders_a_project_workbook() {
        let workspace = Workspace { id: 1, name: "2026 Fashion".into(), description: None, projects: vec![] };
        let project = Project {
            id: 1,
            workspace_id: 1,
            name: "Summer collection".into(),
            description: None,
            items: vec![item(&[(800.0, 2.5)], &[("Labour", 1500.0)], 25.0, [2, 3, 0, 1])],
        };

        let bytes = render_project(&workspace, &project, "LKR", "20 Nov 2026", true).unwrap();
        assert!(bytes.starts_with(b"PK"), "an .xlsx file is a zip archive");
        assert!(render_project(&workspace, &project, "LKR", "20 Nov 2026", false).unwrap().starts_with(b"PK"));
    }
}
