//! Lessons, generated text, typing sessions and saved progress. Nothing here draws.

use crate::words;
use std::fmt::Write as _;

/// Small random numbers (xorshift); practice text needs no more.
pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Id,
    En,
}

impl Lang {
    pub fn words(self) -> impl Iterator<Item = &'static str> {
        match self {
            Lang::Id => words::ID,
            Lang::En => words::EN,
        }
        .split_whitespace()
    }

    /// Letters in the order smart practice introduces them, most frequent first.
    pub fn order(self) -> &'static [u8; 26] {
        match self {
            Lang::Id => b"aneiktrsumdlgpbohyjcwfvzxq",
            Lang::En => b"etaoinshrdlucmfwygpbvkjxqz",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Keys,
    Review,
    Caps,
    Numbers,
    Punct,
    Sentences,
}

pub struct Lesson {
    pub kind: Kind,
    /// Keys introduced here.
    pub new: &'static str,
    /// Every key known after this lesson.
    pub known: &'static str,
}

macro_rules! lesson {
    ($kind:ident, $new:literal, $known:literal) => {
        Lesson { kind: Kind::$kind, new: $new, known: $known }
    };
}

pub const LESSONS: [Lesson; 20] = [
    lesson!(Keys, "fj", "fj"),
    lesson!(Keys, "dk", "fjdk"),
    lesson!(Keys, "sl", "fjdksl"),
    lesson!(Keys, "a;", "asdfjkl;"),
    lesson!(Keys, "gh", "asdfghjkl;"),
    lesson!(Review, "", "asdfghjkl;"),
    lesson!(Keys, "ei", "asdfghjkl;ei"),
    lesson!(Keys, "ru", "asdfghjkl;eiru"),
    lesson!(Keys, "ty", "asdfghjkl;eiruty"),
    lesson!(Keys, "wo", "asdfghjkl;eirutywo"),
    lesson!(Keys, "qp", "asdfghjkl;eirutywoqp"),
    lesson!(Keys, "vm", "asdfghjkl;eirutywoqpvm"),
    lesson!(Keys, "bn", "asdfghjkl;eirutywoqpvmbn"),
    lesson!(Keys, "c,", "asdfghjkl;eirutywoqpvmbnc,"),
    lesson!(Keys, "x.", "asdfghjkl;eirutywoqpvmbnc,x."),
    lesson!(Keys, "z/", "asdfghjkl;eirutywoqpvmbnc,x.z/"),
    lesson!(Caps, "", "abcdefghijklmnopqrstuvwxyz"),
    lesson!(Numbers, "1234567890", "1234567890"),
    lesson!(Punct, "?!:'\"-", "abcdefghijklmnopqrstuvwxyz,.?!:'\"-"),
    lesson!(Sentences, "", "abcdefghijklmnopqrstuvwxyz,."),
];

const SENTENCES_ID: [&str; 6] = [
    "Pagi ini udara terasa sejuk dan segar.",
    "Adik membaca buku cerita di teras rumah.",
    "Kami menanam pohon mangga di kebun belakang.",
    "Latihan sedikit setiap hari lebih baik daripada banyak sekaligus.",
    "Jari yang tenang membuat ketikan lebih tepat.",
    "Komputer kecil ini cukup untuk belajar dan bekerja.",
];
const SENTENCES_EN: [&str; 6] = [
    "The morning air feels cool and fresh.",
    "A little practice every day beats a lot at once.",
    "Calm fingers make fewer mistakes.",
    "This small computer is enough to learn and work.",
    "She planted a young tree behind the house.",
    "Read the whole word before you type it.",
];

const WORDS_PER_DRILL: usize = 24;

fn join(mut next: impl FnMut(usize) -> String, n: usize) -> String {
    (0..n).map(&mut next).collect::<Vec<_>>().join(" ")
}

