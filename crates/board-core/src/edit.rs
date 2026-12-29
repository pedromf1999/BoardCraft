//! Changing a board, and going back.
//!
//! Every change goes through an [`Edit`], which remembers each element as it
//! was. Undo puts those back, so it returns exactly to what there was: there
//! is no second calculation that could come out a little different.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::board::{Board, Item};
use crate::letters;

/// Elements before a change. `None` for one that did not exist.
type Before = BTreeMap<i64, Option<Arc<Item>>>;

/// A board being changed, with one undo list for each page.
pub struct Editor {
    board: Board,
    page: usize,
    selection: Vec<i64>,
    histories: HashMap<i64, History>,
    /// The change still being made with the mouse or the keyboard.
    live: Option<Step>,
    next_serial: u64,
    /// For each page, the last step when the board was saved.
    saved: HashMap<i64, u64>,
    pages_changed: bool,
    revision: u64,
}

#[derive(Default)]
struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
}

struct Step {
    name: &'static str,
    serial: u64,
    before: Before,
    after: Before,
    selection_before: Vec<i64>,
    selection_after: Vec<i64>,
}

impl Editor {
    pub fn new(board: Board) -> Self {
        Self {
            page: board.current_page.min(board.pages.len() - 1),
            board,
            selection: Vec::new(),
            histories: HashMap::new(),
            live: None,
            next_serial: 1,
            saved: HashMap::new(),
            pages_changed: false,
            revision: 0,
        }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Grows with every change to what the board shows.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The page in view: an index into `board().pages`.
    pub fn page(&self) -> usize {
        self.page
    }

    pub fn page_id(&self) -> i64 {
        self.board.pages[self.page].id
    }

    pub fn show_page(&mut self, page: usize) {
        self.finish();
        if page < self.board.pages.len() && page != self.page {
            self.page = page;
            self.board.current_page = page;
            self.selection.clear();
            self.revision += 1;
        }
    }

    /// Changes names, colours, order, legends: what has no undo. Not for
    /// removing pages.
    pub fn change_pages(&mut self, change: impl FnOnce(&mut Board)) {
        self.finish();
        let id = self.page_id();
        change(&mut self.board);
        self.page = self
            .board
            .pages
            .iter()
            .position(|page| page.id == id)
            .unwrap_or(0);
        self.board.current_page = self.page;
        self.pages_changed = true;
        self.revision += 1;
    }

    /// Takes a page away with everything on it. The last page stays.
    pub fn delete_page(&mut self, page: usize) {
        self.finish();
        if self.board.pages.len() < 2 || page >= self.board.pages.len() {
            return;
        }
        let id = self.board.pages.remove(page).id;
        self.board.items.retain(|_, item| item.page != id);
        self.histories.remove(&id);
        self.saved.remove(&id);
        if self.page > page || self.page == self.board.pages.len() {
            self.page -= 1;
        }
        self.board.current_page = self.page;
        self.selection.clear();
        self.pages_changed = true;
        self.revision += 1;
    }

    pub fn selection(&self) -> &[i64] {
        &self.selection
    }

    pub fn select(&mut self, ids: Vec<i64>) {
        self.selection = ids;
        self.selection
            .retain(|id| self.board.items.contains_key(id));
    }

    /// Makes one change, one step of undo.
    pub fn change<T>(&mut self, name: &'static str, make: impl FnOnce(&mut Edit<'_>) -> T) -> T {
        self.finish();
        let result = self.live(name, make);
        self.finish();
        result
    }

