//! 强类型行表：只封装筛选、变换和分组，不复制完整的数据框系统。

use std::{cmp::Ordering, collections::HashMap, hash::Hash, ops::Deref};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table<T>(pub Vec<T>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grouped<K, T>(Vec<(K, Vec<T>)>);

impl<T> Table<T> {
    pub fn new(rows: Vec<T>) -> Self {
        Self(rows)
    }

    pub fn filter(mut self, keep: impl FnMut(&T) -> bool) -> Self {
        self.0.retain(keep);
        self
    }

    pub fn select<U>(self, f: impl FnMut(T) -> U) -> Table<U> {
        self.into_iter().map(f).collect()
    }

    pub fn mutate(mut self, f: impl FnMut(&mut T)) -> Self {
        self.0.iter_mut().for_each(f);
        self
    }

    /// 稳定排序：比较结果相同的行保持原有顺序。
    pub fn arrange(mut self, compare: impl FnMut(&T, &T) -> Ordering) -> Self {
        self.0.sort_by(compare);
        self
    }

    pub fn pipe<U>(self, f: impl FnOnce(Self) -> U) -> U {
        f(self)
    }

    /// 按键分组，保留键首次出现的顺序和组内原有顺序。
    pub fn group_by<K: Eq + Hash + Clone>(self, mut key: impl FnMut(&T) -> K) -> Grouped<K, T> {
        let mut indices = HashMap::new();
        let mut groups: Vec<(K, Vec<T>)> = Vec::new();
        for row in self {
            let key = key(&row);
            let index = match indices.get(&key) {
                Some(&index) => index,
                None => {
                    let index = groups.len();
                    indices.insert(key.clone(), index);
                    groups.push((key, Vec::new()));
                    index
                }
            };
            groups[index].1.push(row);
        }
        Grouped(groups)
    }

    /// 按相邻行切分；split(前一行, 当前行) 为真时另起一组，编号从 0 开始。
    pub fn group_by_adjacent(self, mut split: impl FnMut(&T, &T) -> bool) -> Grouped<usize, T> {
        let mut groups: Vec<(usize, Vec<T>)> = Vec::new();
        for row in self {
            let start = match groups.last().and_then(|(_, rows)| rows.last()) {
                Some(previous) => split(previous, &row),
                None => true,
            };
            if start {
                groups.push((groups.len(), vec![row]));
            } else {
                groups.last_mut().unwrap().1.push(row);
            }
        }
        Grouped(groups)
    }
}

impl<K, T> Grouped<K, T> {
    pub fn summarise<U>(self, mut f: impl FnMut(K, &[T]) -> U) -> Table<U> {
        self.0
            .into_iter()
            .map(|(key, rows)| f(key, &rows))
            .collect()
    }
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> From<Vec<T>> for Table<T> {
    fn from(rows: Vec<T>) -> Self {
        Self(rows)
    }
}

impl<T> FromIterator<T> for Table<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl<T> Deref for Table<T> {
    type Target = [T];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> IntoIterator for Table<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
