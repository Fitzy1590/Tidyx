use serde::Serialize;
use std::collections::HashMap;

/// Compact size tree: u32 ids, interned names. Parents always have a lower id than children.
#[derive(Debug, Default, Serialize)]
pub struct Tree {
    pub names: Vec<String>,
    pub nodes: Vec<Node>,
    pub ext: HashMap<String, ExtStat>,
    pub errors: u32,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Node {
    pub parent: u32, // u32::MAX for the root
    pub name: u32,
    pub size: u64,  // logical bytes
    pub alloc: u64, // allocated bytes on disk
    pub is_dir: bool,
}

#[derive(Debug, Default, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct ExtStat {
    pub count: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Child {
    pub id: u32,
    pub name: String,
    pub size: u64,
    pub alloc: u64,
    pub is_dir: bool,
}

pub const NO_PARENT: u32 = u32::MAX;

#[derive(Default)]
pub struct TreeBuilder {
    tree: Tree,
    intern: HashMap<String, u32>,
}

impl TreeBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a node. The parent must already exist (preorder insertion).
    pub fn add(&mut self, parent: u32, name: &str, size: u64, alloc: u64, is_dir: bool) -> u32 {
        assert!(parent == NO_PARENT || (parent as usize) < self.tree.nodes.len());
        let name_id = match self.intern.get(name) {
            Some(&i) => i,
            None => {
                let i = self.tree.names.len() as u32;
                self.tree.names.push(name.to_owned());
                self.intern.insert(name.to_owned(), i);
                i
            }
        };
        if !is_dir {
            let key = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
            let s = self.tree.ext.entry(key).or_default();
            s.count += 1;
            s.bytes += size;
        }
        self.tree.nodes.push(Node { parent, name: name_id, size, alloc, is_dir });
        (self.tree.nodes.len() - 1) as u32
    }

    pub fn error(&mut self) {
        self.tree.errors += 1;
    }

    /// Rolls file sizes up into their folders and returns the tree.
    pub fn finish(mut self) -> Tree {
        for i in (0..self.tree.nodes.len()).rev() {
            let n = self.tree.nodes[i];
            if n.parent != NO_PARENT {
                let p = &mut self.tree.nodes[n.parent as usize];
                p.size += n.size;
                p.alloc += n.alloc;
            }
        }
        self.tree
    }
}

impl Tree {
    pub fn name(&self, id: u32) -> &str {
        &self.names[self.nodes[id as usize].name as usize]
    }

    /// Full path of a node, joined with `sep`.
    pub fn path(&self, mut id: u32, sep: char) -> String {
        let mut parts = Vec::new();
        loop {
            parts.push(self.name(id));
            let p = self.nodes[id as usize].parent;
            if p == NO_PARENT {
                break;
            }
            id = p;
        }
        parts.reverse();
        parts.join(&sep.to_string())
    }

    pub fn children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        (0..self.nodes.len() as u32).filter(move |&i| self.nodes[i as usize].parent == id)
    }

    /// Largest children of a folder, for zoomable treemaps. Scans all nodes: fine up to a few million.
    pub fn top_children(&self, id: u32, n: usize) -> Vec<Child> {
        let mut v: Vec<u32> = self.children(id).collect();
        v.sort_by(|&a, &b| self.nodes[b as usize].size.cmp(&self.nodes[a as usize].size));
        v.truncate(n);
        v.into_iter()
            .map(|i| {
                let nd = self.nodes[i as usize];
                Child { id: i, name: self.name(i).to_owned(), size: nd.size, alloc: nd.alloc, is_dir: nd.is_dir }
            })
            .collect()
    }

    /// Slices of at most `n` nodes, for streaming to the UI (ARCHITECTURE §3).
    pub fn chunks(&self, n: usize) -> std::slice::Chunks<'_, Node> {
        self.nodes.chunks(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_up_sizes_and_interns_names() {
        let mut b = TreeBuilder::new();
        let root = b.add(NO_PARENT, "r", 0, 0, true);
        let d = b.add(root, "d", 0, 0, true);
        b.add(d, "a.txt", 10, 4096, false);
        b.add(d, "a.txt", 5, 4096, false);
        b.add(root, "B.TXT", 1, 4096, false);
        let t = b.finish();
        assert_eq!(t.nodes[d as usize].size, 15);
        assert_eq!((t.nodes[0].size, t.nodes[0].alloc), (16, 12288));
        assert_eq!(t.names.len(), 4, "a.txt interned once");
        assert_eq!(t.ext["txt"], ExtStat { count: 3, bytes: 16 });
        assert_eq!(t.path(2, '\\'), "r\\d\\a.txt");
        let top = t.top_children(0, 1);
        assert_eq!((top[0].name.as_str(), top[0].size), ("d", 15));
        assert_eq!(t.top_children(0, 10).len(), 2);
    }
}
