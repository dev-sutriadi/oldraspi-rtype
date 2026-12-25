//! Ruztpi Typing: lessons, adaptive practice and timed tests for touch typing.

mod core;
mod font;
mod game;
mod ruztpi;
mod view;
mod words;
mod x;

use crate::core::{lesson_text, test_text, Lang, Mode, Progress, Rng, Score, Session, LESSONS};
use crate::game::{Game, Phase, NAME_MAX, STEP};
use ruztpi_text::{fill, Catalog};
use ruztpi_ui::draw::{Canvas, Fonts, Rect};
use ruztpi_ui::{Chrome, Hit, Layout, State};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use view::{Click, Finished, Screen, Tab, View, H, W};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask, KeyPressEvent, Mapping};
use x11rb::protocol::Event;
use x::{Res, X};

pub static TEXT: Catalog = Catalog::new(&[("id", include_str!("../lang/id.txt")), ("en", include_str!("../lang/en.txt"))]);

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    Lessons,
    Adaptive,
    Test(u32),
    Progress,
    Game,
    Play,
    Resume,
    Restart,
    Next,
    Back,
    Quit,
    Keyboard,
    StopOnError,
    Words(Lang),
    Target(u32),
    Reset,
    About,
}

const fn item(cmd: Cmd, id: &'static str, en: &'static str, key: &'static str) -> ruztpi_ui::Item<Cmd> {
    Some((cmd, id, en, key))
}

static LAYOUT: Layout<Cmd> = Layout {
    menus: &[
        (
            "&Latihan",
            "&Practice",
            &[
                item(Cmd::Lessons, "&Pelajaran", "&Lessons", "F3"),
                item(Cmd::Adaptive, "Latihan &pintar", "&Smart practice", "F4"),
                item(Cmd::Test(15), "Tes &15 detik", "&15 second test", ""),
                item(Cmd::Test(30), "Tes &30 detik", "&30 second test", ""),
                item(Cmd::Test(60), "Tes &60 detik", "&60 second test", "F5"),
                item(Cmd::Game, "Per&mainan", "&Game", "F8"),
                item(Cmd::Progress, "P&rogres", "P&rogress", "F6"),
                None,
                item(Cmd::Restart, "&Ulangi", "&Restart", "Tab"),
                item(Cmd::Quit, "&Keluar", "&Quit", "Ctrl+Q"),
            ],
        ),
        (
            "&Opsi",
            "&Options",
            &[
                item(Cmd::Keyboard, "Tampilkan &papan ketik", "Show &keyboard", "F2"),
                item(Cmd::StopOnError, "&Berhenti saat salah", "S&top on error", ""),
                None,
                item(Cmd::Words(Lang::Id), "Kata bahasa &Indonesia", "&Indonesian words", ""),
                item(Cmd::Words(Lang::En), "Kata bahasa In&ggris", "&English words", "F7"),
                None,
                item(Cmd::Target(20), "Target &20 KPM", "Target &20 WPM", ""),
                item(Cmd::Target(35), "Target &35 KPM", "Target &35 WPM", ""),
                item(Cmd::Target(50), "Target &50 KPM", "Target &50 WPM", ""),
                None,
                item(Cmd::Reset, "&Hapus progres...", "Erase &progress...", ""),
            ],
        ),
        ("&Bantuan", "&Help", &[item(Cmd::About, "&Tentang", "&About", "F1")]),
    ],
    tools: &[],
    icon: |_| &[],
    color: |_| None,
    hint: |_| "",
    fields: &[140, 110],
};

struct Flags<'a> {
    progress: &'a Progress,
    screen: &'a Screen,
}

impl State<Cmd> for Flags<'_> {
    fn enabled(&self, c: Cmd) -> bool {
        match c {
            Cmd::Restart => matches!(self.screen, Screen::Typing(_) | Screen::Result(_) | Screen::Game(_)),
            _ => true,
        }
    }
    fn checked(&self, c: Cmd) -> bool {
        match c {
            Cmd::Keyboard => self.progress.keyboard,
            Cmd::StopOnError => self.progress.stop_on_error,
            Cmd::Words(l) => self.progress.lang == l,
            Cmd::Target(t) => self.progress.target == t,
            _ => false,
        }
    }
    fn toolbar(&self) -> bool {
        false
    }
    fn status_bar(&self) -> bool {
        true
    }
}

