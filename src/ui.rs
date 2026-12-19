//! "The Hi-Fi Listening Room", in a terminal: obsidian canvas, hairline modules,
//! white leads focus, colour only for real signal (meter, lossless badge).
use crate::app::{App, Cover, Repeat, View};
use crate::db::Track;
use ratatui::{prelude::*, widgets::*};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const WHITE: Color = Color::Rgb(0xed, 0xed, 0xed);
const BLACK: Color = Color::Rgb(0, 0, 0);
const CHASSIS: Color = Color::Rgb(0x0a, 0x0a, 0x0a);
const MID: Color = Color::Rgb(0x14, 0x14, 0x14);
const RAISED: Color = Color::Rgb(0x1a, 0x1a, 0x1a);
const MUTED: Color = Color::Rgb(0xa0, 0xa0, 0xa0);
const DIM: Color = Color::Rgb(0x82, 0x82, 0x82);
const HAIR: Color = Color::Rgb(0x33, 0x33, 0x33);
const GREEN: Color = Color::Rgb(0x3f, 0xb6, 0x7a);
const GREEN_BG: Color = Color::Rgb(0x0c, 0x20, 0x16);
const AMBER: Color = Color::Rgb(0xe5, 0xb8, 0x4a);
const CORAL: Color = Color::Rgb(0xe5, 0x59, 0x4a);

fn st(fg: Color) -> Style { Style::new().fg(fg) }
fn bold(fg: Color) -> Style { st(fg).add_modifier(Modifier::BOLD) }
fn span(s: impl Into<String>, style: Style) -> Span<'static> { Span::styled(s.into(), style) }

/// Truncate to `w` display cells with an ellipsis.
fn clip(s: &str, w: usize) -> String {
    if s.width() <= w { return s.to_string() }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if used + cw + 1 > w { break }
        out.push(c);
        used += cw;
    }
    out.push('…');
    out
}

/// Clip then right-pad to exactly `w` cells.
fn fit(s: &str, w: usize) -> String {
    let c = clip(s, w);
    let pad = w.saturating_sub(c.width());
    c + &" ".repeat(pad)
}

fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn hm(secs: f64) -> String {
    let m = (secs / 60.0) as u64;
    if m >= 60 { format!("{}h {:02}m", m / 60, m % 60) } else { format!("{m}m") }
}

fn module<'a>(title: &str, right: Option<String>, focus: bool) -> Block<'a> {
    let mut b = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(st(if focus { DIM } else { HAIR }))
        .style(Style::new().bg(CHASSIS))
        .title(Line::from(vec![span(format!(" {title} "), st(DIM))]));
    if let Some(r) = right {
        b = b.title_top(Line::from(span(format!(" {r} "), st(DIM))).right_aligned());
    }
    b
}

/// A horizontal ━━━●─── control. `thumb` draws the knob (volume), otherwise a plain fill.
fn track_line(frac: f64, w: usize, thumb: bool, fill: impl Fn(usize) -> Color) -> Vec<Span<'static>> {
    let on = ((frac.clamp(0.0, 1.0)) * w as f64).round() as usize;
    (0..w)
        .map(|i| match (i < on, thumb && i + 1 == on) {
            (_, true) => span("●", st(WHITE)),
            (true, _) => span("━", st(fill(i))),
            _ => span("━", st(HAIR)),
        })
        .collect()
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Block::new().style(Style::new().bg(BLACK)), area);
    let area = area.inner(Margin::new(1, 0));
    let [head, body, prog, pill, hints] = Layout::vertical([
        Constraint::Length(1), Constraint::Min(3), Constraint::Length(1), Constraint::Length(3), Constraint::Length(1),
    ]).spacing(0).areas(area);

    draw_header(f, app, head);
    if app.missing_db() { draw_empty_db(f, body) } else if area.width >= 96 {
        let rw = (area.width * 36 / 100).clamp(34, 46);
        let [left, right] = Layout::horizontal([Constraint::Min(40), Constraint::Length(rw)]).spacing(1).areas(body);
        draw_library(f, app, left);
        draw_side(f, app, right);
    } else {
        draw_library(f, app, body);
    }
    draw_progress(f, app, prog);
    draw_transport(f, app, pill);
    draw_hints(f, app, hints);
}