/// A pronounceable string of the given letters, when there are too few real words.
fn pseudo(keys: &[u8], focus: Option<u8>, rng: &mut Rng) -> String {
    let (vowels, others): (Vec<u8>, Vec<u8>) = keys.iter().partition(|k| b"aeiou".contains(k));
    let len = 2 + rng.below(4);
    let mut word: Vec<u8> = (0..len)
        .map(|i| {
            let from = if vowels.is_empty() || others.is_empty() {
                keys
            } else if i % 2 == 0 {
                &others
            } else {
                &vowels
            };
            from[rng.below(from.len())]
        })
        .collect();
    if let Some(f) = focus {
        if !word.contains(&f) {
            let at = rng.below(word.len());
            word[at] = f;
        }
    }
    String::from_utf8_lossy(&word).into_owned()
}

/// Words spelled with `keys` only, each containing one of `focus` when given.
fn word_drill(keys: &str, focus: &str, lang: Lang, rng: &mut Rng, n: usize) -> String {
    let fits: Vec<&str> = lang
        .words()
        .filter(|w| w.len() > 1 && w.chars().all(|c| keys.contains(c)))
        .filter(|w| focus.is_empty() || w.chars().any(|c| focus.contains(c)))
        .collect();
    let letters: Vec<u8> = keys.bytes().filter(u8::is_ascii_lowercase).collect();
    let focus: Vec<u8> = focus.bytes().filter(u8::is_ascii_lowercase).collect();
    let mut last = String::new();
    join(
        |_| loop {
            // Real words when there are enough of them to stay varied.
            let word = if fits.len() >= 12 || (fits.len() > 3 && rng.below(2) == 0) {
                fits[rng.below(fits.len())].to_string()
            } else {
                let f = (!focus.is_empty()).then(|| focus[rng.below(focus.len())]);
                pseudo(&letters, f, rng)
            };
            if word != last {
                last.clone_from(&word);
                return word;
            }
        },
        n,
    )
}

pub fn lesson_text(index: usize, lang: Lang, rng: &mut Rng) -> String {
    let l = &LESSONS[index];
    let chars = |s: &str| s.chars().collect::<Vec<_>>();
    match l.kind {
        Kind::Keys => {
            // First the new keys alone, then mixed with the known ones, then words.
            let new = chars(l.new);
            let known = chars(l.known);
            let alone = join(|i| [new[i % 2], new[i % 2], new[i % 2]].iter().collect(), 4);
            let mixed = join(|_| (0..3).map(|i| if i == 1 { known[rng.below(known.len())] } else { new[rng.below(new.len())] }).collect(), 6);
            let letters: String = l.known.chars().filter(char::is_ascii_lowercase).collect();
            if letters.bytes().any(|b| b"aeiou".contains(&b)) {
                format!("{alone} {mixed} {}", word_drill(&letters, l.new, lang, rng, 12))
            } else {
                let more = join(|_| (0..3).map(|_| known[rng.below(known.len())]).collect(), 10);
                format!("{alone} {mixed} {more}")
            }
        }
        Kind::Review => word_drill(l.known, "", lang, rng, WORDS_PER_DRILL),
        Kind::Caps => {
            let words = word_drill(l.known, "", lang, rng, WORDS_PER_DRILL);
            join(
                |i| {
                    let w = words.split(' ').nth(i).unwrap_or("a");
                    w[..1].to_ascii_uppercase() + &w[1..]
                },
                WORDS_PER_DRILL,
            )
        }
        Kind::Numbers => {
            let digits = chars(l.new);
            join(|_| (0..2 + rng.below(3)).map(|_| digits[rng.below(10)]).collect(), 22)
        }
        Kind::Punct => {
            let words = word_drill("abcdefghijklmnopqrstuvwxyz", "", lang, rng, 20);
            let mut w = words.split(' ');
            join(
                |i| {
                    let a = w.next().unwrap_or("a");
                    match i % 5 {
                        0 => format!("{a}?"),
                        1 => format!("{a}!"),
                        2 => format!("\"{a}\""),
                        3 => format!("{a}:"),
                        _ => format!("{a}-{a}'"),
                    }
                },
                20,
            )
        }
        Kind::Sentences => {
            let all = if lang == Lang::Id { SENTENCES_ID } else { SENTENCES_EN };
            let start = rng.below(all.len());
            join(|i| all[(start + i) % all.len()].to_string(), 3)
        }
    }
}

