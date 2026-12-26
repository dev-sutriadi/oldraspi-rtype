//! Everything inside the window. Drawing also records what can be clicked.

use crate::core::{index, Lang, Mode, Progress, Session, Kind, LESSONS, TOP};
use crate::font::Mono;
use crate::game::{self, Game, Phase, FIELD_H, FIELD_W};
use crate::profiles::Profile;
use crate::{Cmd, TEXT};
use ruztpi_text::fill;
use ruztpi_ui::draw::{button, Canvas, Fonts, Rect, DARK, FACE, HILITE, LIGHT, SHADOW};

pub const W: i32 = 640;
pub const H: i32 = 440;

const BERRY: u32 = 0xb8143c;
const DONE: u32 = 0x8a9482;
/// Key colour of each finger, left little finger to right little finger; 4 is the thumbs.
const FINGER: [u32; 9] =
    [0xf7c6d3, 0xf7dfa0, 0xc3e8b0, 0xb5d7f2, 0xe4e4e4, 0xd9c8f2, 0xc3e8b0, 0xf7dfa0, 0xf7c6d3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Lessons,
    Adaptive,
    Test,
    Game,
    Progress,
}

pub const TABS: [(Tab, &str, Cmd); 5] = [
    (Tab::Lessons, "tab.lessons", Cmd::Lessons),
    (Tab::Adaptive, "tab.adaptive", Cmd::Adaptive),
    (Tab::Test, "tab.test", Cmd::Test(60)),
    (Tab::Game, "tab.game", Cmd::Game),
    (Tab::Progress, "tab.progress", Cmd::Progress),
];

pub struct Finished {
    pub session: Session,
    pub stars: u8,
}

pub enum Screen {
    Lessons { selected: usize },
    Typing(Session),
    Result(Finished),
    TestMenu { selected: usize },
    Profiles(Chooser),
    GameMenu,
    Game(Game),
    Progress { compare: bool },
}

/// The screen that asks who is going to practise.
pub struct Chooser {
    pub selected: usize,
    /// A name being typed.
    pub entry: Option<Entry>,
    pub deleting: bool,
}

#[derive(Default)]
pub struct Entry {
    /// The profile being renamed; none when a new one is made.
    pub rename: Option<usize>,
    pub text: String,
    pub error: &'static str,
}

/// Everyone with a profile, and who is at the keyboard.
pub struct People<'a> {
    pub list: &'a [Profile],
    pub user: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Click {
    Run(Cmd),
    Lesson(usize),
}

pub struct View {
    pub fonts: Fonts,
    pub mono: Mono,
    pub hits: Vec<(Rect, Click)>,
}

// US QWERTY: the characters of each row, plain and shifted, and the finger for each position.
const ROWS: [(&str, &str, &[u8]); 4] = [
    ("`1234567890-=", "~!@#$%^&*()_+", &[0, 0, 1, 2, 3, 3, 5, 5, 6, 7, 8, 8, 8]),
    ("qwertyuiop[]\\", "QWERTYUIOP{}|", &[0, 1, 2, 3, 3, 5, 5, 6, 7, 8, 8, 8, 8]),
    ("asdfghjkl;'", "ASDFGHJKL:\"", &[0, 1, 2, 3, 3, 5, 5, 6, 7, 8, 8]),
    ("zxcvbnm,./", "ZXCVBNM<>?", &[0, 1, 2, 3, 3, 5, 5, 6, 7, 8]),
];

/// Row, position, finger and whether Shift is needed for a character.
pub fn find_key(c: char) -> Option<(usize, usize, u8, bool)> {
    if c == ' ' {
        return Some((4, 0, 4, false));
    }
    ROWS.iter().enumerate().find_map(|(r, (plain, shifted, fingers))| {
        let at = plain.find(c).map(|i| (i, false)).or_else(|| shifted.find(c).map(|i| (i, true)))?;
        Some((r, at.0, fingers[at.0], at.1))
    })
}

fn centered(c: &mut Canvas, f: &mut Fonts, r: Rect, y: i32, s: &str, color: u32) {
    let x = r.x + (r.w - f.width(s)) / 2;
    f.text(c, x, y, s, color);
}

pub fn lesson_title(i: usize) -> String {
    let l = &LESSONS[i];
    match l.kind {
        Kind::Keys => {
            let keys: Vec<String> = l.new.chars().map(|c| c.to_ascii_uppercase().to_string()).collect();
            fill(TEXT.t("lesson.keys"), &[&keys.join(" ")])
        }
        Kind::Review => TEXT.t("lesson.review").into(),
        Kind::Caps => TEXT.t("lesson.caps").into(),
        Kind::Numbers => TEXT.t("lesson.numbers").into(),
        Kind::Punct => TEXT.t("lesson.punct").into(),
        Kind::Sentences => TEXT.t("lesson.sentences").into(),
    }
}

fn stars(n: u8) -> String {
    (0..5).map(|i| if i < n { '\u{2605}' } else { '\u{2606}' }).collect()
}

