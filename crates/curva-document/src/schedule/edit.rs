//! Table edits: the rows a table starts from, its hidden columns, its typed cells, and its widths,
//! alignments and headings.

use super::*;

impl Document {
    /// Makes a table carry on from row `from` of its schedule, under the same heading; 0 for the top.
    pub fn set_table_from(&mut self, id: u64, from: usize) {
        let value = if from == 0 {
            String::new()
        } else {
            from.to_string()
        };
        self.set_user_text(&[id], FROM_KEY, &value);
    }

    /// Hides a column of a table, or shows it again: a hidden column leaves the table's list, and
    /// showing it puts it back in its place.
    pub fn set_table_column_hidden(&mut self, id: u64, key: &str, hide: bool) {
        let Some(object) = self.state.objects.iter().find(|o| o.id == id) else {
            return;
        };
        let Some(schedule) = object.user_text.get(SCHEDULE_KEY).cloned() else {
            return;
        };
        let list = object
            .user_text
            .get(FIELDS_KEY)
            .cloned()
            .unwrap_or_else(|| default_fields(&schedule).to_owned());
        let hidden = object
            .user_text
            .get(HIDDEN_KEY)
            .cloned()
            .unwrap_or_default();
        let (list, hidden) = hidden_list(&list, &hidden, key, hide);
        self.set_user_text(&[id], FIELDS_KEY, &list);
        self.set_user_text(&[id], HIDDEN_KEY, &hidden);
    }

    /// Sets how many rows a table shows on its sheet, from its first row; zero for all of them.
    pub fn set_table_rows(&mut self, id: u64, rows: usize) {
        let value = if rows == 0 {
            String::new()
        } else {
            rows.to_string()
        };
        self.set_user_text(&[id], PAGE_ROWS_KEY, &value);
    }
    /// The object a cell of a table is typed into, and the key it is typed into: `name` or `number`.
    /// `line` counts the table's lines as the drawing has them, its heading first. Refused with the
    /// locale key of the reason: the cell is worked out from the model, or its line is several objects.
    pub fn cell_target(
        &self,
        table: u64,
        line: usize,
        column: usize,
    ) -> Result<(u64, &'static str), &'static str> {
        let marks = self
            .state
            .objects
            .iter()
            .find(|o| o.id == table)
            .map(|o| o.user_text.clone())
            .ok_or(CELL_WORKED_OUT)?;
        let mut settings = Settings::of(&marks).ok_or(CELL_WORKED_OUT)?;
        settings.from = self.continued_start(&marks, 0);
        let key = chosen(settings.schedule, settings.list)
            .get(column)
            .map_or("", |field| field.key);
        let table_lines = lines(self, &settings);
        let data = line
            .checked_sub(table_lines.heading_rows)
            .ok_or(CELL_WORKED_OUT)?;
        let found = table_lines.objects.get(data).ok_or(CELL_WORKED_OUT)?;
        let Some(id) = *found else {
            return Err(CELL_JOINED);
        };
        match key {
            "name" => Ok((id, "name")),
            "number" => Ok((id, "number")),
            _ => Err(CELL_WORKED_OUT),
        }
    }

    /// Types a cell of a table into its object: a name or a number, as `cell_target` allows.
    pub fn set_table_cell(
        &mut self,
        table: u64,
        line: usize,
        column: usize,
        text: &str,
    ) -> Result<(), &'static str> {
        let (id, key) = self.cell_target(table, line, column)?;
        let text = text.trim();
        if key == "name" {
            self.set_object_name(id, text);
        } else {
            self.set_user_text(&[id], NUMBER_KEY, text);
        }
        Ok(())
    }

