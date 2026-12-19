//! History of calculations and saved numbers (bookmarks), saved as history.json.

use crate::settings::Rgb;
use crate::storage;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryEntry {
    pub id: u64,
    pub expr: String,
    pub value: f64,
    /// Unix seconds.
    pub time: i64,
    pub comment: String,
    pub color: Option<Rgb>,
    /// Pinned entries are never removed by the history limit.
    pub pinned: bool,
}

impl Default for HistoryEntry {
    fn default() -> Self {
        Self { id: 0, expr: String::new(), value: 0.0, time: 0, comment: String::new(), color: None, pinned: false }
    }
}

/// A number you keep: from a result, from the history, or typed in yourself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedNumber {
    pub id: u64,
    pub value: f64,
    pub name: String,
    pub comment: String,
    pub color: Rgb,
    /// Phosphor icon name.
    pub icon: String,
    /// The calculation it came from (may be empty).
    pub expr: String,
    pub time: i64,
}

impl Default for SavedNumber {
    fn default() -> Self {
        Self {
            id: 0,
            value: 0.0,
            name: String::new(),
            comment: String::new(),
            color: Rgb::hex(crate::theme::MARK_COLORS[5].1),
            icon: "star".into(),
            expr: String::new(),
            time: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub history: Vec<HistoryEntry>,
    pub saved: Vec<SavedNumber>,
    pub next_id: u64,
}

impl Store {
    pub fn load() -> Self {
        let mut s: Store = storage::load(storage::HISTORY_FILE).unwrap_or_default();
        let max = s.history.iter().map(|h| h.id).chain(s.saved.iter().map(|n| n.id)).max().unwrap_or(0);
        s.next_id = s.next_id.max(max + 1);
        s
    }

    pub fn save(&self) -> Result<(), String> {
        storage::save(storage::HISTORY_FILE, self)
    }

    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn add_history(&mut self, expr: &str, value: f64, limit: usize) -> u64 {
        // The same calculation twice in a row is kept once.
        if let Some(last) = self.history.last() {
            if last.expr == expr && last.value == value {
                return last.id;
            }
        }
        let id = self.new_id();
        self.history.push(HistoryEntry { id, expr: expr.to_string(), value, time: storage::unix_now(), ..Default::default() });
        self.trim(limit);
        id
    }

    pub fn trim(&mut self, limit: usize) {
        let mut extra = self.history.len().saturating_sub(limit);
        if extra == 0 {
            return;
        }
        self.history.retain(|h| {
            if extra > 0 && !h.pinned && h.comment.is_empty() && h.color.is_none() {
                extra -= 1;
                false
            } else {
                true
            }
        });
    }

    pub fn clear_history(&mut self, keep_marked: bool) {
        if keep_marked {
            self.history.retain(|h| h.pinned || !h.comment.is_empty() || h.color.is_some());
        } else {
            self.history.clear();
        }
    }

    pub fn entry_mut(&mut self, id: u64) -> Option<&mut HistoryEntry> {
        self.history.iter_mut().find(|h| h.id == id)
    }

    pub fn saved_mut(&mut self, id: u64) -> Option<&mut SavedNumber> {
        self.saved.iter_mut().find(|n| n.id == id)
    }

    pub fn upsert_saved(&mut self, mut n: SavedNumber) -> u64 {
        if n.id != 0 {
            if let Some(slot) = self.saved_mut(n.id) {
                *slot = n.clone();
                return n.id;
            }
        }
        n.id = self.new_id();
        if n.time == 0 {
            n.time = storage::unix_now();
        }
        let id = n.id;
        self.saved.push(n);
        id
    }

    /// Add entries from another profile, skipping ones that are already here.
    pub fn merge(&mut self, other: Store) {
        for mut h in other.history {
            if !self.history.iter().any(|x| x.expr == h.expr && x.value == h.value && x.time == h.time) {
                h.id = self.new_id();
                self.history.push(h);
            }
        }
        self.history.sort_by_key(|h| h.time);
        for mut n in other.saved {
            if !self.saved.iter().any(|x| x.value == n.value && x.name == n.name && x.comment == n.comment) {
                n.id = self.new_id();
                self.saved.push(n);
            }
        }
    }
}

/// "Today 14:05", "Yesterday 09:12", "12 Mar 2026 18:00"
pub fn when(time: i64) -> String {
    use chrono::{Local, TimeZone};
    let Some(t) = Local.timestamp_opt(time, 0).single() else { return String::new() };
    let today = Local::now().date_naive();
    let d = t.date_naive();
    if d == today {
        format!("Today {}", t.format("%H:%M"))
    } else if Some(d) == today.pred_opt() {
        format!("Yesterday {}", t.format("%H:%M"))
    } else {
        t.format("%d %b %Y %H:%M").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_keeps_marked_entries() {
        let mut s = Store::default();
        let first = s.add_history("1+1", 2.0, 100);
        s.entry_mut(first).unwrap().comment = "keep".into();
        for i in 0..10 {
            s.add_history(&format!("{i}+0"), i as f64, 5);
        }
        assert_eq!(s.history.len(), 5);
        assert!(s.history.iter().any(|h| h.id == first));
    }

    #[test]
    fn duplicates_in_a_row_are_kept_once() {
        let mut s = Store::default();
        s.add_history("2*2", 4.0, 100);
        s.add_history("2*2", 4.0, 100);
        assert_eq!(s.history.len(), 1);
    }

    #[test]
    fn restore_merges_without_duplicates() {
        let mut a = Store::default();
        a.add_history("1+1", 2.0, 100);
        a.upsert_saved(SavedNumber { value: 42.0, name: "answer".into(), ..Default::default() });
        let mut b = Store::default();
        b.add_history("2+2", 4.0, 100);
        b.upsert_saved(SavedNumber { value: 7.0, name: "lucky".into(), ..Default::default() });
        let copy = || Store { history: b.history.clone(), saved: b.saved.clone(), next_id: b.next_id };
        a.merge(copy());
        a.merge(copy());
        assert_eq!(a.history.len(), 2);
        assert_eq!(a.saved.len(), 2);
        let mut ids: Vec<u64> = a.history.iter().map(|h| h.id).chain(a.saved.iter().map(|n| n.id)).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 4, "ids stay unique");
        // Editing a saved number keeps its id; clearing keeps marked entries.
        let id = a.saved[0].id;
        let mut edited = a.saved[0].clone();
        edited.comment = "noted".into();
        assert_eq!(a.upsert_saved(edited), id);
        assert_eq!(a.saved.len(), 2);
        a.history[0].pinned = true;
        a.clear_history(true);
        assert_eq!(a.history.len(), 1);
        a.clear_history(false);
        assert!(a.history.is_empty());
    }
}
