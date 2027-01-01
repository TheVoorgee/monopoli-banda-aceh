//! Menyimpan room ke disk, supaya permainan bisa dilanjutkan setelah server dimulai ulang.
//!
//! Tanpa `DATA_DIR` tidak ada yang disimpan, misalnya saat main di laptop sendiri.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::cards::{CardConfig, CardDef};
use crate::game::{GameState, TurnPhase};
use crate::room::SavedRoom;
use crate::story::PlayerStats;

/// Simpanan yang tidak terbaca (misalnya dari versi yang lebih baru) dibiarkan selama ini.
const KEEP_UNREADABLE: Duration = Duration::from_secs(24 * 60 * 60);

/// Isi `GameState` yang tidak pernah dikirim ke browser, antara lain urutan kartu.
/// Field baru yang memakai `serde(skip)` harus ditambahkan di sini; test di bawah menjaganya.
#[derive(Debug, Serialize, Deserialize)]
struct HiddenState {
    next_offer_round: Vec<u32>,
    stats: Vec<PlayerStats>,
    rent_debt: bool,
    worth_history: Vec<Vec<i64>>,
    bankruptcies: Vec<(usize, u32)>,
    card_config: CardConfig,
    pemutihan_draw: Vec<CardDef>,
    pemutihan_discard: Vec<CardDef>,
    penghitaman_draw: Vec<CardDef>,
    penghitaman_discard: Vec<CardDef>,
    held_keep_cards: Vec<CardDef>,
    next_log_id: u64,
    next_trade_id: u64,
    next_move_seq: u64,
    next_moment_id: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SavedGame {
    state: GameState,
    hidden: HiddenState,
}

impl From<&GameState> for SavedGame {
    fn from(game: &GameState) -> Self {
        let hidden = HiddenState {
            next_offer_round: game.players.iter().map(|p| p.next_offer_round).collect(),
            stats: game.players.iter().map(|p| p.stats.clone()).collect(),
            rent_debt: matches!(&game.phase, TurnPhase::DebtResolution(d) if d.is_rent),
            worth_history: game.worth_history.clone(),
            bankruptcies: game.bankruptcies.clone(),
            card_config: game.card_config.clone(),
            pemutihan_draw: game.pemutihan_draw.clone(),
            pemutihan_discard: game.pemutihan_discard.clone(),
            penghitaman_draw: game.penghitaman_draw.clone(),
            penghitaman_discard: game.penghitaman_discard.clone(),
            held_keep_cards: game.held_keep_cards.clone(),
            next_log_id: game.next_log_id,
            next_trade_id: game.next_trade_id,
            next_move_seq: game.next_move_seq,
            next_moment_id: game.next_moment_id,
        };
        Self {
            state: game.clone(),
            hidden,
        }
    }
}

impl From<SavedGame> for GameState {
    fn from(saved: SavedGame) -> Self {
        let SavedGame {
            mut state,
            hidden: h,
        } = saved;
        let per_player = h.next_offer_round.into_iter().zip(h.stats);
        for (player, (next_offer_round, stats)) in state.players.iter_mut().zip(per_player) {
            player.next_offer_round = next_offer_round;
            player.stats = stats;
        }
        if let TurnPhase::DebtResolution(debt) = &mut state.phase {
            debt.is_rent = h.rent_debt;
        }
        state.worth_history = h.worth_history;
        state.bankruptcies = h.bankruptcies;
        state.card_config = h.card_config;
        state.pemutihan_draw = h.pemutihan_draw;
        state.pemutihan_discard = h.pemutihan_discard;
        state.penghitaman_draw = h.penghitaman_draw;
        state.penghitaman_discard = h.penghitaman_discard;
        state.held_keep_cards = h.held_keep_cards;
        state.next_log_id = h.next_log_id;
        state.next_trade_id = h.next_trade_id;
        state.next_move_seq = h.next_move_seq;
        state.next_moment_id = h.next_moment_id;
        state
    }
}

/// Folder berisi satu file JSON per room.
#[derive(Default)]
pub struct Store {
    dir: Option<PathBuf>,
    /// Dipegang selama menulis atau menghapus. Isi room diambil setelah kunci ini didapat,
    /// jadi simpanan lama tidak mungkin menimpa yang lebih baru.
    pub writing: Mutex<()>,
}

impl Store {
    pub fn open(dir: impl Into<PathBuf>) -> std::io::Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        // Lebih baik gagal sekarang daripada diam-diam tidak menyimpan
        let probe = dir.join(".cek");
        std::fs::write(&probe, b"ok")?;
        std::fs::remove_file(&probe)?;
        Ok(Self {
            dir: Some(dir),
            writing: Mutex::default(),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.dir.is_some()
    }

    /// Ditulis ke file sementara lalu diganti nama, jadi mati listrik di tengah jalan
    /// tidak merusak simpanan sebelumnya.
    pub fn write(&self, room: &SavedRoom) {
        let Some(dir) = &self.dir else { return };
        let path = dir.join(format!("{}.json", room.code));
        let temp = path.with_extension("tmp");
        let result = serde_json::to_vec(room)
            .map_err(std::io::Error::from)
            .and_then(|bytes| {
                let mut file = private_file(&temp)?;
                file.write_all(&bytes)?;
                file.sync_all()?;
                std::fs::rename(&temp, &path)
            });
        if let Err(e) = result {
            tracing::error!("room {} gagal disimpan: {e}", room.code);
        }
    }

    pub fn delete(&self, code: &str) {
        let Some(dir) = &self.dir else { return };
        match std::fs::remove_file(dir.join(format!("{code}.json"))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                tracing::error!("simpanan room {code} gagal dihapus: {e}");
            }
            _ => {}
        }
    }

