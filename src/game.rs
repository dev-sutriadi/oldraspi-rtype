//! "Panen Kata": words ride falling berries and are typed before they reach the basket.

use crate::core::{Lang, Rng};

/// Size of the field the berries fall through, in pixels.
pub const FIELD_W: i32 = 620;
pub const FIELD_H: i32 = 300;
/// Milliseconds between two steps of the game.
pub const STEP: u64 = 100;
pub const LIVES: u8 = 3;
/// Caught words needed for the next level.
const PER_LEVEL: u32 = 8;
pub const NAME_MAX: usize = 12;

pub struct Berry {
    pub word: &'static str,
    /// Left edge and height fallen, in pixels.
    pub x: i32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Playing,
    Paused,
    /// The score made the table and waits for a name.
    Naming,
    Over,
}

pub struct Game {
    pub lang: Lang,
    pub phase: Phase,
    pub berries: Vec<Berry>,
    /// The berry being typed and how many of its letters are done.
    pub target: Option<(usize, usize)>,
    pub score: u32,
    pub lives: u8,
    pub caught: u32,
    pub combo: u32,
    pub name: String,
    hits: u32,
    misses: u32,
    /// Time played, without pauses, in milliseconds.
    pub played: u64,
    spawn_in: u64,
}

impl Game {
    pub fn new(lang: Lang) -> Self {
        Game {
            lang,
            phase: Phase::Playing,
            berries: Vec::new(),
            target: None,
            score: 0,
            lives: LIVES,
            caught: 0,
            combo: 0,
            name: String::new(),
            hits: 0,
            misses: 0,
            played: 0,
            spawn_in: 0,
        }
    }

    pub fn level(&self) -> u32 {
        1 + self.caught / PER_LEVEL
    }

    pub fn wpm(&self) -> f32 {
        if self.played < 1000 {
            0.0
        } else {
            self.hits as f32 * 12000.0 / self.played as f32
        }
    }

    pub fn accuracy(&self) -> f32 {
        let all = self.hits + self.misses;
        if all == 0 {
            100.0
        } else {
            self.hits as f32 * 100.0 / all as f32
        }
    }

    /// Pixels a berry falls in one step.
    fn speed(&self) -> f32 {
        (1.4 + 0.35 * (self.level() - 1) as f32).min(7.0)
    }

    fn spawn(&mut self, rng: &mut Rng) {
        // Longer words arrive as the levels rise.
        let longest = (3 + self.level() as usize).min(12);
        let words: Vec<&'static str> =
            self.lang.words().filter(|w| (2..=longest).contains(&w.len())).collect();
        // Two words with the same first letter would make it unclear which one is meant.
        let free: Vec<&'static str> = words
            .iter()
            .copied()
            .filter(|w| self.berries.iter().all(|b| b.word.as_bytes()[0] != w.as_bytes()[0]))
            .collect();
        let pool = if free.is_empty() { &words } else { &free };
        let word = pool[rng.below(pool.len())];
        let x = 8 + rng.below((FIELD_W - 140) as usize) as i32;
        self.berries.push(Berry { word, x, y: 0.0 });
    }

    /// Moves everything by one step. Returns true when the last life was just lost.
    pub fn step(&mut self, rng: &mut Rng) -> bool {
        if self.phase != Phase::Playing {
            return false;
        }
        self.played += STEP;
        if self.spawn_in <= STEP || self.berries.is_empty() {
            self.spawn(rng);
            self.spawn_in = 2600u64.saturating_sub(u64::from(self.level() - 1) * 180).max(900);
        } else {
            self.spawn_in -= STEP;
        }
        let speed = self.speed();
        for b in &mut self.berries {
            b.y += speed;
        }
        while let Some(i) = self.berries.iter().position(|b| b.y >= FIELD_H as f32) {
            self.remove(i);
            self.combo = 0;
            self.lives = self.lives.saturating_sub(1);
        }
        if self.lives == 0 {
            self.phase = Phase::Over;
            return true;
        }
        false
    }

    fn remove(&mut self, i: usize) {
        self.berries.remove(i);
        self.target = match self.target {
            Some((t, _)) if t == i => None,
            Some((t, n)) if t > i => Some((t - 1, n)),
            other => other,
        };
    }

    /// A typed letter. The first one picks the lowest berry that starts with it.
    pub fn key(&mut self, c: char) {
        if self.phase != Phase::Playing {
            return;
        }
        let next = |w: &str, n: usize| w.as_bytes().get(n).copied() == u8::try_from(c).ok();
        let (i, done) = match self.target {
            Some((i, n)) if next(self.berries[i].word, n) => (i, n + 1),
            Some(_) => return self.miss(),
            None => {
                let lowest = (0..self.berries.len())
                    .filter(|&i| next(self.berries[i].word, 0))
                    .max_by(|&a, &b| self.berries[a].y.total_cmp(&self.berries[b].y));
                match lowest {
                    Some(i) => (i, 1),
                    None => return self.miss(),
                }
            }
        };
        self.hits += 1;
        let len = self.berries[i].word.len();
        if done < len {
            self.target = Some((i, done));
            return;
        }
        self.combo += 1;
        self.caught += 1;
        // Longer words, higher levels and unbroken runs are worth more.
        self.score += len as u32 * self.level() + self.combo.min(20);
        self.target = Some((i, done));
        self.remove(i);
    }

    fn miss(&mut self) {
        self.misses += 1;
        self.combo = 0;
    }

    /// Lets go of the berry being typed, to start on another.
    pub fn release(&mut self) {
        self.target = None;
    }

    pub fn pause(&mut self) {
        if self.phase == Phase::Playing {
            self.phase = Phase::Paused;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_with(words: &[(&'static str, f32)]) -> Game {
        let mut g = Game::new(Lang::Id);
        g.berries = words.iter().map(|&(word, y)| Berry { word, x: 10, y }).collect();
        g
    }

    #[test]
    fn the_lowest_matching_berry_is_caught() {
        let mut g = game_with(&[("api", 10.0), ("air", 90.0), ("buku", 50.0)]);
        g.key('a');
        assert_eq!(g.target, Some((1, 1)));
        g.key('x');
        g.key('i');
        g.key('r');
        assert_eq!(g.berries.len(), 2);
        assert_eq!((g.caught, g.combo, g.score), (1, 1, 4));
        assert_eq!(g.accuracy(), 75.0);
    }

    #[test]
    fn three_fallen_berries_end_the_game() {
        let mut g = game_with(&[("api", 299.0), ("buku", 299.0), ("cabai", 299.0)]);
        assert!(g.step(&mut Rng(5)));
        assert_eq!((g.lives, g.phase), (0, Phase::Over));
    }

    #[test]
    fn a_paused_game_stands_still() {
        let mut g = Game::new(Lang::En);
        g.step(&mut Rng(1));
        g.pause();
        let y = g.berries[0].y;
        g.step(&mut Rng(1));
        g.key(g.berries[0].word.chars().next().unwrap());
        assert_eq!(g.berries[0].y, y);
        assert_eq!(g.target, None);
    }
}
