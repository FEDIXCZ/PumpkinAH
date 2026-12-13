//! A copy of the host's NBT tree that can be written to JSON, so listed items keep every
//! component (enchantments, names, lore, custom data) across restarts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "snake_case")]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List(Vec<u32>),
    Compound(Vec<(String, u32)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tree {
    pub root: u32,
    pub tags: Vec<Tag>,
}

impl Tree {
    /// Checks that every index points inside the tree and that no tag is reached twice, so a
    /// hand-edited save file cannot send the host a loop.
    pub fn validate(&self) -> Result<(), String> {
        let n = self.tags.len();
        if (self.root as usize) >= n {
            return Err("root out of range".into());
        }
        let mut seen = vec![false; n];
        let mut stack = vec![(self.root, 0_u32)];
        while let Some((i, depth)) = stack.pop() {
            let i = i as usize;
            if i >= n {
                return Err("a tag points outside the tree".into());
            }
            if seen[i] {
                return Err(format!("tag {i} is reached twice"));
            }
            if depth > 512 {
                return Err("tree too deep".into());
            }
            seen[i] = true;
            match &self.tags[i] {
                Tag::List(c) => stack.extend(c.iter().map(|&c| (c, depth + 1))),
                Tag::Compound(c) => stack.extend(c.iter().map(|(_, c)| (*c, depth + 1))),
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Tree {
        Tree {
            root: 0,
            tags: vec![
                Tag::Compound(vec![("id".into(), 1), ("count".into(), 2)]),
                Tag::String("minecraft:diamond_sword".into()),
                Tag::Int(1),
            ],
        }
    }

    #[test]
    fn round_trips_through_json() {
        let t = sample();
        let json = serde_json::to_string(&t).unwrap();
        let back: Tree = serde_json::from_str(&json).unwrap();
        assert_eq!(t, back);
        assert!(back.validate().is_ok());
    }

    #[test]
    fn rejects_loops_and_bad_indexes() {
        let mut t = sample();
        t.tags[0] = Tag::Compound(vec![("x".into(), 0)]);
        assert!(t.validate().is_err());
        let mut t = sample();
        t.tags[0] = Tag::List(vec![9]);
        assert!(t.validate().is_err());
        let mut t = sample();
        t.root = 5;
        assert!(t.validate().is_err());
    }
}