    /// Makes a change that may be made again and again until `finish`, such
    /// as while the mouse drags. Each time it starts from the board as it
    /// was at first.
    pub fn live<T>(&mut self, name: &'static str, make: impl FnOnce(&mut Edit<'_>) -> T) -> T {
        self.cancel();
        let selection_before = self.selection.clone();
        let mut edit = Edit {
            page: self.page_id(),
            board: &mut self.board,
            before: BTreeMap::new(),
            selection: &mut self.selection,
        };
        let result = make(&mut edit);
        let is_locked = edit.board.text_size.is_some();
        for (id, scale) in letters::due(edit.board, Some(edit.page)) {
            let is_new = matches!(edit.before.get(&id), Some(None));
            edit.update(id, |item| letters::settle(item, scale, is_locked, is_new));
        }
        let mut before = edit.before;
        before.retain(|id, before| before.as_ref() != self.board.items.get(id));
        let after = before
            .keys()
            .map(|id| (*id, self.board.items.get(id).cloned()))
            .collect();
        self.selection
            .retain(|id| self.board.items.contains_key(id));
        self.live = Some(Step {
            name,
            serial: 0,
            before,
            after,
            selection_before,
            selection_after: self.selection.clone(),
        });
        self.revision += 1;
        result
    }

    /// Whether a change is being made that `finish` has not ended yet.
    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    /// Takes back the change `live` is making.
    pub fn cancel(&mut self) {
        if let Some(step) = self.live.take() {
            put_back(&mut self.board, &step.before);
            self.selection = step.selection_before;
            self.revision += 1;
        }
    }

    /// Makes the change of `live` a step of undo, if it changed anything.
    /// Returns whether it did.
    pub fn finish(&mut self) -> bool {
        let Some(mut step) = self.live.take() else {
            return false;
        };
        if step.before.is_empty() {
            return false;
        }
        step.serial = self.next_serial;
        self.next_serial += 1;
        let history = self.histories.entry(self.page_id()).or_default();
        history.undone.clear();
        history.done.push(step);
        true
    }

    /// Takes over what somebody else made of this board meanwhile, as one
    /// step of undo on each page where something is different. Those have
    /// the same serial, which tells that they belong together.
    pub fn take_over(&mut self, name: &'static str, made: Board) {
        self.finish();
        let mut steps: BTreeMap<i64, (Before, Before)> = BTreeMap::new();
        let ids: BTreeSet<i64> = self
            .board
            .items
            .keys()
            .chain(made.items.keys())
            .copied()
            .collect();
        for id in ids {
            let (old, new) = (self.board.items.get(&id), made.items.get(&id));
            if old == new {
                continue;
            }
            let page = new.or(old).map_or(0, |item| item.page);
            let (before, after) = steps.entry(page).or_default();
            before.insert(id, old.cloned());
            after.insert(id, new.cloned());
        }
        let open = self.page_id();
        let selection_before = self.selection.clone();
        self.board.take_items(made);
        self.selection
            .retain(|id| self.board.items.contains_key(id));
        for (page, (before, after)) in steps {
            let chosen = |ids: &Vec<i64>| {
                if page == open {
                    ids.clone()
                } else {
                    Vec::new()
                }
            };
            let step = Step {
                name,
                serial: self.next_serial,
                before,
                after,
                selection_before: chosen(&selection_before),
                selection_after: chosen(&self.selection),
            };
            let history = self.histories.entry(page).or_default();
            history.undone.clear();
            history.done.push(step);
        }
        self.next_serial += 1;
        self.revision += 1;
    }

    /// The pages, first one first, that have steps of this name which are
    /// not in the file, with the serial of the last one.
    fn unsaved_of(&self, name: &str) -> Vec<(i64, u64)> {
        let pages = self.board.pages.iter();
        pages
            .filter_map(|page| {
                let saved = self.saved.get(&page.id).copied().unwrap_or(0);
                let mut steps = self.histories.get(&page.id)?.done.iter().rev();
                let last = steps.find(|step| step.name == name)?.serial;
                (last > saved).then_some((page.id, last))
            })
            .collect()
    }

    /// The pages with steps of this name that are not in the file.
    pub fn pages_with_unsaved(&self, name: &str) -> Vec<i64> {
        let pages = self.unsaved_of(name).into_iter();
        pages.map(|(page, _)| page).collect()
    }

    /// The pages that the last thing taken over under this name changed,
    /// when it is not in the file.
    pub fn pages_of_last(&self, name: &str) -> Vec<i64> {
        let pages = self.unsaved_of(name);
        let last = pages.iter().map(|(_, serial)| *serial).max();
        let pages = pages.into_iter().filter(|(_, at)| Some(*at) == last);
        pages.map(|(page, _)| page).collect()
    }

    /// Goes one step back on each page that the last thing taken over under
    /// this name changed.
    ///
    /// # Errors
    ///
    /// The pages where something else was done after it, which has to be
    /// undone first. Nothing is changed then.
    pub fn undo_last(&mut self, name: &str) -> Result<(), Vec<i64>> {
        self.finish();
        let pages = self.pages_of_last(name);
        let is_covered = |page: &i64| {
            let last = self.histories.get(page).and_then(|had| had.done.last());
            last.is_none_or(|step| step.name != name)
        };
        let covered: Vec<i64> = pages.iter().copied().filter(is_covered).collect();
        if !covered.is_empty() {
            return Err(covered);
        }
        for page in pages {
            self.undo_on(page);
        }
        Ok(())
    }

    /// Joins the last two steps, when they are one to the person who made
    /// them.
    pub fn join_last_two(&mut self) {
        self.finish();
        let history = self.histories.entry(self.page_id()).or_default();
        let (Some(later), Some(mut step)) = (history.done.pop(), history.done.pop()) else {
            return;
        };
        for (id, before) in later.before {
            step.before.entry(id).or_insert(before);
        }
        step.after.extend(later.after);
        step.selection_after = later.selection_after;
        step.serial = later.serial;
        history.done.push(step);
    }

    /// Goes one step back. Returns what the step did, or `None` without one.
    pub fn undo(&mut self) -> Option<&'static str> {
        self.finish();
        self.undo_on(self.page_id())
    }

    fn undo_on(&mut self, page: i64) -> Option<&'static str> {
        let is_open = page == self.page_id();
        let history = self.histories.entry(page).or_default();
        let step = history.done.pop()?;
        put_back(&mut self.board, &step.before);
        // The sizes may have been locked, or not, since then.
        self.board.settle_letters(Some(page));
        if is_open {
            self.selection.clone_from(&step.selection_before);
        }
        let name = step.name;
        history.undone.push(step);
        self.revision += 1;
        Some(name)
    }

    pub fn redo(&mut self) -> Option<&'static str> {
        self.finish();
        let history = self.histories.entry(self.page_id()).or_default();
        let step = history.undone.pop()?;
        put_back(&mut self.board, &step.after);
        self.selection.clone_from(&step.selection_after);
        let name = step.name;
        history.done.push(step);
        self.board.settle_letters(Some(self.page_id()));
        self.revision += 1;
        Some(name)
    }

    /// Undoes the last step as if it had never been: `redo` does not bring
    /// it back.
    pub fn forget_last(&mut self) {
        if self.undo().is_some()
            && let Some(history) = self.histories.get_mut(&self.page_id())
        {
            history.undone.pop();
        }
    }

    /// What `undo` and `redo` would do.
    pub fn next_steps(&self) -> (Option<&'static str>, Option<&'static str>) {
        let history = self.histories.get(&self.page_id());
        let name = |steps: Option<&Vec<Step>>| Some(steps?.last()?.name);
        (
            name(history.map(|history| &history.done)),
            name(history.map(|history| &history.undone)),
        )
    }

    pub fn has_unsaved_changes(&self) -> bool {
        let is_live = self
            .live
            .as_ref()
            .is_some_and(|step| !step.before.is_empty());
        self.pages_changed || is_live || self.last_steps() != self.saved
    }

    /// The board, as it is now, is in the file.
    pub fn mark_saved(&mut self) {
        self.finish();
        self.saved = self.last_steps();
        self.pages_changed = false;
    }

    /// The last step of each page that has any.
    fn last_steps(&self) -> HashMap<i64, u64> {
        self.histories
            .iter()
            .filter_map(|(page, history)| Some((*page, history.done.last()?.serial)))
            .collect()
    }
}

