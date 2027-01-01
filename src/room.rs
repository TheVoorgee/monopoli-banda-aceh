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
/// Room tanpa satu pun pemain terhubung dihapus dari memori setelah selama ini.
const EMPTY_ROOM_TTL: Duration = Duration::from_secs(60 * 60);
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
        if self.clients.is_empty() {
            // Permainan dijeda selama tidak ada yang menonton, jadi bot tidak menghabiskan game sendirian.
            self.timer = None;
            let since = *self.empty_since.get_or_insert(now);
            return if now.duration_since(since) >= EMPTY_ROOM_TTL {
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
}

impl RoomManager {
    pub async fn create_room(
        &self,
        host_name: String,
        max_players: usize,
        conn_id: Uuid,
        tx: ClientTx,
    ) -> Result<(String, usize, String, Arc<Mutex<Room>>), String> {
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

    /// Room yang hilang kalau server dihentikan sekarang. Yang sudah ada pemenangnya tidak dihitung.
    pub async fn active_rooms(&self) -> usize {
        let rooms: Vec<_> = self.rooms.read().await.values().cloned().collect();
        let mut active = 0;
        for room in rooms {
            let finished = matches!(room.lock().await.game.phase, TurnPhase::Finished { .. });
            active += usize::from(!finished);
        }
        active
    }

    fn spawn_room_runner(&self, code: String, room: Arc<Mutex<Room>>) {
        let rooms = self.rooms.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(ROOM_TICK).await;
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
}