/// Text for a timed test: more words than anyone types in that time.
pub fn test_text(seconds: u32, lang: Lang, rng: &mut Rng) -> String {
    let words: Vec<&str> = lang.words().collect();
    join(|_| words[rng.below(words.len())].to_string(), seconds as usize * 4)
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct KeyStat {
    /// Smoothed time to type the key, in milliseconds; 0 when never measured.
    pub ms: f32,
    /// Best confidence ever reached; a letter once learned stays unlocked.
    pub best: f32,
    pub hits: u32,
    pub misses: u32,
}

pub fn index(c: char) -> Option<usize> {
    c.is_ascii_alphabetic().then(|| (c.to_ascii_lowercase() as u8 - b'a') as usize)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    /// Seconds since 1970.
    pub when: u64,
    pub mode: Mode,
    pub wpm: f32,
    pub accuracy: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Lesson(usize),
    Adaptive,
    Test(u32),
}

impl Mode {
    fn code(self) -> String {
        match self {
            Mode::Lesson(i) => format!("l{i}"),
            Mode::Adaptive => "a".into(),
            Mode::Test(s) => format!("t{s}"),
        }
    }

    fn parse(s: &str) -> Option<Mode> {
        let n = || s.get(1..)?.parse::<usize>().ok();
        match s.chars().next()? {
            'l' => n().filter(|&i| i < LESSONS.len()).map(Mode::Lesson),
            'a' => Some(Mode::Adaptive),
            't' => n().filter(|n| [15, 30, 60].contains(n)).map(|n| Mode::Test(n as u32)),
            _ => None,
        }
    }
}

/// A game worth remembering.
#[derive(Clone, PartialEq, Debug)]
pub struct Score {
    pub lang: Lang,
    pub score: u32,
    pub level: u32,
    pub wpm: f32,
    pub accuracy: f32,
    /// Seconds since 1970.
    pub when: u64,
    pub name: String,
}

pub const TOP: usize = 10;

#[derive(Clone, PartialEq, Debug)]
pub struct Progress {
    /// Best game scores of both languages, highest first.
    pub records: Vec<Score>,
    pub stars: [u8; LESSONS.len()],
    pub keys: [KeyStat; 26],
    pub history: Vec<Record>,
    pub target: u32,
    pub lang: Lang,
    pub keyboard: bool,
    pub stop_on_error: bool,
}

const HISTORY: usize = 200;

impl Progress {
    pub fn new(lang: Lang) -> Self {
        Progress {
            records: Vec::new(),
            stars: [0; LESSONS.len()],
            keys: [KeyStat::default(); 26],
            history: Vec::new(),
            target: 35,
            lang,
            keyboard: true,
            stop_on_error: true,
        }
    }

    /// How close a letter is to the target speed; 1 or more means learned.
    pub fn confidence(&self, letter: usize) -> f32 {
        let ms = self.keys[letter].ms;
        if ms <= 0.0 {
            0.0
        } else {
            12000.0 / self.target as f32 / ms
        }
    }

    /// The letters smart practice uses, and the one it concentrates on.
    pub fn unlocked(&self) -> (Vec<u8>, u8) {
        let order = self.lang.order();
        let learned = |k: &u8| self.keys[(k - b'a') as usize].best >= 1.0;
        let mut n = 6;
        while n < order.len() && order[..n].iter().all(learned) {
            n += 1;
        }
        let set = order[..n].to_vec();
        let focus = set
            .iter()
            .copied()
            .min_by(|a, b| self.confidence((a - b'a') as usize).total_cmp(&self.confidence((b - b'a') as usize)))
            .unwrap_or(b'e');
        (set, focus)
    }

    pub fn adaptive_text(&self, rng: &mut Rng) -> String {
        let (set, focus) = self.unlocked();
        let keys = String::from_utf8_lossy(&set).into_owned();
        word_drill(&keys, &(focus as char).to_string(), self.lang, rng, WORDS_PER_DRILL)
    }

    /// Adds a finished session; returns the stars it earned.
    pub fn finish(&mut self, s: &Session, when: u64) -> u8 {
        for (c, ms) in &s.times {
            if let Some(i) = index(*c) {
                let k = &mut self.keys[i];
                k.ms = if k.ms <= 0.0 { *ms } else { k.ms * 0.9 + ms * 0.1 };
                k.best = k.best.max(12000.0 / self.target as f32 / k.ms);
            }
        }
        for (c, missed) in &s.strokes {
            if let Some(i) = index(*c) {
                let k = &mut self.keys[i];
                if *missed {
                    k.misses += 1;
                } else {
                    k.hits += 1;
                }
            }
        }
        let (wpm, accuracy) = (s.wpm(), s.accuracy());
        self.history.push(Record { when, mode: s.mode, wpm, accuracy });
        let extra = self.history.len().saturating_sub(HISTORY);
        self.history.drain(..extra);
        let stars = stars(wpm, accuracy, self.target);
        if let Mode::Lesson(i) = s.mode {
            self.stars[i] = self.stars[i].max(stars);
        }
        stars
    }

    pub fn best_wpm(&self, mode: Mode) -> Option<f32> {
        self.history.iter().filter(|r| r.mode == mode).map(|r| r.wpm).max_by(f32::total_cmp)
    }

    /// The record table of one language.
    pub fn top(&self, lang: Lang) -> impl Iterator<Item = &Score> {
        self.records.iter().filter(move |r| r.lang == lang)
    }

    /// Whether a score would enter the table.
    pub fn qualifies(&self, lang: Lang, score: u32) -> bool {
        score > 0 && (self.top(lang).count() < TOP || self.top(lang).any(|r| score > r.score))
    }

    /// Puts a score in its place; among equals the older one stays ahead.
    pub fn record(&mut self, new: Score) {
        let lang = new.lang;
        let at = self.records.iter().position(|r| new.score > r.score).unwrap_or(self.records.len());
        self.records.insert(at, new);
        let mut n = 0;
        self.records.retain(|r| {
            n += usize::from(r.lang == lang);
            r.lang != lang || n <= TOP
        });
    }

    pub fn save_text(&self) -> String {
        let mut s = format!(
            "target {}\nlang {}\nkeyboard {}\nstop {}\n",
            self.target,
            if self.lang == Lang::Id { "id" } else { "en" },
            u8::from(self.keyboard),
            u8::from(self.stop_on_error)
        );
        let stars: String = self.stars.iter().map(|&n| char::from(b'0' + n)).collect();
        let _ = writeln!(s, "stars {stars}");
        for (i, k) in self.keys.iter().enumerate() {
            if *k != KeyStat::default() {
                let _ = writeln!(s, "key {} {} {} {} {}", char::from(b'a' + i as u8), k.ms, k.best, k.hits, k.misses);
            }
        }
        for r in &self.history {
            let _ = writeln!(s, "run {} {} {} {}", r.when, r.mode.code(), r.wpm, r.accuracy);
        }
        for r in &self.records {
            let lang = if r.lang == Lang::Id { "id" } else { "en" };
            // The name comes last because it may hold spaces.
            let _ = writeln!(s, "score {lang} {} {} {} {} {} {}", r.score, r.level, r.wpm, r.accuracy, r.when, r.name);
        }
        s
    }

    /// Reads saved progress; damaged lines are ignored.
    pub fn load_text(text: &str, lang: Lang) -> Self {
        let mut p = Progress::new(lang);
        for line in text.lines() {
            let mut w = line.split_whitespace();
            let tag = w.next();
            let v: Vec<&str> = w.collect();
            let num = |i: usize| v.get(i).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite() && *x >= 0.0);
            match (tag, v.first()) {
                (Some("target"), Some(x)) => p.target = x.parse().ok().filter(|t| (5..=200).contains(t)).unwrap_or(p.target),
                (Some("lang"), Some(&x)) => p.lang = if x == "en" { Lang::En } else { Lang::Id },
                (Some("keyboard"), Some(&x)) => p.keyboard = x != "0",
                (Some("stop"), Some(&x)) => p.stop_on_error = x != "0",
                (Some("stars"), Some(x)) => {
                    for (slot, c) in p.stars.iter_mut().zip(x.chars()) {
                        *slot = c.to_digit(10).unwrap_or(0).min(5) as u8;
                    }
                }
                (Some("key"), Some(x)) => {
                    let i = x.chars().next().and_then(index);
                    if let (Some(i), Some(ms), Some(best), Some(hits), Some(misses)) = (i, num(1), num(2), num(3), num(4)) {
                        p.keys[i] = KeyStat { ms, best, hits: hits as u32, misses: misses as u32 };
                    }
                }
                (Some("score"), Some(&x)) => {
                    let lang = if x == "en" { Lang::En } else { Lang::Id };
                    let when = v.get(5).and_then(|w| w.parse().ok());
                    if let (Some(score), Some(level), Some(wpm), Some(accuracy), Some(when)) =
                        (num(1), num(2), num(3), num(4), when)
                    {
                        let name = v.get(6..).unwrap_or_default().join(" ");
                        let name = name.chars().take(crate::game::NAME_MAX).collect();
                        p.record(Score { lang, score: score as u32, level: level as u32, wpm, accuracy, when, name });
                    }
                }
                (Some("run"), Some(x)) => {
                    let mode = v.get(1).and_then(|m| Mode::parse(m));
                    if let (Ok(when), Some(mode), Some(wpm), Some(accuracy)) = (x.parse(), mode, num(2), num(3)) {
                        p.history.push(Record { when, mode, wpm, accuracy });
                    }
                }
                _ => {}
            }
        }
        p
    }
}

