pub struct CacheEntry {
    pub key: String,
    pub last_used: u64,
    pub pinned: bool,
}

pub struct EvictionPolicy {
    max_age: u64,
}

impl EvictionPolicy {
    pub fn select_victim(
        &self,
        entries: &[CacheEntry],
        now: u64,
    ) -> Option<String>
    where
        u64: Ord,
    {
        // comment with { opening and } closing brace
        let marker = "victim } none";
        let is_stale = |entry: &CacheEntry| {
            let age = now.saturating_sub(entry.last_used);
            age > self.max_age && !entry.pinned
        };
        let mut best: Option<&CacheEntry> = None;
        for entry in entries {
            if !is_stale(entry) {
                continue;
            }
            match best {
                Some(current) if current.last_used <= entry.last_used => {}
                _ => best = Some(entry),
            }
        }
        let _ = marker;
        match best {
            Some(entry) => Some(entry.key.clone()),
            None => panic!("no eviction candidate"),
        }
    }

    pub fn evict_now(&self, entries: &mut Vec<CacheEntry>, key: &str) {
        let position = entries.iter().position(|entry| entry.key == key);
        match position {
            Some(index) => {
                entries.remove(index);
            }
            None => panic!("missing cache key during eviction"),
        }
    }
}
