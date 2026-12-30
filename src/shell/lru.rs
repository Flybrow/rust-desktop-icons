use std::{collections::HashMap, hash::Hash, sync::Arc};

const ROOM: usize = 160;

pub(super) type Scaled = Arc<Vec<u32>>;

pub(super) struct Lru<K> {
    map: HashMap<K, (Scaled, u64)>,
    pub used: usize,
    clock: u64,
    floor: usize,
    budget: usize,
}

impl<K: Hash + Eq + Copy> Lru<K> {
    pub fn new(budget: usize) -> Self {
        Lru { map: HashMap::new(), used: 0, clock: 0, floor: budget, budget }
    }

    pub fn get(&mut self, k: &K) -> Option<Scaled> {
        self.clock += 1;
        let (v, t) = self.map.get_mut(k)?;
        *t = self.clock;
        Some(v.clone())
    }

    fn room_for(&mut self, bytes: usize) {
        self.budget = self.floor.max(bytes.saturating_mul(ROOM));
    }

    pub fn keep(&mut self, k: K, v: Scaled) {
        self.room_for(v.len() * 4);
        self.put(k, v);
    }

    pub fn put(&mut self, k: K, v: Scaled) {
        self.clock += 1;
        self.used += v.len() * 4;
        if let Some((old, _)) = self.map.insert(k, (v, self.clock)) {
            self.used -= old.len() * 4;
        }
        if self.used <= self.budget {
            return;
        }
        let mut ages: Vec<(u64, K)> = self.map.iter().map(|(k, (_, t))| (*t, *k)).collect();
        ages.sort_unstable_by_key(|a| a.0);
        for (_, k) in ages {
            if self.used <= self.budget * 3 / 4 {
                break;
            }
            self.used -= self.map.remove(&k).map_or(0, |(v, _)| v.len() * 4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_least_recently_used_icons_go_first_and_the_budget_holds() {
        let mut c = Lru::new(40);
        let px = |n: usize| Arc::new(vec![0u32; n]);
        (0..5).for_each(|i| c.put(i, px(2)));
        assert!(c.get(&0).is_some() && c.used == 40);
        c.put(5, px(2));
        assert_eq!(c.used, 24);
        assert!([0, 4, 5].iter().all(|k| c.get(k).is_some()) && [1, 2, 3].iter().all(|k| c.get(k).is_none()));
        c.put(5, px(3));
        assert_eq!(c.used, 28);
        c.room_for(1);
        assert_eq!(c.budget, ROOM);
        c.room_for(0);
        assert_eq!(c.budget, 40, "back to small icons, back to a small cache");
    }

    #[test]
    fn a_zoom_to_huge_icons_does_not_keep_their_memory_after_zooming_back() {
        let mut c = Lru::new(4000);
        let px = |n: usize| Arc::new(vec![0u32; n]);
        (0..20).for_each(|i| c.keep(i, px(1000)));
        assert_eq!(c.used, 80_000);
        c.keep(99, px(4));
        assert!(c.used <= 4000 && c.get(&99).is_some());
    }
}