    pub fn load_all(&self) -> Vec<SavedRoom> {
        let Some(dir) = &self.dir else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut rooms = Vec::new();
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let parsed = std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|raw| {
                    serde_json::from_slice::<SavedRoom>(&raw).map_err(|e| e.to_string())
                });
            match parsed {
                Ok(room) if path.file_stem().is_some_and(|stem| stem == room.code.as_str()) => {
                    rooms.push(room);
                }
                Ok(_) => tracing::warn!("{} dilewati: kode room tidak cocok", path.display()),
                Err(e) => {
                    tracing::warn!("{} tidak bisa dibaca: {e}", path.display());
                    if is_older_than(&path, KEEP_UNREADABLE) {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
        rooms
    }
}

/// Simpanan berisi token pemain, jadi hanya boleh dibaca oleh server.
fn private_file(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn is_older_than(path: &Path, age: Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|elapsed| elapsed > age)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::step_bot;

    fn bots(count: usize) -> GameState {
        let mut g = GameState::new_lobby("Bot1".into(), count);
        g.players[0].is_bot = true;
        for i in 2..=count {
            g.add_player(format!("Bot{i}"), true).unwrap();
        }
        g.round_limit = Some(80);
        g.start_game(0).unwrap();
        g
    }

    fn round_trip(game: &GameState) -> GameState {
        let json = serde_json::to_string(&SavedGame::from(game)).unwrap();
        serde_json::from_str::<SavedGame>(&json).unwrap().into()
    }

    /// Kalau gagal setelah menambah field: field itu hilang saat disimpan. Yang memakai
    /// `serde(skip)` perlu masuk `HiddenState`.
    #[test]
    fn nothing_in_the_game_is_lost_when_saved() {
        let mut phases = std::collections::HashSet::new();
        for players in 2..=6 {
            let mut g = bots(players);
            loop {
                phases.insert(std::mem::discriminant(&g.phase));
                assert_eq!(format!("{:?}", round_trip(&g)), format!("{g:?}"));
                if matches!(g.phase, TurnPhase::Finished { .. }) {
                    break;
                }
                assert!(step_bot(&mut g));
            }
            assert!(g.players.iter().any(|p| p.stats.paid_out > 0), "statistik terisi");
        }
        assert!(phases.len() >= 5, "hanya {} fase yang teruji", phases.len());
    }
}