/// Red for a slow letter through yellow to green at the target speed.
fn heat(confidence: f32) -> u32 {
    let t = confidence.clamp(0.0, 1.0);
    let (r, g) = if t < 0.5 { (232.0, 120.0 + 200.0 * t) } else { (232.0 - 312.0 * (t - 0.5), 220.0) };
    (r as u32) << 16 | (g as u32) << 8 | 0x70
}

/// A small raspberry: a cluster of drupelets under two leaves.
fn berry(c: &mut Canvas, x: i32, y: i32) {
    let mut dot = |cx: i32, cy: i32, r: i32, color: u32| {
        for dy in -r..=r {
            let half = ((r * r - dy * dy) as f32).sqrt() as i32;
            c.fill(Rect::new(cx - half, cy + dy, half * 2 + 1, 1), color);
        }
    };
    dot(x - 3, y - 7, 3, 0x3f8f3a);
    dot(x + 3, y - 7, 3, 0x3f8f3a);
    for (dx, dy) in [(-4, -2), (4, -2), (0, -3), (-2, 3), (2, 3), (0, 7), (0, 1)] {
        dot(x + dx, y + dy, 4, 0x5a1030);
        dot(x + dx, y + dy, 3, BERRY);
        dot(x + dx - 1, y + dy - 1, 1, 0xec5a80);
    }
}

/// A line chart from zero with the largest value written above it.
fn chart(c: &mut Canvas, f: &mut Fonts, r: Rect, values: &[f32], target: Option<f32>) {
    c.field(r, LIGHT);
    let max = values.iter().copied().chain(target).fold(10.0, f32::max) * 1.1;
    let y = |v: f32| r.y + r.h - 4 - (v / max * (r.h - 20) as f32) as i32;
    if let Some(t) = target {
        for x in (r.x + 4..r.x + r.w - 4).step_by(6) {
            c.fill(Rect::new(x, y(t), 3, 1), BERRY);
        }
    }
    let n = values.len();
    let x = |i: usize| {
        if n < 2 {
            r.x + r.w / 2
        } else {
            r.x + 8 + (i as i32 * (r.w - 16)) / (n as i32 - 1)
        }
    };
    for i in 1..n {
        let (x0, x1) = (x(i - 1), x(i));
        let (y0, y1) = (y(values[i - 1]), y(values[i]));
        let mut last = y0;
        for px in x0..=x1 {
            let py = y0 + (y1 - y0) * (px - x0) / (x1 - x0).max(1);
            c.fill(Rect::new(px, last.min(py), 2, (py - last).abs() + 2), HILITE);
            last = py;
        }
    }
    if n > 0 {
        c.fill(Rect::new(x(n - 1) - 2, y(values[n - 1]) - 2, 5, 5), HILITE);
    }
    let top = values.iter().copied().fold(0.0, f32::max);
    f.text(c, r.x + 6, r.y + 3, &format!("max {top:.0}"), SHADOW);
}

impl View {
    pub fn new(fonts: Fonts) -> Self {
        View { fonts, mono: Mono::load(), hits: Vec::new() }
    }

    fn button(&mut self, c: &mut Canvas, r: Rect, text: &str, down: bool, click: Click) {
        button(c, &mut self.fonts, r, text, down);
        self.hits.push((r, click));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, c: &mut Canvas, screen: &Screen, tab: Tab, p: &Progress, people: &People, now: u64, notice: &str) {
        self.hits.clear();
        c.fill(Rect::new(0, 0, c.w, c.h), FACE);
        let choosing = matches!(screen, Screen::Profiles(_));
        for (i, (t, key, cmd)) in TABS.iter().enumerate().filter(|_| !choosing) {
            let r = Rect::new(8 + i as i32 * 107, 23, 104, 24);
            self.button(c, r, TEXT.t(key), *t == tab, Click::Run(*cmd));
        }
        // The language of the exercises, always in reach.
        for (i, (lang, name)) in [(Lang::Id, "ID"), (Lang::En, "EN")].into_iter().enumerate().filter(|_| !choosing) {
            let r = Rect::new(548 + i as i32 * 43, 23, 41, 24);
            self.button(c, r, name, p.lang == lang, Click::Run(Cmd::Words(lang)));
        }
        match screen {
            Screen::Lessons { selected } => self.lessons(c, p, *selected),
            Screen::Typing(s) => self.typing(c, s, p, now),
            Screen::Result(r) => self.result(c, r, p),
            Screen::TestMenu { selected } => self.test_menu(c, p, *selected),
            Screen::Profiles(chooser) => self.profiles(c, chooser, people),
            Screen::Progress { compare } => {
                if *compare {
                    self.compare(c, p, people);
                } else {
                    self.progress(c, p);
                }
                for (i, (key, on)) in [("progress.mine", false), ("progress.compare", true)].iter().enumerate() {
                    let r = Rect::new(424 + i as i32 * 106, 53, 102, 22);
                    self.button(c, r, TEXT.t(key), *compare == *on, Click::Run(Cmd::Compare(*on)));
                }
            }
            Screen::GameMenu => self.game_menu(c, p, people),
            Screen::Game(g) => self.game(c, g, people),
        }
        if !notice.is_empty() {
            let r = Rect::new(40, 200, W - 80, 44);
            c.fill(r, FACE);
            c.raised(r);
            let text = self.fonts.fit(notice, r.w - 20);
            centered(c, &mut self.fonts, r, r.y + 15, &text, DARK);
        }
    }

