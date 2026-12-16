use crate::{power, timer::Timer};
use flowster_core::Today;
use flowster_core::i18n::t;
use rusqlite::{Connection, OptionalExtension, params};
use std::io;

pub struct Storage(Connection);
impl Storage {
    pub fn open(path: &std::path::Path) -> io::Result<Self> {
        Self::init(Connection::open(path).map_err(io::Error::other)?)
    }

    fn init(db: Connection) -> io::Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS timer(id INTEGER PRIMARY KEY, state TEXT NOT NULL, saved_ms INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS sessions(day TEXT NOT NULL, seconds INTEGER NOT NULL);
        CREATE INDEX IF NOT EXISTS sessions_day ON sessions(day);").map_err(io::Error::other)?;
        Ok(Self(db))
    }

    pub fn load(&self) -> io::Result<Timer> {
        let row: Option<(String, i64)> = self
            .0
            .query_row("SELECT state,saved_ms FROM timer WHERE id=1", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()
            .map_err(io::Error::other)?;
        let Some((json, _saved)) = row else {
            return Ok(Timer::default());
        };
        let mut timer: Timer = serde_json::from_str(&json)?;
        if !timer.settings.valid() {
            return Err(io::Error::other(t("error.saved_settings")));
        }
        if timer.mode == flowster_core::Mode::Running {
            timer
                .command(flowster_core::Command::Pause)
                .map_err(io::Error::other)?;
        }
        Ok(timer)
    }

    pub fn save(&mut self, timer: &Timer, session: Option<u32>, day: &str) -> io::Result<()> {
        let json = serde_json::to_string(timer)?;
        let tx = self.0.transaction().map_err(io::Error::other)?;
        tx.execute(
            "INSERT OR REPLACE INTO timer VALUES(1,?1,?2)",
            params![json, power::now() as i64],
        )
        .map_err(io::Error::other)?;
        if let Some(duration) = session {
            tx.execute("INSERT INTO sessions VALUES(?1,?2)", params![day, duration])
                .map_err(io::Error::other)?;
        }
        tx.commit().map_err(io::Error::other)
    }

    pub fn stats(&self, day: &str) -> io::Result<Today> {
        self.0
            .query_row(
                "SELECT count(*),coalesce(sum(seconds),0) FROM sessions WHERE day=?1",
                [day],
                |r| {
                    Ok(Today {
                        sessions: r.get(0)?,
                        seconds: r.get(1)?,
                    })
                },
            )
            .map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flowster_core::{Command, Mode, Phase, Settings};

    #[test]
    fn restore_and_count_once_per_day() {
        let mut db = Storage::init(Connection::open_in_memory().unwrap()).unwrap();
        let mut timer = db.load().unwrap();
        timer
            .command(Command::UpdateSettings(Settings {
                work: 20,
                ..Settings::default()
            }))
            .unwrap();
        timer.command(Command::Start).unwrap();
        timer.tick(3000, false);
        db.save(&timer, None, "2026-12-16").unwrap();
        let mut restored = db.load().unwrap();
        assert_eq!(restored.mode, Mode::Paused);
        assert_eq!(restored.snapshot(Today::default()).remaining_seconds, 17);
        restored.command(Command::Resume).unwrap();
        let session = restored.tick(17_000, false).session;
        db.save(&restored, session, "2026-12-16").unwrap();
        assert_eq!(db.load().unwrap().phase, Phase::ShortBreak);
        db.0.execute("UPDATE timer SET saved_ms=saved_ms-400000", [])
            .unwrap();
        let restored = db.load().unwrap();
        assert_eq!(restored.phase, Phase::ShortBreak);
        assert_eq!(restored.mode, Mode::Paused);
        assert_eq!(
            db.stats("2026-12-16").unwrap(),
            Today {
                sessions: 1,
                seconds: 20
            }
        );
        assert_eq!(db.stats("2026-12-17").unwrap(), Today::default());
    }
}
