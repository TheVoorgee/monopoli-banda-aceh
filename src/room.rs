use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rand::Rng;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, Mutex, RwLock};
use uuid::Uuid;

use crate::bot;
use crate::game::{sanitize_name, GameState, TurnPhase};
use crate::store::{SavedGame, Store};

/// Jeda sebelum pemain yang terputus digantikan autopilot (atau dikeluarkan dari lobby).
const DISCONNECT_GRACE: Duration = Duration::from_secs(45);
/// Lobby tanpa satu pun pemain terhubung cepat dibersihkan agar tidak menahan auto-update.
const EMPTY_LOBBY_TTL: Duration = Duration::from_secs(3 * 60);
/// Permainan yang belum selesai menunggu pemainnya kembali selama ini, lalu dihapus.
const EMPTY_GAME_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// Permainan yang sudah ada pemenangnya cukup disimpan sebentar untuk melihat hasilnya.
const EMPTY_FINISHED_TTL: Duration = Duration::from_secs(60 * 60);
/// Permainan yang ditinggal semua pemain berhenti menahan update setelah selama ini,
/// walaupun room-nya sendiri masih disimpan sampai `EMPTY_GAME_TTL`.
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
const MAX_SPECTATORS: usize = 10;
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
/// Jeda minimal antar pesan obrolan dari pemain atau penonton yang sama.
const CHAT_COOLDOWN: Duration = Duration::from_millis(1200);
/// Warna nama penonton di obrolan, sengaja tidak mirip warna pemain mana pun.
const SPECTATOR_COLOR: &str = "#a8a29e";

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
    SelectToken {
        token_id: String,
    },
    KickPlayer {
        player_id: usize,
    },
    LeaveRoom,
    /// Penonton ikut bermain, selagi masih di lobby dan ada kursi kosong
    TakeSeat,
    KickSpectator {
        spectator_id: u32,
    },
    SetAutopilot {
        player_id: usize,
        enabled: bool,
    },
    StartGame {
        /// `None` = main sampai semua lawan bangkrut
        rounds: Option<u32>,
        /// `None` = tanpa batas waktu
        turn_seconds: Option<u32>,
        /// `true` = tiap pemain langsung dapat 2 tanah acak dan bebas putaran pertama
        #[serde(default)]
        fast_start: bool,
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
        #[serde(default)]
        replaces_trade_id: Option<u64>,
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
        /// Tepat satu dari keduanya terisi
        player_id: Option<usize>,
        spectator_id: Option<u32>,
        token: String,
    },
    State {
        room_code: String,
        state: GameState,
        chat: Vec<ChatMessage>,
        spectators: Vec<SpectatorView>,
        /// Sisa waktu untuk keputusan yang sedang ditunggu. Dikirim sebagai durasi karena jam
        /// tiap perangkat bisa berbeda.
        turn_ms_left: Option<u64>,
    },
    /// Balon sesaat di samping nama pemain. Tidak disimpan, jadi tidak ikut `State`.
    Reaction {
        player_id: Option<usize>,
        spectator_id: Option<u32>,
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
    pub spectator_count: usize,
    pub empty_for_secs: Option<u64>,
    pub blocks_update: bool,
    pub players: Vec<AdminPlayerSummary>,
}

pub type ClientTx = mpsc::UnboundedSender<String>;

/// Peran pemilik sebuah token di room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Member {
    Player(usize),
    Spectator(u32),
}

