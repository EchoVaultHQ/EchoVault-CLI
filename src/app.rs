use crate::audio::Audio;
use crate::db::{self, Db, Stats, Track};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Line;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum View { Songs, Liked }

#[derive(Clone, Copy, PartialEq)]
pub enum Repeat { Off, All, One }

pub struct Cover { pub path: String, pub w: u16, pub h: u16, pub lines: Vec<Line<'static>> }

pub struct App {
    db: Option<Db>,
    pub audio: Option<Audio>,
    pub tracks: Vec<Track>,
    pub stats: Stats,
    pub view: View,
    pub query: String,
    pub searching: bool,
    pub list: Vec<usize>, // indices into tracks for the current view + filter
    pub sel: usize,
    pub offset: usize,
    pub page: usize, // rows visible in the library, set by ui
    pub now: Option<usize>,
    pub sample_rate: u32,
    pub shuffle: bool,
    pub repeat: Repeat,
    history: Vec<usize>,
    pub level: f32,
    pub toast: Option<(String, Instant)>,
    pub cover: Option<Cover>,
    pub quit: bool,
    rng: u64,
}

impl App {
    pub fn new() -> App {
        let (db, tracks, artists, err) = match Db::open() {
            Ok(db) => match db.tracks() {
                Ok(t) => { let a = db.artist_count(); (Some(db), t, a, None) }
                Err(e) => (Some(db), vec![], 0, Some(format!("library unreadable: {e}"))),
            },
            Err(e) => (None, vec![], 0, Some(e.to_string())),
        };
        let (audio, aerr) = match Audio::open() {
            Ok(a) => (Some(a), None),
            Err(e) => (None, Some(format!("no audio output: {e}"))),
        };
        let mut app = App {
            stats: db::stats(&tracks, artists), db, audio, tracks,
            view: View::Songs, query: String::new(), searching: false,
            list: vec![], sel: 0, offset: 0, page: 10, now: None, sample_rate: 0,
            shuffle: false, repeat: Repeat::Off, history: vec![], level: 0.0,
            toast: None, cover: None, quit: false,
            rng: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1,
        };
        app.refilter();
        if let Some(m) = err.or(aerr) { app.say(m) }
        app
    }

    pub fn missing_db(&self) -> bool { self.db.is_none() }

    pub fn say(&mut self, m: impl Into<String>) { self.toast = Some((m.into(), Instant::now())) }

    pub fn refilter(&mut self) {
        let q = self.query.to_lowercase();
        self.list = (0..self.tracks.len())
            .filter(|&i| {
                let t = &self.tracks[i];
                (self.view == View::Songs || t.liked)
                    && (q.is_empty() || [&t.title, &t.artist, &t.album].iter().any(|s| s.to_lowercase().contains(&q)))
            })
            .collect();
        self.sel = self.sel.min(self.list.len().saturating_sub(1));
        self.offset = 0;
    }

    pub fn playing_track(&self) -> Option<&Track> { self.now.map(|i| &self.tracks[i]) }
    pub fn is_playing(&self) -> bool { self.audio.as_ref().is_some_and(|a| a.is_playing()) }
    pub fn elapsed(&self) -> f64 { self.audio.as_ref().map_or(0.0, |a| a.pos()) }

    fn rand(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17;
        (self.rng % n as u64) as usize
    }

    pub fn play(&mut self, idx: usize) {
        let Some(audio) = self.audio.as_mut() else { return self.say("no audio output") };
        let t = &self.tracks[idx];
        if !std::path::Path::new(&t.path).exists() {
            let m = format!("file not found: {}", t.path);
            return self.say(m);
        }
        match audio.play(&t.path) {
            Ok(rate) => {
                self.sample_rate = rate;
                self.now = Some(idx);
                self.history.push(idx);
                if let Some(db) = &self.db { db.bump_plays(t.id) }
                self.tracks[idx].plays += 1;
                self.stats.listened_secs += self.tracks[idx].duration;
            }
            Err(e) => self.say(format!("can't play {}: {e}", self.tracks[idx].title)),
        }
    }

    fn pos_in_list(&self) -> Option<usize> { self.now.and_then(|n| self.list.iter().position(|&i| i == n)) }

    /// `auto` = track ended on its own.
    pub fn next(&mut self, auto: bool) {
        if self.list.is_empty() { return }
        if auto && self.repeat == Repeat::One {
            if let Some(n) = self.now { return self.play(n) }
        }
        let pos = self.pos_in_list();
        let to = if self.shuffle {
            { let n = self.list.len(); let r = self.rand(n); self.list[r] }
        } else {
            let p = pos.map_or(self.sel, |p| p + 1);
            if p >= self.list.len() && auto && self.repeat == Repeat::Off {
                if let Some(a) = self.audio.as_mut() { a.stop() }
                return;
            }
            self.list[p % self.list.len()]
        };
        self.play(to);
        self.follow();
    }