pub fn stars(wpm: f32, accuracy: f32, target: u32) -> u8 {
    let target = target as f32;
    match () {
        _ if accuracy >= 97.0 && wpm >= target => 5,
        _ if accuracy >= 95.0 && wpm >= target * 0.7 => 4,
        _ if accuracy >= 95.0 => 3,
        _ if accuracy >= 90.0 => 2,
        _ => 1,
    }
}

/// One run of typing. Times are milliseconds from any fixed start.
pub struct Session {
    pub mode: Mode,
    pub text: Vec<char>,
    /// What was typed at each position so far; shorter than or equal to `text`.
    pub typed: Vec<char>,
    pub stop_on_error: bool,
    /// The last key was wrong and the cursor did not move.
    pub refused: bool,
    pub started: Option<u64>,
    pub ended: Option<u64>,
    last: u64,
    keystrokes: u32,
    errors: u32,
    /// Position that already had a wrong key, so its time says nothing about the letter.
    dirty: bool,
    pub times: Vec<(char, f32)>,
    pub strokes: Vec<(char, bool)>,
    /// Correct characters at the end of each full second.
    pub seconds: Vec<u32>,
}

impl Session {
    pub fn new(mode: Mode, text: &str, stop_on_error: bool) -> Self {
        Session {
            mode,
            text: text.chars().collect(),
            typed: Vec::new(),
            stop_on_error,
            refused: false,
            started: None,
            ended: None,
            last: 0,
            keystrokes: 0,
            errors: 0,
            dirty: false,
            times: Vec::new(),
            strokes: Vec::new(),
            seconds: Vec::new(),
        }
    }