    fn lessons(&mut self, c: &mut Canvas, p: &Progress, selected: usize) {
        let next = p.stars.iter().position(|&s| s < 2);
        for (i, &earned) in p.stars.iter().enumerate() {
            let r = Rect::new(8 + (i as i32 % 4) * 157, 56 + (i as i32 / 4) * 68, 153, 62);
            let on = i == selected;
            c.fill(r, if on { LIGHT } else { FACE });
            c.raised(r);
            if next == Some(i) {
                c.frame_rect(Rect::new(r.x + 3, r.y + 3, r.w - 6, r.h - 6), BERRY);
            }
            if on {
                c.focus(Rect::new(r.x + 5, r.y + 5, r.w - 10, r.h - 10), DARK);
            }
            let f = &mut self.fonts;
            centered(c, f, r, r.y + 9, &format!("{}.  {}", i + 1, lesson_title(i)), DARK);
            let color = if earned > 0 { 0x9a6a00 } else { SHADOW };
            centered(c, f, r, r.y + 35, &stars(earned), color);
            self.hits.push((r, Click::Lesson(i)));
        }
        let hint = if p.history.is_empty() { TEXT.t("lesson.home") } else { "" };
        let text = format!("{} {}", TEXT.t("lessons.hint"), hint);
        let text = self.fonts.fit(text.trim(), W - 16);
        centered(c, &mut self.fonts, Rect::new(0, 0, W, 0), 400, &text, DARK);
    }

    fn typing(&mut self, c: &mut Canvas, s: &Session, p: &Progress, now: u64) {
        let test = s.limit();
        let f = &mut self.fonts;
        let left = match test {
            Some(l) => format!("{}: {}", TEXT.t("stat.time"), (l - s.elapsed(now).min(l)).div_ceil(1000)),
            None => format!("{}: {}", TEXT.t("stat.left"), s.text.len() - s.typed.len()),
        };
        // A test shows only the time, so the eyes stay on the text.
        if test.is_none() {
            let title = match s.mode {
                Mode::Lesson(i) => format!("{}.  {}", i + 1, lesson_title(i)),
                _ => TEXT.t("tab.adaptive").into(),
            };
            f.text(c, 10, 54, &title, DARK);
            let stats = format!(
                "{}: {:.0}    {}: {:.0}%    {left}",
                TEXT.t("stat.wpm"),
                s.wpm_at(now),
                TEXT.t("stat.acc"),
                s.accuracy()
            );
            let x = W - 10 - f.width(&stats);
            f.text(c, x, 54, &stats, DARK);
            let done = (W - 20) * s.typed.len() as i32 / s.text.len().max(1) as i32;
            c.fill(Rect::new(10, 70, W - 20, 4), LIGHT);
            c.fill(Rect::new(10, 70, done, 4), HILITE);
        } else {
            self.mono.text(c, 24, 84, 34, &left, HILITE);
        }
        let adaptive = s.mode == Mode::Adaptive;
        if adaptive {
            self.letters(c, p, 78);
        }
        let field = match (test.is_some(), adaptive) {
            (true, _) => Rect::new(8, 140, W - 16, 150),
            (false, true) => Rect::new(8, 100, W - 16, 82),
            (false, false) => Rect::new(8, 80, W - 16, 102),
        };
        self.text_field(c, field, s, if test.is_some() { 4 } else if adaptive { 2 } else { 3 });
        let next = s.text.get(s.typed.len()).copied();
        if test.is_some() {
            if s.started.is_none() {
                centered(c, &mut self.fonts, Rect::new(0, 0, W, 0), 310, TEXT.t("start"), DARK);
            }
            return;
        }
        let instruction = match next.and_then(find_key) {
            _ if s.started.is_none() => TEXT.t("start").into(),
            Some((_, _, finger, shift)) => {
                let name = |ch: char| {
                    if ch == ' ' { TEXT.t("key.space").to_string() } else { ch.to_string() }
                };
                let ch = next.unwrap_or(' ');
                let by = TEXT.t(FINGER_NAME[finger as usize]);
                if shift {
                    let side = TEXT.t(if finger < 4 { "side.right" } else { "side.left" });
                    fill(TEXT.t("press.shift"), &[side, &name(ch), by])
                } else {
                    fill(TEXT.t("press"), &[&name(ch), by])
                }
            }
            None => String::new(),
        };
        centered(c, &mut self.fonts, Rect::new(0, 0, W, 0), 188, &instruction, if s.refused { BERRY } else { DARK });
        if p.keyboard {
            self.keyboard(c, next, s.refused);
            self.hands(c, next);
        }
    }