    pub fn prev(&mut self) {
        if self.elapsed() > 3.0 { return self.audio.as_ref().map_or((), |a| a.seek(0.0)) }
        let to = if self.shuffle && self.history.len() > 1 {
            self.history.pop();
            self.history.pop()
        } else {
            let n = self.list.len();
            self.pos_in_list().map(|p| self.list[(p + n - 1) % n])
        };
        if let Some(i) = to { self.play(i); self.follow() }
    }

    /// Keep the cursor on the playing track.
    fn follow(&mut self) { if let Some(p) = self.pos_in_list() { self.sel = p } }

    pub fn tick(&mut self) {
        if self.toast.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(4)) { self.toast = None }
        if self.audio.as_ref().is_some_and(|a| a.finished()) && self.now.is_some() { self.next(true) }
        // peak -> dBFS, 40 dB window, so quiet passages still move the meter
        let target = self.audio.as_ref().map_or(0.0, |a| a.level());
        let target = if target > 0.0 { ((20.0 * target.log10() + 40.0) / 40.0).clamp(0.0, 1.0) } else { 0.0 };
        // fast attack, slow release
        self.level = if target > self.level { target } else { self.level * 0.82 };
    }

    fn toggle_like(&mut self) {
        let Some(&i) = self.list.get(self.sel) else { return };
        let liked = !self.tracks[i].liked;
        if self.db.as_ref().is_some_and(|d| d.set_liked(self.tracks[i].id, liked)) {
            self.tracks[i].liked = liked;
            self.stats.liked = self.tracks.iter().filter(|t| t.liked).count();
            if self.view == View::Liked && !liked { self.refilter() }
        } else {
            self.say("couldn't update library (is it locked?)");
        }
    }

    fn vol(&mut self, d: f32) {
        if let Some(a) = self.audio.as_mut() { let v = (a.volume * 100.0).round() / 100.0 + d; a.set_volume(v) }
    }

    fn goto(&mut self, sel: usize) { self.sel = sel.min(self.list.len().saturating_sub(1)) }

    pub fn key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && k.code == KeyCode::Char('c') { return self.quit = true }
        if self.searching {
            match k.code {
                KeyCode::Esc => { self.query.clear(); self.searching = false }
                KeyCode::Enter => self.searching = false,
                KeyCode::Backspace => { self.query.pop(); }
                KeyCode::Char(c) if !ctrl => self.query.push(c),
                _ => return,
            }
            return self.refilter();
        }
        let seek = |a: &App, d: f64| {
            if let (Some(au), Some(t)) = (&a.audio, a.playing_track()) { au.seek((au.pos() + d).clamp(0.0, t.duration.max(1.0) - 0.5)) }
        };
        match k.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char(' ') => if self.audio.as_ref().is_some_and(|a| a.loaded()) {
                self.audio.as_ref().unwrap().toggle()
            } else if let Some(&i) = self.list.get(self.sel) { self.play(i) },
            KeyCode::Enter => if let Some(&i) = self.list.get(self.sel) { self.play(i) },
            KeyCode::Down | KeyCode::Char('j') => self.goto(self.sel + 1),
            KeyCode::Up | KeyCode::Char('k') => self.goto(self.sel.saturating_sub(1)),
            KeyCode::PageDown => self.goto(self.sel + self.page),
            KeyCode::PageUp => self.goto(self.sel.saturating_sub(self.page)),
            KeyCode::Home | KeyCode::Char('g') => self.goto(0),
            KeyCode::End | KeyCode::Char('G') => self.goto(usize::MAX),
            KeyCode::Char('n') => self.next(false),
            KeyCode::Char('p') => self.prev(),
            KeyCode::Right => seek(self, 5.0),
            KeyCode::Left => seek(self, -5.0),
            KeyCode::Char('s') => self.shuffle = !self.shuffle,
            KeyCode::Char('r') => self.repeat = match self.repeat { Repeat::Off => Repeat::All, Repeat::All => Repeat::One, Repeat::One => Repeat::Off },
            KeyCode::Char('+' | '=') => self.vol(0.05),
            KeyCode::Char('-' | '_') => self.vol(-0.05),
            KeyCode::Char('l') => self.toggle_like(),
            KeyCode::Char('/') => self.searching = true,
            KeyCode::Tab | KeyCode::Char('1' | '2') => {
                self.view = match (k.code, self.view) {
                    (KeyCode::Char('1'), _) | (KeyCode::Tab, View::Liked) => View::Songs,
                    _ => View::Liked,
                };
                self.refilter();
            }
            KeyCode::Esc => if !self.query.is_empty() { self.query.clear(); self.refilter() },
            _ => {}
        }
    }
}