fn chip(label: String, on: bool) -> Span<'static> {
    if on { span(format!(" {label} "), Style::new().fg(BLACK).bg(WHITE)) } else { span(format!(" {label} "), Style::new().fg(MUTED).bg(MID)) }
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let liked = app.stats.liked;
    let left = Line::from(vec![
        span("echovault", bold(WHITE)),
        span("   ", Style::new()),
        chip(format!("Songs {}", app.stats.tracks), app.view == View::Songs),
        span(" ", Style::new()),
        chip(format!("Liked {liked}"), app.view == View::Liked),
    ]);
    f.render_widget(left, area);

    let left_w = 9 + 3 + 2 * 2 + format!("Songs {}Liked {}", app.stats.tracks, liked).width() + 4;
    let sw = (area.width as usize / 3).clamp(18, 30).min((area.width as usize).saturating_sub(left_w + 1));
    if sw < 10 { return }
    let (text, style) = if app.searching || !app.query.is_empty() {
        let caret = if app.searching { "▏" } else { "" };
        (format!("/ {}{}", app.query, caret), st(WHITE))
    } else {
        ("/ search".to_string(), st(DIM))
    };
    // keep the tail of the query visible
    let text = if text.width() > sw - 2 { format!("…{}", text.chars().rev().take(sw - 3).collect::<Vec<_>>().into_iter().rev().collect::<String>()) } else { text };
    let r = Rect { x: area.right().saturating_sub(sw as u16), width: (sw as u16).min(area.width), ..area };
    f.render_widget(Paragraph::new(format!(" {}", fit(&text, sw - 1))).style(style.bg(MID)), r);
}

fn draw_empty_db(f: &mut Frame, area: Rect) {
    let p = crate::db::db_path();
    let lines = vec![
        Line::from(span("No library yet", bold(WHITE))),
        Line::from(""),
        Line::from(span("echovault reads the library built by the EchoVault desktop app.", st(MUTED))),
        Line::from(span("Open the app once and add a music folder, then come back.", st(MUTED))),
        Line::from(""),
        Line::from(span(format!("looked for {}", p.display()), st(DIM))),
    ];
    let h = lines.len() as u16;
    let r = Rect { y: area.y + area.height.saturating_sub(h) / 2, height: h.min(area.height), ..area };
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), r);
}