fn data_file() -> Option<PathBuf> {
    let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?;
    Some(dir.join("rtype/progress.txt"))
}

struct App {
    progress: Progress,
    screen: Screen,
    tab: Tab,
    rng: Rng,
    chrome: Chrome<Cmd>,
    view: View,
    start: Instant,
    /// A message shown over the window until the next key or click.
    notice: String,
    confirm_reset: bool,
    /// Time of the last game step.
    stepped: u64,
    quit: bool,
}

impl App {
    fn new(mut view: View, seed: u64) -> Self {
        let system = if ruztpi_text::lang() == "en" { Lang::En } else { Lang::Id };
        let saved = data_file().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        App {
            progress: Progress::load_text(&saved, system),
            screen: Screen::Lessons { selected: 0 },
            tab: Tab::Lessons,
            rng: Rng(seed | 1),
            chrome: Chrome::new(&LAYOUT, &mut view.fonts),
            view,
            start: Instant::now(),
            notice: String::new(),
            confirm_reset: false,
            stepped: 0,
            quit: false,
        }
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn save(&mut self) {
        let Some(path) = data_file() else { return };
        let tmp = path.with_extension("tmp");
        let done = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&tmp, self.progress.save_text()))
            .and_then(|()| std::fs::rename(&tmp, &path));
        if let Err(e) = done {
            self.notice = fill(TEXT.t("save.error"), &[&e.to_string()]);
        }
    }

    fn begin(&mut self, mode: Mode) {
        let lang = self.progress.lang;
        let text = match mode {
            Mode::Lesson(i) => lesson_text(i, lang, &mut self.rng),
            Mode::Adaptive => self.progress.adaptive_text(&mut self.rng),
            Mode::Test(s) => test_text(s, lang, &mut self.rng),
        };
        // A test always allows mistakes to be corrected or left, as speed tests do.
        let stop = self.progress.stop_on_error && !matches!(mode, Mode::Test(_));
        self.tab = match mode {
            Mode::Lesson(_) => Tab::Lessons,
            Mode::Adaptive => Tab::Adaptive,
            Mode::Test(_) => Tab::Test,
        };
        self.screen = Screen::Typing(Session::new(mode, &text, stop));
    }

    fn play(&mut self) {
        self.tab = Tab::Game;
        self.stepped = self.now();
        self.screen = Screen::Game(Game::new(self.progress.lang));
    }

    /// Advances a running game by the time that has passed.
    fn advance(&mut self) {
        let now = self.now();
        let Screen::Game(g) = &mut self.screen else { return };
        if now.saturating_sub(self.stepped) < STEP {
            return;
        }
        // A stalled machine slows the game down; it never jumps ahead.
        self.stepped = now;
        if g.step(&mut self.rng) && self.progress.qualifies(g.lang, g.score) {
            g.phase = Phase::Naming;
            g.name = self.progress.records.iter().max_by_key(|r| r.when).map(|r| r.name.clone()).unwrap_or_default();
        }
    }

    /// Enters the finished game in the record table.
    fn keep_record(&mut self) {
        let when = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let Screen::Game(g) = &mut self.screen else { return };
        if g.phase != Phase::Naming {
            return;
        }
        let name = match g.name.trim() {
            "" => TEXT.t("game.noname"),
            n => n,
        };
        self.progress.record(Score {
            lang: g.lang,
            score: g.score,
            level: g.level(),
            wpm: g.wpm(),
            accuracy: g.accuracy(),
            when,
            name: name.to_string(),
        });
        g.phase = Phase::Over;
        self.save();
    }

    fn lessons(&mut self) {
        let next = self.progress.stars.iter().position(|&s| s < 2).unwrap_or(0);
        self.tab = Tab::Lessons;
        self.screen = Screen::Lessons { selected: next };
    }

    fn current_mode(&self) -> Option<Mode> {
        match &self.screen {
            Screen::Typing(s) => Some(s.mode),
            Screen::Result(r) => Some(r.session.mode),
            _ => None,
        }
    }

    fn back(&mut self) {
        if matches!(self.screen, Screen::Game(_)) {
            return self.run(Cmd::Game);
        }
        match self.current_mode() {
            Some(Mode::Test(_)) => self.run(Cmd::Test(60)),
            _ => self.lessons(),
        }
    }

    fn run(&mut self, cmd: Cmd) {
        // Leaving the name entry by any road still keeps the score.
        if matches!(cmd, Cmd::Lessons | Cmd::Adaptive | Cmd::Test(_) | Cmd::Progress | Cmd::Game | Cmd::Play | Cmd::Restart | Cmd::Back | Cmd::Quit | Cmd::Words(_)) {
            self.keep_record();
        }
        match cmd {
            Cmd::Game => {
                self.tab = Tab::Game;
                self.screen = Screen::GameMenu;
            }
            Cmd::Play => self.play(),
            Cmd::Resume => {
                if let Screen::Game(g) = &mut self.screen {
                    g.phase = Phase::Playing;
                    self.stepped = self.now();
                }
            }
            Cmd::Lessons => self.lessons(),
            Cmd::Adaptive => self.begin(Mode::Adaptive),
            // From the tab, or going back, the choice of length is shown first.
            Cmd::Test(seconds) => {
                self.tab = Tab::Test;
                self.screen = Screen::TestMenu { selected: [15, 30, 60].iter().position(|&s| s == seconds).unwrap_or(2) };
            }
            Cmd::Progress => {
                self.tab = Tab::Progress;
                self.screen = Screen::Progress;
            }
            Cmd::Restart => {
                if matches!(self.screen, Screen::Game(_)) {
                    self.play();
                } else if let Some(m) = self.current_mode() {
                    self.begin(m);
                }
            }
            Cmd::Next => match self.current_mode() {
                Some(Mode::Lesson(i)) if i + 1 < LESSONS.len() => self.begin(Mode::Lesson(i + 1)),
                Some(Mode::Lesson(_)) => self.lessons(),
                Some(m) => self.begin(m),
                None => {}
            },
            Cmd::Back => self.back(),
            Cmd::Quit => self.quit = true,
            Cmd::Keyboard => self.progress.keyboard = !self.progress.keyboard,
            Cmd::StopOnError => {
                self.progress.stop_on_error = !self.progress.stop_on_error;
                self.run(Cmd::Restart);
            }
            // Choosing the language already in use leaves the running session alone.
            Cmd::Words(l) if l == self.progress.lang => {}
            Cmd::Words(l) => {
                self.progress.lang = l;
                if matches!(self.screen, Screen::Game(_)) {
                    self.run(Cmd::Game);
                } else {
                    self.run(Cmd::Restart);
                }
            }
            Cmd::Target(t) => self.progress.target = t,
            Cmd::Reset => {
                self.confirm_reset = true;
                self.notice = TEXT.t("reset.ask").into();
            }
            Cmd::About => self.notice = fill(TEXT.t("about"), &[VERSION]),
        }
        if matches!(cmd, Cmd::Keyboard | Cmd::StopOnError | Cmd::Words(_) | Cmd::Target(_)) {
            self.save();
        }
    }

    /// Runs a command chosen from a menu, where a test length starts the test at once.
    fn menu(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Test(s) => self.begin(Mode::Test(s)),
            _ => self.run(cmd),
        }
    }

    fn finish_if_over(&mut self) {
        if !matches!(&self.screen, Screen::Typing(s) if s.ended.is_some()) {
            return;
        }
        let Screen::Typing(session) = std::mem::replace(&mut self.screen, Screen::Progress) else { return };
        let when = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let stars = self.progress.finish(&session, when);
        self.screen = Screen::Result(Finished { session, stars });
        self.save();
    }

    fn key(&mut self, sym: u32, ctrl: bool, alt: bool) {
        if !self.notice.is_empty() {
            self.notice.clear();
            if std::mem::take(&mut self.confirm_reset) && (sym == 0x79 || sym == 0x59) {
                let old = &self.progress;
                let mut new = Progress::new(old.lang);
                (new.target, new.keyboard, new.stop_on_error) = (old.target, old.keyboard, old.stop_on_error);
                self.progress = new;
                self.save();
                self.lessons();
            }
            return;
        }
        let flags = Flags { progress: &self.progress, screen: &self.screen };
        match self.chrome.key(&flags, sym, alt) {
            Hit::Run(cmd) => return self.menu(cmd),
            Hit::Used => return,
            Hit::Outside => {}
        }
        match sym {
            0xffbe => return self.run(Cmd::About),
            0xffbf => return self.run(Cmd::Keyboard),
            0xffc0 => return self.run(Cmd::Lessons),
            0xffc1 => return self.run(Cmd::Adaptive),
            0xffc2 => return self.run(Cmd::Test(60)),
            0xffc3 => return self.run(Cmd::Progress),
            0xffc5 => return self.run(Cmd::Game),
            0xffc4 => {
                let other = if self.progress.lang == Lang::Id { Lang::En } else { Lang::Id };
                return self.run(Cmd::Words(other));
            }
            0x71 if ctrl => return self.run(Cmd::Quit),
            _ => {}
        }
        if ctrl || alt {
            return;
        }
        let now = self.now();
        match &mut self.screen {
            Screen::Typing(s) => match sym {
                0xff1b => self.back(),
                0xff09 | 0xfe20 => self.run(Cmd::Restart),
                0xff08 => s.backspace(),
                0x20..=0x7e => {
                    s.key(sym as u8 as char, now);
                    self.finish_if_over();
                }
                _ => {}
            },
            Screen::Result(_) => match sym {
                // Not Space: it would skip the result while the last word is still being typed.
                0xff0d => {
                    let test = matches!(self.current_mode(), Some(Mode::Test(_)));
                    self.run(if test { Cmd::Restart } else { Cmd::Next });
                }
                0xff09 => self.run(Cmd::Restart),
                0xff1b => self.back(),
                _ => {}
            },
            Screen::Lessons { selected } => {
                let n = LESSONS.len();
                match sym {
                    0xff51 => *selected = (*selected + n - 1) % n,
                    0xff53 => *selected = (*selected + 1) % n,
                    0xff52 => *selected = (*selected + n - 4) % n,
                    0xff54 => *selected = (*selected + 4) % n,
                    0xff0d | 0x20 => {
                        let i = *selected;
                        self.begin(Mode::Lesson(i));
                    }
                    0xff09 => self.run(Cmd::Adaptive),
                    _ => {}
                }
            }
            Screen::TestMenu { selected } => match sym {
                0xff52 => *selected = (*selected + 2) % 3,
                0xff54 => *selected = (*selected + 1) % 3,
                0x31..=0x33 => self.begin(Mode::Test([15, 30, 60][(sym - 0x31) as usize])),
                0xff0d | 0x20 => {
                    let s = [15, 30, 60][*selected];
                    self.begin(Mode::Test(s));
                }
                0xff09 => self.run(Cmd::Progress),
                0xff1b => self.lessons(),
                _ => {}
            },
            Screen::GameMenu => match sym {
                0xff0d | 0x20 => self.play(),
                0xff09 => self.run(Cmd::Progress),
                0xff1b => self.lessons(),
                _ => {}
            },
            Screen::Game(g) => match (g.phase, sym) {
                (Phase::Playing, 0xff1b) => g.pause(),
                (Phase::Playing, 0xff08) => g.release(),
                (Phase::Playing, 0x20..=0x7e) => g.key(sym as u8 as char),
                (Phase::Playing | Phase::Paused | Phase::Over, 0xff09) => self.play(),
                (Phase::Paused, 0xff0d) => self.run(Cmd::Resume),
                (Phase::Paused | Phase::Over, 0xff1b) => self.back(),
                (Phase::Over, 0xff0d) => self.play(),
                (Phase::Naming, 0xff0d | 0xff1b) => self.keep_record(),
                (Phase::Naming, 0xff08) => {
                    g.name.pop();
                }
                (Phase::Naming, 0x20..=0x7e) if g.name.len() < NAME_MAX => g.name.push(sym as u8 as char),
                _ => {}
            },
            Screen::Progress => {
                if matches!(sym, 0xff09 | 0xff1b) {
                    self.lessons();
                }
            }
        }
    }

    fn click(&mut self, x: i32, y: i32) {
        match self.view.hits.iter().rev().find(|h| h.0.contains(x, y)).map(|h| h.1) {
            Some(Click::Lesson(i)) => self.begin(Mode::Lesson(i)),
            Some(Click::Run(Cmd::Test(s))) if matches!(self.screen, Screen::TestMenu { .. }) && y > 60 => {
                self.begin(Mode::Test(s))
            }
            Some(Click::Run(cmd)) => self.run(cmd),
            None => {}
        }
    }

    fn draw(&mut self, c: &mut Canvas) {
        let now = self.now();
        self.view.draw(c, &self.screen, self.tab, &self.progress, now, &self.notice);
        let hint = match self.screen {
            Screen::Typing(_) | Screen::Result(_) => TEXT.t("status.stop"),
            Screen::Game(_) => TEXT.t("status.game"),
            _ => "",
        };
        let target = fill(TEXT.t("status.target"), &[&self.progress.target.to_string()]);
        let words = match self.progress.lang {
            Lang::Id => "Latihan: Indonesia",
            Lang::En => "Latihan: English",
        };
        let words = if ruztpi_text::lang() == "en" { words.replace("Latihan", "Practice") } else { words.to_string() };
        let flags = Flags { progress: &self.progress, screen: &self.screen };
        self.chrome.draw(c, &mut self.view.fonts, &flags, &[hint, &words, &target]);
    }
}

