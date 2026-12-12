use crate::model::{Game, GameSource, SourceKind};
use rusqlite::{Connection, OpenFlags};
use std::path::PathBuf;

pub struct LutrisSource {
    db_path: PathBuf,
}

impl LutrisSource {
    pub fn new(config: &toml::map::Map<String, toml::Value>) -> Self {
        let db_path_str = config
            .get("lutris_db")
            .and_then(|v| v.as_str())
            .unwrap_or("~/.local/share/lutris/pga.db")
            .to_string();

        let db_path = Self::expand_path(&db_path_str);
        Self { db_path }
    }

    fn expand_path(path_str: &str) -> PathBuf {
        if let Some(stripped) = path_str.strip_prefix("~/") {
            if let Some(home) = std::env::var_os("HOME") {
                return PathBuf::from(home).join(stripped);
            }
        }
        PathBuf::from(path_str)
    }
}

impl GameSource for LutrisSource {
    fn scan(&self) -> Vec<Game> {
        if !self.db_path.exists() {
            return vec![];
        }

        let conn = match Connection::open_with_flags(
            &self.db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) {
            Ok(conn) => conn,
            Err(_) => return vec![],
        };

        let mut stmt = match conn
            .prepare("SELECT id, name FROM games WHERE installed = 1 AND name IS NOT NULL")
        {
            Ok(stmt) => stmt,
            Err(_) => return vec![],
        };

        let mut games = Vec::new();
        let mut rows = match stmt.query(()) {
            Ok(rows) => rows,
            Err(_) => return vec![],
        };

        while let Ok(Some(row)) = rows.next() {
            let id = match row.get::<_, i64>(0) {
                Ok(id) => id,
                Err(_) => continue,
            };
            let name = match row.get::<_, String>(1) {
                Ok(name) => name,
                Err(_) => continue,
            };

            games.push(Game {
                id: id.to_string(),
                title: name,
                source: SourceKind::Lutris,
                launch_args: vec![
                    "lutris".to_string(),
                    format!("lutris:rungameid/{}", id),
                ],
            });
        }

        games
    }
}
