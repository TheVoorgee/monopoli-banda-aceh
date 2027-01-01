use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rand::Rng;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, Mutex, RwLock};
use uuid::Uuid;

use crate::bot;
use crate::game::{GameState, TurnPhase};

/// Jeda sebelum pemain yang terputus digantikan autopilot (atau dikeluarkan dari lobby).
const DISCONNECT_GRACE: Duration = Duration::from_secs(45);
/// Lobby tanpa satu pun pemain terhubung cepat dibersihkan agar tidak menahan auto-update.
const EMPTY_LOBBY_TTL: Duration = Duration::from_secs(3 * 60);
/// Room yang sedang bermain tanpa satu pun pemain terhubung dihapus setelah selama ini.
const EMPTY_ROOM_TTL: Duration = Duration::from_secs(60 * 60);
/// Permainan yang ditinggal semua pemain berhenti menahan update setelah selama ini,
/// walaupun room-nya sendiri masih disimpan sampai `EMPTY_ROOM_TTL`.
const AWAY_HOLD: Duration = Duration::from_secs(10 * 60);
/// Sama, untuk tab yang masih terbuka tetapi tidak ada yang menekan apa pun.
const IDLE_HOLD: Duration = Duration::from_secs(30 * 60);
/// Room yang ditampilkan di halaman depan.
const MAX_GLIMPSES: usize = 3;
const ROOM_TICK: Duration = Duration::from_millis(1900);
const TURN_SECONDS: std::ops::RangeInclusive<u32> = 20..=600;
/// Setelah waktunya habis sebanyak ini berturut-turut, pemain dianggap pergi.
const TIMEOUTS_BEFORE_AUTOPILOT: u8 = 2;
const MAX_ROOMS: usize = 500;
/// Reaksi cepat. Daftar yang sama ada di `web/app.js`; server menolak teks lain.
pub const REACTIONS: [&str; 8] = [
    "Bayar!",
    "Sabar dulu",
    "Nego dong",
    "Jangan dibeli",
    "Hoki kali",
    "Apes",
    "Cepat sikit",
    "Mantap",
];
const REACTION_COOLDOWN: Duration = Duration::from_secs(2);

const ROOM_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: u64,
    pub sender: String,
    pub color: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    CreateRoom {
        name: String,
        max_players: Option<usize>,
    },
    JoinRoom {
        room_code: String,
        name: String,
        token: Option<String>,
    },
    AddBot {
        name: Option<String>,
    },
    KickPlayer {
        player_id: usize,
    },
    LeaveRoom,
    SetAutopilot {
        player_id: usize,
        enabled: bool,
    },
    StartGame {
        /// `None` = main sampai semua lawan bangkrut
        rounds: Option<u32>,
        /// `None` = tanpa batas waktu
        turn_seconds: Option<u32>,
    },
    Rematch,
    RollDice,
    PayJailBail,
    UseJailCard,
    BuyProperty,
    StartAuction,
    PlaceBid {
        amount: i64,
    },
    PassAuction,
    BuildHouse {
        tile_id: usize,
    },
    SellHouse {
        tile_id: usize,
    },
    Mortgage {
        tile_id: usize,
    },
    Unmortgage {
        tile_id: usize,
    },
    PayDebt,
    DeclareBankruptcy,
    EndTurn,
    ResolveCardChoice {
        target_id: usize,
    },
    RespondTax {
        use_waiver: bool,
    },
    ProposeTrade {
        to_player: usize,
        offer_cash: i64,
        offer_tiles: Vec<usize>,
        offer_jail_cards: u8,
        request_cash: i64,
        request_tiles: Vec<usize>,
        request_jail_cards: u8,
    },
    RespondTrade {
        trade_id: u64,
        accept: bool,
    },
    Chat {
        text: String,
    },
    React {
        text: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Joined {
        room_code: String,
        player_id: usize,
        token: String,
    },
    State {
        room_code: String,
        state: GameState,
        chat: Vec<ChatMessage>,
        /// Sisa waktu untuk keputusan yang sedang ditunggu. Dikirim sebagai durasi karena jam
        /// tiap perangkat bisa berbeda.
        turn_ms_left: Option<u64>,
    },
    /// Balon sesaat di samping nama pemain. Tidak disimpan, jadi tidak ikut `State`.
    Reaction {
        player_id: usize,
        text: String,
    },
    /// Klien sudah bukan anggota room lagi (dikeluarkan host atau room-nya sudah tidak ada).
    Removed {
        message: String,
    },
    Error {
        message: String,
    },
}