    fn text_field(&mut self, c: &mut Canvas, r: Rect, s: &Session, shown: usize) {
        const SIZE: u32 = 22;
        const LINE: i32 = 30;
        c.field(r, LIGHT);
        let adv = self.mono.advance(SIZE).max(1);
        let width = ((r.w - 24) / adv) as usize;
        let lines = wrap(&s.text, width);
        let at = s.typed.len().min(s.text.len().saturating_sub(1));
        let current = lines.iter().position(|l| l.contains(&at)).unwrap_or(0);
        // The line being typed is the second one, once there is a line above it.
        let first = current.saturating_sub(1).min(lines.len().saturating_sub(shown));
        for (n, line) in lines.iter().skip(first).take(shown).enumerate() {
            let y = r.y + (r.h - shown as i32 * LINE) / 2 + n as i32 * LINE;
            for (col, i) in line.clone().enumerate() {
                let x = r.x + 12 + col as i32 * adv;
                let want = s.text[i];
                let mut ch = want;
                let mut ink = DARK;
                if let Some(&got) = s.typed.get(i) {
                    ink = DONE;
                    if got != want {
                        ink = LIGHT;
                        c.fill(Rect::new(x, y, adv, LINE - 2), BERRY);
                        if want == ' ' {
                            ch = got;
                        }
                    }
                } else if i == s.typed.len() {
                    ink = LIGHT;
                    c.fill(Rect::new(x, y, adv, LINE - 2), if s.refused { BERRY } else { HILITE });
                }
                self.mono.text(c, x, y + 1, SIZE, &ch.to_string(), ink);
            }
        }
    }

    fn keyboard(&mut self, c: &mut Canvas, next: Option<char>, refused: bool) {
        const U: i32 = 40;
        const RH: i32 = 34;
        let target = next.and_then(find_key);
        let lit = if refused { BERRY } else { HILITE };
        let shift_side = target.and_then(|t| t.3.then_some(usize::from(t.2 < 4)));
        let cap = |view: &mut View, c: &mut Canvas, r: Rect, text: &str, face: u32, on: bool| {
            c.fill(r, if on { lit } else { face });
            c.raised(r);
            let w = view.fonts.width(text);
            view.fonts.text(c, r.x + (r.w - w) / 2, r.y + (r.h - 14) / 2, text, if on { LIGHT } else { DARK });
        };
        // Widths, in pixels, of the unnamed keys left and right of each row.
        let sides: [(&str, i32, &str, i32); 4] =
            [("", 0, "\u{232b}", 80), ("Tab", 60, "", 0), ("Caps", 70, "Enter", 90), ("Shift", 90, "Shift", 110)];
        for (row, ((plain, _, fingers), (before, bw, after, aw))) in ROWS.iter().zip(sides).enumerate() {
            let y = 206 + row as i32 * RH;
            let mut x = 20;
            if bw > 0 {
                cap(self, c, Rect::new(x, y, bw - 2, RH - 2), before, FACE, row == 3 && shift_side == Some(0));
                x += bw;
            }
            for (i, ch) in plain.chars().enumerate() {
                // The backslash key is half as wide again, so the rows end together.
                let w = if ch == '\\' { 60 } else { U };
                let on = target.is_some_and(|t| t.0 == row && t.1 == i);
                let face = FINGER[fingers[i] as usize];
                let r = Rect::new(x, y, w - 2, RH - 2);
                cap(self, c, r, &ch.to_ascii_uppercase().to_string(), face, on);
                if ch == 'f' || ch == 'j' {
                    c.fill(Rect::new(r.x + 14, r.y + r.h - 6, 10, 2), if on { LIGHT } else { DARK });
                }
                x += w;
            }
            if aw > 0 {
                cap(self, c, Rect::new(x, y, aw - 2, RH - 2), after, FACE, row == 3 && shift_side == Some(1));
            }
        }
        let space = TEXT.t("key.space");
        cap(self, c, Rect::new(180, 206 + 4 * RH, 238, RH - 2), space, FINGER[4], next == Some(' '));
    }

    /// Two hands as bars; the finger to use stands out.
    fn hands(&mut self, c: &mut Canvas, next: Option<char>) {
        let Some((_, _, finger, shift)) = next.and_then(find_key) else { return };
        const HEIGHT: [i32; 5] = [18, 24, 28, 25, 14];
        for hand in 0..2 {
            for k in 0..5 {
                // Fingers from the little finger inwards; the right hand is mirrored.
                let x = if hand == 0 { 40 + k * 22 } else { W - 58 - k * 22 };
                let n = if k == 4 { 4 } else if hand == 0 { k } else { 8 - k };
                let shift_hand = shift && k == 0 && (hand == 0) == (finger > 4);
                let on = n == i32::from(finger) || shift_hand;
                let h = HEIGHT[k as usize];
                let r = Rect::new(x, 416 - h, 18, h);
                c.fill(r, if on { HILITE } else { FINGER[n as usize] });
                c.raised(r);
            }
        }
    }

