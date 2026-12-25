//! What assistive technology is given: the visible lines and the cursor.
use crate::view::{Drawn, place};
use gpui_kit::{
    accesskit::{Node, NodeId, Rect, TextDirection, TextPosition, TextSelection},
    *,
};

/// The visible lines as text runs, and the cursor as an empty selection.
pub fn describe(builder: &mut A11ySubtreeBuilder, drawn: &Drawn) {
    let Drawn {
        screen,
        bounds,
        cell,
        scale,
    } = drawn;
    let mut caret = None;
    let ids: Vec<NodeId> = (0..screen.rows.len())
        .map(|y| builder.synthetic_node_id(("row", y)))
        .collect();
    let width = |cells: usize| f32::from(cell.width) * cells as f32 * scale;
    for (y, row) in screen.rows.iter().enumerate() {
        let used = row
            .iter()
            .rposition(|c| c.c != ' ' || c.combining.is_some())
            .map_or(0, |i| i + 1);
        // The cursor may stand after the last character.
        let at = screen.cursor.filter(|c| c.row == y).map(|c| c.column);
        let used = used.max(at.unwrap_or(0)).min(row.len());
        let (mut value, mut lengths, mut positions, mut widths, mut words) =
            (String::new(), vec![], vec![], vec![], vec![]);
        let mut in_word = false;
        for (x, c) in row[..used].iter().enumerate() {
            if at == Some(x) {
                caret = Some(TextPosition {
                    node: ids[y],
                    character_index: lengths.len(),
                });
            }
            if c.spacer {
                continue;
            }
            let start = value.len();
            value.push(c.c);
            value.extend(c.combining.iter().flatten());
            // Word starts are bytes, so a very long line has none at its end.
            if let Ok(index) = u8::try_from(lengths.len())
                && !c.c.is_whitespace()
                && !in_word
            {
                words.push(index);
            }
            in_word = !c.c.is_whitespace();
            // The guard keeps a cell far below 255 bytes.
            lengths.push((value.len() - start) as u8);
            positions.push(width(x));
            widths.push(width(1 + c.wide as usize));
        }
        if at == Some(used) {
            caret = Some(TextPosition {
                node: ids[y],
                character_index: lengths.len(),
            });
        }
        value.push('\n');
        lengths.push(1);
        positions.push(width(used));
        widths.push(0.);
        let mut node = Node::new(Role::TextRun);
        let area = Bounds::new(
            place(*bounds, *cell, 0, y),
            size(bounds.size.width, cell.height),
        );
        let [x0, y0, x1, y1] = [area.left(), area.top(), area.right(), area.bottom()]
            .map(|v| f64::from(f32::from(v) * scale));
        node.set_bounds(Rect { x0, y0, x1, y1 });
        node.set_value(value);
        node.set_character_lengths(lengths);
        node.set_character_positions(positions);
        node.set_character_widths(widths);
        node.set_word_starts(words);
        // Without it a line has no rectangle to outline.
        node.set_text_direction(TextDirection::LeftToRight);
        builder.push_child(ids[y], node);
    }
    if let Some(caret) = caret {
        builder.parent_node().set_text_selection(TextSelection {
            anchor: caret,
            focus: caret,
        });
    }
    builder.parent_node().set_read_only();
}
