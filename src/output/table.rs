use crate::smart::types::{AttributeStatus, SmartAttribute, CRITICAL_ATTRS};

use comfy_table::{presets::UTF8_FULL_CONDENSED, Attribute, Cell, CellAlignment, Color, Table};

pub fn smart_table(attributes: &[SmartAttribute]) -> Table {
    let mut table = Table::new();
    table.load_preset(UTF8_FULL_CONDENSED);

    table.set_header(vec![
        Cell::new("ID").add_attribute(Attribute::Bold),
        Cell::new("Atributo").add_attribute(Attribute::Bold),
        Cell::new("Value")
            .add_attribute(Attribute::Bold)
            .set_alignment(CellAlignment::Right),
        Cell::new("Worst")
            .add_attribute(Attribute::Bold)
            .set_alignment(CellAlignment::Right),
        Cell::new("Thresh")
            .add_attribute(Attribute::Bold)
            .set_alignment(CellAlignment::Right),
        Cell::new("Raw")
            .add_attribute(Attribute::Bold)
            .set_alignment(CellAlignment::Right),
        Cell::new("Flags").add_attribute(Attribute::Bold),
        Cell::new("Status").add_attribute(Attribute::Bold),
    ]);

    for attr in attributes {
        let status_color = match attr.status {
            AttributeStatus::Ok => Color::Green,
            AttributeStatus::Warning => Color::Yellow,
            AttributeStatus::Critical => Color::Red,
            AttributeStatus::PreFail => Color::Red,
        };

        let is_critical = CRITICAL_ATTRS.contains(&attr.id);

        let name_cell = if is_critical {
            Cell::new(&attr.name).add_attribute(Attribute::Bold)
        } else {
            Cell::new(&attr.name)
        };

        table.add_row(vec![
            Cell::new(attr.id).set_alignment(CellAlignment::Right),
            name_cell,
            Cell::new(attr.value).set_alignment(CellAlignment::Right),
            Cell::new(attr.worst).set_alignment(CellAlignment::Right),
            Cell::new(attr.threshold).set_alignment(CellAlignment::Right),
            Cell::new(attr.raw_value).set_alignment(CellAlignment::Right),
            Cell::new(&attr.flags),
            Cell::new(attr.status.to_string())
                .fg(status_color)
                .add_attribute(Attribute::Bold),
        ]);
    }

    table
}