    fn letters(&mut self, c: &mut Canvas, p: &Progress, y: i32) {
        let (set, focus) = p.unlocked();
        for (i, k) in p.lang.order().iter().enumerate() {
            let r = Rect::new(8 + i as i32 * 24, y, 22, 18);
            let open = set.contains(k);
            let l = usize::from(k - b'a');
            let face = if !open || p.keys[l].ms <= 0.0 { if open { LIGHT } else { FACE } } else { heat(p.confidence(l)) };
            c.fill(r, face);
            c.frame_rect(r, SHADOW);
            if *k == focus {
                c.frame_rect(r, DARK);
                c.frame_rect(Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2), DARK);
            }
            let name = (*k as char).to_ascii_uppercase().to_string();
            centered(c, &mut self.fonts, r, r.y + 2, &name, if open { DARK } else { SHADOW });
        }
    }

    fn result(&mut self, c: &mut Canvas, done: &Finished, p: &Progress) {
        let s = &done.session;
        let title = match s.mode {
            Mode::Lesson(i) => format!("{}: {}", TEXT.t("result.title"), lesson_title(i)),
            _ => TEXT.t("result.title").into(),
        };
        centered(c, &mut self.fonts, Rect::new(0, 0, W, 0), 56, &title, DARK);
        for (i, (name, value)) in [("stat.wpm", format!("{:.0}", s.wpm())), ("stat.acc", format!("{:.0}%", s.accuracy()))]
            .iter()
            .enumerate()
        {
            let r = Rect::new(120 + i as i32 * 210, 76, 190, 74);
            c.field(r, LIGHT);
            let x = r.x + (r.w - self.mono.width(36, value)) / 2;
            self.mono.text(c, x, r.y + 8, 36, value, HILITE);
            centered(c, &mut self.fonts, r, r.y + 52, TEXT.t(name), DARK);
        }
        self.mono.text(c, (W - self.mono.width(24, "00000")) / 2, 156, 24, &stars(done.stars), 0x9a6a00);
        let advice = if s.accuracy() < 95.0 {
            "result.accuracy"
        } else if s.wpm() < p.target as f32 {
            "result.speed"
        } else {
            "result.good"
        };
        let f = &mut self.fonts;
        centered(c, f, Rect::new(0, 0, W, 0), 190, TEXT.t(advice), DARK);
        let worst: Vec<String> = s
            .worst()
            .iter()
            .map(|(ch, n)| {
                let name = if *ch == ' ' { TEXT.t("key.space").into() } else { ch.to_string() };
                format!("{name} ({n}\u{d7})")
            })
            .collect();
        let worst = if worst.is_empty() { TEXT.t("result.none").into() } else { worst.join("   ") };
        centered(c, f, Rect::new(0, 0, W, 0), 210, &format!("{}: {worst}", TEXT.t("result.worst")), DARK);
        // Speed over a window of three seconds.
        let secs = &s.seconds;
        let speed: Vec<f32> = (0..secs.len())
            .map(|i| {
                let from = i.checked_sub(3);
                let n = from.map_or(i + 1, |_| 3);
                (secs[i] as f32 - from.map_or(0.0, |j| secs[j] as f32)).max(0.0) * 12.0 / n as f32
            })
            .collect();
        if speed.len() > 2 {
            f.text(c, 40, 232, TEXT.t("result.graph"), DARK);
            chart(c, f, Rect::new(40, 250, W - 80, 120), &speed, Some(p.target as f32));
        }
        let test = matches!(s.mode, Mode::Test(_));
        let mut buttons = vec![("result.again", Cmd::Restart), ("result.next", Cmd::Next), ("result.back", Cmd::Back)];
        // After a test there is no next step, only another try.
        if test {
            buttons.remove(1);
        }
        let left = (W - buttons.len() as i32 * 170 + 10) / 2;
        for (i, (key, cmd)) in buttons.into_iter().enumerate() {
            let r = Rect::new(left + i as i32 * 170, 384, 160, 28);
            self.button(c, r, TEXT.t(key), false, Click::Run(cmd));
        }
    }

    fn test_menu(&mut self, c: &mut Canvas, p: &Progress, selected: usize) {
        for (i, (seconds, key)) in [(15, "cmd.test15"), (30, "cmd.test30"), (60, "cmd.test60")].iter().enumerate() {
            let r = Rect::new(170, 90 + i as i32 * 70, 300, 44);
            let text = ruztpi_text::plain(TEXT.t(key));
            self.button(c, r, &text, false, Click::Run(Cmd::Test(*seconds)));
            if i == selected {
                c.focus(Rect::new(r.x + 4, r.y + 4, r.w - 8, r.h - 8), DARK);
            }
            if let Some(best) = p.best_wpm(Mode::Test(*seconds)) {
                let text = format!("{}: {best:.0} {}", TEXT.t("stat.best"), TEXT.t("stat.wpm"));
                centered(c, &mut self.fonts, r, r.y + 48, &text, DARK);
            }
        }
    }

    fn game_menu(&mut self, c: &mut Canvas, p: &Progress, people: &People) {
        let f = &mut self.fonts;
        centered(c, f, Rect::new(0, 0, W, 0), 58, TEXT.t("game.title"), HILITE);
        centered(c, f, Rect::new(0, 0, W, 0), 78, TEXT.t("game.how"), DARK);
        self.records(c, people, p.lang, 100);
        self.button(c, Rect::new(220, 380, 200, 32), TEXT.t("game.start"), false, Click::Run(Cmd::Play));
    }

    /// The ten best games of a language.
    fn records(&mut self, c: &mut Canvas, people: &People, lang: Lang, y: i32) {
        let f = &mut self.fonts;
        let r = Rect::new(40, y, W - 80, 268);
        c.field(r, LIGHT);
        const COLUMNS: [(i32, &str); 6] =
            [(12, "game.rank"), (60, "game.name"), (220, "game.score"), (300, "game.level"), (380, "stat.wpm"), (450, "stat.acc")];
        for (x, key) in COLUMNS {
            f.text(c, r.x + x, r.y + 8, TEXT.t(key), SHADOW);
        }
        let mut board: Vec<_> = people.list.iter().flat_map(|p| p.progress.top(lang)).collect();
        board.sort_by(|a, b| b.score.cmp(&a.score).then(a.when.cmp(&b.when)));
        board.truncate(TOP);
        for (i, s) in board.iter().enumerate() {
            let y = r.y + 34 + i as i32 * 23;
            let cells = [
                format!("{}.", i + 1),
                f.fit(&s.name, 150),
                s.score.to_string(),
                s.level.to_string(),
                format!("{:.0}", s.wpm),
                format!("{:.0}%", s.accuracy),
            ];
            for ((x, _), text) in COLUMNS.iter().zip(cells) {
                f.text(c, r.x + x, y, &text, DARK);
            }
        }
        if board.is_empty() {
            centered(c, f, r, r.y + 120, TEXT.t("game.empty"), DARK);
        }
    }

    fn game(&mut self, c: &mut Canvas, g: &Game, people: &People) {
        if g.phase == Phase::Over {
            centered(c, &mut self.fonts, Rect::new(0, 0, W, 0), 58, TEXT.t(if g.best { "game.record" } else { "game.over" }), BERRY);
            let line = format!(
                "{}: {}    {}: {}    {}: {:.0}    {}: {:.0}%",
                TEXT.t("game.score"),
                g.score,
                TEXT.t("game.level"),
                g.level(),
                TEXT.t("stat.wpm"),
                g.wpm(),
                TEXT.t("stat.acc"),
                g.accuracy()
            );
            centered(c, &mut self.fonts, Rect::new(0, 0, W, 0), 78, &line, DARK);
            self.records(c, people, g.lang, 100);
            self.button(c, Rect::new(150, 380, 160, 28), TEXT.t("result.again"), false, Click::Run(Cmd::Play));
            self.button(c, Rect::new(330, 380, 160, 28), TEXT.t("result.back"), false, Click::Run(Cmd::Back));
            return;
        }
        let hearts: String = (0..game::LIVES).map(|i| if i < g.lives { '\u{2665}' } else { '\u{2661}' }).collect();
        let f = &mut self.fonts;
        let line = format!(
            "{}: {}      {}: {}      {}: {hearts}",
            TEXT.t("game.score"),
            g.score,
            TEXT.t("game.level"),
            g.level(),
            TEXT.t("game.lives")
        );
        f.text(c, 12, 56, &line, DARK);
        if g.combo > 1 {
            let text = format!("{} \u{d7}{}", TEXT.t("game.combo"), g.combo);
            let x = W - 12 - f.width(&text);
            f.text(c, x, 56, &text, BERRY);
        }
        let field = Rect::new(8, 76, FIELD_W + 4, FIELD_H + 36);
        c.field(field, LIGHT);
        // The basket line: a berry that reaches it is lost.
        c.fill(Rect::new(field.x + 2, field.y + FIELD_H + 8, field.w - 4, 2), BERRY);
        for (i, b) in g.berries.iter().enumerate() {
            let (x, y) = (field.x + 2 + b.x, field.y + 6 + b.y as i32);
            let done = g.target.filter(|t| t.0 == i).map(|t| t.1);
            berry(c, x + 10, y + 10);
            let width = self.mono.width(18, b.word);
            if let Some(done) = done {
                c.fill(Rect::new(x + 22, y, width + 6, 23), 0xfff0b0);
                self.mono.text(c, x + 25, y, 18, b.word, DARK);
                self.mono.text(c, x + 25, y, 18, &b.word[..done], HILITE);
                c.fill(Rect::new(x + 25, y + 21, self.mono.width(18, &b.word[..done]), 2), HILITE);
            } else {
                self.mono.text(c, x + 25, y, 18, b.word, DARK);
            }
        }
        if g.phase == Phase::Playing {
            centered(c, &mut self.fonts, Rect::new(0, 0, W, 0), 398, TEXT.t("game.keys"), SHADOW);
            return;
        }
        let r = Rect::new(150, 170, 340, 100);
        c.fill(r, FACE);
        c.raised(r);
        centered(c, &mut self.fonts, r, r.y + 24, TEXT.t("game.paused"), DARK);
        self.button(c, Rect::new(r.x + 90, r.y + 58, 160, 28), TEXT.t("game.resume"), false, Click::Run(Cmd::Resume));
    }

    fn profiles(&mut self, c: &mut Canvas, chooser: &Chooser, people: &People) {
        let whole = Rect::new(0, 0, W, 0);
        centered(c, &mut self.fonts, whole, 40, TEXT.t("profile.title"), HILITE);
        for (i, who) in people.list.iter().enumerate() {
            let r = Rect::new(100, 68 + i as i32 * 34, 440, 30);
            let on = i == chooser.selected;
            c.fill(r, if on { HILITE } else { FACE });
            c.raised(r);
            let ink = if on { LIGHT } else { DARK };
            let f = &mut self.fonts;
            f.text(c, r.x + 14, r.y + 8, &who.name, ink);
            let stars: u32 = who.progress.stars.iter().map(|&s| u32::from(s)).sum();
            let summary = format!("\u{2605} {stars}/{}", LESSONS.len() * 5);
            let x = r.x + r.w - 14 - f.width(&summary);
            f.text(c, x, r.y + 8, &summary, ink);
            self.hits.push((r, Click::Run(Cmd::Pick(i))));
        }
        if !people.list.is_empty() {
            let buttons =
                [("profile.new", Cmd::NewProfile), ("profile.rename", Cmd::RenameProfile), ("profile.delete", Cmd::DeleteProfile)];
            for (i, (key, cmd)) in buttons.into_iter().enumerate() {
                let r = Rect::new(100 + i as i32 * 150, 350, 140, 28);
                self.button(c, r, TEXT.t(key), false, Click::Run(cmd));
            }
            centered(c, &mut self.fonts, whole, 394, TEXT.t("profile.hint"), DARK);
        }
        if chooser.entry.is_none() && !chooser.deleting {
            return;
        }
        // The box covers the list, and nothing behind it can be clicked.
        self.hits.clear();
        let r = Rect::new(100, 140, 440, 130);
        c.fill(r, FACE);
        c.raised(r);
        if let Some(e) = &chooser.entry {
            let label = if e.rename.is_some() { "profile.rename_ask" } else { "profile.name_ask" };
            centered(c, &mut self.fonts, r, r.y + 14, TEXT.t(label), DARK);
            let field = Rect::new(r.x + 100, r.y + 40, 240, 30);
            c.field(field, LIGHT);
            self.mono.text(c, field.x + 8, field.y + 4, 18, &format!("{}_", e.text), DARK);
            // With no profile yet there is nothing to cancel back to.
            let keys = if people.list.is_empty() { "profile.first" } else { "profile.enter" };
            centered(c, &mut self.fonts, r, r.y + 82, TEXT.t(keys), DARK);
            centered(c, &mut self.fonts, r, r.y + 104, e.error, BERRY);
        } else if let Some(who) = people.list.get(chooser.selected) {
            let ask = fill(TEXT.t("profile.delete_ask"), &[&who.name]);
            centered(c, &mut self.fonts, r, r.y + 40, &ask, BERRY);
            centered(c, &mut self.fonts, r, r.y + 76, TEXT.t("profile.delete_keys"), DARK);
        }
    }

    /// Everyone side by side: totals first, then the stars of each lesson.
    fn compare(&mut self, c: &mut Canvas, p: &Progress, people: &People) {
        const COLUMNS: [(i32, &str); 6] = [
            (8, "game.name"),
            (132, "compare.stars"),
            (214, "compare.lessons"),
            (322, "compare.test"),
            (422, "stat.acc"),
            (510, "compare.game"),
        ];
        const MARK: u32 = 0xfff0b0;
        let f = &mut self.fonts;
        f.text(c, 16, 58, TEXT.t("compare.title"), DARK);
        let table = Rect::new(8, 80, W - 16, 174);
        c.field(table, LIGHT);
        for (x, key) in COLUMNS {
            f.text(c, table.x + x, table.y + 6, TEXT.t(key), SHADOW);
        }
        for (i, who) in people.list.iter().enumerate() {
            let y = table.y + 26 + i as i32 * 18;
            if i == people.user {
                c.fill(Rect::new(table.x + 2, y - 1, table.w - 4, 18), MARK);
            }
            let q = &who.progress;
            let stars: u32 = q.stars.iter().map(|&s| u32::from(s)).sum();
            let passed = q.stars.iter().filter(|&&s| s >= 2).count();
            let test = q.history.iter().filter(|r| matches!(r.mode, Mode::Test(_))).map(|r| r.wpm).reduce(f32::max);
            let recent = q.history.len().min(10);
            let accuracy = q.history.iter().rev().take(10).map(|r| r.accuracy).sum::<f32>() / recent as f32;
            let none = || "-".to_string();
            let cells = [
                f.fit(&who.name, 118),
                stars.to_string(),
                format!("{passed}/{}", LESSONS.len()),
                test.map_or_else(none, |w| format!("{w:.0} {}", TEXT.t("stat.wpm"))),
                if recent > 0 { format!("{accuracy:.0}%") } else { none() },
                q.top(p.lang).next().map_or_else(none, |r| r.score.to_string()),
            ];
            for ((x, _), text) in COLUMNS.iter().zip(cells) {
                f.text(c, table.x + x, y + 1, &text, DARK);
            }
        }
        f.text(c, 16, 258, TEXT.t("compare.each"), DARK);
        let left = |lesson: usize| 130 + lesson as i32 * 25;
        for lesson in 0..LESSONS.len() {
            centered(c, f, Rect::new(left(lesson), 0, 23, 0), 273, &(lesson + 1).to_string(), SHADOW);
        }
        for (i, who) in people.list.iter().enumerate() {
            let y = 290 + i as i32 * 16;
            let name = f.fit(&who.name, 116);
            f.text(c, 10, y, &name, if i == people.user { HILITE } else { DARK });
            for (lesson, &n) in who.progress.stars.iter().enumerate() {
                // More stars, deeper colour; the number says how many.
                let face = [LIGHT, 0xf7dfa0, 0xf0d070, 0xc3e8b0, 0x98d888, 0x70c868][usize::from(n.min(5))];
                let r = Rect::new(left(lesson), y, 23, 15);
                c.fill(r, face);
                if n > 0 {
                    centered(c, f, r, y, &n.to_string(), DARK);
                }
            }
        }
    }

    fn progress(&mut self, c: &mut Canvas, p: &Progress) {
        let f = &mut self.fonts;
        if p.history.is_empty() {
            centered(c, f, Rect::new(0, 0, W, 0), 200, TEXT.t("progress.empty"), DARK);
            return;
        }
        let recent: Vec<f32> = p.history.iter().rev().take(60).rev().map(|r| r.wpm).collect();
        let best = p.history.iter().map(|r| r.wpm).fold(0.0, f32::max);
        let acc = p.history.iter().rev().take(10).map(|r| r.accuracy).sum::<f32>() / p.history.len().min(10) as f32;
        let line = format!(
            "{}: {}    {}: {best:.0} {}    {}: {acc:.0}%",
            TEXT.t("stat.sessions"),
            p.history.len(),
            TEXT.t("stat.best"),
            TEXT.t("stat.wpm"),
            TEXT.t("stat.acc"),
        );
        f.text(c, 16, 58, &line, DARK);
        f.text(c, 16, 80, TEXT.t("progress.graph"), DARK);
        chart(c, f, Rect::new(16, 98, W - 32, 170), &recent, Some(p.target as f32));
        f.text(c, 16, 282, TEXT.t("progress.keys"), DARK);
        for (row, keys) in ["qwertyuiop", "asdfghjkl", "zxcvbnm"].iter().enumerate() {
            for (i, ch) in keys.chars().enumerate() {
                let r = Rect::new(124 + row as i32 * 20 + i as i32 * 40, 302 + row as i32 * 36, 38, 34);
                let l = index(ch).unwrap_or(0);
                c.fill(r, if p.keys[l].ms > 0.0 { heat(p.confidence(l)) } else { LIGHT });
                c.raised(r);
                centered(c, f, r, r.y + 10, &ch.to_ascii_uppercase().to_string(), DARK);
            }
        }
    }
}