    pub fn limit(&self) -> Option<u64> {
        match self.mode {
            Mode::Test(s) => Some(u64::from(s) * 1000),
            _ => None,
        }
    }

    pub fn elapsed(&self, now: u64) -> u64 {
        let end = self.ended.unwrap_or(now);
        self.started.map_or(0, |s| end.saturating_sub(s))
    }

    pub fn correct(&self) -> u32 {
        self.typed.iter().zip(&self.text).filter(|(a, b)| a == b).count() as u32
    }

    /// Words of five correct characters per minute.
    pub fn wpm_at(&self, now: u64) -> f32 {
        let ms = self.elapsed(now);
        if ms < 500 {
            0.0
        } else {
            self.correct() as f32 * 12000.0 / ms as f32
        }
    }

    pub fn wpm(&self) -> f32 {
        self.wpm_at(self.ended.unwrap_or(0))
    }

    pub fn accuracy(&self) -> f32 {
        if self.keystrokes == 0 {
            100.0
        } else {
            (self.keystrokes - self.errors) as f32 * 100.0 / self.keystrokes as f32
        }
    }

    /// Records the seconds that have passed and ends a timed test.
    pub fn tick(&mut self, now: u64) {
        let (Some(start), None) = (self.started, self.ended) else { return };
        let limit = self.limit();
        let passed = now.saturating_sub(start).min(limit.unwrap_or(u64::MAX));
        while (self.seconds.len() as u64 + 1) * 1000 <= passed && self.seconds.len() < 3600 {
            self.seconds.push(self.correct());
        }
        if limit.is_some_and(|l| passed >= l) {
            self.ended = Some(start + passed);
        }
    }

