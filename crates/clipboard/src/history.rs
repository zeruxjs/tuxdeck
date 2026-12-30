//! Bounded, process-local history. Payloads deliberately lack Debug and serialization.
use std::time::{Duration, Instant};

#[derive(PartialEq, Eq)]
pub enum Content {
    Text(String),
    Png(Vec<u8>),
}

pub struct Limits {
    pub count: usize,
    pub text_bytes: usize,
    pub images: bool,
    pub retention: Duration,
}

pub struct Entry {
    pub id: u64,
    pub content: Content,
    pub pinned: bool,
    added: Instant,
}
impl Entry {
    pub fn expired(&self, retention: Duration) -> bool {
        self.added.elapsed() >= retention
    }
    pub fn preview(&self, hidden: bool) -> String {
        match &self.content {
            Content::Text(text) if hidden => format!("Text · {} bytes", text.len()),
            Content::Text(text) => text
                .chars()
                .take(120)
                .map(|c| {
                    if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    {
                        ' '
                    } else {
                        c
                    }
                })
                .collect(),
            Content::Png(bytes) => format!("PNG image · {} KiB", bytes.len().div_ceil(1024)),
        }
    }
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || match &self.content {
                Content::Text(text) => text.to_lowercase().contains(query),
                Content::Png(_) => "png image".contains(query),
            }
    }
}

#[derive(Default)]
pub struct History {
    items: Vec<Entry>,
    next: u64,
}
impl History {
    pub fn entries(&self) -> &[Entry] {
        &self.items
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
    pub fn remove(&mut self, id: u64) {
        self.items.retain(|i| i.id != id);
    }
    pub fn pin(&mut self, id: u64) {
        if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
            item.pinned = !item.pinned;
        }
        self.sort();
    }
    fn sort(&mut self) {
        self.items
            .sort_by_key(|i| std::cmp::Reverse((i.pinned, i.added)));
    }
    /// Order by selection change, even when a large transfer finishes late.
    pub fn insert_at(&mut self, content: Content, limits: &Limits, added: Instant) -> bool {
        if self
            .items
            .iter()
            .any(|i| i.content == content && i.added >= added)
        {
            return true;
        }
        let id = self.next;
        self.next = self.next.wrapping_add(1);
        let pinned = self.items.iter().any(|i| i.content == content && i.pinned);
        self.items.retain(|i| i.content != content);
        self.items.push(Entry {
            id,
            content,
            pinned,
            added,
        });
        self.sort();
        self.prune(limits);
        self.items.iter().any(|i| i.id == id)
    }
    pub fn prune(&mut self, limits: &Limits) -> bool {
        let old = self.items.len();
        let mut images = 0;
        self.items.retain(|i| {
            !i.expired(limits.retention)
                && match &i.content {
                    Content::Text(s) => s.len() <= limits.text_bytes.min(65536),
                    Content::Png(bytes) => {
                        images += 1;
                        limits.images && images <= 8 && bytes.len() <= 1048576
                    }
                }
        });
        self.items.truncate(limits.count.min(100));
        old != self.items.len()
    }
}