/// The plain and shifted symbols of the keys.
struct Keys {
    first: u8,
    symbols: Vec<[u32; 2]>,
}

impl Keys {
    fn load(x: &X) -> Res<Self> {
        let setup = x.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let map = x.conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
        let symbols = map
            .keysyms
            .chunks(usize::from(map.keysyms_per_keycode).max(1))
            .map(|c| [c[0], c.get(1).copied().filter(|&s| s != 0).unwrap_or(c[0])])
            .collect();
        Ok(Keys { first: min, symbols })
    }

    /// Key symbol of a key press. Keypad keys become their ordinary counterparts.
    fn symbol(&self, e: &KeyPressEvent) -> u32 {
        let has = |m: KeyButMask| u16::from(e.state) & u16::from(m) != 0;
        let index = usize::from(e.detail.saturating_sub(self.first));
        let [plain, shifted] = self.symbols.get(index).copied().unwrap_or([0, 0]);
        let keypad = (0xff80..=0xffbf).contains(&plain) && plain < 0xffbe;
        let shift = has(KeyButMask::SHIFT) != (keypad && has(KeyButMask::MOD2));
        let letter = (0x61..=0x7a).contains(&plain);
        // Caps Lock turns letters round, as on any keyboard.
        let symbol = if letter && has(KeyButMask::LOCK) != shift {
            plain - 0x20
        } else if shift && !letter {
            shifted
        } else {
            plain
        };
        match symbol {
            0xff8d => 0xff0d,
            0xff96..=0xff99 => symbol - 0xff96 + 0xff51,
            0xffaa..=0xffb9 => symbol - 0xff80,
            _ => symbol,
        }
    }
}