fn draw_library(f: &mut Frame, app: &mut App, area: Rect) {
    let pos = if app.list.is_empty() { "0".to_string() } else { format!("{} / {}", app.sel + 1, app.list.len()) };
    let title = match app.view { View::Songs => "songs", View::Liked => "liked" };
    let block = module(title, Some(pos), true);
    let inner = block.inner(area).inner(Margin::new(1, 0));
    f.render_widget(block, area);
    if inner.height < 2 { return }

    let w = inner.width as usize;
    let time_w = 5;
    let marker_w = 2;
    let rest = w.saturating_sub(marker_w + time_w + 6);
    let (mut tw, mut aw) = (rest * 42 / 100, rest * 29 / 100);
    let mut alw = rest - tw - aw;
    let show_album = alw >= 10;
    if !show_album {
        let rest = w.saturating_sub(marker_w + time_w + 4);
        (tw, aw, alw) = (rest * 58 / 100, rest - rest * 58 / 100, 0);
    }

    let hdr = format!("{}{}  {}  {}{}", " ".repeat(marker_w), fit("title", tw), fit("artist", aw),
        if show_album { format!("{}  ", fit("album", alw)) } else { String::new() }, format!("{:>time_w$}", "time"));
    f.render_widget(Paragraph::new(hdr).style(st(DIM)), Rect { height: 1, ..inner });
    let rows = Rect { y: inner.y + 1, height: inner.height - 1, ..inner };

    app.page = rows.height.max(1) as usize;
    if app.sel < app.offset { app.offset = app.sel }
    if app.sel >= app.offset + app.page { app.offset = app.sel + 1 - app.page }

    if app.list.is_empty() {
        let msg = if !app.query.is_empty() { format!("nothing matches “{}”", app.query) }
            else if app.view == View::Liked { "no liked songs yet — press l on a track".into() }
            else { "no tracks in the library".into() };
        f.render_widget(Paragraph::new(span(msg, st(DIM))).alignment(Alignment::Center),
            Rect { y: rows.y + rows.height / 2, height: 1, ..rows });
        return;
    }

    let lines: Vec<Line> = app.list.iter().enumerate().skip(app.offset).take(app.page).map(|(n, &i)| {
        let t: &Track = &app.tracks[i];
        let sel = n == app.sel;
        let playing = app.now == Some(i);
        let bg = if sel { RAISED } else { CHASSIS };
        let mark = if playing { span("● ", st(GREEN)) } else if t.liked { span("♥ ", st(DIM)) } else { span("  ", st(DIM)) };
        let mut v = vec![
            mark,
            span(fit(&t.title, tw), if sel || playing { bold(WHITE) } else { st(WHITE) }),
            span("  ", Style::new()),
            span(fit(&t.artist, aw), st(MUTED)),
            span("  ", Style::new()),
        ];
        if show_album { v.push(span(fit(&t.album, alw), st(DIM))); v.push(span("  ", Style::new())) }
        v.push(span(format!("{:>time_w$}", clock(t.duration)), st(DIM)));
        Line::from(v).style(Style::new().bg(bg))
    }).collect();
    f.render_widget(Paragraph::new(lines), rows);
}

fn draw_side(f: &mut Frame, app: &mut App, area: Rect) {
    let block = module("now playing", None, false);
    let inner = block.inner(area).inner(Margin::new(1, 0));
    f.render_widget(block, area);
    let (iw, ih) = (inner.width, inner.height);

    let show_stats = ih >= 23;
    let fixed = if show_stats { 16 } else { 9 };
    let cover_h = ih.saturating_sub(fixed).min(iw / 2);
    let show_cover = cover_h >= 4;
    let cover_w = cover_h * 2;

    let mut y = inner.y;
    if show_cover {
        let r = Rect { x: inner.x, y, width: cover_w, height: cover_h };
        draw_cover(f, app, r);
        y += cover_h + 1;
    }
    let row = |y: u16, h: u16| Rect { x: inner.x, y, width: iw, height: h };
    let bottom = inner.bottom();

    match app.playing_track().cloned() {
        None => {
            f.render_widget(Paragraph::new(vec![
                Line::from(span("Nothing playing", bold(MUTED))),
                Line::from(span("enter plays the selected track", st(DIM))),
            ]), row(y, 2));
        }
        Some(t) => {
            if y + 2 <= bottom {
                f.render_widget(Paragraph::new(span(t.title.clone(), bold(WHITE))).wrap(Wrap { trim: true }), row(y, 2));
            }
            y += 2;
            if y < bottom { f.render_widget(span(clip(&t.artist, iw as usize), st(MUTED)), row(y, 1)); y += 1 }
            if y < bottom { f.render_widget(span(clip(&t.album, iw as usize), st(DIM)), row(y, 1)); y += 1 }
            y += 1;
            if y < bottom { f.render_widget(Line::from(signal_chips(&t, app.sample_rate)), row(y, 1)); y += 1 }
            y += 1;
        }
    }
    if show_stats && y + 7 <= bottom {
        let s = &app.stats;
        let rows = [
            ("tracks", s.tracks.to_string()),
            ("artists", s.artists.to_string()),
            ("liked", s.liked.to_string()),
            ("runtime", hm(s.runtime_secs)),
            ("listened", hm(s.listened_secs)),
            ("storage", format!("{:.1} GB", s.storage_bytes as f64 / 1e9)),
        ];
        let label = Line::from(vec![span("library ", st(DIM)), span("─".repeat((iw as usize).saturating_sub(8)), st(HAIR))]);
        f.render_widget(label, row(y, 1));
        let lines: Vec<Line> = rows.iter().map(|(k, v)| {
            let gap = (iw as usize).saturating_sub(k.width() + v.width());
            Line::from(vec![span(*k, st(DIM)), span(" ".repeat(gap), Style::new()), span(v.clone(), st(WHITE))])
        }).collect();
        f.render_widget(Paragraph::new(lines), row(y + 1, 6));
    }
}

