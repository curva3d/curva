//! The table refresh: brings each table's lines up to date with the document, and batches edits.

use super::*;
use crate::annotation::Text;

/// The user text key a part Curva made is marked with, so that only Curva's own parts are removed.
pub const PART_MADE_KEY: &str = ".curva.va.table.made_part";
/// The gap between a table and the part Curva makes beside it, in text heights.
pub const PART_GAP_HEIGHTS: f64 = 2.0;

thread_local! {
    /// How many times the tables were brought up to date on this thread, for the tests to count.
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the tables were brought up to date on this thread.
#[must_use]
pub fn builds_on_this_thread() -> usize {
    BUILDS.with(std::cell::Cell::get)
}
/// Where a table's new lines go: the words, the rows of its heading and totals, and the widths of
/// its columns, which are worked out only when the words change.
struct TableUpdate {
    index: usize,
    words: String,
    columns: Vec<Column>,
    heading_rows: usize,
    total_rows: usize,
}

impl Document {
    /// Brings each table's lines up to date with the objects of its kind, and writes only a table
    /// whose lines, heading or totals changed. A text with no table mark is left alone.
    pub(crate) fn refresh_schedules(&mut self) {
        BUILDS.with(|builds| builds.set(builds.get() + 1));
        // The parts are made or removed first, with the tables held, so that their own changes do
        // not bring the tables up to date again.
        let outer = std::mem::replace(&mut self.schedules_held, true);
        self.refresh_parts();
        self.schedules_held = outer;
        let updates: Vec<TableUpdate> = self
            .state
            .objects
            .iter()
            .enumerate()
            .filter_map(|(index, object)| self.table_update(index, object))
            .collect();
        for update in updates {
            let object = Arc::make_mut(&mut self.state.objects[update.index]);
            if let Shape::Annotation(Annotation::Text(text)) = &mut object.shape {
                text.content = update.words;
                text.columns = update.columns;
                text.heading_rows = update.heading_rows;
                text.total_rows = update.total_rows;
            }
        }
    }
    /// The row a table starts from: its own, or, when it carries on from another table, the row after
    /// the last row that table shows.
    #[must_use]
    pub fn continued_start(&self, marks: &BTreeMap<String, String>, depth: usize) -> usize {
        let Some(settings) = Settings::of(marks) else {
            return 0;
        };
        match marks
            .get(CONTINUES_KEY)
            .and_then(|id| id.parse::<u64>().ok())
        {
            Some(id) if depth < 16 => self.part_end(id, depth + 1).unwrap_or(settings.from),
            _ => settings.from,
        }
    }

    /// The row after the last row the table `id` shows.
    fn part_end(&self, id: u64, depth: usize) -> Option<usize> {
        let object = self.state.objects.iter().find(|o| o.id == id)?;
        let start = self.continued_start(&object.user_text, depth);
        let mut settings = Settings::of(&object.user_text)?;
        settings.from = start;
        let table = lines(self, &settings);
        Some(
            start
                + table
                    .cells
                    .len()
                    .saturating_sub(table.heading_rows + table.total_rows),
        )
    }
    /// The user text of the object `id`, when it is a table.
    fn marks_of_table(&self, id: u64) -> Option<BTreeMap<String, String>> {
        self.state
            .objects
            .iter()
            .find(|object| object.id == id && object.user_text.contains_key(TABLE_KEY))
            .map(|object| object.user_text.clone())
    }

    /// The data rows a table's schedule has in all, from its first row, its heading and totals left out.
    fn all_data_rows(&self, marks: &BTreeMap<String, String>) -> usize {
        let Some(mut settings) = Settings::of(marks) else {
            return 0;
        };
        settings.from = 0;
        settings.rows = 0;
        let all = lines(self, &settings);
        all.cells.len() - all.heading_rows - all.total_rows
    }

    /// Makes the parts a long table needs and removes the ones it no longer needs, for each table
    /// that shows a set number of rows (its rows per part). A part Curva made goes beside the last
    /// part when rows are left over, and an empty one Curva made is removed; a part a person placed
    /// is never removed, and a table's own first part is always the one a person placed.
    fn refresh_parts(&mut self) {
        self.refresh_part_chains();
        // A part Curva made whose table is gone has nothing to show: it goes too.
        loop {
            let orphans: Vec<u64> = self
                .state
                .objects
                .iter()
                .filter(|o| o.user_text.contains_key(PART_MADE_KEY))
                .filter(|o| {
                    o.user_text
                        .get(CONTINUES_KEY)
                        .and_then(|id| id.parse::<u64>().ok())
                        .is_none_or(|id| self.state.object(id).is_none())
                })
                .map(|o| o.id)
                .collect();
            if orphans.is_empty() {
                break;
            }
            self.remove(&orphans);
        }
    }

    fn refresh_part_chains(&mut self) {
        let roots: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| {
                object.user_text.contains_key(TABLE_KEY)
                    && !object.user_text.contains_key(CONTINUES_KEY)
                    && object
                        .user_text
                        .get(PAGE_ROWS_KEY)
                        .and_then(|rows| rows.parse::<usize>().ok())
                        .is_some_and(|rows| rows > 0)
            })
            .map(|object| object.id)
            .collect();
        for root in roots {
            let Some(root_marks) = self.marks_of_table(root) else {
                continue;
            };
            let total = self.all_data_rows(&root_marks);
            let mut chain = vec![root];
            loop {
                let Some(&last) = chain.last() else {
                    break;
                };
                // A part already placed after `last` is followed, or removed when it shows no rows
                // any more; a part is never placed twice.
                let child = self
                    .state
                    .objects
                    .iter()
                    .find(|o| {
                        o.user_text.get(CONTINUES_KEY).map(String::as_str)
                            == Some(last.to_string().as_str())
                    })
                    .map(|o| o.id);
                if let Some(child) = child
                    && chain.len() < 64
                {
                    let start = self
                        .marks_of_table(child)
                        .map_or(0, |marks| self.continued_start(&marks, 0));
                    let made = self.state.objects.iter().any(|object| {
                        object.id == child && object.user_text.contains_key(PART_MADE_KEY)
                    });
                    if start >= total && made {
                        self.remove(&[child]);
                    } else {
                        chain.push(child);
                    }
                    continue;
                }
                let Some(end) = self.part_end(last, 0) else {
                    break;
                };
                if end < total && chain.len() < 64 {
                    let Some(placed) = self.place_part(root, last, &root_marks) else {
                        break;
                    };
                    chain.push(placed);
                    continue;
                }
                // Shrinks: a trailing part Curva made that shows no rows goes.
                let start = self
                    .marks_of_table(last)
                    .map_or(0, |marks| self.continued_start(&marks, 0));
                let made = self.state.objects.iter().any(|object| {
                    object.id == last && object.user_text.contains_key(PART_MADE_KEY)
                });
                if chain.len() > 1 && start >= total && made {
                    self.remove(&[last]);
                    chain.pop();
                    continue;
                }
                break;
            }
        }
    }

    /// Places a new part beside `last` in the table `root`'s chain, with the root's marks and a mark
    /// that Curva made it. None when `last` is not a text.
    fn place_part(
        &mut self,
        root: u64,
        last: u64,
        root_marks: &BTreeMap<String, String>,
    ) -> Option<u64> {
        let root_text = match self
            .state
            .objects
            .iter()
            .find(|o| o.id == root)?
            .shape
            .clone()
        {
            Shape::Annotation(Annotation::Text(text)) => text,
            _ => return None,
        };
        let last_text = match self
            .state
            .objects
            .iter()
            .find(|o| o.id == last)?
            .shape
            .clone()
        {
            Shape::Annotation(Annotation::Text(text)) => text,
            _ => return None,
        };
        let width: f64 = root_text.columns.iter().map(|column| column.width).sum();
        let step = width + PART_GAP_HEIGHTS * last_text.height;
        let origin = [0, 1, 2].map(|i| last_text.origin[i] + last_text.x[i] * step);
        let part = Annotation::Text(Text {
            content: String::new(),
            origin,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            ..last_text
        });
        let id = self.add_shape(Shape::Annotation(part));
        for (key, value) in root_marks {
            self.set_user_text(&[id], key, value);
        }
        self.set_user_text(&[id], CONTINUES_KEY, &last.to_string());
        self.set_user_text(&[id], PART_MADE_KEY, "1");
        Some(id)
    }

    /// Runs several edits as one: the tables are brought up to date once, when the last of them is
    /// made, and only if one of them touched a table.
    pub fn batch_edits<R>(&mut self, edits: impl FnOnce(&mut Document) -> R) -> R {
        let outer = std::mem::replace(&mut self.schedules_held, true);
        let before = self.state.clone();
        let result = edits(self);
        self.schedules_held = outer;
        if !outer && self.tables_changed(&before) {
            self.refresh_schedules();
        }
        result
    }

    /// Brings the tables up to date after a change from `before`, unless a batch is holding them.
    pub(crate) fn refresh_tables_for(&mut self, before: &crate::State) {
        if !self.schedules_held && self.tables_changed(before) {
            self.refresh_schedules();
        }
    }

    /// Whether a change from `before` touches a table: a table's own text, an object of a kind a
    /// table lists, or a level. Only then are the tables brought up to date.
    #[must_use]
    pub(crate) fn tables_changed(&self, before: &crate::State) -> bool {
        let is_table =
            |object: &std::sync::Arc<crate::Object>| object.user_text.contains_key(TABLE_KEY);
        let kinds: std::collections::BTreeSet<String> = self
            .state
            .objects
            .iter()
            .filter(|object| is_table(*object))
            .flat_map(|object| types_of(object.user_text.get(KINDS_KEY).map_or("", String::as_str)))
            .collect();
        if kinds.is_empty() && !before.objects.iter().any(is_table) {
            return false;
        }
        if self.state.levels != before.levels {
            return true;
        }
        let relevant = |object: &std::sync::Arc<crate::Object>| {
            is_table(object)
                || matches!(&object.shape, Shape::Opo(opo) if kinds.contains(&opo.opo_type))
        };
        let earlier: std::collections::HashMap<u64, &std::sync::Arc<crate::Object>> = before
            .objects
            .iter()
            .map(|object| (object.id, object))
            .collect();
        let now: std::collections::HashSet<u64> =
            self.state.objects.iter().map(|object| object.id).collect();
        self.state.objects.iter().any(|object| {
            relevant(object)
                && earlier
                    .get(&object.id)
                    .is_none_or(|old| !Arc::ptr_eq(old, object))
        }) || before
            .objects
            .iter()
            .any(|object| relevant(object) && !now.contains(&object.id))
    }

    /// The update for the table at `index`, when its lines changed; None when it is up to date or
    /// is not a table.
    fn table_update(&self, index: usize, object: &crate::Object) -> Option<TableUpdate> {
        if !object.user_text.contains_key(TABLE_KEY) {
            return None;
        }
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return None;
        };
        let mut settings = Settings::of(&object.user_text)?;
        settings.from = self.continued_start(&object.user_text, 0);
        let table = lines(self, &settings);
        let font = curva_kernel::font_bytes(text.font.as_deref());
        let height = text.height;
        // A text that cannot be measured is never broken: its font could not be read.
        let measure = |cell: &str| curva_kernel::text_width(cell, &font, height).unwrap_or(0.0);
        let tail_at = table.cells.len() - table.total_rows;
        let head = wrap_cells(
            &table.cells[..table.heading_rows],
            &settings.widths,
            &measure,
        );
        let body = wrap_cells(
            &table.cells[table.heading_rows..tail_at],
            &settings.widths,
            &measure,
        );
        let tail = wrap_cells(&table.cells[tail_at..], &settings.widths, &measure);
        let heading_rows = head.len();
        let total_rows = tail.len();
        let words = joined(&head.into_iter().chain(body).chain(tail).collect::<Vec<_>>());
        if text.content == words
            && text.heading_rows == heading_rows
            && text.total_rows == total_rows
            && !text.columns.is_empty()
        {
            return None;
        }
        let aligns: Vec<TextAlign> = chosen(settings.schedule, settings.list)
            .iter()
            .map(|field| field.align)
            .collect();
        let mut columns = columns(&words, &aligns, text.font.as_deref(), text.height);
        hand_set(&mut columns, &object.user_text);
        Some(TableUpdate {
            index,
            words,
            columns,
            heading_rows,
            total_rows,
        })
    }
}