    pub fn key(&mut self, c: char, now: u64) {
        self.tick(now);
        let at = self.typed.len();
        if self.ended.is_some() || at >= self.text.len() {
            return;
        }
        let want = self.text[at];
        if !self.stop_on_error && self.skip_word(c, at, now) {
            return;
        }
        if self.started.is_none() {
            self.started = Some(now);
        }
        let right = c == want;
        self.keystrokes += 1;
        self.errors += u32::from(!right);
        self.strokes.push((want, !right));
        self.refused = !right && self.stop_on_error;
        if right && !self.dirty && at > 0 {
            let ms = now.saturating_sub(self.last);
            // Pauses say nothing about how fast a key can be found.
            if ms > 0 && ms < 2000 {
                self.times.push((want, ms as f32));
            }
        }
        self.dirty = !right && self.stop_on_error;
        if right || !self.stop_on_error {
            self.typed.push(c);
            self.last = now;
        }
        if self.typed.len() == self.text.len() {
            self.ended = Some(now);
        }
    }

    /// As in other speed tests, Space inside a word gives the word up, and letters typed past
    /// the end of a word go nowhere, so one slip does not shift everything after it.
    fn skip_word(&mut self, c: char, at: usize, now: u64) -> bool {
        let want = self.text[at];
        if want == ' ' && c != ' ' {
            self.keystrokes += 1;
            self.errors += 1;
            self.strokes.push((want, true));
            return true;
        }
        if c != ' ' || want == ' ' || at == 0 || self.text[at - 1] == ' ' {
            return false;
        }
        self.keystrokes += 1;
        self.errors += 1;
        self.strokes.push((want, true));
        let gap = self.text[at..].iter().position(|&t| t == ' ').map_or(self.text.len(), |i| at + i);
        self.typed.resize(gap, '\0');
        if gap < self.text.len() {
            self.typed.push(' ');
        }
        self.last = now;
        if self.typed.len() == self.text.len() {
            self.ended = Some(now);
        }
        true
    }

    pub fn backspace(&mut self) {
        self.refused = false;
        if self.ended.is_none() && !self.stop_on_error {
            self.typed.pop();
        }
    }