/// Runs of rows that differ, so two small changes far apart do not send all that lies between.
fn changed_bands(new: &Canvas, old: &Canvas) -> Vec<Rect> {
    let w = new.w as usize;
    let mut out: Vec<Rect> = Vec::new();
    for (y, (a, b)) in new.px.chunks(w).zip(old.px.chunks(w)).enumerate() {
        if a == b {
            continue;
        }
        let x0 = a.iter().zip(b).position(|(a, b)| a != b).unwrap_or(0) as i32;
        let x1 = w as i32 - a.iter().zip(b).rev().position(|(a, b)| a != b).unwrap_or(0) as i32;
        let y = y as i32;
        match out.last_mut() {
            Some(r) if r.y + r.h == y => {
                let right = (r.x + r.w).max(x1);
                r.x = r.x.min(x0);
                (r.w, r.h) = (right - r.x, r.h + 1);
            }
            _ => out.push(Rect::new(x0, y, x1 - x0, 1)),
        }
    }
    out
}

/// Sleeps until the server has something to say, or for `ms` milliseconds.
fn wait(x: &X, ms: i32) {
    let mut fd = libc::pollfd { fd: x.conn.stream().as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: one valid pollfd; an interrupted call only means another turn of the loop.
    unsafe { libc::poll(&mut fd, 1, ms) };
}

fn run() -> Res<()> {
    let x = X::open()?;
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let mut app = App::new(View::new(Fonts::load()), seed);
    let win = x.window((W, H), "Ruztpi Typing", &ruztpi::net_wm_icon())?;
    let mut keys = Keys::load(&x)?;
    let mut canvas = Canvas::new(W, H);
    let mut shown: Option<Canvas> = None;
    let whole = Rect::new(0, 0, W, H);
    while !app.quit {
        app.draw(&mut canvas);
        let changed = shown.as_ref().map_or_else(|| vec![whole], |old| changed_bands(&canvas, old));
        if !changed.is_empty() {
            for r in changed {
                x.put(win, &canvas, r)?;
            }
            shown = Some(canvas.clone());
        }
        x.conn.flush()?;
        let mut event = x.conn.poll_for_event()?;
        if event.is_none() {
            // Only a running session needs the clock.
            let pause = match &app.screen {
                Screen::Typing(s) if s.started.is_some() => 250,
                Screen::Game(g) if g.phase == Phase::Playing => STEP.saturating_sub(app.now() - app.stepped) as i32,
                _ => -1,
            };
            wait(&x, pause);
            event = x.conn.poll_for_event()?;
        }
        while let Some(ev) = event {
            match ev {
                Event::Expose(e) if e.count == 0 => shown = None,
                Event::MappingNotify(e) if e.request != Mapping::POINTER => keys = Keys::load(&x)?,
                // A game waits while another window or a menu has the attention.
                Event::FocusOut(_) => {
                    if let Screen::Game(g) = &mut app.screen {
                        g.pause();
                    }
                }
                Event::ClientMessage(e) if e.data.as_data32()[0] == x.a.WM_DELETE_WINDOW => app.quit = true,
                Event::KeyPress(e) => {
                    let has = |m: KeyButMask| u16::from(e.state) & u16::from(m) != 0;
                    app.key(keys.symbol(&e), has(KeyButMask::CONTROL), has(KeyButMask::MOD1));
                }
                Event::ButtonPress(e) if e.detail == 1 => {
                    let (px, py) = (i32::from(e.event_x), i32::from(e.event_y));
                    if !app.notice.is_empty() {
                        app.notice.clear();
                        app.confirm_reset = false;
                    } else {
                        let flags = Flags { progress: &app.progress, screen: &app.screen };
                        if app.chrome.press(&mut app.view.fonts, &flags, W, px, py) == Hit::Outside {
                            app.click(px, py);
                        }
                    }
                }
                Event::ButtonRelease(e) if e.detail == 1 => {
                    let flags = Flags { progress: &app.progress, screen: &app.screen };
                    let (px, py) = (i32::from(e.event_x), i32::from(e.event_y));
                    if let Hit::Run(cmd) = app.chrome.release(&mut app.view.fonts, &flags, W, px, py) {
                        app.menu(cmd);
                    }
                }
                Event::MotionNotify(e) => {
                    let flags = Flags { progress: &app.progress, screen: &app.screen };
                    let (px, py) = (i32::from(e.event_x), i32::from(e.event_y));
                    app.chrome.motion(&mut app.view.fonts, &flags, W, px, py);
                }
                _ => {}
            }
            event = x.conn.poll_for_event()?;
        }
        let now = app.now();
        if let Screen::Typing(s) = &mut app.screen {
            s.tick(now);
        }
        app.finish_if_over();
        if app.chrome.open.is_some() {
            if let Screen::Game(g) = &mut app.screen {
                g.pause();
            }
        }
        app.advance();
    }
    // Closing the window while naming a record still keeps it.
    app.keep_record();
    Ok(())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("rtype {VERSION}");
        return;
    }
    if let Err(e) = run() {
        eprintln!("rtype: {e}");
        std::process::exit(1);
    }
}