/// Yang boleh dilihat siapa saja di halaman depan. Kode room sengaja tidak ikut,
/// supaya orang tidak bisa masuk tanpa diajak.
#[derive(Debug, Clone, Serialize)]
pub struct RoomGlimpse {
    pub names: Vec<String>,
    pub in_lobby: bool,
    pub round_number: u32,
    pub online_count: usize,
    /// Sejak terakhir ada pemain yang menekan sesuatu
    pub idle_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminPlayerSummary {
    pub id: usize,
    pub name: String,
    pub color: String,
    pub is_host: bool,
    pub is_bot: bool,
    pub connected: bool,
    pub autopilot: bool,
    pub bankrupt: bool,
    pub cash: i64,
    pub disconnected_for_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminRoomSummary {
    pub code: String,
    pub phase: String,
    pub phase_label: String,
    pub round_number: u32,
    pub round_limit: Option<u32>,
    pub max_players: usize,
    pub online_count: usize,
    pub human_count: usize,
    pub bot_count: usize,
    pub empty_for_secs: Option<u64>,
    pub blocks_update: bool,
    pub players: Vec<AdminPlayerSummary>,
}

pub type ClientTx = mpsc::UnboundedSender<String>;

/// Hitungan mundur untuk satu keputusan satu pemain.
struct TurnTimer {
    decision: Decision,
    ends_at: Instant,
}

/// Berubah setiap kali keputusan yang ditunggu berganti: pemain, giliran, kocokan, fase, tawaran.
type Decision = (usize, u32, u64, std::mem::Discriminant<TurnPhase>, i64);

pub struct Room {
    pub code: String,
    pub game: GameState,
    pub tokens: HashMap<String, usize>,
    pub clients: HashMap<usize, (Uuid, ClientTx)>,
    pub chat: Vec<ChatMessage>,
    next_chat_id: u64,
    disconnected_at: HashMap<usize, Instant>,
    empty_since: Option<Instant>,
    /// Terakhir kali manusia masuk atau menekan sesuatu. Langkah bot dan autopilot tidak dihitung.
    last_played: Instant,
    turn_limit: Option<Duration>,
    timer: Option<TurnTimer>,
    /// Berapa kali berturut-turut pemain kehabisan waktu
    timeouts: HashMap<usize, u8>,
    last_reaction: HashMap<usize, Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TickOutcome {
    Idle,
    Changed,
    /// Room sudah kosong terlalu lama dan boleh dibuang
    Expired,
}

impl Room {
    pub fn new(code: String, host_name: String, max_players: usize) -> (Self, String) {
        let game = GameState::new_lobby(host_name, max_players);
        let token = Uuid::new_v4().to_string();
        let mut tokens = HashMap::new();
        tokens.insert(token.clone(), 0);
        let room = Self {
            code,
            game,
            tokens,
            clients: HashMap::new(),
            chat: Vec::new(),
            next_chat_id: 1,
            disconnected_at: HashMap::new(),
            empty_since: None,
            last_played: Instant::now(),
            turn_limit: None,
            timer: None,
            timeouts: HashMap::new(),
            last_reaction: HashMap::new(),
        };
        (room, token)
    }

    pub fn attach_client(&mut self, player_id: usize, conn_id: Uuid, tx: ClientTx) {
        self.clients.insert(player_id, (conn_id, tx));
        self.disconnected_at.remove(&player_id);
        self.empty_since = None;
        self.mark_played(Instant::now());
        if let Some(p) = self.game.players.get_mut(player_id) {
            p.connected = true;
            p.autopilot = false;
        }
    }

    pub fn detach_client(&mut self, player_id: usize, conn_id: Uuid) {
        if self
            .clients
            .get(&player_id)
            .is_none_or(|(existing_id, _)| *existing_id != conn_id)
        {
            return;
        }
        self.clients.remove(&player_id);
        self.disconnected_at.insert(player_id, Instant::now());
        if let Some(p) = self.game.players.get_mut(player_id) {
            p.connected = false;
        }
    }

    pub fn player_id_for(&self, token: &str) -> Option<usize> {
        self.tokens.get(token).copied()
    }

    /// Mengeluarkan pemain dari lobby sekaligus menggeser semua data yang memakai ID pemain,
    /// lalu memberi tahu klien yang ID-nya berubah.
    fn remove_lobby_player(&mut self, player_id: usize) -> Result<(), String> {
        self.game.remove_lobby_player(player_id)?;
        let shift = |pid: usize| if pid > player_id { pid - 1 } else { pid };
        self.tokens.retain(|_, pid| *pid != player_id);
        self.tokens.values_mut().for_each(|pid| *pid = shift(*pid));
        self.clients.remove(&player_id);
        self.clients = std::mem::take(&mut self.clients)
            .into_iter()
            .map(|(pid, client)| (shift(pid), client))
            .collect();
        self.disconnected_at.remove(&player_id);
        self.disconnected_at = std::mem::take(&mut self.disconnected_at)
            .into_iter()
            .map(|(pid, since)| (shift(pid), since))
            .collect();

        for (token, pid) in &self.tokens {
            self.send_to(
                *pid,
                &ServerMsg::Joined {
                    room_code: self.code.clone(),
                    player_id: *pid,
                    token: token.clone(),
                },
            );
        }
        self.migrate_host_if_gone();
        Ok(())
    }

    /// Keluar permanen: di lobby kursinya dikosongkan, di tengah permainan diteruskan oleh bot.
    fn vacate_seat(&mut self, player_id: usize) -> Result<(), String> {
        if matches!(self.game.phase, TurnPhase::Lobby) {
            return self.remove_lobby_player(player_id);
        }
        self.tokens.retain(|_, pid| *pid != player_id);
        self.clients.remove(&player_id);
        self.disconnected_at.remove(&player_id);
        let Some(p) = self.game.players.get_mut(player_id) else {
            return Err("Pemain tidak ditemukan.".into());
        };
        p.is_bot = true;
        p.autopilot = false;
        p.connected = true;
        let name = p.name.clone();
        self.game
            .push_log("info", format!("{name} keluar. Kursinya diteruskan oleh Bot."));
        self.migrate_host_if_gone();
        Ok(())
    }

    pub fn leave(&mut self, player_id: usize) -> Result<(), String> {
        self.vacate_seat(player_id)
    }

    pub fn kick(&mut self, requester_id: usize, target_id: usize) -> Result<(), String> {
        if requester_id != self.game.host_id {
            return Err("Hanya host yang dapat mengeluarkan pemain.".into());
        }
        if target_id == requester_id {
            return Err("Pakai tombol Keluar Room untuk keluar sendiri.".into());
        }
        let Some(target) = self.game.players.get(target_id) else {
            return Err("Pemain tidak ditemukan.".into());
        };
        if target.is_bot && !matches!(self.game.phase, TurnPhase::Lobby) {
            return Err("Bot tidak bisa dikeluarkan saat permainan berjalan.".into());
        }
        self.send_to(
            target_id,
            &ServerMsg::Removed {
                message: "Kamu dikeluarkan dari room oleh host.".into(),
            },
        );
        self.vacate_seat(target_id)
    }

    /// Admin bisa mengeluarkan siapa pun (termasuk host) dari room mana pun.
    pub fn admin_kick(&mut self, target_id: usize, reason: &str) -> Result<String, String> {
        let Some(target) = self.game.players.get(target_id) else {
            return Err("Pemain tidak ditemukan.".into());
        };
        if target.is_bot && !matches!(self.game.phase, TurnPhase::Lobby) {
            return Err("Bot tidak bisa dikeluarkan saat permainan berjalan.".into());
        }
        let name = target.name.clone();
        self.send_to(
            target_id,
            &ServerMsg::Removed {
                message: reason.to_string(),
            },
        );
        self.vacate_seat(target_id)?;
        Ok(name)
    }

    /// Menutup room paksa dari panel admin; semua klien terhubung diberi tahu.
    pub fn admin_close(&mut self, reason: &str) -> usize {
        let notified = self.clients.len();
        let msg = ServerMsg::Removed {
            message: reason.to_string(),
        };
        if let Ok(json) = serde_json::to_string(&msg) {
            for (_, tx) in self.clients.values() {
                let _ = tx.send(json.clone());
            }
        }
        self.clients.clear();
        self.tokens.clear();
        self.disconnected_at.clear();
        notified
    }

    /// Kirim pengumuman admin ke obrolan & riwayat room.
    pub fn admin_announce(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let clean: String = trimmed.chars().take(180).collect();
        let msg = ChatMessage {
            id: self.next_chat_id,
            sender: "Admin".into(),
            color: "#dba945".into(),
            text: clean.clone(),
        };
        self.next_chat_id += 1;
        self.chat.push(msg);
        if self.chat.len() > 60 {
            let drain = self.chat.len() - 60;
            self.chat.drain(0..drain);
        }
        self.game
            .push_log("info", format!("Pengumuman Admin: {clean}"));
    }

    pub fn mark_played(&mut self, now: Instant) {
        self.last_played = now;
    }

    /// Apakah update sebaiknya menunggu room ini: permainannya belum selesai dan masih ada yang main.
    pub fn blocks_update(&self, now: Instant) -> bool {
        let away = self
            .empty_since
            .is_some_and(|since| now.duration_since(since) >= AWAY_HOLD);
        let idle = now.duration_since(self.last_played) >= IDLE_HOLD;
        !matches!(self.game.phase, TurnPhase::Finished { .. }) && !away && !idle
    }

    /// `None` kalau tidak ada yang perlu diketahui orang lain: sudah selesai atau tanpa manusia.
    fn glimpse(&self, now: Instant) -> Option<RoomGlimpse> {
        let names: Vec<String> = self
            .game
            .players
            .iter()
            .filter(|p| !p.is_bot)
            .map(|p| p.name.clone())
            .collect();
        let finished = matches!(self.game.phase, TurnPhase::Finished { .. });
        (!finished && !names.is_empty()).then(|| RoomGlimpse {
            names,
            in_lobby: matches!(self.game.phase, TurnPhase::Lobby),
            round_number: self.game.round_number,
            online_count: self.clients.len(),
            idle_secs: now.duration_since(self.last_played).as_secs(),
        })
    }

    pub fn admin_summary(&self, now: Instant) -> AdminRoomSummary {
        let (phase, phase_label) = match &self.game.phase {
            TurnPhase::Lobby => ("lobby".into(), "Lobby".into()),
            TurnPhase::Finished { .. } => ("finished".into(), "Selesai".into()),
            _ => {
                let label = match self.game.round_limit {
                    Some(lim) => format!("Bermain (Ronde {}/{lim})", self.game.round_number),
                    None => format!("Bermain (Ronde {})", self.game.round_number),
                };
                ("playing".into(), label)
            }
        };
        let online_count = self.clients.len();
        let bot_count = self.game.players.iter().filter(|p| p.is_bot).count();
        let human_count = self.game.players.len().saturating_sub(bot_count);
        let players = self
            .game
            .players
            .iter()
            .map(|p| AdminPlayerSummary {
                id: p.id,
                name: p.name.clone(),
                color: p.color.clone(),
                is_host: p.id == self.game.host_id,
                is_bot: p.is_bot,
                connected: p.connected,
                autopilot: p.autopilot,
                bankrupt: p.bankrupt,
                cash: p.cash,
                disconnected_for_secs: self
                    .disconnected_at
                    .get(&p.id)
                    .map(|since| now.duration_since(*since).as_secs()),
            })
            .collect();
        AdminRoomSummary {
            code: self.code.clone(),
            phase,
            phase_label,
            round_number: self.game.round_number,
            round_limit: self.game.round_limit,
            max_players: self.game.max_players,
            online_count,
            human_count,
            bot_count,
            empty_for_secs: self
                .empty_since
                .map(|since| now.duration_since(since).as_secs()),
            blocks_update: self.blocks_update(now),
            players,
        }
    }

    /// Pemain boleh menitipkan gilirannya sendiri; host boleh melakukannya untuk pemain yang AFK.
    pub fn set_autopilot(
        &mut self,
        requester_id: usize,
        target_id: usize,
        enabled: bool,
    ) -> Result<(), String> {
        if requester_id != target_id && (requester_id != self.game.host_id || !enabled) {
            return Err("Hanya pemain itu sendiri atau host yang bisa mengaktifkan autopilot.".into());
        }
        if matches!(
            self.game.phase,
            TurnPhase::Lobby | TurnPhase::Finished { .. }
        ) {
            return Err("Autopilot hanya tersedia saat permainan berjalan.".into());
        }
        let Some(p) = self.game.players.get_mut(target_id) else {
            return Err("Pemain tidak ditemukan.".into());
        };
        if p.is_bot || p.bankrupt || p.autopilot == enabled {
            return Ok(());
        }
        p.autopilot = enabled;
        let text = if enabled {
            format!("Giliran {} dijalankan otomatis untuk sementara.", p.name)
        } else {
            format!("{} kembali bermain sendiri.", p.name)
        };
        self.game.push_log("info", text);
        Ok(())
    }

    pub fn start(
        &mut self,
        requester_id: usize,
        rounds: Option<u32>,
        turn_seconds: Option<u32>,
    ) -> Result<(), String> {
        if turn_seconds.is_some_and(|s| !TURN_SECONDS.contains(&s)) {
            return Err(format!(
                "Waktu per giliran harus antara {} dan {} detik.",
                TURN_SECONDS.start(),
                TURN_SECONDS.end()
            ));
        }
        self.game.set_round_limit(requester_id, rounds)?;
        self.game.start_game(requester_id)?;
        self.turn_limit = turn_seconds.map(|s| Duration::from_secs(s.into()));
        self.timeouts.clear();
        Ok(())
    }

    fn decision(&self) -> Option<Decision> {
        let pid = self.game.waiting_on()?;
        if self.game.players[pid].is_automated() {
            return None;
        }
        let bid = match &self.game.phase {
            TurnPhase::Auction(a) => a.current_bid,
            _ => 0,
        };
        Some((
            pid,
            self.game.turn_number,
            self.game.dice_seq,
            std::mem::discriminant(&self.game.phase),
            bid,
        ))
    }

    /// Memulai hitungan baru kalau keputusan yang ditunggu sudah berganti.
    fn sync_timer(&mut self, now: Instant) {
        let (Some(limit), Some(decision)) = (self.turn_limit, self.decision()) else {
            self.timer = None;
            return;
        };
        if self.timer.as_ref().is_none_or(|t| t.decision != decision) {
            self.timer = Some(TurnTimer {
                decision,
                ends_at: now + limit,
            });
        }
    }

    /// Pemain yang sedang ditunggu masih aktif (misal menjual rumah untuk bayar utang),
    /// jadi waktunya dihitung dari awal lagi.
    pub fn note_action(&mut self, player_id: usize) {
        self.timeouts.remove(&player_id);
        if self.timer.as_ref().is_some_and(|t| t.decision.0 == player_id) {
            self.timer = None;
        }
    }

    /// Menjalankan 1 langkah untuk pemain yang kehabisan waktu.
    fn step_if_timed_out(&mut self, now: Instant) -> bool {
        self.sync_timer(now);
        let Some(pid) = self
            .timer
            .as_ref()
            .filter(|t| now >= t.ends_at)
            .map(|t| t.decision.0)
        else {
            return false;
        };
        let strikes = self.timeouts.entry(pid).or_insert(0);
        *strikes += 1;
        if *strikes >= TIMEOUTS_BEFORE_AUTOPILOT {
            self.timeouts.remove(&pid);
            return self.set_autopilot(pid, pid, true).is_ok();
        }
        let name = self.game.players[pid].name.clone();
        self.game.push_log(
            "info",
            format!("Waktu {name} habis, langkah ini dijalankan otomatis."),
        );
        bot::step_timed_out(&mut self.game, pid)
    }

    pub fn rematch(&mut self, requester_id: usize) -> Result<(), String> {
        if requester_id != self.game.host_id {
            return Err("Hanya host yang dapat memulai main lagi.".into());
        }
        self.game.reset_to_lobby()?;
        // Yang masih terputus diberi jeda baru untuk kembali sebelum dikeluarkan dari lobby.
        let now = Instant::now();
        for p in self.game.players.iter().filter(|p| !p.connected) {
            self.disconnected_at.entry(p.id).or_insert(now);
        }
        Ok(())
    }

    fn migrate_host_if_gone(&mut self) {
        if self.clients.contains_key(&self.game.host_id) {
            return;
        }
        let Some(&new_host) = self.clients.keys().min() else {
            return;
        };
        self.game.host_id = new_host;
        let name = self.game.players[new_host].name.clone();
        self.game
            .push_log("info", format!("{name} sekarang menjadi host room."));
    }

    /// Satu langkah berkala: tangani pemain yang terputus, lalu jalankan giliran bot.
    pub fn tick(&mut self, now: Instant) -> TickOutcome {
        if self.game.players.is_empty() {
            return TickOutcome::Expired;
        }
        if self.clients.is_empty() {
            // Permainan dijeda selama tidak ada yang menonton, jadi bot tidak menghabiskan game sendirian.
            self.timer = None;
            let since = *self.empty_since.get_or_insert(now);
            let ttl = if matches!(self.game.phase, TurnPhase::Lobby) {
                EMPTY_LOBBY_TTL
            } else {
                EMPTY_ROOM_TTL
            };
            return if now.duration_since(since) >= ttl {
                TickOutcome::Expired
            } else {
                TickOutcome::Idle
            };
        }
        self.empty_since = None;

        let mut changed = false;
        let overdue = |room: &Self| {
            room.disconnected_at
                .iter()
                .filter(|(_, since)| now.duration_since(**since) >= DISCONNECT_GRACE)
                .map(|(pid, _)| *pid)
                .max()
        };
        while let Some(pid) = overdue(self) {
            changed = true;
            self.disconnected_at.remove(&pid);
            if matches!(self.game.phase, TurnPhase::Lobby) {
                let _ = self.remove_lobby_player(pid);
            } else {
                let _ = self.set_autopilot(pid, pid, true);
                self.migrate_host_if_gone();
            }
        }
        // Kursi host kosong, misal host keluar dari lobby yang saat itu hanya berisi bot.
        if !self.disconnected_at.contains_key(&self.game.host_id)
            && !self.clients.contains_key(&self.game.host_id)
        {
            self.migrate_host_if_gone();
            changed = true;
        }
        if self.step_if_timed_out(now) || bot::step_bot(&mut self.game) || changed {
            TickOutcome::Changed
        } else {
            TickOutcome::Idle
        }
    }

    pub fn add_chat(&mut self, player_id: usize, text: String) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let clean: String = trimmed.chars().take(180).collect();
        let (sender, color) = self
            .game
            .players
            .get(player_id)
            .map(|p| (p.name.clone(), p.color.clone()))
            .unwrap_or_else(|| ("Pemain".into(), "#059669".into()));
        let msg = ChatMessage {
            id: self.next_chat_id,
            sender,
            color,
            text: clean,
        };
        self.next_chat_id += 1;
        self.chat.push(msg);
        if self.chat.len() > 60 {
            let drain = self.chat.len() - 60;
            self.chat.drain(0..drain);
        }
    }

    /// Meneruskan reaksi ke semua pemain. Yang dikirim terlalu rapat atau di luar daftar diabaikan
    /// tanpa pesan galat, karena tombolnya sendiri sudah menahan jeda yang sama.
    pub fn react(&mut self, player_id: usize, text: &str, now: Instant) {
        let too_soon = self
            .last_reaction
            .get(&player_id)
            .is_some_and(|last| now.duration_since(*last) < REACTION_COOLDOWN);
        if too_soon
            || matches!(self.game.phase, TurnPhase::Lobby)
            || !REACTIONS.contains(&text)
        {
            return;
        }
        self.last_reaction.insert(player_id, now);
        self.send_all(&ServerMsg::Reaction {
            player_id,
            text: text.into(),
        });
    }

    fn send_to(&self, player_id: usize, msg: &ServerMsg) {
        if let Some((_, tx)) = self.clients.get(&player_id) {
            if let Ok(json) = serde_json::to_string(msg) {
                let _ = tx.send(json);
            }
        }
    }

    pub fn broadcast_state(&mut self) {
        let now = Instant::now();
        self.sync_timer(now);
        let payload = ServerMsg::State {
            room_code: self.code.clone(),
            state: self.game.clone(),
            chat: self.chat.clone(),
            turn_ms_left: self
                .timer
                .as_ref()
                .map(|t| t.ends_at.saturating_duration_since(now).as_millis() as u64),
        };
        self.send_all(&payload);
    }

    fn send_all(&self, msg: &ServerMsg) {
        if let Ok(json) = serde_json::to_string(msg) {
            for (_, tx) in self.clients.values() {
                let _ = tx.send(json.clone());
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct RoomManager {
    pub rooms: Arc<RwLock<HashMap<String, Arc<Mutex<Room>>>>>,
    maintenance: Arc<RwLock<Option<String>>>,
}

impl RoomManager {
    pub async fn maintenance_status(&self) -> Option<String> {
        self.maintenance.read().await.clone()
    }

    pub async fn set_maintenance(
        &self,
        enabled: bool,
        message: Option<String>,
    ) -> Option<String> {
        let mut guard = self.maintenance.write().await;
        if enabled {
            let msg = message
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    "Server sedang bersiap update ke versi baru. Tunggu sebentar ya!".into()
                });
            *guard = Some(msg.clone());
            Some(msg)
        } else {
            *guard = None;
            None
        }
    }

    pub async fn create_room(
        &self,
        host_name: String,
        max_players: usize,
        conn_id: Uuid,
        tx: ClientTx,
    ) -> Result<(String, usize, String, Arc<Mutex<Room>>), String> {
        if let Some(msg) = self.maintenance_status().await {
            return Err(msg);
        }
        let mut rooms = self.rooms.write().await;
        if rooms.len() >= MAX_ROOMS {
            return Err("Server sedang penuh, coba lagi nanti ya.".into());
        }
        let code = loop {
            let candidate = generate_room_code();
            if !rooms.contains_key(&candidate) {
                break candidate;
            }
        };
        let (mut room, token) = Room::new(code.clone(), host_name, max_players);
        room.attach_client(0, conn_id, tx);
        let arc_room = Arc::new(Mutex::new(room));
        rooms.insert(code.clone(), arc_room.clone());
        drop(rooms);
        self.spawn_room_runner(code.clone(), arc_room.clone());
        Ok((code, 0, token, arc_room))
    }

    pub async fn join_room(
        &self,
        room_code: &str,
        name: String,
        token_opt: Option<String>,
        conn_id: Uuid,
        tx: ClientTx,
    ) -> Result<(String, usize, String, Arc<Mutex<Room>>), String> {
        let normalized = room_code.trim().to_uppercase();
        let arc_room = {
            let rooms = self.rooms.read().await;
            rooms
                .get(&normalized)
                .cloned()
                .ok_or_else(|| format!("Room '{normalized}' tidak ditemukan."))?
        };

        let mut room = arc_room.lock().await;
        // Cek reconnect dengan token
        if let Some(tok) = token_opt {
            if let Some(pid) = room.player_id_for(&tok) {
                room.attach_client(pid, conn_id, tx);
                return Ok((normalized, pid, tok, arc_room.clone()));
            }
        }

        // Pemain baru bergabung
        let pid = room.game.add_player(name, false)?;
        let token = Uuid::new_v4().to_string();
        room.tokens.insert(token.clone(), pid);
        room.attach_client(pid, conn_id, tx);
        Ok((normalized, pid, token, arc_room.clone()))
    }

    /// Banyaknya room yang sedang dimainkan, jadi update harus menunggu.
    pub async fn active_rooms(&self) -> usize {
        let now = Instant::now();
        let rooms: Vec<_> = self.rooms.read().await.values().cloned().collect();
        let mut active = 0;
        for room in rooms {
            active += usize::from(room.lock().await.blocks_update(now));
        }
        active
    }

    /// Room untuk halaman depan, yang paling baru dimainkan lebih dulu, dan sisanya yang tidak muat.
    pub async fn glimpses(&self) -> (Vec<RoomGlimpse>, usize) {
        let now = Instant::now();
        let rooms: Vec<_> = self.rooms.read().await.values().cloned().collect();
        let mut list = Vec::new();
        for room in rooms {
            list.extend(room.lock().await.glimpse(now));
        }
        list.sort_by_key(|g| g.idle_secs);
        let hidden = list.len().saturating_sub(MAX_GLIMPSES);
        list.truncate(MAX_GLIMPSES);
        (list, hidden)
    }

    pub async fn online_players(&self) -> usize {
        let rooms: Vec<_> = self.rooms.read().await.values().cloned().collect();
        let mut total = 0;
        for room in rooms {
            total += room.lock().await.clients.len();
        }
        total
    }

    pub async fn admin_rooms(&self) -> Vec<AdminRoomSummary> {
        let rooms: Vec<_> = self.rooms.read().await.values().cloned().collect();
        let now = Instant::now();
        let mut list = Vec::with_capacity(rooms.len());
        for room in rooms {
            list.push(room.lock().await.admin_summary(now));
        }
        list.sort_by(|a, b| {
            b.blocks_update
                .cmp(&a.blocks_update)
                .then_with(|| b.online_count.cmp(&a.online_count))
                .then_with(|| a.code.cmp(&b.code))
        });
        list
    }

    pub async fn admin_kick_player(
        &self,
        room_code: &str,
        player_id: usize,
    ) -> Result<String, String> {
        let code = room_code.trim().to_uppercase();
        let arc_room = self
            .rooms
            .read()
            .await
            .get(&code)
            .cloned()
            .ok_or_else(|| format!("Room '{code}' tidak ditemukan."))?;

        let (kicked_name, remove_empty_room) = {
            let mut room = arc_room.lock().await;
            let name = room.admin_kick(player_id, "Kamu dikeluarkan dari room oleh admin.")?;
            let empty_lobby = room.game.players.is_empty();
            if !empty_lobby {
                room.broadcast_state();
            }
            (name, empty_lobby)
        };
        if remove_empty_room {
            self.rooms.write().await.remove(&code);
        }
        Ok(kicked_name)
    }

    pub async fn admin_close_room(
        &self,
        room_code: &str,
        reason: Option<String>,
    ) -> Result<usize, String> {
        let code = room_code.trim().to_uppercase();
        let arc_room = self
            .rooms
            .write()
            .await
            .remove(&code)
            .ok_or_else(|| format!("Room '{code}' tidak ditemukan."))?;
        let msg = reason
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Room ditutup oleh admin (persiapan pembaruan server).".into());
        let notified = arc_room.lock().await.admin_close(&msg);
        Ok(notified)
    }

    /// Menghapus semua room yang tidak punya pemain terhubung (atau sudah selesai dan kosong).
    pub async fn admin_cleanup_idle(&self) -> usize {
        let entries: Vec<(String, Arc<Mutex<Room>>)> = self
            .rooms
            .read()
            .await
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut to_remove = Vec::new();
        for (code, room) in entries {
            let r = room.lock().await;
            let finished = matches!(r.game.phase, TurnPhase::Finished { .. });
            if r.clients.is_empty() || finished {
                to_remove.push((code, room.clone()));
            }
        }
        let mut removed = 0;
        let mut map = self.rooms.write().await;
        for (code, room) in to_remove {
            if map.remove(&code).is_some() {
                room.lock()
                    .await
                    .admin_close("Room dibersihkan oleh admin.");
                removed += 1;
            }
        }
        removed
    }

    pub async fn admin_broadcast(&self, message: String) -> usize {
        let trimmed = message.trim();
        if trimmed.is_empty() {
            return 0;
        }
        let rooms: Vec<_> = self.rooms.read().await.values().cloned().collect();
        for room in &rooms {
            let mut r = room.lock().await;
            r.admin_announce(trimmed);
            r.broadcast_state();
        }
        rooms.len()
    }

    fn spawn_room_runner(&self, code: String, room: Arc<Mutex<Room>>) {
        let rooms = self.rooms.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(ROOM_TICK).await;
                if !rooms.read().await.contains_key(&code) {
                    break;
                }
                let mut r = room.lock().await;
                match r.tick(Instant::now()) {
                    TickOutcome::Idle => {}
                    TickOutcome::Changed => r.broadcast_state(),
                    TickOutcome::Expired => break,
                }
            }
            rooms.write().await.remove(&code);
            tracing::info!("room {code} dihapus karena kosong");
        });
    }
}

fn generate_room_code() -> String {
    let mut rng = rand::thread_rng();
    (0..5)
        .map(|_| {
            let idx = rng.gen_range(0..ROOM_ALPHABET.len());
            ROOM_ALPHABET[idx] as char
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::UnboundedReceiver;

    struct Seat {
        token: String,
        conn: Uuid,
        rx: UnboundedReceiver<String>,
    }

    #[tokio::test]
    async fn active_rooms_counts_everything_that_an_update_would_interrupt() {
        let manager = RoomManager::default();
        assert_eq!(manager.active_rooms().await, 0);

        let conn = Uuid::new_v4();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let (_, pid, _, room) = manager
            .create_room("Host".into(), 2, conn, tx)
            .await
            .unwrap();
        assert_eq!(manager.active_rooms().await, 1, "lobby");

        room.lock().await.detach_client(pid, conn);
        assert_eq!(manager.active_rooms().await, 1, "pemain masih bisa kembali");

        room.lock().await.game.phase = TurnPhase::Finished {
            winner_id: 0,
            reason: crate::game::FinishReason::LastStanding,
        };
        assert_eq!(manager.active_rooms().await, 0, "sudah ada pemenang");
    }

    #[test]
    fn abandoned_game_stops_holding_updates_but_keeps_its_room() {
        let (mut room, seats) = room_with(1);
        room.game.start_game(0).unwrap();
        for (pid, s) in seats.iter().enumerate() {
            room.detach_client(pid, s.conn);
        }
        let left = Instant::now();
        room.tick(left);
        assert!(room.blocks_update(left + AWAY_HOLD - Duration::from_secs(1)));
        assert!(!room.blocks_update(left + AWAY_HOLD));
        assert_eq!(room.tick(left + AWAY_HOLD), TickOutcome::Idle, "masih bisa dilanjutkan");
    }

    #[test]
    fn forgotten_open_tab_stops_holding_updates_until_someone_plays() {
        let (mut room, _seats) = room_with(1);
        room.game.start_game(0).unwrap();
        let start = Instant::now();
        room.mark_played(start);
        assert!(room.blocks_update(start + IDLE_HOLD - Duration::from_secs(1)));
        assert!(!room.blocks_update(start + IDLE_HOLD));
        room.mark_played(start + IDLE_HOLD);
        assert!(room.blocks_update(start + IDLE_HOLD));
    }

    #[tokio::test]
    async fn landing_page_sees_who_is_playing_but_never_the_room_code() {
        let manager = RoomManager::default();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let (code, _, token, room) = manager
            .create_room("Rafi".into(), 3, Uuid::new_v4(), tx)
            .await
            .unwrap();
        {
            let mut r = room.lock().await;
            r.game.add_player("Cut AI".into(), true).unwrap();
            r.game.start_game(0).unwrap();
        }

        let (list, hidden) = manager.glimpses().await;
        assert_eq!((list.len(), hidden), (1, 0));
        assert_eq!(list[0].names, ["Rafi"], "bot tidak disebut");
        assert!(!list[0].in_lobby);
        let json = serde_json::to_string(&list).unwrap();
        assert!(!json.contains(&code) && !json.contains(&token));
    }

    /// Room dengan host + `guests` teman yang semuanya terhubung.
    fn room_with(guests: usize) -> (Room, Vec<Seat>) {
        let (mut room, host_token) = Room::new("TEST1".into(), "Host".into(), 6);
        room.game.card_config.tukang_parkir_chance_pct = 0;
        let mut seats = vec![seat(&mut room, 0, host_token)];
        for i in 1..=guests {
            let pid = room.game.add_player(format!("Teman{i}"), false).unwrap();
            let token = format!("token-{i}");
            room.tokens.insert(token.clone(), pid);
            seats.push(seat(&mut room, pid, token));
        }
        (room, seats)
    }

    fn seat(room: &mut Room, pid: usize, token: String) -> Seat {
        let (tx, rx) = mpsc::unbounded_channel();
        let conn = Uuid::new_v4();
        room.attach_client(pid, conn, tx);
        Seat { token, conn, rx }
    }

    fn after_grace() -> Instant {
        Instant::now() + DISCONNECT_GRACE
    }

    #[test]
    fn removing_a_bot_keeps_every_friend_on_their_own_seat() {
        let (mut room, _host) = room_with(0);
        room.game.add_player("Bot".into(), true).unwrap();
        let pid = room.game.add_player("Teman".into(), false).unwrap();
        room.tokens.insert("t".into(), pid);
        let mut friend = seat(&mut room, pid, "t".into());

        room.kick(0, 1).unwrap();

        let new_pid = room.player_id_for("t").unwrap();
        assert_eq!(room.game.players[new_pid].name, "Teman");
        assert_eq!(room.game.players[new_pid].id, new_pid);
        // Klien diberi tahu ID barunya
        let msg = friend.rx.try_recv().unwrap();
        assert!(msg.contains(r#""type":"joined""#) && msg.contains(r#""player_id":1"#));
        // Putus koneksi setelahnya tetap mengenai kursi yang benar
        room.detach_client(new_pid, friend.conn);
        assert!(!room.game.players[1].connected);
        assert!(room.game.players[0].connected);
    }

    #[test]
    fn disconnected_player_is_played_by_autopilot_until_they_return() {
        let (mut room, seats) = room_with(1);
        room.game.start_game(0).unwrap();
        room.detach_client(0, seats[0].conn);

        assert_eq!(room.tick(Instant::now()), TickOutcome::Idle);
        assert!(!room.game.players[0].autopilot);

        assert_eq!(room.tick(after_grace()), TickOutcome::Changed);
        assert!(room.game.players[0].autopilot);
        assert!(room.game.last_dice.is_some(), "giliran harus tetap jalan");
        assert_eq!(room.game.host_id, 1, "host pindah ke pemain yang masih ada");

        let pid = room.player_id_for(&seats[0].token).unwrap();
        seat(&mut room, pid, seats[0].token.clone());
        assert!(!room.game.players[0].autopilot);
    }

    #[test]
    fn ghost_players_are_dropped_from_the_lobby() {
        let (mut room, seats) = room_with(2);
        room.detach_client(0, seats[0].conn);
        room.detach_client(1, seats[1].conn);
        room.tick(after_grace());
        assert_eq!(room.game.players.len(), 1);
        assert_eq!(room.player_id_for(&seats[2].token), Some(0));
        assert_eq!(room.game.host_id, 0);
        assert!(room.player_id_for(&seats[0].token).is_none());
    }

    #[test]
    fn leaving_mid_game_hands_the_seat_to_a_bot() {
        let (mut room, seats) = room_with(2);
        room.game.start_game(0).unwrap();
        room.leave(0).unwrap();
        assert!(room.game.players[0].is_bot);
        assert!(room.player_id_for(&seats[0].token).is_none());
        assert_eq!(room.game.host_id, 1);
        assert_eq!(room.game.players.len(), 3);
    }

    #[test]
    fn host_seat_left_to_bots_is_claimed_by_the_next_friend() {
        let (mut room, _seats) = room_with(0);
        room.game.add_player("Bot".into(), true).unwrap();
        room.leave(0).unwrap();
        let pid = room.game.add_player("Teman".into(), false).unwrap();
        room.tokens.insert("t".into(), pid);
        let _friend = seat(&mut room, pid, "t".into());
        room.tick(Instant::now());
        assert_eq!(room.game.host_id, pid);
    }

    #[test]
    fn reactions_reach_everyone_but_cannot_be_spammed() {
        let (mut room, mut seats) = room_with(1);
        let now = Instant::now();
        let mut heard = |room: &mut Room, text: &str, at: Instant| {
            while seats[1].rx.try_recv().is_ok() {}
            room.react(0, text, at);
            seats[1].rx.try_recv().is_ok()
        };
        assert!(!heard(&mut room, "Mantap", now), "belum ada di lobby");
        room.start(0, None, None).unwrap();
        assert!(heard(&mut room, "Mantap", now));
        assert!(!heard(&mut room, "Apes", now + Duration::from_millis(500)));
        assert!(heard(&mut room, "Apes", now + REACTION_COOLDOWN));
        assert!(!heard(&mut room, "teks bebas", now + REACTION_COOLDOWN * 3));
    }

    #[test]
    fn only_host_can_kick_or_force_autopilot() {
        let (mut room, mut seats) = room_with(2);
        room.game.start_game(0).unwrap();
        assert!(room.kick(1, 2).is_err());
        assert!(room.set_autopilot(1, 2, true).is_err());
        room.set_autopilot(0, 2, true).unwrap();
        assert!(room.set_autopilot(0, 2, false).is_err());
        room.set_autopilot(2, 2, false).unwrap();
        room.kick(0, 2).unwrap();
        assert!(room.game.players[2].is_bot);
        assert!(seats[2].rx.try_recv().unwrap().contains(r#""type":"removed""#));
    }

    #[test]
    fn empty_room_pauses_then_expires() {
        let (mut room, seats) = room_with(1);
        room.game.start_game(0).unwrap();
        for (pid, s) in seats.iter().enumerate() {
            room.detach_client(pid, s.conn);
        }
        let start = Instant::now();
        assert_eq!(room.tick(start), TickOutcome::Idle);
        assert_eq!(room.tick(start + DISCONNECT_GRACE * 2), TickOutcome::Idle);
        assert!(room.game.last_dice.is_none(), "game dijeda saat kosong");
        assert_eq!(room.tick(start + EMPTY_ROOM_TTL), TickOutcome::Expired);
    }

    #[test]
    fn rematch_keeps_players_but_resets_the_game() {
        let (mut room, seats) = room_with(2);
        room.game.set_round_limit(0, Some(20)).unwrap();
        room.game.start_game(0).unwrap();
        assert!(room.rematch(0).is_err());
        room.detach_client(2, seats[2].conn);
        room.tick(after_grace());
        room.game.players[1].cash = 1;
        room.game.phase = TurnPhase::Finished {
            winner_id: 1,
            reason: crate::game::FinishReason::LastStanding,
        };
        assert!(room.rematch(1).is_err());
        room.rematch(0).unwrap();
        assert!(matches!(room.game.phase, TurnPhase::Lobby));
        assert_eq!(room.game.players[1].cash, crate::board::STARTING_CASH);
        assert_eq!(room.game.round_limit, Some(20));
        // Yang tetap tidak kembali akhirnya dikeluarkan dari lobby
        room.tick(after_grace());
        assert_eq!(room.game.players.len(), 2);
    }
    fn playing_with_timer() -> (Room, Vec<Seat>) {
        let (mut room, seats) = room_with(1);
        room.start(0, None, Some(60)).unwrap();
        (room, seats)
    }

    #[test]
    fn slow_player_gets_one_automatic_step_then_autopilot() {
        let (mut room, _seats) = playing_with_timer();
        let start = Instant::now();
        assert_eq!(room.tick(start), TickOutcome::Idle);
        assert_eq!(room.tick(start + Duration::from_secs(59)), TickOutcome::Idle);
        assert!(room.game.last_dice.is_none());

        assert_eq!(room.tick(start + Duration::from_secs(60)), TickOutcome::Changed);
        assert!(room.game.last_dice.is_some(), "dadu dikocok otomatis");
        assert!(!room.game.players[0].autopilot);

        // Keputusan berikutnya milik pemain yang sama juga dibiarkan habis.
        room.game.current_turn = 0;
        room.game.phase = TurnPhase::AwaitingEndTurn;
        let later = start + Duration::from_secs(70);
        room.tick(later);
        room.tick(later + Duration::from_secs(60));
        assert!(room.game.players[0].autopilot);
    }

    #[test]
    fn acting_restarts_the_clock_and_clears_earlier_timeouts() {
        let (mut room, _seats) = playing_with_timer();
        let start = Instant::now();
        room.tick(start);
        room.timeouts.insert(0, 1);
        room.note_action(0);
        assert!(room.timeouts.is_empty());
        room.tick(start + Duration::from_secs(50));
        assert_eq!(room.tick(start + Duration::from_secs(100)), TickOutcome::Idle);
        assert!(room.game.last_dice.is_none());
    }

    #[test]
    fn clock_stops_while_nobody_is_watching() {
        let (mut room, seats) = playing_with_timer();
        let start = Instant::now();
        room.tick(start);
        for (pid, seat) in seats.iter().enumerate() {
            room.detach_client(pid, seat.conn);
        }
        room.tick(start + Duration::from_secs(40));
        assert!(room.timer.is_none());
    }

    #[test]
    fn start_rejects_bad_options_without_starting() {
        let (mut room, _seats) = room_with(1);
        assert!(room.start(0, None, Some(1)).is_err());
        assert!(room.start(0, Some(1), None).is_err());
        assert!(room.start(1, None, None).is_err());
        assert!(matches!(room.game.phase, TurnPhase::Lobby));
        room.start(0, None, None).unwrap();
        room.sync_timer(Instant::now());
        assert!(room.timer.is_none(), "tanpa batas waktu tidak ada hitungan");
    }

    #[test]
    fn empty_lobby_expires_much_faster_than_running_game() {
        let (mut room, seats) = room_with(0);
        room.detach_client(0, seats[0].conn);
        let start = Instant::now();
        assert_eq!(room.tick(start), TickOutcome::Idle);
        assert_eq!(
            room.tick(start + EMPTY_LOBBY_TTL - Duration::from_secs(1)),
            TickOutcome::Idle
        );
        assert_eq!(room.tick(start + EMPTY_LOBBY_TTL), TickOutcome::Expired);
    }

    #[tokio::test]
    async fn admin_can_list_kick_close_broadcast_and_toggle_maintenance() {
        let manager = RoomManager::default();
        let (tx0, mut rx0) = mpsc::unbounded_channel();
        let (tx1, mut rx1) = mpsc::unbounded_channel();
        let (code, _, _, _) = manager
            .create_room("Host".into(), 4, Uuid::new_v4(), tx0)
            .await
            .unwrap();
        manager
            .join_room(&code, "Tamu".into(), None, Uuid::new_v4(), tx1)
            .await
            .unwrap();

        let list = manager.admin_rooms().await;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].code, code);
        assert_eq!(list[0].online_count, 2);
        assert!(list[0].blocks_update);

        // Broadcast masuk ke chat/log
        assert_eq!(manager.admin_broadcast("Update bentar lagi".into()).await, 1);
        let bcast = rx0.try_recv().unwrap();
        assert!(bcast.contains("Update bentar lagi"));

        // Kick tamu oleh admin
        let kicked = manager.admin_kick_player(&code, 1).await.unwrap();
        assert_eq!(kicked, "Tamu");
        let _ = rx1.try_recv(); // state broadcast sebelumnya
        let removed_msg = rx1.try_recv().unwrap();
        assert!(removed_msg.contains(r#""type":"removed""#));

        // Maintenance mode menolak pembuatan room baru
        manager
            .set_maintenance(true, Some("Lagi update".into()))
            .await;
        let (tx2, _rx2) = mpsc::unbounded_channel();
        let blocked = manager
            .create_room("Baru".into(), 2, Uuid::new_v4(), tx2)
            .await;
        assert!(blocked.is_err());

        // Tutup room oleh admin -> active_rooms jadi 0
        let notified = manager.admin_close_room(&code, None).await.unwrap();
        assert_eq!(notified, 1);
        assert_eq!(manager.active_rooms().await, 0);

        // Matikan maintenance -> boleh bikin room lagi
        manager.set_maintenance(false, None).await;
        let (tx3, _rx3) = mpsc::unbounded_channel();
        assert!(manager
            .create_room("Lagi".into(), 2, Uuid::new_v4(), tx3)
            .await
            .is_ok());
    }
}