    /// The columns of a table, each as its Properties show it; empty when `id` is not a table.
    #[must_use]
    pub fn table_columns_of(&self, id: u64) -> Vec<TableColumn> {
        let Some(object) = self.state.objects.iter().find(|o| o.id == id) else {
            return Vec::new();
        };
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return Vec::new();
        };
        let Some(schedule) = object.user_text.get(SCHEDULE_KEY) else {
            return Vec::new();
        };
        let all = chosen(schedule, default_fields(schedule));
        let list = object
            .user_text
            .get(FIELDS_KEY)
            .map_or(default_fields(schedule), String::as_str);
        let visible = chosen(schedule, list);
        let titles = object.user_text.get(TITLES_KEY).map_or("", String::as_str);
        all.iter()
            .map(|field| {
                let at = visible.iter().position(|v| v.key == field.key);
                let column = at.and_then(|at| text.columns.get(at));
                TableColumn {
                    key: field.key.to_owned(),
                    title: title_of(titles, field.key, field.title),
                    shown: at.is_some(),
                    width: column.map_or(0.0, |c| c.width),
                    align: column.map_or(TextAlign::Left, |c| c.align),
                }
            })
            .collect()
    }

    /// The position of the column `key` among a table's shown columns, and how many it shows.
    fn shown_position(&self, id: u64, key: &str) -> Option<(usize, usize)> {
        let object = self.state.objects.iter().find(|o| o.id == id)?;
        let schedule = object.user_text.get(SCHEDULE_KEY)?;
        let list = object
            .user_text
            .get(FIELDS_KEY)
            .map_or(default_fields(schedule), String::as_str);
        let visible = chosen(schedule, list);
        let at = visible.iter().position(|field| field.key == key)?;
        Some((at, visible.len()))
    }

    /// The widths a table has by hand, one for each of its shown columns, `None` where worked out.
    fn hand_widths_of(&self, id: u64, count: usize) -> Vec<Option<f64>> {
        let stored = self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.user_text.get(WIDTHS_KEY).cloned())
            .unwrap_or_default();
        let mut widths: Vec<Option<f64>> = stored
            .split(',')
            .map(|width| width.parse::<f64>().ok())
            .collect();
        widths.resize(count, None);
        widths
    }

    /// The alignments of a table's shown columns, as they are now.
    fn aligns_of(&self, id: u64) -> Vec<TextAlign> {
        match self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| &o.shape)
        {
            Some(Shape::Annotation(Annotation::Text(text))) => {
                text.columns.iter().map(|c| c.align).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Sets the width of a shown column by hand; the other columns keep theirs.
    pub fn set_table_width(&mut self, id: u64, key: &str, width: f64) {
        let Some((at, count)) = self.shown_position(id, key) else {
            return;
        };
        let mut widths = self.hand_widths_of(id, count);
        widths[at] = Some(width);
        let aligns = self.aligns_of(id);
        self.set_table_columns(id, &widths, &aligns);
    }

    /// Sets the alignment of a shown column by hand; the other columns keep theirs.
    pub fn set_table_align(&mut self, id: u64, key: &str, align: TextAlign) {
        let Some((at, count)) = self.shown_position(id, key) else {
            return;
        };
        let mut aligns = self.aligns_of(id);
        aligns.resize(count, TextAlign::Left);
        aligns[at] = align;
        let widths = self.hand_widths_of(id, count);
        self.set_table_columns(id, &widths, &aligns);
    }

    /// Gives a column of a table its own heading; an empty heading gives back the schedule's.
    pub fn set_table_title(&mut self, id: u64, key: &str, title: &str) {
        let current = self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.user_text.get(TITLES_KEY).cloned())
            .unwrap_or_default();
        let mut lines: Vec<String> = current
            .lines()
            .filter(|line| line.split_once('=').is_none_or(|(name, _)| name != key))
            .map(str::to_owned)
            .collect();
        let title = title.replace(['\n', '\r'], " ");
        if !title.is_empty() {
            lines.push(format!("{key}={title}"));
        }
        self.set_user_text(&[id], TITLES_KEY, &lines.join("\n"));
    }

    /// Sets a table's column widths and alignments by hand. A width of `None` is worked out from the
    /// words again; the widths and alignments are kept with the table, so they survive its updates.
    pub fn set_table_columns(&mut self, id: u64, widths: &[Option<f64>], aligns: &[TextAlign]) {
        let width_text: Vec<String> = widths
            .iter()
            .map(|width| width.map_or(String::new(), |w| w.to_string()))
            .collect();
        let align_text: Vec<&str> = aligns.iter().map(align_letter).collect();
        self.set_user_text(&[id], WIDTHS_KEY, &width_text.join(","));
        self.set_user_text(&[id], ALIGNS_KEY, &align_text.join(","));
        if let Some(index) = self.state.objects.iter().position(|o| o.id == id) {
            let object = Arc::make_mut(&mut self.state.objects[index]);
            if let Shape::Annotation(Annotation::Text(text)) = &mut object.shape {
                for (column, width) in text.columns.iter_mut().zip(widths) {
                    if let Some(width) = width {
                        column.width = *width;
                    }
                }
                for (column, align) in text.columns.iter_mut().zip(aligns) {
                    column.align = align.clone();
                }
            }
        }
    }
}