/// Orang yang masuk saat permainan berjalan atau kursinya habis. Ia melihat semuanya dan
/// boleh mengobrol, tetapi tidak dihitung sebagai pemain: room tetap dijeda, dan update
/// tetap jalan, kalau yang tersisa hanya penonton.
struct Spectator {
    id: u32,
    name: String,
    token: String,
    client: Option<(Uuid, ClientTx)>,
    left_at: Option<Instant>,
    last_reaction: Option<Instant>,
    last_chat: Option<Instant>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpectatorView {
    pub id: u32,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct SavedSpectator {
    id: u32,
    name: String,
    token: String,
}

/// Isi satu file simpanan. Field baru harus punya `serde(default)`, supaya room yang disimpan
/// versi sebelumnya tetap bisa dilanjutkan.
#[derive(Debug, Serialize, Deserialize)]
pub struct SavedRoom {
    pub code: String,
    game: SavedGame,
    tokens: HashMap<String, usize>,
    spectators: Vec<SavedSpectator>,
    next_spectator_id: u32,
    chat: Vec<ChatMessage>,
    next_chat_id: u64,
    turn_seconds: Option<u64>,
    /// Detik sejak 1970, karena `Instant` tidak berlaku lagi setelah server dimulai ulang
    empty_since: Option<u64>,
    last_played: u64,
}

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
    last_chat: HashMap<usize, Instant>,
    spectators: Vec<Spectator>,
    next_spectator_id: u32,
    /// Ada perubahan yang belum ditulis ke disk
    unsaved: bool,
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
            last_chat: HashMap::new(),
            spectators: Vec::new(),
            next_spectator_id: 1,
            unsaved: true,
        };
        (room, token)
    }

    fn save(&self, now: Instant) -> SavedRoom {
        let unix_now = unix_time();
        let unix = |t: Instant| unix_now.saturating_sub(now.duration_since(t).as_secs());
        SavedRoom {
            code: self.code.clone(),
            game: SavedGame::from(&self.game),
            tokens: self.tokens.clone(),
            spectators: self
                .spectators
                .iter()
                .map(|s| SavedSpectator {
                    id: s.id,
                    name: s.name.clone(),
                    token: s.token.clone(),
                })
                .collect(),
            next_spectator_id: self.next_spectator_id,
            chat: self.chat.clone(),
            next_chat_id: self.next_chat_id,
            turn_seconds: self.turn_limit.map(|t| t.as_secs()),
            empty_since: self.empty_since.map(unix),
            last_played: unix(self.last_played),
        }
    }

    /// Room hasil pemulihan masih kosong: semua orang dianggap baru saja terputus,
    /// dan permainannya lanjut begitu ada pemain yang tersambung lagi.
    fn restore(saved: SavedRoom, now: Instant) -> Self {
        let unix_now = unix_time();
        // Jam monotonik bisa lebih muda dari umur room kalau mesinnya baru menyala
        let instant = |unix: u64| {
            now.checked_sub(Duration::from_secs(unix_now.saturating_sub(unix)))
                .unwrap_or(now)
        };
        let mut game = GameState::from(saved.game);
        let mut disconnected_at = HashMap::new();
        for p in game.players.iter_mut().filter(|p| !p.is_bot) {
            p.connected = false;
            disconnected_at.insert(p.id, now);
        }
        Self {
            code: saved.code,
            game,
            tokens: saved.tokens,
            clients: HashMap::new(),
            chat: saved.chat,
            next_chat_id: saved.next_chat_id,
            disconnected_at,
            empty_since: Some(saved.empty_since.map_or(now, instant)),
            last_played: instant(saved.last_played),
            turn_limit: saved.turn_seconds.map(Duration::from_secs),
            timer: None,
            timeouts: HashMap::new(),
            last_reaction: HashMap::new(),
            last_chat: HashMap::new(),
            spectators: saved
                .spectators
                .into_iter()
                .map(|s| Spectator {
                    id: s.id,
                    name: s.name,
                    token: s.token,
                    client: None,
                    left_at: Some(now),
                    last_reaction: None,
                    last_chat: None,
                })
                .collect(),
            next_spectator_id: saved.next_spectator_id,
            unsaved: false,
        }
    }

    pub fn member(&self, token: &str) -> Option<Member> {
        self.player_id_for(token).map(Member::Player).or_else(|| {
            self.spectators
                .iter()
                .find(|s| s.token == token)
                .map(|s| Member::Spectator(s.id))
        })
    }

    pub fn attach(&mut self, member: Member, conn_id: Uuid, tx: ClientTx) {
        match member {
            Member::Player(pid) => self.attach_client(pid, conn_id, tx),
            Member::Spectator(id) => {
                if let Some(s) = self.spectator_mut(id) {
                    s.client = Some((conn_id, tx));
                    s.left_at = None;
                }
            }
        }
    }

    pub fn detach(&mut self, member: Member, conn_id: Uuid) {
        match member {
            Member::Player(pid) => self.detach_client(pid, conn_id),
            Member::Spectator(id) => {
                if let Some(s) = self.spectator_mut(id) {
                    if s.client.as_ref().is_some_and(|(c, _)| *c == conn_id) {
                        s.client = None;
                        s.left_at = Some(Instant::now());
                    }
                }
            }
        }
    }

    fn spectator_mut(&mut self, id: u32) -> Option<&mut Spectator> {
        self.spectators.iter_mut().find(|s| s.id == id)
    }

    fn add_spectator(&mut self, name: &str, token: String) -> Result<Member, String> {
        if self.spectators.len() >= MAX_SPECTATORS {
            return Err(format!(
                "Room ini sudah penuh, termasuk {MAX_SPECTATORS} tempat penonton."
            ));
        }
        let id = self.next_spectator_id;
        self.next_spectator_id += 1;
        self.spectators.push(Spectator {
            id,
            name: sanitize_name(name, &format!("Penonton {id}")),
            token,
            client: None,
            left_at: None,
            last_reaction: None,
            last_chat: None,
        });
        Ok(Member::Spectator(id))
    }

    pub fn remove_spectator(&mut self, id: u32) {
        self.spectators.retain(|s| s.id != id);
    }

    pub fn kick_spectator(&mut self, requester_id: usize, id: u32) -> Result<(), String> {
        if requester_id != self.game.host_id {
            return Err("Hanya host yang dapat mengeluarkan penonton.".into());
        }
        if let Some((_, tx)) = self.spectator_mut(id).and_then(|s| s.client.as_ref()) {
            send(
                tx,
                &ServerMsg::Removed {
                    message: "Kamu dikeluarkan dari room oleh host.".into(),
                },
            );
        }
        self.remove_spectator(id);
        Ok(())
    }

    /// Tokennya tetap sama, jadi sambungan yang sedang terbuka langsung menjadi pemain.
    pub fn take_seat(&mut self, id: u32) -> Result<(), String> {
        let Some(idx) = self.spectators.iter().position(|s| s.id == id) else {
            return Err("Penonton tidak ditemukan.".into());
        };
        let pid = self
            .game
            .add_player(self.spectators[idx].name.clone(), false)?;
        let seated = self.spectators.remove(idx);
        self.tokens.insert(seated.token.clone(), pid);
        if let Some((conn_id, tx)) = seated.client {
            send(
                &tx,
                &self.joined_msg(Member::Player(pid), seated.token),
            );
            self.attach_client(pid, conn_id, tx);
        }
        Ok(())
    }

    pub fn joined_msg(&self, member: Member, token: String) -> ServerMsg {
        let (player_id, spectator_id) = match member {
            Member::Player(pid) => (Some(pid), None),
            Member::Spectator(id) => (None, Some(id)),
        };
        ServerMsg::Joined {
            room_code: self.code.clone(),
            player_id,
            spectator_id,
            token,
        }
    }

    pub fn attach_client(&mut self, player_id: usize, conn_id: Uuid, tx: ClientTx) {
        if self.clients.is_empty() {
            // Room baru dibuka lagi, mungkin setelah berjam-jam. Yang lain diberi waktu
            // menyusul dari sekarang, bukan dari saat mereka terputus.
            let now = Instant::now();
            self.disconnected_at.values_mut().for_each(|since| *since = now);
        }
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
        self.last_chat.remove(&player_id);
        self.last_chat = std::mem::take(&mut self.last_chat)
            .into_iter()
            .map(|(pid, at)| (shift(pid), at))
            .collect();

        for (token, pid) in &self.tokens {
            self.send_to(*pid, &self.joined_msg(Member::Player(*pid), token.clone()));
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

    /// Menutup room; semua klien terhubung diberi tahu alasannya.
    pub fn close(&mut self, reason: &str) -> usize {
        let notified = self.connections().count();
        self.send_all(&ServerMsg::Removed {
            message: reason.to_string(),
        });
        self.spectators.clear();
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
            spectator_count: self.spectators.len(),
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
        fast_start: bool,
    ) -> Result<(), String> {
        if turn_seconds.is_some_and(|s| !TURN_SECONDS.contains(&s)) {
            return Err(format!(
                "Waktu per giliran harus antara {} dan {} detik.",
                TURN_SECONDS.start(),
                TURN_SECONDS.end()
            ));
        }
        self.game.set_round_limit(requester_id, rounds)?;
        self.game.set_fast_start(requester_id, fast_start)?;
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
        let before = self.spectators.len();
        self.spectators.retain(|s| {
            s.left_at
                .is_none_or(|since| now.duration_since(since) < DISCONNECT_GRACE)
        });
        let mut changed = self.spectators.len() != before;
        if self.clients.is_empty() {
            // Permainan dijeda selama tidak ada yang menonton, jadi bot tidak menghabiskan game sendirian.
            self.timer = None;
            let since = *self.empty_since.get_or_insert(now);
            let ttl = match self.game.phase {
                TurnPhase::Lobby => EMPTY_LOBBY_TTL,
                TurnPhase::Finished { .. } => EMPTY_FINISHED_TTL,
                _ => EMPTY_GAME_TTL,
            };
            return if now.duration_since(since) >= ttl {
                TickOutcome::Expired
            } else if changed {
                TickOutcome::Changed
            } else {
                TickOutcome::Idle
            };
        }
        self.empty_since = None;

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

    pub fn add_chat(&mut self, member: Member, text: String, now: Instant) -> Result<(), String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let last = match member {
            Member::Player(pid) => self.last_chat.get(&pid).copied(),
            Member::Spectator(id) => self.spectator_mut(id).and_then(|s| s.last_chat),
        };
        if last.is_some_and(|at| now.duration_since(at) < CHAT_COOLDOWN) {
            return Err("Terlalu cepat mengirim pesan. Tunggu sebentar.".into());
        }
        let clean: String = trimmed.chars().take(180).collect();
        let (sender, color) = match member {
            Member::Player(pid) => {
                self.last_chat.insert(pid, now);
                let p = &self.game.players[pid];
                (p.name.clone(), p.color.clone())
            }
            Member::Spectator(id) => {
                let Some(s) = self.spectator_mut(id) else {
                    return Ok(());
                };
                s.last_chat = Some(now);
                (format!("{} (penonton)", s.name), SPECTATOR_COLOR.into())
            }
        };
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
        Ok(())
    }

    /// Meneruskan reaksi ke semua orang di room. Yang dikirim terlalu rapat atau di luar daftar diabaikan
    /// tanpa pesan galat, karena tombolnya sendiri sudah menahan jeda yang sama.
    pub fn react(&mut self, member: Member, text: &str, now: Instant) {
        let last = match member {
            Member::Player(pid) => self.last_reaction.get(&pid).copied(),
            Member::Spectator(id) => self.spectator_mut(id).and_then(|s| s.last_reaction),
        };
        if last.is_some_and(|last| now.duration_since(last) < REACTION_COOLDOWN)
            || matches!(self.game.phase, TurnPhase::Lobby)
            || !REACTIONS.contains(&text)
        {
            return;
        }
        let (player_id, spectator_id) = match member {
            Member::Player(pid) => {
                self.last_reaction.insert(pid, now);
                (Some(pid), None)
            }
            Member::Spectator(id) => {
                if let Some(s) = self.spectator_mut(id) {
                    s.last_reaction = Some(now);
                }
                (None, Some(id))
            }
        };
        self.send_all(&ServerMsg::Reaction {
            player_id,
            spectator_id,
            text: text.into(),
        });
    }

    fn send_to(&self, player_id: usize, msg: &ServerMsg) {
        if let Some((_, tx)) = self.clients.get(&player_id) {
            send(tx, msg);
        }
    }

    fn connections(&self) -> impl Iterator<Item = &ClientTx> {
        let watching = self.spectators.iter().filter_map(|s| s.client.as_ref());
        self.clients.values().chain(watching).map(|(_, tx)| tx)
    }

    pub fn broadcast_state(&mut self) {
        self.unsaved = true;
        let now = Instant::now();
        self.sync_timer(now);
        let payload = ServerMsg::State {
            room_code: self.code.clone(),
            state: self.game.clone(),
            chat: self.chat.clone(),
            spectators: self
                .spectators
                .iter()
                .map(|s| SpectatorView {
                    id: s.id,
                    name: s.name.clone(),
                    connected: s.client.is_some(),
                })
                .collect(),
            turn_ms_left: self
                .timer
                .as_ref()
                .map(|t| t.ends_at.saturating_duration_since(now).as_millis() as u64),
        };
        self.send_all(&payload);
    }

    fn send_all(&self, msg: &ServerMsg) {
        if let Ok(json) = serde_json::to_string(msg) {
            for tx in self.connections() {
                let _ = tx.send(json.clone());
            }
        }
    }
}

fn send(tx: &ClientTx, msg: &ServerMsg) {
    if let Ok(json) = serde_json::to_string(msg) {
        let _ = tx.send(json);
    }
}

fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

type Rooms = HashMap<String, Arc<Mutex<Room>>>;

#[derive(Clone, Default)]
pub struct RoomManager {
    pub rooms: Arc<RwLock<Rooms>>,
    maintenance: Arc<RwLock<Option<String>>>,
    store: Arc<Store>,
}

impl RoomManager {
    /// Manajer yang menyimpan room ke `store`, dimulai dengan room yang tersimpan di sana.
    pub async fn with_store(store: Store) -> Self {
        let now = Instant::now();
        let saved = store.load_all();
        let manager = Self {
            store: Arc::new(store),
            ..Self::default()
        };
        for room in saved {
            let code = room.code.clone();
            let room = Arc::new(Mutex::new(Room::restore(room, now)));
            manager.rooms.write().await.insert(code.clone(), room.clone());
            manager.spawn_room_runner(code, room);
        }
        manager
    }

    /// Menulis room kalau ada yang berubah dan room-nya belum ditutup.
    async fn save_room(&self, code: &str) {
        if !self.store.is_enabled() {
            return;
        }
        let _writing = self.store.writing.lock().await;
        let Some(room) = self.rooms.read().await.get(code).cloned() else {
            return;
        };
        let saved = {
            let mut r = room.lock().await;
            if !std::mem::take(&mut r.unsaved) {
                return;
            }
            r.save(Instant::now())
        };
        self.store.write(&saved);
    }

    /// Dipanggil sebelum server berhenti.
    pub async fn save_all(&self) {
        let codes: Vec<String> = self.rooms.read().await.keys().cloned().collect();
        for code in codes {
            self.save_room(&code).await;
        }
    }

    async fn forget_room(&self, code: &str) -> Option<Arc<Mutex<Room>>> {
        let _writing = self.store.writing.lock().await;
        let removed = self.rooms.write().await.remove(code);
        self.store.delete(code);
        removed
    }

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
    ) -> Result<(Member, String, Arc<Mutex<Room>>), String> {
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
            if let Some(member) = room.member(&tok) {
                room.attach(member, conn_id, tx);
                return Ok((member, tok, arc_room.clone()));
            }
        }

        let token = Uuid::new_v4().to_string();
        let seat_open = matches!(room.game.phase, TurnPhase::Lobby)
            && room.game.players.len() < room.game.max_players;
        let member = if seat_open {
            let pid = room.game.add_player(name, false)?;
            room.tokens.insert(token.clone(), pid);
            Member::Player(pid)
        } else {
            room.add_spectator(&name, token.clone())?
        };
        room.attach(member, conn_id, tx);
        Ok((member, token, arc_room.clone()))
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
            total += room.lock().await.connections().count();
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
            self.forget_room(&code).await;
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
            .forget_room(&code)
            .await
            .ok_or_else(|| format!("Room '{code}' tidak ditemukan."))?;
        let msg = reason
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Room ditutup oleh admin (persiapan pembaruan server).".into());
        let notified = arc_room.lock().await.close(&msg);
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
        for (code, room) in to_remove {
            if self.forget_room(&code).await.is_some() {
                room.lock().await.close("Room dibersihkan oleh admin.");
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
        let manager = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(ROOM_TICK).await;
                if !manager.rooms.read().await.contains_key(&code) {
                    return;
                }
                let mut r = room.lock().await;
                match r.tick(Instant::now()) {
                    TickOutcome::Idle => {}
                    TickOutcome::Changed => r.broadcast_state(),
                    TickOutcome::Expired => break,
                }
                drop(r);
                manager.save_room(&code).await;
            }
            manager.forget_room(&code).await;
            room.lock()
                .await
                .close("Room ditutup karena sudah lama ditinggal pemainnya.");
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
            room.react(Member::Player(0), text, at);
            seats[1].rx.try_recv().is_ok()
        };
        assert!(!heard(&mut room, "Mantap", now), "belum ada di lobby");
        room.start(0, None, None, false).unwrap();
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
        assert_eq!(room.tick(start + EMPTY_GAME_TTL), TickOutcome::Expired);
    }

    /// Simpan ke JSON lalu baca lagi, seperti saat server dimulai ulang.
    fn restarted(room: &Room, now: Instant) -> Room {
        let json = serde_json::to_string(&room.save(now)).unwrap();
        Room::restore(serde_json::from_str(&json).unwrap(), now)
    }

    #[test]
    fn restored_game_waits_for_a_player_then_continues() {
        let (mut room, seats) = room_with(1);
        let bot = room.game.add_player("Bot".into(), true).unwrap();
        room.start(0, None, Some(60), false).unwrap();
        room.add_chat(Member::Player(1), "sebentar ya".into(), Instant::now())
            .unwrap();
        room.game.current_turn = bot;

        let now = Instant::now();
        let mut back = restarted(&room, now);
        assert!(back.blocks_update(now), "pemainnya sempat kembali");
        assert!(!back.blocks_update(now + AWAY_HOLD));
        assert_eq!(back.tick(now), TickOutcome::Idle, "bot tidak jalan sendirian");
        assert_eq!(back.game.players[0].cash, room.game.players[0].cash);
        assert_eq!(back.chat[0].text, "sebentar ya");
        assert_eq!(back.turn_limit, Some(Duration::from_secs(60)));
        assert!(!back.game.players[0].connected);

        assert_eq!(back.member(&seats[1].token), Some(Member::Player(1)));
        let _friend = seat(&mut back, 1, seats[1].token.clone());
        assert_eq!(back.tick(Instant::now()), TickOutcome::Changed, "giliran bot jalan lagi");
        assert_eq!(back.game.host_id, 0, "host masih diberi waktu menyusul");
        back.tick(after_grace());
        assert!(back.game.players[0].autopilot);
        assert_eq!(back.game.host_id, 1);
    }

    #[test]
    fn restarting_does_not_extend_the_24_hours() {
        let (mut room, seats) = room_with(0);
        room.game.add_player("Bot".into(), true).unwrap();
        room.game.start_game(0).unwrap();
        room.detach_client(0, seats[0].conn);
        let left = Instant::now();
        room.tick(left);
        let later = left + EMPTY_GAME_TTL - Duration::from_secs(60);
        let mut back = restarted(&room, later);
        // Laptop yang baru menyala belum punya jam monotonik sejauh itu, jadi waktu kosongnya diulang
        if later.checked_sub(EMPTY_GAME_TTL).is_some() {
            assert_eq!(back.tick(later), TickOutcome::Idle);
            assert_eq!(back.tick(later + Duration::from_secs(61)), TickOutcome::Expired);
        }
    }

    /// Room yang disimpan versi pertama harus tetap bisa dilanjutkan. Kalau test ini gagal,
    /// beri field barunya `serde(default)`; jangan mengganti berkasnya.
    #[test]
    fn room_saved_by_the_first_version_still_loads() {
        let saved: SavedRoom =
            serde_json::from_str(include_str!("testdata/room-v1.json")).unwrap();
        let mut room = Room::restore(saved, Instant::now());
        assert_eq!(room.code, "TEST1");
        assert_eq!(room.game.players.len(), 4);
        let _host = seat(&mut room, 0, "token-host".into());
        for _ in 0..200 {
            room.tick(after_grace());
        }
        assert!(room.game.round_number > 0);
    }

    fn watch(room: &mut Room, name: &str) -> Result<(u32, mpsc::UnboundedReceiver<String>), String> {
        let token = Uuid::new_v4().to_string();
        let member = room.add_spectator(name, token)?;
        let (tx, rx) = mpsc::unbounded_channel();
        room.attach(member, Uuid::new_v4(), tx);
        match member {
            Member::Spectator(id) => Ok((id, rx)),
            Member::Player(_) => unreachable!(),
        }
    }

    #[test]
    fn chat_messages_are_rate_limited_for_players_and_spectators() {
        let (mut room, _) = room_with(1);
        room.start(0, None, None, false).unwrap();
        let (sid, _) = watch(&mut room, "Cut").unwrap();
        let now = Instant::now();

        assert!(room.add_chat(Member::Player(0), "   ".into(), now).is_ok());
        assert!(room.chat.is_empty());

        room.add_chat(Member::Player(0), "halo".into(), now).unwrap();
        assert!(room
            .add_chat(
                Member::Player(0),
                "spam".into(),
                now + Duration::from_millis(400),
            )
            .is_err());
        assert_eq!(room.chat.len(), 1);
        room.add_chat(Member::Player(0), "lanjut".into(), now + CHAT_COOLDOWN)
            .unwrap();
        assert_eq!(room.chat.len(), 2);

        room.add_chat(Member::Spectator(sid), "semangat".into(), now)
            .unwrap();
        assert!(room
            .add_chat(
                Member::Spectator(sid),
                "spam".into(),
                now + Duration::from_millis(400),
            )
            .is_err());
        assert_eq!(room.chat.len(), 3);
        room.add_chat(
            Member::Spectator(sid),
            "oke".into(),
            now + CHAT_COOLDOWN,
        )
        .unwrap();
        assert_eq!(room.chat.len(), 4);
    }

    #[test]
    fn spectators_watch_and_talk_but_hold_no_seat() {
        let (mut room, mut seats) = room_with(1);
        room.start(0, None, None, false).unwrap();
        let (id, mut rx) = watch(&mut room, "  Cut  ").unwrap();
        room.broadcast_state();
        let state = rx.try_recv().unwrap();
        assert!(state.contains(r#""spectators":[{"id":1,"name":"Cut","connected":true}]"#));
        assert!(!state.contains(&seats[0].token), "token orang lain tidak bocor");

        room.add_chat(Member::Spectator(id), "semangat".into(), Instant::now())
            .unwrap();
        assert_eq!(room.chat[0].sender, "Cut (penonton)");
        while seats[0].rx.try_recv().is_ok() {}
        let now = Instant::now();
        room.react(Member::Spectator(id), "Mantap", now);
        room.react(Member::Spectator(id), "Apes", now);
        assert!(seats[0].rx.try_recv().unwrap().contains(r#""spectator_id":1"#));
        assert!(seats[0].rx.try_recv().is_err(), "jeda reaksi berlaku juga untuk penonton");
        assert!(room.take_seat(id).is_err(), "kursi tidak bisa diambil di tengah game");

        // Tinggal penonton: permainan dijeda dan tidak menahan update
        for (pid, s) in seats.iter().enumerate() {
            room.detach_client(pid, s.conn);
        }
        assert_eq!(room.tick(now), TickOutcome::Idle);
        assert!(!room.blocks_update(now + AWAY_HOLD * 2));
    }

    #[test]
    fn spectator_places_are_limited_and_freed() {
        let (mut room, _seats) = room_with(1);
        room.start(0, None, None, false).unwrap();
        let mut watching: Vec<_> = (0..MAX_SPECTATORS)
            .map(|i| watch(&mut room, &format!("P{i}")).unwrap())
            .collect();
        assert!(watch(&mut room, "Telat").is_err());

        assert!(room.kick_spectator(1, watching[0].0).is_err(), "hanya host");
        room.kick_spectator(0, watching[0].0).unwrap();
        assert!(watching[0].1.try_recv().unwrap().contains("removed"));
        watch(&mut room, "Telat").unwrap();

        let (conn, _) = room.spectators[0].client.clone().unwrap();
        let gone = Member::Spectator(room.spectators[0].id);
        room.detach(gone, conn);
        room.tick(Instant::now());
        assert_eq!(room.spectators.len(), MAX_SPECTATORS, "sempat menyambung lagi");
        assert_eq!(room.tick(after_grace()), TickOutcome::Changed);
        assert_eq!(room.spectators.len(), MAX_SPECTATORS - 1);
    }

    #[test]
    fn spectator_can_take_a_free_seat_for_the_rematch() {
        let (mut room, mut seats) = room_with(1);
        room.start(0, None, None, false).unwrap();
        let (id, mut rx) = watch(&mut room, "Cut").unwrap();
        let token = room.spectators[0].token.clone();
        room.leave(1).unwrap();
        room.game.phase = TurnPhase::Finished {
            winner_id: 0,
            reason: crate::game::FinishReason::LastStanding,
        };
        room.rematch(0).unwrap();
        room.take_seat(id).unwrap();
        assert!(room.spectators.is_empty());
        let Some(Member::Player(pid)) = room.member(&token) else {
            panic!("token penonton menjadi token pemain")
        };
        assert_eq!(room.game.players[pid].name, "Cut");
        assert!(room.game.players[pid].connected);
        let joined = rx.try_recv().unwrap();
        assert!(joined.contains(&format!(r#""player_id":{pid},"spectator_id":null"#)));
        while seats[0].rx.try_recv().is_ok() {}
    }

    #[tokio::test]
    async fn rooms_survive_a_server_restart_until_they_are_closed() {
        let dir = std::env::temp_dir().join(format!("monopoli-test-{}", Uuid::new_v4()));
        let files = || std::fs::read_dir(&dir).unwrap().count();
        let first = RoomManager::with_store(Store::open(&dir).unwrap()).await;
        let (tx, _rx) = mpsc::unbounded_channel();
        let (code, _, token, room) = first
            .create_room("Rafi".into(), 3, Uuid::new_v4(), tx)
            .await
            .unwrap();
        {
            let mut r = room.lock().await;
            r.game.add_player("Cut AI".into(), true).unwrap();
            r.game.start_game(0).unwrap();
            r.broadcast_state();
        }
        first.save_all().await;
        first.rooms.write().await.clear();
        std::fs::write(dir.join("RUSAK.json"), "{").unwrap();

        let second = RoomManager::with_store(Store::open(&dir).unwrap()).await;
        assert_eq!(second.rooms.read().await.len(), 1, "file rusak tidak menggagalkan yang lain");
        let (tx, _rx) = mpsc::unbounded_channel();
        let (member, _, _) = second
            .join_room(&code, "x".into(), Some(token), Uuid::new_v4(), tx)
            .await
            .unwrap();
        assert_eq!(member, Member::Player(0));
        assert_eq!(files(), 2);
        second.admin_close_room(&code, None).await.unwrap();
        assert_eq!(files(), 1, "room yang ditutup tidak hidup lagi");
        std::fs::remove_dir_all(&dir).unwrap();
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
        room.start(0, None, Some(60), false).unwrap();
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
        assert!(room.start(0, None, Some(1), false).is_err());
        assert!(room.start(0, Some(1), None, false).is_err());
        assert!(room.start(1, None, None, false).is_err());
        assert!(matches!(room.game.phase, TurnPhase::Lobby));
        room.start(0, None, None, false).unwrap();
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