fn signal_chips(t: &Track, rate: u32) -> Vec<Span<'static>> {
    let ext = std::path::Path::new(&t.path).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let lossless = matches!(ext.as_str(), "flac" | "wav" | "aiff" | "aif" | "alac");
    let khz = format!("{:.1} kHz", rate as f64 / 1000.0);
    let detail = match (lossless, t.bit_depth) {
        (true, Some(b)) => format!("{b}-bit / {khz}"),
        (false, _) if t.duration > 0.0 && t.size > 0 => format!("{} kbps / {khz}", (t.size as f64 * 8.0 / t.duration / 1000.0).round() as u64),
        _ => khz,
    };
    let mut v = vec![];
    if lossless { v.push(span(" LOSSLESS ", Style::new().fg(GREEN).bg(GREEN_BG).add_modifier(Modifier::BOLD))); }
    v.push(span(format!(" {detail} "), Style::new().fg(if lossless { GREEN } else { MUTED }).bg(if lossless { GREEN_BG } else { MID })));
    if !ext.is_empty() { v.push(span(" ", Style::new())); v.push(span(format!(" {} ", ext.to_uppercase()), Style::new().fg(MUTED).bg(MID))); }
    v
}

fn draw_cover(f: &mut Frame, app: &mut App, r: Rect) {
    let path = app.playing_track().and_then(|t| t.cover.clone());
    let stale = app.cover.as_ref().is_none_or(|c| Some(&c.path) != path.as_ref() || c.w != r.width || c.h != r.height);
    if stale {
        app.cover = path.as_ref().and_then(|p| render_cover(p, r.width, r.height));
    }
    match &app.cover {
        Some(c) => f.render_widget(Paragraph::new(c.lines.clone()), r),
        None => {
            let msg = if app.now.is_some() { "no artwork" } else { "" };
            f.render_widget(Block::new().style(Style::new().bg(MID)), r);
            f.render_widget(Paragraph::new(span(msg, st(DIM))).alignment(Alignment::Center),
                Rect { y: r.y + r.height / 2, height: 1, ..r });
        }
    }
}

/// Half-block rendering: each cell is two vertically stacked pixels.
fn render_cover(path: &str, w: u16, h: u16) -> Option<Cover> {
    let img = image::open(path).ok()?.resize_exact(w as u32, h as u32 * 2, image::imageops::FilterType::Triangle).to_rgb8();
    let px = |x, y| { let p = img.get_pixel(x, y); Color::Rgb(p[0], p[1], p[2]) };
    let lines = (0..h as u32).map(|row| {
        Line::from((0..w as u32).map(|x| span("▀", Style::new().fg(px(x, row * 2)).bg(px(x, row * 2 + 1)))).collect::<Vec<_>>())
    }).collect();
    Some(Cover { path: path.to_string(), w, h, lines })
}

fn draw_progress(f: &mut Frame, app: &App, area: Rect) {
    let dur = app.playing_track().map_or(0.0, |t| t.duration);
    let el = app.elapsed().min(dur.max(0.0));
    let l = format!("{:>5} ", clock(el));
    let r = format!(" {:>6}", if dur > 0.0 { format!("-{}", clock(dur - el)) } else { clock(0.0) });
    let w = (area.width as usize).saturating_sub(l.width() + r.width());
    let frac = if dur > 0.0 { el / dur } else { 0.0 };
    let mut v = vec![span(l, st(DIM))];
    v.extend(track_line(frac, w, false, |_| WHITE));
    v.push(span(r, st(DIM)));
    f.render_widget(Line::from(v), area);
}

