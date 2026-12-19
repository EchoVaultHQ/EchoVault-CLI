//! Read/write access to the EchoVault desktop app's SQLite library.
use anyhow::{Context, Result};
use rusqlite::Connection;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Track {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub path: String,
    pub cover: Option<String>,
    pub liked: bool,
    pub plays: i64,
    pub bit_depth: Option<i64>,
    pub size: i64,
}

#[derive(Default, Clone)]
pub struct Stats {
    pub tracks: usize,
    pub artists: usize,
    pub liked: usize,
    pub storage_bytes: i64,
    pub runtime_secs: f64,
    pub listened_secs: f64,
}

pub fn db_path() -> PathBuf {
    // Electron's userData: ~/.config/EchoVault, ~/Library/Application Support/EchoVault, %APPDATA%/EchoVault
    dirs::config_dir().unwrap_or_default().join("EchoVault").join("sonicbox.db")
}

pub struct Db(Connection);

impl Db {
    pub fn open() -> Result<Db> {
        let p = db_path();
        if !p.exists() {
            anyhow::bail!("no library at {}", p.display());
        }
        let c = Connection::open(&p).with_context(|| format!("open {}", p.display()))?;
        c.busy_timeout(Duration::from_secs(2))?; // desktop app may hold the write lock
        Ok(Db(c))
    }

    pub fn tracks(&self) -> Result<Vec<Track>> {
        let mut st = self.0.prepare(
            "SELECT id, title, artist, album, duration, file_path, cover, isLiked, noOfPlays,
                    bitDepth, COALESCE(file_size, 0)
             FROM tracks ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, title COLLATE NOCASE",
        )?;
        let rows = st.query_map([], |r| {
            let s = |i| r.get::<_, Option<String>>(i);
            Ok(Track {
                id: r.get(0)?,
                title: s(1)?.filter(|t| !t.is_empty()).unwrap_or_else(|| "Unknown title".into()),
                artist: s(2)?.filter(|t| !t.is_empty()).unwrap_or_else(|| "Unknown artist".into()),
                album: s(3)?.filter(|t| !t.is_empty()).unwrap_or_default(),
                duration: r.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
                path: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                cover: s(6)?.filter(|t| !t.is_empty()),
                liked: r.get::<_, Option<i64>>(7)?.unwrap_or(0) == 1,
                plays: r.get::<_, Option<i64>>(8)?.unwrap_or(0),
                bit_depth: r.get(9)?,
                size: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn artist_count(&self) -> usize {
        self.0
            .query_row("SELECT COUNT(DISTINCT artist_id) FROM tracks WHERE artist_id IS NOT NULL", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize
    }

    pub fn bump_plays(&self, id: i64) {
        let _ = self.0.execute("UPDATE tracks SET noOfPlays = COALESCE(noOfPlays, 0) + 1 WHERE id = ?", [id]);
    }

    pub fn set_liked(&self, id: i64, liked: bool) -> bool {
        self.0.execute("UPDATE tracks SET isLiked = ? WHERE id = ?", (liked as i64, id)).is_ok()
    }
}

pub fn stats(tracks: &[Track], artists: usize) -> Stats {
    Stats {
        tracks: tracks.len(),
        artists,
        liked: tracks.iter().filter(|t| t.liked).count(),
        storage_bytes: tracks.iter().map(|t| t.size).sum(),
        runtime_secs: tracks.iter().map(|t| t.duration).sum(),
        listened_secs: tracks.iter().map(|t| t.duration * t.plays as f64).sum(),
    }
}