const FINGER_NAME: [&str; 9] = [
    "finger.0", "finger.1", "finger.2", "finger.3", "finger.4", "finger.5", "finger.6", "finger.7", "finger.8",
];

/// A one pixel rectangle outline.
trait Outline {
    fn frame_rect(&mut self, r: Rect, color: u32);
}

impl Outline for Canvas {
    fn frame_rect(&mut self, r: Rect, color: u32) {
        self.fill(Rect::new(r.x, r.y, r.w, 1), color);
        self.fill(Rect::new(r.x, r.y + r.h - 1, r.w, 1), color);
        self.fill(Rect::new(r.x, r.y, 1, r.h), color);
        self.fill(Rect::new(r.x + r.w - 1, r.y, 1, r.h), color);
    }
}

/// Splits text into lines of at most `width` characters, after spaces where possible.
pub fn wrap(text: &[char], width: usize) -> Vec<std::ops::Range<usize>> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut start = 0;
    while text.len() - start > width {
        let end = text[start..start + width].iter().rposition(|&c| c == ' ').map_or(start + width, |i| start + i + 1);
        lines.push(start..end);
        start = end;
    }
    lines.push(start..text.len());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{lesson_text, Lang, Rng};

    #[test]
    fn lines_cover_the_whole_text() {
        let text: Vec<char> = "satu dua tiga empat lima".chars().collect();
        let lines = wrap(&text, 10);
        assert_eq!(lines, [0..9, 9..14, 14..24]);
    }

    #[test]
    fn every_lesson_character_is_on_the_keyboard() {
        for lang in [Lang::Id, Lang::En] {
            for i in 0..LESSONS.len() {
                for c in lesson_text(i, lang, &mut Rng(3)).chars() {
                    assert!(find_key(c).is_some(), "{c}");
                }
            }
        }
    }
}