fn draw_transport(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::bordered().border_type(BorderType::Rounded).border_style(st(HAIR)).style(Style::new().bg(CHASSIS));
    let inner = block.inner(area).inner(Margin::new(1, 0));
    f.render_widget(block, area);
    let w = inner.width;
    let (right_w, mid_w) = (if w >= 86 { 38 } else { 0 }, 42u16);
    let show_mid = w >= mid_w + 12;
    let [left, mid, right] = Layout::horizontal([
        Constraint::Min(8),
        Constraint::Length(if show_mid { mid_w } else { 0 }),
        Constraint::Length(right_w),
    ]).areas(inner);

    // left: what's playing
    let lw = left.width as usize;
    let l = match app.playing_track() {
        Some(t) => {
            let title = clip(&t.title, lw);
            let room = lw.saturating_sub(title.width() + 2);
            let mut v = vec![span(title, bold(WHITE))];
            if room >= 6 { v.push(span(format!("  {}", clip(&t.artist, room)), st(MUTED))) }
            Line::from(v)
        }
        None => Line::from(span("nothing playing", st(DIM))),
    };
    f.render_widget(l, left);

    if show_mid {
        let play = if app.is_playing() { " ❚❚ " } else { " ▶ " };
        let rep = match app.repeat { Repeat::Off => "repeat", Repeat::All => "repeat all", Repeat::One => "repeat one" };
        let line = Line::from(vec![
            chip("shuffle".into(), app.shuffle), span("  ", Style::new()),
            span("◂◂", st(MUTED)), span("  ", Style::new()),
            span(play, Style::new().fg(BLACK).bg(WHITE).add_modifier(Modifier::BOLD)), span("  ", Style::new()),
            span("▸▸", st(MUTED)), span("  ", Style::new()),
            chip(rep.into(), app.repeat != Repeat::Off),
        ]);
        f.render_widget(Paragraph::new(line).alignment(Alignment::Center), mid);
    }

    if right_w > 0 {
        let vol = app.audio.as_ref().map_or(0.0, |a| a.volume as f64);
        let mut m = vec![span("level ", st(DIM))];
        m.extend(track_line(app.level as f64, 10, false, |i| if i >= 8 { CORAL } else if i >= 6 { AMBER } else { GREEN }));
        m.push(span("  vol ", st(DIM)));
        m.extend(track_line(vol, 8, true, |_| WHITE));
        m.push(span(format!(" {:>3}%", (vol * 100.0).round() as u32), st(MUTED)));
        f.render_widget(Paragraph::new(Line::from(m)).alignment(Alignment::Right), right);
    }
}

fn draw_hints(f: &mut Frame, app: &App, area: Rect) {
    if let Some((m, _)) = &app.toast {
        return f.render_widget(Line::from(vec![span(" ", Style::new()), span(clip(m, area.width as usize - 2), st(AMBER))]), area);
    }
    let keys: &[(&str, &str)] = if app.searching {
        &[("type", "filter"), ("enter", "keep"), ("esc", "clear")]
    } else {
        &[("space", "play/pause"), ("enter", "play"), ("n/p", "next/prev"), ("←/→", "seek"), ("s", "shuffle"), ("r", "repeat"),
          ("l", "like"), ("+/-", "volume"), ("/", "search"), ("tab", "view"), ("q", "quit")]
    };
    let mut v = vec![];
    let mut used = 0;
    for (k, d) in keys {
        let n = k.width() + d.width() + 4;
        if used + n > area.width as usize { break }
        v.push(span(*k, st(WHITE)));
        v.push(span(format!(" {d}   "), st(DIM)));
        used += n;
    }
    f.render_widget(Line::from(v), area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_helpers() {
        assert_eq!(clip("hello", 10), "hello");
        assert_eq!(clip("hello world", 6), "hello…");
        assert_eq!(fit("ab", 5).width(), 5);
        // wide (CJK) glyphs count 2 cells and never overflow the column
        assert!(fit("日本語のタイトル", 7).width() <= 7);
        assert_eq!(clock(65.0), "1:05");
        assert_eq!(clock(3725.0), "1:02:05");
        assert_eq!(hm(5400.0), "1h 30m");
    }
}