    /// The letters missed most in this run.
    pub fn worst(&self) -> Vec<(char, u32)> {
        let mut out: Vec<(char, u32)> = Vec::new();
        for (c, _) in self.strokes.iter().filter(|s| s.1) {
            match out.iter_mut().find(|o| o.0 == *c) {
                Some(o) => o.1 += 1,
                None => out.push((*c, 1)),
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.1));
        out.truncate(4);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_all(s: &mut Session, step: u64) {
        let text = s.text.clone();
        for (i, c) in text.into_iter().enumerate() {
            s.key(c, 1000 + i as u64 * step);
        }
    }

    #[test]
    fn lessons_use_only_keys_already_taught() {
        for lang in [Lang::Id, Lang::En] {
            let mut rng = Rng(7);
            for (i, l) in LESSONS.iter().enumerate() {
                for _ in 0..30 {
                    let text = lesson_text(i, lang, &mut rng);
                    assert!(text.len() > 20 && text.is_ascii(), "{i}: {text}");
                    if matches!(l.kind, Kind::Keys | Kind::Review | Kind::Numbers) {
                        assert!(text.chars().all(|c| c == ' ' || l.known.contains(c)), "{i}: {text}");
                    }
                }
            }
        }
    }

    #[test]
    fn wrong_key_stops_the_cursor_and_counts() {
        let mut s = Session::new(Mode::Adaptive, "ab", true);
        s.key('x', 0);
        assert!(s.refused && s.typed.is_empty());
        s.key('a', 500);
        s.key('b', 1200);
        assert_eq!(s.ended, Some(1200));
        assert_eq!(s.accuracy().round(), 67.0);
        assert_eq!(s.wpm(), 20.0);
        assert_eq!(s.times, [('b', 700.0)]);
        assert_eq!(s.worst(), [('a', 1)]);
    }

    #[test]
    fn without_stop_on_error_backspace_corrects() {
        let mut s = Session::new(Mode::Adaptive, "ab", false);
        s.key('x', 0);
        assert_eq!(s.correct(), 0);
        s.backspace();
        s.key('a', 100);
        s.key('b', 200);
        assert_eq!(s.correct(), 2);
    }

    #[test]
    fn space_gives_up_a_word_without_shifting_the_rest() {
        let mut s = Session::new(Mode::Test(60), "abc de f", false);
        for (i, c) in "a dex f".chars().enumerate() {
            s.key(c, i as u64 * 100);
        }
        assert_eq!(s.typed.len(), s.text.len());
        assert_eq!(s.correct(), 6);
        assert!(s.ended.is_some());
    }

    #[test]
    fn timed_test_ends_on_time() {
        let mut s = Session::new(Mode::Test(15), &"a".repeat(1000), true);
        for i in 0..300 {
            s.key('a', i * 100);
        }
        assert_eq!(s.ended, Some(15000));
        assert_eq!(s.seconds.len(), 15);
        assert_eq!(s.typed.len(), 150);
        assert_eq!(s.wpm(), 120.0);
    }

    #[test]
    fn a_letter_unlocks_when_all_are_fast_enough() {
        let mut p = Progress::new(Lang::En);
        assert_eq!(p.unlocked().0, b"etaoin");
        let mut s = Session::new(Mode::Adaptive, &"etaoin".repeat(5), true);
        type_all(&mut s, 200);
        p.finish(&s, 1);
        assert_eq!(p.unlocked().0, b"etaoins");
        assert_eq!(p.unlocked().1, b's');
    }

    #[test]
    fn progress_survives_saving() {
        let mut p = Progress::new(Lang::Id);
        let mut s = Session::new(Mode::Lesson(0), "fj fj fj", true);
        type_all(&mut s, 250);
        p.finish(&s, 42);
        p.keyboard = false;
        assert_eq!(Progress::load_text(&p.save_text(), Lang::En), p);
        assert_eq!(Progress::load_text("key ? 1\nrun x\nstars 9", Lang::Id).stars[0], 5);
    }

    #[test]
    fn keeps_ten_records_per_language() {
        let mut p = Progress::new(Lang::Id);
        let score = |lang, score| Score { lang, score, level: 1, wpm: 20.0, accuracy: 90.0, when: 7, name: "Ana B".into() };
        for n in 1..=12 {
            p.record(score(Lang::Id, n));
        }
        p.record(score(Lang::En, 1));
        assert_eq!(p.top(Lang::Id).map(|r| r.score).collect::<Vec<_>>(), (3..=12).rev().collect::<Vec<_>>());
        assert_eq!(p.top(Lang::En).count(), 1);
        assert!(p.qualifies(Lang::Id, 4) && !p.qualifies(Lang::Id, 3) && !p.qualifies(Lang::En, 0));
        assert_eq!(Progress::load_text(&p.save_text(), Lang::En).records, p.records);
    }

    #[test]
    fn stars_reward_accuracy_before_speed() {
        assert_eq!(stars(80.0, 85.0, 35), 1);
        assert_eq!(stars(10.0, 96.0, 35), 3);
        assert_eq!(stars(36.0, 98.0, 35), 5);
    }
}
