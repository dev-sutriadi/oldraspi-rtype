//! The people who practise on this computer. Each has a progress file of their own.

use crate::core::{Lang, Progress, Score, TOP};
use crate::game::NAME_MAX;
use std::path::PathBuf;

/// As many as fit on the screens that list and compare them.
pub const MAX: usize = 8;

pub struct Profile {
    id: u32,
    pub name: String,
    pub progress: Progress,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NameError {
    Empty,
    Taken,
    Full,
}

pub struct Store {
    /// The data folder; without one nothing is kept.
    dir: Option<PathBuf>,
    pub list: Vec<Profile>,
}

impl Store {
    fn file(&self, id: u32) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(format!("profiles/{id}.txt")))
    }

    /// The progress kept by versions that had no profiles.
    fn legacy(&self) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join("progress.txt"))
    }

    pub fn load(dir: Option<PathBuf>, lang: Lang) -> Self {
        let mut store = Store { dir, list: Vec::new() };
        let entries = store.dir.as_ref().and_then(|d| std::fs::read_dir(d.join("profiles")).ok());
        for entry in entries.into_iter().flatten().flatten() {
            let path = entry.path();
            let id = path.file_name().and_then(|n| n.to_str()?.strip_suffix(".txt")?.parse().ok());
            let (Some(id), Ok(text)) = (id, std::fs::read_to_string(&path)) else { continue };
            let name = text.lines().find_map(|l| l.strip_prefix("name ")).unwrap_or("?").to_string();
            store.list.push(Profile { id, name, progress: Progress::load_text(&text, lang) });
        }
        store.list.sort_by_key(|p| p.id);
        store
    }

    fn check(&self, name: &str, own: Option<usize>) -> Result<String, NameError> {
        let name: String = name.trim().chars().take(NAME_MAX).collect();
        let taken = |(i, p): (usize, &Profile)| Some(i) != own && p.name.eq_ignore_ascii_case(&name);
        if name.is_empty() {
            Err(NameError::Empty)
        } else if self.list.iter().enumerate().any(taken) {
            Err(NameError::Taken)
        } else {
            Ok(name)
        }
    }

    /// Adds a profile. The first one takes over what was saved before there were profiles.
    pub fn add(&mut self, name: &str, lang: Lang) -> Result<usize, NameError> {
        if self.list.len() >= MAX {
            return Err(NameError::Full);
        }
        let name = self.check(name, None)?;
        let old = self.legacy().filter(|_| self.list.is_empty());
        let text = old.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        let progress = text.map_or_else(|| Progress::new(lang), |t| Progress::load_text(&t, lang));
        let id = self.list.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        self.list.push(Profile { id, name, progress });
        let at = self.list.len() - 1;
        // The old file goes aside only once its content is safe in the profile.
        if self.save(at).is_ok() {
            if let Some(old) = old {
                let _ = std::fs::rename(&old, old.with_extension("old"));
            }
        }
        Ok(at)
    }

    pub fn rename(&mut self, at: usize, name: &str) -> Result<(), NameError> {
        let name = self.check(name, Some(at))?;
        let Some(p) = self.list.get_mut(at) else { return Ok(()) };
        for r in &mut p.progress.records {
            if r.name == p.name {
                r.name.clone_from(&name);
            }
        }
        p.name = name;
        let _ = self.save(at);
        Ok(())
    }

    pub fn remove(&mut self, at: usize) -> std::io::Result<()> {
        if at >= self.list.len() {
            return Ok(());
        }
        if let Some(path) = self.file(self.list[at].id) {
            match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        self.list.remove(at);
        Ok(())
    }

    fn write(path: Option<PathBuf>, text: &str) -> std::io::Result<()> {
        let Some(path) = path else { return Ok(()) };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)
    }

    pub fn save(&self, at: usize) -> std::io::Result<()> {
        let Some(p) = self.list.get(at) else { return Ok(()) };
        Self::write(self.file(p.id), &format!("name {}\n{}", p.name, p.progress.save_text()))
    }

    /// Remembers who practised last, to have them selected next time.
    pub fn set_last(&self, at: usize) {
        if let Some(p) = self.list.get(at) {
            // Losing this only means choosing from the top of the list.
            let _ = Self::write(self.dir.as_ref().map(|d| d.join("last")), &p.id.to_string());
        }
    }

    pub fn last(&self) -> usize {
        let id: Option<u32> =
            self.dir.as_ref().and_then(|d| std::fs::read_to_string(d.join("last")).ok()?.trim().parse().ok());
        self.list.iter().position(|p| Some(p.id) == id).unwrap_or(0)
    }

    /// The best games of everyone, in one language.
    pub fn records(&self, lang: Lang) -> Vec<&Score> {
        let mut all: Vec<&Score> = self.list.iter().flat_map(|p| p.progress.top(lang)).collect();
        all.sort_by(|a, b| b.score.cmp(&a.score).then(a.when.cmp(&b.when)));
        all.truncate(TOP);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rtype-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn profiles_are_kept_apart_and_compared() {
        let dir = folder("apart");
        let mut s = Store::load(Some(dir.clone()), Lang::Id);
        let ana = s.add(" Ana ", Lang::Id).unwrap();
        let budi = s.add("Budi", Lang::En).unwrap();
        assert_eq!(s.add("ana", Lang::Id), Err(NameError::Taken));
        assert_eq!(s.add("  ", Lang::Id), Err(NameError::Empty));
        for (who, score) in [(ana, 10), (budi, 30)] {
            let name = s.list[who].name.clone();
            let record = Score { lang: Lang::Id, score, level: 1, wpm: 9.0, accuracy: 90.0, when: 1, name };
            s.list[who].progress.record(record);
            s.save(who).unwrap();
        }
        s.list[ana].progress.stars[0] = 4;
        s.save(ana).unwrap();
        s.set_last(budi);
        s.rename(budi, "Budiman").unwrap();
        let mut again = Store::load(Some(dir.clone()), Lang::Id);
        assert_eq!(again.last(), 1);
        assert_eq!(again.list[0].progress.stars[0], 4);
        assert_eq!(again.list[1].progress.lang, Lang::En);
        let board: Vec<_> = again.records(Lang::Id).iter().map(|r| (r.name.clone(), r.score)).collect();
        assert_eq!(board, [("Budiman".to_string(), 30), ("Ana".to_string(), 10)]);
        again.remove(0).unwrap();
        assert_eq!(Store::load(Some(dir.clone()), Lang::Id).list.len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_first_profile_takes_over_the_old_progress() {
        let dir = folder("legacy");
        std::fs::write(dir.join("progress.txt"), "stars 5\n").unwrap();
        let mut s = Store::load(Some(dir.clone()), Lang::Id);
        let first = s.add("Ana", Lang::Id).unwrap();
        let second = s.add("Budi", Lang::Id).unwrap();
        assert_eq!((s.list[first].progress.stars[0], s.list[second].progress.stars[0]), (5, 0));
        assert!(!dir.join("progress.txt").exists() && dir.join("progress.old").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