fn put_back(board: &mut Board, items: &Before) {
    for (id, item) in items {
        match item {
            Some(item) => board.items.insert(*id, item.clone()),
            None => board.items.remove(id),
        };
    }
}

/// A change being made.
pub struct Edit<'a> {
    board: &'a mut Board,
    page: i64,
    before: Before,
    selection: &'a mut Vec<i64>,
}

impl Edit<'_> {
    pub fn board(&self) -> &Board {
        self.board
    }

    pub fn item(&self, id: i64) -> Option<&Item> {
        self.board.item(id)
    }

    /// The page in view, where new elements go.
    pub fn page_id(&self) -> i64 {
        self.page
    }

    fn remember(&mut self, id: i64) {
        let now = self.board.items.get(&id);
        self.before.entry(id).or_insert_with(|| now.cloned());
    }

    /// Changes an element, if it exists.
    pub fn update(&mut self, id: i64, change: impl FnOnce(&mut Item)) {
        self.remember(id);
        if let Some(item) = self.board.items.get_mut(&id) {
            change(Arc::make_mut(item));
        }
    }

    /// Adds an element to the page in view, and returns its id.
    pub fn add(&mut self, mut item: Item) -> i64 {
        let id = self.board.new_id();
        item.id = id;
        item.page = self.page;
        self.before.insert(id, None);
        self.board.items.insert(id, Arc::new(item));
        id
    }

    /// Removes one element, and nothing that it holds.
    pub fn remove(&mut self, id: i64) {
        self.remember(id);
        self.board.items.remove(&id);
    }

    pub fn select(&mut self, ids: Vec<i64>) {
        *self.selection = ids;
    }
}
