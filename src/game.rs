use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::board::{
    board_row_for_tile, build_board, ColorGroup, TileDef, TileKind, BOARD_SIZE, BONUS_BASE_REWARD,
    JAIL_BAIL, JAIL_TILE, MAX_HOTELS_BANK, MAX_HOUSES_BANK, PASS_START_REWARD, STARTING_CASH,
    START_TILE,
};
use crate::cards::{
    pemutihan_cards, penghitaman_cards, CardConfig, CardDef, CardEffect, DeckKind,
};
use crate::story::{GameSummary, Moment, MomentKind, PlayerStats};

pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 6;
pub const MIN_AUCTION_INCREMENT: i64 = 100_000;
/// Batas penawaran trade yang masih menunggu jawaban per pengirim.
const MAX_PENDING_TRADES_PER_PLAYER: usize = 3;
/// Riwayat trade yang sudah selesai ikut terkirim di setiap broadcast, jadi cukup simpan yang terbaru.
const MAX_CLOSED_TRADES: usize = 10;
pub const MIN_ROUND_LIMIT: u32 = 10;
pub const MAX_ROUND_LIMIT: u32 = 200;

/// 6 bidak catur untuk pemain Monopoli Banda Aceh
pub const TOKEN_PRESETS: [(&str, &str, &str); 6] = [
    ("king", "Raja Catur", "#d97706"),
    ("queen", "Ratu Catur", "#059669"),
    ("rook", "Benteng Catur", "#0284c7"),
    ("bishop", "Gajah Catur", "#dc2626"),
    ("knight", "Kuda Catur", "#7c3aed"),
    ("pawn", "Pion Catur", "#db2777"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: usize,
    pub name: String,
    pub token_id: String,
    pub token_label: String,
    pub color: String,
    pub cash: i64,
    pub position: usize,
    /// Jumlah putaran melewati Mulai; baru boleh membeli tanah jika >= 1
    pub laps_completed: u32,
    /// Tiket upgrade rumah/hotel gratis (dari Petak Bonus atau Renovasi Gratis)
    pub free_upgrades: u8,
    /// Keep Card: Kartu Pemutihan Pajak
    pub tax_waiver_cards: u8,
    /// Keep Card: Bebas Penjara
    pub jail_free_cards: u8,
    /// Efek Diskon Beli Tanah (persen diskon, misal 50)
    pub land_discount_pct: u8,
    /// Efek Orang Dalam (sisa giliran perlindungan sewa; dikonsumsi saat bebas sewa)
    pub orang_dalam_turns: u8,
    /// Efek Memuliakan Tamu (tamu berikutnya dibayar sewa oleh pemilik)
    pub memuliakan_tamu_active: bool,
    /// Efek Mati Lampu (sisa putaran properti tidak menghasilkan sewa)
    pub mati_lampu_turns: u8,
    /// Efek Santet Orang / Berkas Hilang (jumlah giliran yang dilewati)
    pub skip_turns: u8,
    pub in_jail: bool,
    pub jail_turns: u8,
    pub bankrupt: bool,
    pub is_bot: bool,
    pub connected: bool,
    /// Giliran pemain manusia ini sementara dijalankan otomatis (terputus / AFK)
    pub autopilot: bool,
    /// Bot tidak menawarkan trade lagi sebelum ronde ini
    #[serde(skip)]
    pub next_offer_round: u32,
    #[serde(skip)]
    pub stats: PlayerStats,
}

impl Player {
    fn new(id: usize, name: String, is_bot: bool) -> Self {
        let (token_id, token_label, color) = TOKEN_PRESETS[id % TOKEN_PRESETS.len()];
        Self {
            id,
            name,
            token_id: token_id.into(),
            token_label: token_label.into(),
            color: color.into(),
            cash: STARTING_CASH,
            position: START_TILE,
            laps_completed: 0,
            free_upgrades: 0,
            tax_waiver_cards: 0,
            jail_free_cards: 0,
            land_discount_pct: 0,
            orang_dalam_turns: 0,
            memuliakan_tamu_active: false,
            mati_lampu_turns: 0,
            skip_turns: 0,
            in_jail: false,
            jail_turns: 0,
            bankrupt: false,
            is_bot,
            connected: true,
            autopilot: false,
            next_offer_round: 0,
            stats: PlayerStats::default(),
        }
    }

    /// `true` jika langkah pemain ini harus dijalankan oleh logika bot.
    pub fn is_automated(&self) -> bool {
        self.is_bot || self.autopilot
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TileState {
    pub owner: Option<usize>,
    /// 0 = tanah kosong, 1..=4 = jumlah rumah, 5 = hotel
    pub houses: u8,
    pub mortgaged: bool,
    /// Efek Harga Tanah Naik (sewa 2x hingga giliran pemilik berikutnya)
    pub double_rent_turns: u8,
    /// Efek Jalan Rusak (tidak menghasilkan sewa selama N putaran penuh)
    pub broken_road_turns: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Creditor {
    Bank,
    Player { player_id: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtState {
    pub debtor_id: usize,
    pub creditor: Creditor,
    pub amount: i64,
    pub reason: String,
    pub feed_bonus_pot: bool,
    /// Jumlah langkah yang masih harus dijalani setelah utang lunas (denda Penjara giliran ke-3)
    pub resume_steps: Option<usize>,
    /// Utang sewa, supaya pelunasannya tercatat sebagai pendapatan sewa pemilik
    #[serde(skip)]
    pub is_rent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingBankAuction {
    pub label: String,
    pub tile_ids: Vec<usize>,
    pub original_value: i64,
    pub starting_bid: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuctionState {
    pub tile_ids: Vec<usize>,
    pub label: String,
    pub is_bankruptcy_package: bool,
    pub original_value: i64,
    pub starting_bid: i64,
    pub current_bid: i64,
    pub highest_bidder: Option<usize>,
    pub bidders: Vec<usize>,
    pub active_bidder_idx: usize,
    pub resume_next_turn: bool,
}

impl AuctionState {
    pub fn active_bidder(&self) -> Option<usize> {
        self.bidders.get(self.active_bidder_idx).copied()
    }

    pub fn min_next_bid(&self) -> i64 {
        if self.highest_bidder.is_none() {
            self.starting_bid
        } else {
            self.current_bid + MIN_AUCTION_INCREMENT
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardTargetKind {
    Property,
    Player,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardChoiceState {
    pub player_id: usize,
    pub deck: DeckKind,
    pub card_title: String,
    pub card_icon: String,
    pub effect: CardEffect,
    pub prompt: String,
    pub target_kind: CardTargetKind,
    pub valid_targets: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxDecisionState {
    pub player_id: usize,
    pub amount: i64,
    pub reason: String,
    pub feed_bonus_pot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum TurnPhase {
    Lobby,
    AwaitingRoll,
    AwaitingBuyDecision { tile_id: usize },
    AwaitingCardChoice(CardChoiceState),
    AwaitingTaxDecision(TaxDecisionState),
    Auction(AuctionState),
    DebtResolution(DebtState),
    AwaitingEndTurn,
    Finished { winner_id: usize, reason: FinishReason },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    /// Semua lawan bangkrut
    LastStanding,
    /// Batas ronde habis, pemenang ditentukan dari kekayaan bersih
    RoundLimit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeStatus {
    Pending,
    Accepted,
    Rejected,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeOffer {
    pub id: u64,
    pub from_player: usize,
    pub to_player: usize,
    pub offer_cash: i64,
    pub offer_tiles: Vec<usize>,
    pub offer_jail_cards: u8,
    pub request_cash: i64,
    pub request_tiles: Vec<usize>,
    pub request_jail_cards: u8,
    pub status: TradeStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: u64,
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveTrace {
    pub seq: u64,
    pub player_id: usize,
    pub from: usize,
    pub to: usize,
    pub teleport: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub board: Vec<TileDef>,
    pub tile_states: Vec<TileState>,
    pub players: Vec<Player>,
    pub max_players: usize,
    pub host_id: usize,
    pub current_turn: usize,
    pub phase: TurnPhase,
    pub last_dice: Option<(u8, u8)>,
    pub last_dice_player: Option<usize>,
    pub dice_seq: u64,
    pub last_move: Option<MoveTrace>,
    pub doubles_count: u8,
    pub pending_extra_roll: bool,
    pub houses_remaining: u8,
    pub hotels_remaining: u8,
    pub bonus_pot: i64,
    pub pemutihan_remaining: usize,
    pub penghitaman_remaining: usize,
    pub pending_auctions: Vec<PendingBankAuction>,
    pub trades: Vec<TradeOffer>,
    pub logs: Vec<LogEntry>,
    /// Kejadian penting terbaru, urut dari yang lama
    pub moments: Vec<Moment>,
    pub turn_number: u32,
    /// 1 ronde = semua pemain aktif sudah mendapat giliran
    pub round_number: u32,
    /// `None` = main sampai semua lawan bangkrut
    pub round_limit: Option<u32>,
    /// Mulai cepat: tiap pemain dapat 2 tanah acak dan langsung boleh membeli tanah
    #[serde(default)]
    pub fast_start: bool,
    pub summary: Option<GameSummary>,
    /// Kekayaan semua pemain di awal permainan dan di akhir tiap ronde
    #[serde(skip)]
    pub(crate) worth_history: Vec<Vec<i64>>,
    /// Pemain yang bangkrut beserta rondenya, urut waktu
    #[serde(skip)]
    pub(crate) bankruptcies: Vec<(usize, u32)>,
    #[serde(skip)]
    pub card_config: CardConfig,
    #[serde(skip)]
    pub pemutihan_draw: Vec<CardDef>,
    #[serde(skip)]
    pub pemutihan_discard: Vec<CardDef>,
    #[serde(skip)]
    pub penghitaman_draw: Vec<CardDef>,
    #[serde(skip)]
    pub penghitaman_discard: Vec<CardDef>,
    #[serde(skip)]
    pub held_keep_cards: Vec<CardDef>,
    #[serde(skip)]
    pub(crate) next_log_id: u64,
    #[serde(skip)]
    pub(crate) next_trade_id: u64,
    #[serde(skip)]
    pub(crate) next_move_seq: u64,
    #[serde(skip)]
    pub(crate) next_moment_id: u64,
}

impl GameState {
    pub fn new_lobby(host_name: String, max_players: usize) -> Self {
        let capacity = max_players.clamp(MIN_PLAYERS, MAX_PLAYERS);
        let mut rng = rand::thread_rng();
        let mut pemutihan = pemutihan_cards();
        let mut penghitaman = penghitaman_cards();
        pemutihan.shuffle(&mut rng);
        penghitaman.shuffle(&mut rng);

        let host = Player::new(0, sanitize_name(&host_name, "Pemain 1"), false);

        let pem_len = pemutihan.len();
        let pen_len = penghitaman.len();

        let mut gs = Self {
            board: build_board(),
            tile_states: vec![TileState::default(); BOARD_SIZE],
            players: vec![host],
            max_players: capacity,
            host_id: 0,
            current_turn: 0,
            phase: TurnPhase::Lobby,
            last_dice: None,
            last_dice_player: None,
            dice_seq: 0,
            last_move: None,
            doubles_count: 0,
            pending_extra_roll: false,
            houses_remaining: MAX_HOUSES_BANK,
            hotels_remaining: MAX_HOTELS_BANK,
            bonus_pot: BONUS_BASE_REWARD,
            pemutihan_remaining: pem_len,
            penghitaman_remaining: pen_len,
            pending_auctions: Vec::new(),
            trades: Vec::new(),
            logs: Vec::new(),
            moments: Vec::new(),
            turn_number: 0,
            round_number: 0,
            round_limit: None,
            fast_start: false,
            summary: None,
            worth_history: Vec::new(),
            bankruptcies: Vec::new(),
            card_config: CardConfig::default(),
            pemutihan_draw: pemutihan,
            pemutihan_discard: Vec::new(),
            penghitaman_draw: penghitaman,
            penghitaman_discard: Vec::new(),
            held_keep_cards: Vec::new(),
            next_log_id: 1,
            next_trade_id: 1,
            next_move_seq: 1,
            next_moment_id: 1,
        };
        gs.push_log(
            "info",
            "Room Monopoli Banda Aceh dibuat. Dek Pemutihan dan Penghitaman siap, masing-masing 17 kartu.",
        );
        gs
    }

    pub fn push_log(&mut self, kind: &str, text: impl Into<String>) {
        let entry = LogEntry {
            id: self.next_log_id,
            kind: kind.into(),
            text: text.into(),
        };
        self.next_log_id += 1;
        self.logs.push(entry);
        if self.logs.len() > 80 {
            let drain = self.logs.len() - 80;
            self.logs.drain(0..drain);
        }
    }

    fn record_move(&mut self, player_id: usize, from: usize, to: usize, teleport: bool) {
        self.last_move = Some(MoveTrace {
            seq: self.next_move_seq,
            player_id,
            from,
            to,
            teleport,
        });
        self.next_move_seq += 1;
    }

    /// Menghitung ulang stok bangunan Bank dari isi papan, supaya totalnya selalu tetap
    /// walau hotel turun menjadi 4 rumah ketika stok rumah sedang menipis.
    fn sync_building_stock(&mut self) {
        let (mut houses, mut hotels) = (0u8, 0u8);
        for st in &self.tile_states {
            match st.houses {
                5 => hotels += 1,
                h => houses += h,
            }
        }
        self.houses_remaining = MAX_HOUSES_BANK.saturating_sub(houses);
        self.hotels_remaining = MAX_HOTELS_BANK.saturating_sub(hotels);
    }

    fn sync_deck_counts(&mut self) {
        self.pemutihan_remaining = self.pemutihan_draw.len();
        self.penghitaman_remaining = self.penghitaman_draw.len();
    }

    /// Mengambil 1 kartu acak tanpa pengulangan sampai deck habis, lalu reshuffle discard.
    /// Kartu bertipe `keep_card` disimpan di `held_keep_cards` dan tidak kembali ke deck sampai dipakai.
    fn draw_from_deck(&mut self, deck: DeckKind) -> Option<CardDef> {
        let (draw_pile, discard_pile) = match deck {
            DeckKind::Pemutihan => (&mut self.pemutihan_draw, &mut self.pemutihan_discard),
            DeckKind::Penghitaman => (&mut self.penghitaman_draw, &mut self.penghitaman_discard),
        };

        if draw_pile.is_empty() && !discard_pile.is_empty() {
            draw_pile.append(discard_pile);
            draw_pile.shuffle(&mut rand::thread_rng());
        }

        let card = if draw_pile.is_empty() {
            return None;
        } else {
            draw_pile.remove(0)
        };

        if card.keep_card {
            self.held_keep_cards.push(card.clone());
        } else {
            discard_pile.push(card.clone());
        }
        self.sync_deck_counts();
        Some(card)
    }

    fn return_keep_card_to_discard(&mut self, effect: CardEffect) {
        if let Some(idx) = self
            .held_keep_cards
            .iter()
            .position(|c| c.effect == effect)
        {
            let card = self.held_keep_cards.remove(idx);
            match card.deck {
                DeckKind::Pemutihan => self.pemutihan_discard.push(card),
                DeckKind::Penghitaman => self.penghitaman_discard.push(card),
            }
        }
    }

    fn next_free_token_preset(&self) -> (&'static str, &'static str, &'static str) {
        TOKEN_PRESETS
            .iter()
            .copied()
            .find(|(tid, _, _)| !self.players.iter().any(|p| p.token_id == *tid))
            .unwrap_or(TOKEN_PRESETS[self.players.len() % TOKEN_PRESETS.len()])
    }

    pub fn add_player(&mut self, name: String, is_bot: bool) -> Result<usize, String> {
        if !matches!(self.phase, TurnPhase::Lobby) {
            return Err("Permainan sudah dimulai, tidak bisa menambah pemain baru.".into());
        }
        if self.players.len() >= self.max_players {
            return Err(format!(
                "Room sudah penuh (kapasitas {} pemain).",
                self.max_players
            ));
        }
        let id = self.players.len();
        let fallback = if is_bot {
            format!("Bot Aceh {}", id)
        } else {
            format!("Pemain {}", id + 1)
        };
        let clean = sanitize_name(&name, &fallback);
        let (tid, tlabel, col) = self.next_free_token_preset();
        let mut player = Player::new(id, clean.clone(), is_bot);
        player.token_id = tid.into();
        player.token_label = tlabel.into();
        player.color = col.into();
        self.players.push(player);
        let tag = if is_bot { " (Bot AI)" } else { "" };
        self.push_log("info", format!("{clean}{tag} bergabung ke room."));
        Ok(id)
    }

    pub fn select_token(&mut self, player_id: usize, token_id: &str) -> Result<(), String> {
        if !matches!(self.phase, TurnPhase::Lobby) {
            return Err("Bidak hanya bisa diganti di lobby sebelum permainan dimulai.".into());
        }
        if player_id >= self.players.len() {
            return Err("Pemain tidak ditemukan.".into());
        }
        let Some(&(tid, tlabel, col)) = TOKEN_PRESETS.iter().find(|(id, _, _)| *id == token_id)
        else {
            return Err("Bidak tidak dikenal.".into());
        };
        if self.players[player_id].token_id == tid {
            return Ok(());
        }
        if self
            .players
            .iter()
            .any(|p| p.id != player_id && p.token_id == tid)
        {
            return Err("Bidak ini sudah dipakai pemain lain.".into());
        }
        let p = &mut self.players[player_id];
        p.token_id = tid.into();
        p.token_label = tlabel.into();
        p.color = col.into();
        Ok(())
    }

    /// Mengeluarkan pemain (manusia atau bot) dari lobby.
    ///
    /// ID semua pemain setelahnya bergeser turun satu, jadi pemanggil wajib ikut
    /// memetakan ulang data lain yang memakai ID pemain (lihat `Room::remove_lobby_player`).
    pub fn remove_lobby_player(&mut self, player_id: usize) -> Result<String, String> {
        if !matches!(self.phase, TurnPhase::Lobby) {
            return Err("Tidak bisa menghapus pemain setelah game dimulai.".into());
        }
        if player_id >= self.players.len() {
            return Err("Pemain tidak ditemukan.".into());
        }
        let removed = self.players.remove(player_id);
        for (idx, pl) in self.players.iter_mut().enumerate() {
            pl.id = idx;
        }
        if self.host_id > player_id {
            self.host_id -= 1;
        }
        self.push_log("info", format!("{} keluar dari lobby.", removed.name));
        Ok(removed.name)
    }

    pub fn set_round_limit(&mut self, requester_id: usize, limit: Option<u32>) -> Result<(), String> {
        if requester_id != self.host_id {
            return Err("Hanya host yang dapat mengubah aturan room.".into());
        }
        if !matches!(self.phase, TurnPhase::Lobby) {
            return Err("Aturan hanya bisa diubah sebelum permainan dimulai.".into());
        }
        if limit.is_some_and(|l| !(MIN_ROUND_LIMIT..=MAX_ROUND_LIMIT).contains(&l)) {
            return Err(format!(
                "Batas ronde harus antara {MIN_ROUND_LIMIT} dan {MAX_ROUND_LIMIT}."
            ));
        }
        self.round_limit = limit;
        Ok(())
    }

    pub fn set_fast_start(&mut self, requester_id: usize, enabled: bool) -> Result<(), String> {
        if requester_id != self.host_id {
            return Err("Hanya host yang dapat mengubah aturan room.".into());
        }
        if !matches!(self.phase, TurnPhase::Lobby) {
            return Err("Aturan hanya bisa diubah sebelum permainan dimulai.".into());
        }
        self.fast_start = enabled;
        Ok(())
    }

    /// Mengembalikan room yang sudah selesai ke lobby dengan pemain & aturan yang sama.
    pub fn reset_to_lobby(&mut self) -> Result<(), String> {
        if !matches!(self.phase, TurnPhase::Finished { .. }) {
            return Err("Main lagi hanya bisa setelah permainan selesai.".into());
        }
        let mut fresh = GameState::new_lobby(String::new(), self.max_players);
        fresh.players = self
            .players
            .iter()
            .map(|old| Player {
                token_id: old.token_id.clone(),
                token_label: old.token_label.clone(),
                color: old.color.clone(),
                connected: old.connected,
                ..Player::new(old.id, old.name.clone(), old.is_bot)
            })
            .collect();
        fresh.host_id = self.host_id;
        fresh.round_limit = self.round_limit;
        fresh.fast_start = self.fast_start;
        fresh.card_config = self.card_config.clone();
        *self = fresh;
        Ok(())
    }

    pub fn start_game(&mut self, requester_id: usize) -> Result<(), String> {
        if requester_id != self.host_id {
            return Err("Hanya host yang dapat memulai permainan.".into());
        }
        if !matches!(self.phase, TurnPhase::Lobby) {
            return Err("Permainan sudah berjalan.".into());
        }
        if self.players.len() < MIN_PLAYERS {
            return Err(format!(
                "Minimal {MIN_PLAYERS} pemain untuk memulai (bisa tambah Bot AI)."
            ));
        }
        self.current_turn = 0;
        self.turn_number = 1;
        self.round_number = 1;
        let starter_summary = if self.fast_start {
            let mut rng = rand::thread_rng();
            let mut pool: Vec<usize> = self
                .board
                .iter()
                .filter(|t| matches!(t.kind, TileKind::Property { .. }))
                .map(|t| t.id)
                .collect();
            pool.shuffle(&mut rng);
            let mut summary = Vec::with_capacity(self.players.len());
            for pid in 0..self.players.len() {
                self.players[pid].laps_completed = 1;
                let Some(t1) = pool.pop() else { break };
                let g1 = self.board[t1].color_group();
                let t2 = pool
                    .iter()
                    .position(|&tid| self.board[tid].color_group() != g1)
                    .map(|idx| pool.remove(idx));
                self.tile_states[t1].owner = Some(pid);
                let mut names = vec![self.board[t1].name.clone()];
                if let Some(t2) = t2 {
                    self.tile_states[t2].owner = Some(pid);
                    names.push(self.board[t2].name.clone());
                }
                summary.push(format!("{} ({})", self.players[pid].name, names.join(", ")));
            }
            Some(summary.join("; "))
        } else {
            None
        };
        self.record_worth();
        self.phase = TurnPhase::AwaitingRoll;
        let first_name = self.players[0].name.clone();
        if let Some(summary) = starter_summary {
            self.push_log(
                "info",
                format!(
                    "Permainan dimulai (Mulai Cepat). Giliran pertama: {first_name}. Tiap pemain langsung mendapat 2 tanah acak dan boleh membeli tanah sejak putaran pertama."
                ),
            );
            self.push_log("info", format!("Tanah awal: {summary}."));
        } else {
            self.push_log(
                "info",
                format!(
                    "Permainan dimulai. Giliran pertama: {first_name}. Selesaikan 1 putaran (gajian di Mulai) untuk membuka izin membeli tanah."
                ),
            );
        }
        Ok(())
    }

    pub fn roll_dice(&mut self, player_id: usize) -> Result<(u8, u8), String> {
        let mut rng = rand::thread_rng();
        let d1 = rng.gen_range(1..=6);
        let d2 = rng.gen_range(1..=6);
        self.roll_dice_with_values(player_id, d1, d2)
    }

    pub fn roll_dice_with_values(
        &mut self,
        player_id: usize,
        d1: u8,
        d2: u8,
    ) -> Result<(u8, u8), String> {
        if !matches!(self.phase, TurnPhase::AwaitingRoll) {
            return Err("Bukan fase lempar dadu.".into());
        }
        if self.current_turn != player_id {
            return Err("Bukan giliran kamu.".into());
        }
        if self.players[player_id].bankrupt {
            return Err("Pemain sudah bangkrut.".into());
        }

        self.last_dice = Some((d1, d2));
        self.last_dice_player = Some(player_id);
        self.dice_seq += 1;

        let is_double = d1 == d2;
        let total = (d1 + d2) as usize;
        let pname = self.players[player_id].name.clone();

        if self.players[player_id].in_jail {
            if is_double {
                self.players[player_id].in_jail = false;
                self.players[player_id].jail_turns = 0;
                self.pending_extra_roll = false;
                self.push_log(
                    "jail",
                    format!("{pname} melempar dadu kembar ({d1} + {d2}) dan bebas dari Penjara."),
                );
                self.advance_player_steps(player_id, total, total);
                return Ok((d1, d2));
            } else {
                self.players[player_id].jail_turns += 1;
                if self.players[player_id].jail_turns >= 3 {
                    self.players[player_id].in_jail = false;
                    self.players[player_id].jail_turns = 0;
                    self.push_log(
                        "jail",
                        format!(
                            "{pname} melempar ({d1} + {d2}) pada giliran ke-3 di Penjara. Wajib bayar denda Rp 500k dan bergerak."
                        ),
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        JAIL_BAIL,
                        "Denda keluar Penjara (giliran ke-3)".into(),
                        true,
                    );
                    if let TurnPhase::DebtResolution(debt) = &mut self.phase {
                        debt.resume_steps = Some(total);
                    } else {
                        self.advance_player_steps(player_id, total, total);
                    }
                    return Ok((d1, d2));
                } else {
                    let turns_left = 3 - self.players[player_id].jail_turns;
                    self.push_log(
                        "jail",
                        format!(
                            "{pname} melempar ({d1} + {d2}), belum kembar. Tetap di Penjara (sisa {turns_left} percobaan)."
                        ),
                    );
                    self.phase = TurnPhase::AwaitingEndTurn;
                    return Ok((d1, d2));
                }
            }
        }

        if is_double {
            self.doubles_count += 1;
            if self.doubles_count >= 3 {
                self.push_log(
                    "jail",
                    format!(
                        "{pname} melempar dadu kembar ({d1} + {d2}) 3× berturut-turut. Langsung masuk Penjara."
                    ),
                );
                self.send_to_jail(player_id);
                return Ok((d1, d2));
            }
            self.pending_extra_roll = true;
            self.push_log(
                "info",
                format!(
                    "{pname} melempar dadu kembar ({d1} + {d2} = {total}). Dapat lemparan ekstra."
                ),
            );
        } else {
            self.doubles_count = 0;
            self.pending_extra_roll = false;
            self.push_log(
                "info",
                format!("{pname} melempar dadu ({d1} + {d2} = {total})."),
            );
        }

        self.advance_player_steps(player_id, total, total);
        Ok((d1, d2))
    }

    pub fn pay_jail_bail(&mut self, player_id: usize) -> Result<(), String> {
        if !matches!(self.phase, TurnPhase::AwaitingRoll) || self.current_turn != player_id {
            return Err("Hanya bisa membayar tebusan penjara di awal giliranmu.".into());
        }
        if !self.players[player_id].in_jail {
            return Err("Kamu tidak sedang di dalam Penjara.".into());
        }
        if self.players[player_id].cash < JAIL_BAIL {
            return Err("Uang tunai tidak cukup untuk bayar tebusan Rp 500k.".into());
        }
        self.players[player_id].cash -= JAIL_BAIL;
        self.players[player_id].stats.paid_out += JAIL_BAIL;
        self.bonus_pot += JAIL_BAIL;
        self.players[player_id].in_jail = false;
        self.players[player_id].jail_turns = 0;
        let pname = self.players[player_id].name.clone();
        self.push_log(
            "jail",
            format!("{pname} membayar tebusan Rp 500k (masuk ke Pot Bonus) dan bebas dari Penjara."),
        );
        Ok(())
    }

    pub fn use_jail_free_card(&mut self, player_id: usize) -> Result<(), String> {
        if !matches!(self.phase, TurnPhase::AwaitingRoll) || self.current_turn != player_id {
            return Err("Hanya bisa memakai kartu Bebas Penjara di awal giliranmu.".into());
        }
        if !self.players[player_id].in_jail {
            return Err("Kamu tidak sedang di dalam Penjara.".into());
        }
        if self.players[player_id].jail_free_cards == 0 {
            return Err("Kamu tidak punya Kartu Bebas Penjara.".into());
        }
        self.players[player_id].jail_free_cards -= 1;
        self.return_keep_card_to_discard(CardEffect::BebasPenjara);
        self.players[player_id].in_jail = false;
        self.players[player_id].jail_turns = 0;
        let pname = self.players[player_id].name.clone();
        self.push_log(
            "pemutihan",
            format!("{pname} menggunakan Kartu Bebas Penjara. Kartunya kembali ke dek, silakan kocok dadu."),
        );
        Ok(())
    }

    fn send_to_jail(&mut self, player_id: usize) {
        let old_pos = self.players[player_id].position;
        self.players[player_id].position = JAIL_TILE;
        self.players[player_id].in_jail = true;
        self.players[player_id].jail_turns = 0;
        self.doubles_count = 0;
        self.pending_extra_roll = false;
        self.record_move(player_id, old_pos, JAIL_TILE, true);
        self.players[player_id].stats.jail_visits += 1;
        self.push_moment(Moment::new(MomentKind::Jail, player_id).at(JAIL_TILE));
        self.phase = TurnPhase::AwaitingEndTurn;
    }

    fn grant_start_payday(&mut self, player_id: usize) {
        let first_lap = self.players[player_id].laps_completed == 0;
        self.players[player_id].laps_completed += 1;
        self.players[player_id].cash += PASS_START_REWARD;
        let pname = self.players[player_id].name.clone();
        if first_lap {
            self.push_log(
                "money",
                format!(
                    "{pname} menyelesaikan putaran pertama dan menerima gaji Rp 2.000k. Sekarang sudah boleh membeli tanah."
                ),
            );
        } else {
            self.push_log(
                "money",
                format!("{pname} melewati Mulai dan menerima gaji Rp 2.000k."),
            );
        }
    }

    fn advance_player_steps(&mut self, player_id: usize, steps: usize, dice_total: usize) {
        let old_pos = self.players[player_id].position;
        let new_pos = (old_pos + steps) % BOARD_SIZE;
        if old_pos + steps >= BOARD_SIZE {
            self.grant_start_payday(player_id);
        }
        self.players[player_id].position = new_pos;
        self.record_move(player_id, old_pos, new_pos, false);
        self.resolve_landing(player_id, dice_total);
    }

    fn finish_move_phase(&mut self) {
        if self.pending_extra_roll && !self.players[self.current_turn].in_jail {
            self.phase = TurnPhase::AwaitingRoll;
        } else {
            self.phase = TurnPhase::AwaitingEndTurn;
        }
    }

    pub fn owns_any_full_group(&self, player_id: usize) -> bool {
        let all = [
            ColorGroup::Brown,
            ColorGroup::LightBlue,
            ColorGroup::Pink,
            ColorGroup::Orange,
            ColorGroup::Red,
            ColorGroup::Yellow,
            ColorGroup::Green,
            ColorGroup::DarkBlue,
        ];
        all.iter().any(|&g| self.owns_full_group(player_id, g))
    }

    fn owned_tiles_of(&self, player_id: usize) -> Vec<usize> {
        (0..BOARD_SIZE)
            .filter(|&tid| self.tile_states[tid].owner == Some(player_id))
            .collect()
    }

    fn buildable_tiles_of(&self, player_id: usize) -> Vec<usize> {
        if self.players[player_id].in_jail {
            return Vec::new();
        }
        let mut out = Vec::new();
        for tid in 0..BOARD_SIZE {
            if let TileKind::Property { group, .. } = self.board[tid].kind {
                if !self.owns_full_group(player_id, group) || self.group_has_mortgaged(group) {
                    continue;
                }
                let h = self.tile_states[tid].houses;
                if h >= 5 {
                    continue;
                }
                let min_h = group
                    .tiles()
                    .iter()
                    .map(|&t| self.tile_states[t].houses)
                    .min()
                    .unwrap_or(0);
                if h == min_h {
                    if (h == 4 && self.hotels_remaining > 0) || (h < 4 && self.houses_remaining > 0)
                    {
                        out.push(tid);
                    }
                }
            }
        }
        out
    }

    fn trigger_tax(&mut self, player_id: usize, amount: i64, reason: String) {
        if self.players[player_id].tax_waiver_cards > 0 {
            self.phase = TurnPhase::AwaitingTaxDecision(TaxDecisionState {
                player_id,
                amount,
                reason,
                feed_bonus_pot: true,
            });
            return;
        }
        self.charge_player(player_id, Creditor::Bank, amount, reason, true);
        if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
            self.finish_move_phase();
        }
    }

    pub fn respond_tax(&mut self, player_id: usize, use_waiver: bool) -> Result<(), String> {
        let tax = match &self.phase {
            TurnPhase::AwaitingTaxDecision(t) => t.clone(),
            _ => return Err("Tidak ada kewajiban pajak yang menunggu keputusan.".into()),
        };
        if tax.player_id != player_id {
            return Err("Bukan keputusan pajak milikmu.".into());
        }
        let pname = self.players[player_id].name.clone();
        if use_waiver {
            if self.players[player_id].tax_waiver_cards == 0 {
                return Err("Kamu tidak memiliki Kartu Pemutihan Pajak.".into());
            }
            self.players[player_id].tax_waiver_cards -= 1;
            self.return_keep_card_to_discard(CardEffect::PemutihanPajak);
            self.push_log(
                "pemutihan",
                format!(
                    "{pname} menggunakan Kartu Pemutihan Pajak. Kewajiban {} ({}) dibatalkan.",
                    format_rp(tax.amount),
                    tax.reason
                ),
            );
            self.finish_move_phase();
            return Ok(());
        }
        self.charge_player(
            player_id,
            Creditor::Bank,
            tax.amount,
            tax.reason,
            tax.feed_bonus_pot,
        );
        if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
            self.finish_move_phase();
        }
        Ok(())
    }

    fn maybe_trigger_tukang_parkir(&mut self, player_id: usize, tile_id: usize) {
        let chance = self.card_config.tukang_parkir_chance_pct;
        if chance == 0 || self.players[player_id].bankrupt {
            return;
        }
        let roll: u8 = rand::thread_rng().gen_range(0..100);
        if roll >= chance {
            return;
        }
        let fee = self.card_config.tukang_parkir_fee;
        let paid = self.players[player_id].cash.max(0).min(fee);
        self.players[player_id].cash -= paid;
        self.players[player_id].stats.paid_out += paid;
        self.players[player_id].stats.parking_hits += 1;
        let tile_name = self.board[tile_id].name.clone();

        let quips = [
            "PRIIIT! Terus... terus... balas kanan bang! Parkir sini ya!",
            "PRIIIT! Baru turun udah langsung muncul tukang parkir nih!",
            "PRIIIT! Aman bang, helm udah dijaga... uang parkirnya dulu!",
            "PRIIIT! Tadi pas datang kosong, pas mau pergi tiba-tiba ada pluit!",
            "PRIIIT! Mundur dikit bang... sip, bayar parkir dulu ya!",
        ];
        let quip = quips[rand::thread_rng().gen_range(0..quips.len())].to_string();
        let pname = self.players[player_id].name.clone();

        if paid > 0 {
            self.push_log(
                "parkir",
                format!(
                    "Tukang parkir mendadak di {tile_name}. {pname} bayar {}. \"{quip}\"",
                    format_rp(paid)
                ),
            );
        } else {
            self.push_log(
                "parkir",
                format!(
                    "Tukang parkir muncul di {tile_name}, tapi dompet {pname} sedang kosong. \"Yaudah lain kali ya bang!\""
                ),
            );
        }

        self.push_moment(
            Moment::new(MomentKind::Parkir, player_id)
                .at(tile_id)
                .money(-paid)
                .text(quip),
        );
    }

    fn resolve_landing(&mut self, player_id: usize, dice_total: usize) {
        let tile_id = self.players[player_id].position;
        let tile = self.board[tile_id].clone();
        let pname = self.players[player_id].name.clone();

        // Peluang kecil tukang parkir tiba-tiba muncul di petak mana pun pemain mendarat!
        self.maybe_trigger_tukang_parkir(player_id, tile_id);

        match tile.kind {
            TileKind::Start => {
                self.push_log("info", format!("{pname} mendarat di petak Mulai."));
                self.finish_move_phase();
            }
            TileKind::Jail => {
                self.push_log(
                    "info",
                    format!("{pname} hanya lewat di depan Penjara Banda Aceh."),
                );
                self.finish_move_phase();
            }
            TileKind::Bonus => {
                let reward = self.bonus_pot.max(BONUS_BASE_REWARD);
                self.players[player_id].cash += reward;
                self.bonus_pot = BONUS_BASE_REWARD;
                let has_set = self.owns_any_full_group(player_id);
                if has_set {
                    self.players[player_id].free_upgrades =
                        self.players[player_id].free_upgrades.saturating_add(1);
                    self.push_log(
                        "bonus",
                        format!(
                            "{pname} mendarat di Petak Bonus. Terima pot {} dan 1 tiket upgrade rumah/hotel gratis.",
                            format_rp(reward)
                        ),
                    );
                } else {
                    self.push_log(
                        "bonus",
                        format!(
                            "{pname} mendarat di Petak Bonus. Terima pot {} (belum punya 1 set warna lengkap untuk tiket upgrade gratis).",
                            format_rp(reward)
                        ),
                    );
                }
                self.push_moment(
                    Moment::new(MomentKind::Bonus, player_id)
                        .at(tile_id)
                        .money(reward)
                        .note(if has_set {
                            "Dapat 1 tiket bangun rumah atau hotel gratis"
                        } else {
                            ""
                        }),
                );
                self.finish_move_phase();
            }
            TileKind::Sabang { ferry_ticket } => {
                self.push_log(
                    "sabang",
                    format!(
                        "{pname} tiba di Sabang, Pulau Weh. Wajib membayar tiket kapal {} (masuk ke Pot Bonus).",
                        format_rp(ferry_ticket)
                    ),
                );
                self.push_moment(
                    Moment::new(MomentKind::Sabang, player_id)
                        .at(tile_id)
                        .money(-ferry_ticket),
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    ferry_ticket,
                    "Tiket Kapal menuju Sabang (Pulau Weh)".into(),
                    true,
                );
                if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                    self.finish_move_phase();
                }
            }
            TileKind::Tax { amount } => {
                self.push_log(
                    "money",
                    format!(
                        "{pname} mendarat di {} ({}).",
                        tile.name,
                        format_rp(amount)
                    ),
                );
                self.trigger_tax(player_id, amount, format!("Pembayaran {}", tile.name));
            }
            TileKind::Pemutihan => {
                self.trigger_deck_draw(player_id, DeckKind::Pemutihan);
            }
            TileKind::Penghitaman => {
                self.trigger_deck_draw(player_id, DeckKind::Penghitaman);
            }
            TileKind::Property { .. } | TileKind::Transport { .. } | TileKind::Utility { .. } => {
                let state = self.tile_states[tile_id].clone();
                match state.owner {
                    None => {
                        if self.players[player_id].laps_completed == 0 {
                            self.push_log(
                                "info",
                                format!(
                                    "{pname} mendarat di {}, belum menyelesaikan 1 putaran, jadi tanah dilewati.",
                                    tile.name
                                ),
                            );
                            self.finish_move_phase();
                            return;
                        }
                        self.push_log(
                            "info",
                            format!(
                                "{pname} mendarat di {} (harga {}). Beli atau wajib dilelang.",
                                tile.name,
                                format_rp(self.effective_buy_price(player_id, tile_id))
                            ),
                        );
                        self.phase = TurnPhase::AwaitingBuyDecision { tile_id };
                    }
                    Some(owner_id) if owner_id == player_id => {
                        self.push_log(
                            "info",
                            format!("{pname} singgah di properti miliknya sendiri ({}).", tile.name),
                        );
                        self.finish_move_phase();
                    }
                    Some(owner_id) => {
                        if state.mortgaged {
                            self.push_log(
                                "info",
                                format!(
                                    "{pname} mendarat di {}, namun sedang digadaikan (bebas sewa).",
                                    tile.name
                                ),
                            );
                            self.finish_move_phase();
                            return;
                        }
                        let owner_name = self.players[owner_id].name.clone();
                        // 1. Cek Mati Lampu pemilik
                        if self.players[owner_id].mati_lampu_turns > 0 {
                            self.push_log(
                                "penghitaman",
                                format!(
                                    "Properti {owner_name} ({}) sedang mati lampu. {pname} bebas sewa.",
                                    tile.name
                                ),
                            );
                            self.finish_move_phase();
                            return;
                        }
                        // 2. Cek Jalan Rusak pada properti
                        if state.broken_road_turns > 0 {
                            self.push_log(
                                "penghitaman",
                                format!(
                                    "{} jalannya rusak, sisa {} putaran. {pname} bebas sewa.",
                                    tile.name, state.broken_road_turns
                                ),
                            );
                            self.finish_move_phase();
                            return;
                        }
                        // 3. Cek Memuliakan Tamu (pemilik justru membayar tamu sebesar sewa normal!)
                        if self.players[owner_id].memuliakan_tamu_active {
                            self.players[owner_id].memuliakan_tamu_active = false;
                            let normal_rent =
                                self.calculate_rent_raw(tile_id, owner_id, dice_total, false);
                            self.push_log(
                                "penghitaman",
                                format!(
                                    "Efek Memuliakan Tamu aktif. {owner_name} justru harus membayar {} kepada tamunya {pname} di {}.",
                                    format_rp(normal_rent),
                                    tile.name
                                ),
                            );
                            self.push_moment(
                                Moment::new(MomentKind::Rent, owner_id)
                                    .with(player_id)
                                    .at(tile_id)
                                    .money(-normal_rent)
                                    .note("Efek kartu Memuliakan Tamu: pemilik yang membayar"),
                            );
                            self.charge_player(
                                owner_id,
                                Creditor::Player {
                                    player_id,
                                },
                                normal_rent,
                                format!("Memuliakan Tamu di {} kepada {pname}", tile.name),
                                false,
                            );
                            if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                                self.finish_move_phase();
                            }
                            return;
                        }
                        // 4. Cek Orang Dalam (pengunjung bebas sewa 1×)
                        if self.players[player_id].orang_dalam_turns > 0 {
                            self.players[player_id].orang_dalam_turns = 0;
                            self.push_log(
                                "pemutihan",
                                format!(
                                    "Efek Orang Dalam aktif. {pname} bebas sewa saat singgah di {} milik {owner_name}.",
                                    tile.name
                                ),
                            );
                            self.finish_move_phase();
                            return;
                        }

                        // 5. Sewa normal (sudah termasuk 2x jika Harga Tanah Naik aktif)
                        let rent = self.calculate_rent(tile_id, owner_id, dice_total);
                        let boost_tag = if state.double_rent_turns > 0 {
                            " (harga tanah naik 2×)"
                        } else {
                            ""
                        };
                        self.push_log(
                            "money",
                            format!(
                                "{pname} mendarat di {} milik {owner_name}, sewa {}{boost_tag}.",
                                tile.name,
                                format_rp(rent)
                            ),
                        );
                        self.push_moment(
                            Moment::new(MomentKind::Rent, player_id)
                                .with(owner_id)
                                .at(tile_id)
                                .money(-rent)
                                .note(if state.double_rent_turns > 0 {
                                    "Sewa 2 kali lipat, harga tanah sedang naik"
                                } else {
                                    ""
                                }),
                        );
                        self.charge_player(
                            player_id,
                            Creditor::Player {
                                player_id: owner_id,
                            },
                            rent,
                            format!("Sewa {} kepada {owner_name}", tile.name),
                            false,
                        );
                        if let TurnPhase::DebtResolution(debt) = &mut self.phase {
                            debt.is_rent = true;
                        } else {
                            self.players[owner_id].stats.rent_received += rent;
                        }
                        if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                            self.finish_move_phase();
                        }
                    }
                }
            }
        }
    }

    pub fn effective_buy_price(&self, player_id: usize, tile_id: usize) -> i64 {
        let base = self.board[tile_id].purchase_price().unwrap_or(0);
        let disc = self.players[player_id].land_discount_pct;
        if disc > 0 {
            ((base * (100 - disc as i64)) / 100).max(50_000)
        } else {
            base
        }
    }

    pub fn calculate_rent(&self, tile_id: usize, owner_id: usize, dice_total: usize) -> i64 {
        self.calculate_rent_raw(tile_id, owner_id, dice_total, true)
    }

    fn calculate_rent_raw(
        &self,
        tile_id: usize,
        owner_id: usize,
        dice_total: usize,
        apply_boost: bool,
    ) -> i64 {
        let tile = &self.board[tile_id];
        let state = &self.tile_states[tile_id];
        if state.mortgaged {
            return 0;
        }
        let mut rent = match tile.kind {
            TileKind::Property { group, rents, .. } => {
                if state.houses > 0 {
                    rents[state.houses.min(5) as usize]
                } else if self.owns_full_group(owner_id, group) {
                    rents[0] * 2
                } else {
                    rents[0]
                }
            }
            TileKind::Transport { .. } => {
                let count = self
                    .board
                    .iter()
                    .enumerate()
                    .filter(|(idx, t)| {
                        matches!(t.kind, TileKind::Transport { .. })
                            && self.tile_states[*idx].owner == Some(owner_id)
                            && !self.tile_states[*idx].mortgaged
                    })
                    .count();
                match count {
                    1 => 250_000,
                    2 => 500_000,
                    3 => 1_000_000,
                    _ => 2_000_000,
                }
            }
            TileKind::Utility { .. } => {
                let count = self
                    .board
                    .iter()
                    .enumerate()
                    .filter(|(idx, t)| {
                        matches!(t.kind, TileKind::Utility { .. })
                            && self.tile_states[*idx].owner == Some(owner_id)
                            && !self.tile_states[*idx].mortgaged
                    })
                    .count();
                let mult = if count >= 2 { 10 } else { 4 };
                (dice_total.max(2) as i64) * mult * 10_000
            }
            _ => 0,
        };
        if apply_boost && state.double_rent_turns > 0 {
            rent *= 2;
        }
        rent
    }

    pub fn owns_full_group(&self, player_id: usize, group: ColorGroup) -> bool {
        group
            .tiles()
            .iter()
            .all(|&tid| self.tile_states[tid].owner == Some(player_id))
    }

    fn group_has_mortgaged(&self, group: ColorGroup) -> bool {
        group
            .tiles()
            .iter()
            .any(|&tid| self.tile_states[tid].mortgaged)
    }

    fn group_has_buildings(&self, group: ColorGroup) -> bool {
        group
            .tiles()
            .iter()
            .any(|&tid| self.tile_states[tid].houses > 0)
    }

    // ================= SISTEM KARTU PEMUTIHAN & PENGHITAMAN =================
    fn trigger_deck_draw(&mut self, player_id: usize, deck: DeckKind) {
        let Some(card) = self.draw_from_deck(deck) else {
            self.push_log(
                "info",
                format!("Deck {} sedang kosong sementara.", deck.label()),
            );
            self.finish_move_phase();
            return;
        };
        self.apply_card_def(player_id, card);
    }

    pub fn apply_card_def(&mut self, player_id: usize, card: CardDef) {
        let cfg = self.card_config.clone();
        let pname = self.players[player_id].name.clone();
        let log_kind = match card.deck {
            DeckKind::Pemutihan => "pemutihan",
            DeckKind::Penghitaman => "penghitaman",
        };
        let mut result_note = String::new();
        let mut needs_choice: Option<CardChoiceState> = None;
        let mut handled_phase_transition = false;

        match card.effect {
            // ================= 17 PEMUTIHAN =================
            CardEffect::PemutihanPajak => {
                self.players[player_id].tax_waiver_cards += 1;
                result_note = "Kartu disimpan di inventaris. Bisa dipakai saat kena pajak.".into();
            }
            CardEffect::PulangKampung => {
                let old_pos = self.players[player_id].position;
                self.players[player_id].position = START_TILE;
                self.record_move(player_id, old_pos, START_TILE, false);
                self.grant_start_payday(player_id);
                result_note = "Berpindah ke petak Mulai dan menerima gaji Rp 2.000k.".into();
            }
            CardEffect::OrangDalam => {
                // 2 => tetap aktif saat giliran sendiri berikutnya (berkurang 1 di awal giliran berikut -> 1)
                self.players[player_id].orang_dalam_turns = 2;
                result_note = "Bebas sewa aktif untuk properti lawan berikutnya.".into();
            }
            CardEffect::RezekiAnakSoleh => {
                let steps = ((cfg.rezeki_max - cfg.rezeki_min) / cfg.rezeki_step).max(0) as u64;
                let pick = rand::thread_rng().gen_range(0..=steps) as i64;
                let amount = cfg.rezeki_min + pick * cfg.rezeki_step;
                self.players[player_id].cash += amount;
                result_note = format!("Alhamdulillah. Terima {} dari Bank.", format_rp(amount));
            }
            CardEffect::SantunanPemerintah => {
                self.players[player_id].cash += cfg.santunan_pemerintah;
                result_note = format!("Terima {} dari Bank.", format_rp(cfg.santunan_pemerintah));
            }
            CardEffect::WarisanKeluarga => {
                let count = self.owned_tiles_of(player_id).len() as i64;
                let amount = if count > 0 {
                    count * cfg.warisan_per_property
                } else {
                    cfg.warisan_fallback
                };
                self.players[player_id].cash += amount;
                result_note = format!(
                    "Terima {} ({count} properti dimiliki).",
                    format_rp(amount)
                );
            }
            CardEffect::InvestasiBerhasil => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    self.players[player_id].cash += cfg.investasi_fallback;
                    result_note = format!(
                        "Belum memiliki properti, terima dana investasi dasar {} dari Bank.",
                        format_rp(cfg.investasi_fallback)
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu untuk menerima dividen 2× lipat sewanya."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::DiskonBeliTanah => {
                self.players[player_id].land_discount_pct = cfg.diskon_beli_tanah_pct;
                result_note = format!(
                    "Diskon {}% aktif untuk pembelian 1 properti kosong berikutnya.",
                    cfg.diskon_beli_tanah_pct
                );
            }
            CardEffect::RenovasiGratis => {
                let buildable = self.buildable_tiles_of(player_id);
                if buildable.is_empty() {
                    self.players[player_id].free_upgrades =
                        self.players[player_id].free_upgrades.saturating_add(1);
                    result_note =
                        "Belum ada set warna siap bangun, 1× Tiket Renovasi Gratis disimpan di inventaris."
                            .into();
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti yang memenuhi syarat untuk dibangun gratis."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: buildable,
                    });
                }
            }
            CardEffect::HargaTanahNaik => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    self.players[player_id].cash += cfg.harga_tanah_naik_fallback;
                    result_note = format!(
                        "Belum memiliki properti, terima kompensasi pasar {}.",
                        format_rp(cfg.harga_tanah_naik_fallback)
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu agar sewanya naik 2× hingga giliranmu berikutnya."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::GantiRugi => {
                self.players[player_id].cash += cfg.ganti_rugi;
                result_note = format!("Terima kompensasi {} dari Bank.", format_rp(cfg.ganti_rugi));
            }
            CardEffect::GotongRoyong => {
                let total = self.collect_from_all_others(player_id, cfg.gotong_royong_per_player);
                result_note = format!("Total terkumpul {} dari semua pemain lain.", format_rp(total));
            }
            CardEffect::Kenduri => {
                let total = self.collect_from_all_others(player_id, cfg.kenduri_per_player);
                result_note = format!("Total iuran kenduri {} diterima.", format_rp(total));
            }
            CardEffect::SantetOrang => {
                let others: Vec<usize> = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.id != player_id)
                    .map(|p| p.id)
                    .collect();
                if others.is_empty() {
                    result_note = "Tidak ada pemain lawan aktif untuk ditarget.".into();
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 pemain lawan yang akan melewatkan 1 giliran berikutnya."
                            .into(),
                        target_kind: CardTargetKind::Player,
                        valid_targets: others,
                    });
                }
            }
            CardEffect::DanaDesaCair => {
                let count = self.owned_tiles_of(player_id).len() as i64;
                let amount = cfg.dana_desa_base + count * cfg.dana_desa_per_property;
                self.players[player_id].cash += amount;
                result_note = format!(
                    "Terima {} (dasar {} + bonus {count} properti).",
                    format_rp(amount),
                    format_rp(cfg.dana_desa_base)
                );
            }
            CardEffect::BebasPenjara => {
                self.players[player_id].jail_free_cards += 1;
                result_note = "Kartu Bebas Penjara disimpan di inventaris.".into();
            }
            CardEffect::MalaikatPenolong => {
                let jailed: Vec<usize> = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.in_jail)
                    .map(|p| p.id)
                    .collect();
                if jailed.is_empty() {
                    self.players[player_id].cash += cfg.malaikat_penolong_fallback;
                    result_note = format!(
                        "Tidak ada pemain di Penjara, terima hadiah kebaikan {} dari Bank.",
                        format_rp(cfg.malaikat_penolong_fallback)
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 pemain di Penjara untuk dibebaskan secara gratis.".into(),
                        target_kind: CardTargetKind::Player,
                        valid_targets: jailed,
                    });
                }
            }

            // ================= 17 PENGHITAMAN =================
            CardEffect::KenaTilangSimpang5 => {
                result_note = format!(
                    "Bayar denda tilang {} ke Bank.",
                    format_rp(cfg.tilang_simpang_5)
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.tilang_simpang_5,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::BayarOrmas => {
                let count = self.owned_tiles_of(player_id).len() as i64;
                let amount = (count * cfg.ormas_per_property).max(cfg.ormas_min);
                result_note = format!(
                    "Bayar {} ({count} properti) ke Bank.",
                    format_rp(amount)
                );
                self.charge_player(player_id, Creditor::Bank, amount, card.title.clone(), true);
            }
            CardEffect::BayarParkir => {
                result_note = format!("Bayar parkir {} ke Bank.", format_rp(cfg.bayar_parkir));
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.bayar_parkir,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::MemuliakanTamu => {
                self.players[player_id].memuliakan_tamu_active = true;
                result_note =
                    "Tamu berikutnya yang singgah di propertimu akan kamu bayar sebesar sewa normal."
                        .into();
            }
            CardEffect::GempaBumi => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    result_note = format!(
                        "Belum memiliki properti, bayar biaya tanggap darurat {} ke Bank.",
                        format_rp(cfg.gempa_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.gempa_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu yang terdampak Gempa Bumi (turun 1 tingkat, atau kembali ke Bank jika tanah kosong)."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::MatiLampu => {
                self.players[player_id].mati_lampu_turns = cfg.mati_lampu_rounds;
                result_note = format!(
                    "Semua propertimu tidak menghasilkan sewa selama {} putaran penuh.",
                    cfg.mati_lampu_rounds
                );
            }
            CardEffect::PerpanjangSim => {
                result_note = format!(
                    "Bayar biaya perpanjangan SIM {} ke Bank.",
                    format_rp(cfg.perpanjang_sim)
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.perpanjang_sim,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::KenaRazia => {
                let roll = rand::thread_rng().gen_range(1..=6) as i64;
                let fine = roll * cfg.razia_per_die_pip;
                result_note = format!(
                    "Dadu Razia keluar angka {roll}, bayar denda {} ke Bank.",
                    format_rp(fine)
                );
                self.charge_player(player_id, Creditor::Bank, fine, card.title.clone(), true);
            }
            CardEffect::KenaGusur => {
                let built: Vec<usize> = self
                    .owned_tiles_of(player_id)
                    .into_iter()
                    .filter(|&tid| self.tile_states[tid].houses > 0)
                    .collect();
                let candidates = if !built.is_empty() {
                    built
                } else {
                    self.owned_tiles_of(player_id)
                };
                if candidates.is_empty() {
                    result_note = format!(
                        "Belum memiliki properti, bayar biaya relokasi {} ke Bank.",
                        format_rp(cfg.gusur_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.gusur_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu yang Kena Gusur (seluruh bangunan diratakan menjadi tanah kosong)."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: candidates,
                    });
                }
            }
            CardEffect::MenyantuniOrangMiskin => {
                let poorest = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.id != player_id)
                    .min_by_key(|p| (p.cash, p.id))
                    .map(|p| (p.id, p.name.clone()));
                if let Some((pid, target_name)) = poorest {
                    let raw = (self.players[player_id].cash.max(0)
                        * cfg.menyantuni_miskin_pct as i64)
                        / 100;
                    let amount = (raw / 10_000) * 10_000;
                    if amount > 0 {
                        self.players[player_id].cash -= amount;
                        self.players[pid].cash += amount;
                        result_note = format!(
                            "Transfer {}% kas ({}) kepada {target_name}.",
                            cfg.menyantuni_miskin_pct,
                            format_rp(amount)
                        );
                    } else {
                        result_note = "Kas terlalu kecil untuk ditransfer (Rp 0).".into();
                    }
                } else {
                    result_note = "Tidak ada pemain lawan aktif.".into();
                }
            }
            CardEffect::BerkasHilang => {
                self.players[player_id].skip_turns =
                    self.players[player_id].skip_turns.saturating_add(1);
                result_note = format!(
                    "Bayar biaya administrasi {} ke Bank dan lewatkan 1 giliran berikutnya.",
                    format_rp(cfg.berkas_hilang_fee)
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.berkas_hilang_fee,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::PajakMendadak => {
                let total_prop_val: i64 = self
                    .owned_tiles_of(player_id)
                    .into_iter()
                    .map(|tid| self.board[tid].purchase_price().unwrap_or(0))
                    .sum();
                let tax_amt = if total_prop_val > 0 {
                    let raw = (total_prop_val * cfg.pajak_mendadak_pct as i64) / 100;
                    (((raw + 5_000) / 10_000) * 10_000).max(50_000)
                } else {
                    cfg.pajak_mendadak_fallback
                };
                result_note = format!(
                    "Tagihan pajak aset {}% sebesar {}.",
                    cfg.pajak_mendadak_pct,
                    format_rp(tax_amt)
                );
                self.push_log(
                    log_kind,
                    format!(
                        "{pname} menarik kartu {} \"{}\": {result_note}",
                        card.deck.label(),
                        card.title
                    ),
                );
                self.push_moment(
                    Moment::new(card.deck.into(), player_id)
                        .titled(card.title.clone())
                        .text(card.text.clone())
                        .icon(card.icon.clone())
                        .note(result_note),
                );
                self.trigger_tax(player_id, tax_amt, "Pajak Mendadak (Kartu Penghitaman)".into());
                return;
            }
            CardEffect::KebakaranRumah => {
                let built: Vec<usize> = self
                    .owned_tiles_of(player_id)
                    .into_iter()
                    .filter(|&tid| self.tile_states[tid].houses > 0)
                    .collect();
                if built.is_empty() {
                    result_note = format!(
                        "Belum memiliki bangunan rumah/hotel, bayar biaya pemadam {} ke Bank.",
                        format_rp(cfg.kebakaran_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.kebakaran_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti berbangunan milikmu yang terdampak Kebakaran (turun 1 tingkat)."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: built,
                    });
                }
            }
            CardEffect::JalanRusak => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    result_note = format!(
                        "Belum memiliki properti, bayar iuran perbaikan jalan {} ke Bank.",
                        format_rp(cfg.jalan_rusak_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.jalan_rusak_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: format!(
                            "Pilih 1 properti milikmu yang Jalan Rusak (tidak menghasilkan sewa selama {} putaran).",
                            cfg.jalan_rusak_rounds
                        ),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::SalahTransfer => {
                let next_p = self.next_active_player_after(player_id);
                if let Some(nid) = next_p {
                    let next_name = self.players[nid].name.clone();
                    result_note = format!(
                        "Salah transfer {} kepada {next_name}.",
                        format_rp(cfg.salah_transfer_amount)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Player { player_id: nid },
                        cfg.salah_transfer_amount,
                        format!("Salah Transfer kepada {next_name}"),
                        false,
                    );
                } else {
                    result_note = "Tidak ada pemain berikutnya.".into();
                }
            }
            CardEffect::BangkrutMendadak => {
                let raw = (self.players[player_id].cash.max(0)
                    * cfg.bangkrut_mendadak_pct as i64)
                    / 100;
                let fine = (raw / 10_000) * 10_000;
                result_note = format!(
                    "Bayar denda {}% uang tunai ({}) ke Bank.",
                    cfg.bangkrut_mendadak_pct,
                    format_rp(fine)
                );
                if fine > 0 {
                    self.charge_player(player_id, Creditor::Bank, fine, card.title.clone(), true);
                }
            }
            CardEffect::KenaDendaAdministrasi => {
                let mut houses = 0i64;
                let mut hotels = 0i64;
                for st in &self.tile_states {
                    if st.owner == Some(player_id) {
                        if st.houses == 5 {
                            hotels += 1;
                        } else {
                            houses += st.houses as i64;
                        }
                    }
                }
                let fine = if houses > 0 || hotels > 0 {
                    houses * cfg.denda_admin_per_house + hotels * cfg.denda_admin_per_hotel
                } else {
                    cfg.denda_admin_fallback
                };
                result_note = format!(
                    "Bayar denda administrasi {} ({houses} rumah, {hotels} hotel).",
                    format_rp(fine)
                );
                self.charge_player(player_id, Creditor::Bank, fine, card.title.clone(), true);
            }
        }

        if let Some(choice) = needs_choice {
            let prompt_copy = choice.prompt.clone();
            self.push_log(
                log_kind,
                format!(
                    "{pname} menarik kartu {} \"{}\": {prompt_copy}",
                    card.deck.label(),
                    card.title
                ),
            );
            self.phase = TurnPhase::AwaitingCardChoice(choice);
            handled_phase_transition = true;
        } else {
            self.push_log(
                log_kind,
                format!(
                    "{pname} menarik kartu {} \"{}\": {result_note}",
                    card.deck.label(),
                    card.title
                ),
            );
            self.push_moment(
                Moment::new(card.deck.into(), player_id)
                    .titled(card.title)
                    .text(card.text)
                    .icon(card.icon)
                    .note(result_note),
            );
        }

        if !handled_phase_transition && !matches!(self.phase, TurnPhase::DebtResolution(_)) {
            self.finish_move_phase();
        }
    }

    pub fn resolve_card_choice(
        &mut self,
        player_id: usize,
        target_id: usize,
    ) -> Result<(), String> {
        let choice = match &self.phase {
            TurnPhase::AwaitingCardChoice(c) => c.clone(),
            _ => return Err("Tidak ada pilihan target kartu yang aktif.".into()),
        };
        if choice.player_id != player_id {
            return Err("Bukan giliranmu memilih target kartu ini.".into());
        }
        if !choice.valid_targets.contains(&target_id) {
            return Err("Target yang dipilih tidak valid untuk kartu ini.".into());
        }

        let pname = self.players[player_id].name.clone();
        let cfg = self.card_config.clone();
        let log_kind = match choice.deck {
            DeckKind::Pemutihan => "pemutihan",
            DeckKind::Penghitaman => "penghitaman",
        };
        let note: String;

        match choice.effect {
            CardEffect::InvestasiBerhasil => {
                let rent = self.calculate_rent(target_id, player_id, 7).max(100_000);
                let payout = rent * 2;
                self.players[player_id].cash += payout;
                let tname = self.board[target_id].name.clone();
                note = format!(
                    "{pname} memilih {tname} untuk Investasi Berhasil, terima 2× sewa ({}) dari Bank.",
                    format_rp(payout)
                );
            }
            CardEffect::RenovasiGratis => {
                self.tile_states[target_id].houses += 1;
                let tname = self.board[target_id].name.clone();
                let bld = if self.tile_states[target_id].houses == 5 {
                    "Hotel".to_string()
                } else {
                    format!("Rumah ke-{}", self.tile_states[target_id].houses)
                };
                note = format!("{pname} memakai Renovasi Gratis membangun {bld} di {tname}.");
            }
            CardEffect::HargaTanahNaik => {
                self.tile_states[target_id].double_rent_turns = 1;
                let tname = self.board[target_id].name.clone();
                note = format!(
                    "{pname} menaikkan sewa {tname} menjadi 2× lipat hingga giliran berikutnya."
                );
            }
            CardEffect::SantetOrang => {
                self.players[target_id].skip_turns =
                    self.players[target_id].skip_turns.saturating_add(1);
                let tname = self.players[target_id].name.clone();
                note = format!(
                    "{pname} menggunakan Santet Orang kepada {tname}. {tname} melewatkan 1 giliran berikutnya."
                );
            }
            CardEffect::MalaikatPenolong => {
                self.players[target_id].in_jail = false;
                self.players[target_id].jail_turns = 0;
                let tname = self.players[target_id].name.clone();
                note = format!(
                    "{pname} membebaskan {tname} dari Penjara secara gratis."
                );
            }
            CardEffect::GempaBumi => {
                let tname = self.board[target_id].name.clone();
                let h = self.tile_states[target_id].houses;
                if h > 0 {
                    self.tile_states[target_id].houses -= 1;
                    note = format!(
                        "Gempa Bumi menurunkan 1 tingkat bangunan di {tname} milik {pname}."
                    );
                } else {
                    self.tile_states[target_id].owner = None;
                    self.tile_states[target_id].mortgaged = false;
                    self.tile_states[target_id].double_rent_turns = 0;
                    self.tile_states[target_id].broken_road_turns = 0;
                    note = format!(
                        "Gempa Bumi. {tname} (tanah kosong) dikembalikan ke Bank dan kini bebas dibeli pemain lain."
                    );
                }
            }
            CardEffect::KenaGusur => {
                let tname = self.board[target_id].name.clone();
                self.tile_states[target_id].houses = 0;
                note = format!(
                    "Kena Gusur. Seluruh bangunan di {tname} dihapus dan kembali menjadi tanah kosong."
                );
            }
            CardEffect::KebakaranRumah => {
                let tname = self.board[target_id].name.clone();
                let h = self.tile_states[target_id].houses;
                if h > 0 {
                    self.tile_states[target_id].houses -= 1;
                }
                note = format!("Kebakaran Rumah. 1 tingkat bangunan di {tname} hangus terbakar.");
            }
            CardEffect::JalanRusak => {
                let tname = self.board[target_id].name.clone();
                self.tile_states[target_id].broken_road_turns = cfg.jalan_rusak_rounds;
                note = format!(
                    "Jalan Rusak di {tname}. Properti ini tidak menghasilkan sewa selama {} putaran penuh.",
                    cfg.jalan_rusak_rounds
                );
            }
            _ => return Err("Efek kartu ini tidak membutuhkan pemilihan target.".into()),
        }

        self.sync_building_stock();
        self.push_log(log_kind, note.clone());
        self.push_moment(
            Moment::new(choice.deck.into(), player_id)
                .titled(choice.card_title)
                .icon(choice.card_icon)
                .note(note),
        );
        self.finish_move_phase();
        Ok(())
    }

    fn collect_from_all_others(&mut self, receiver_id: usize, per_player: i64) -> i64 {
        let mut collected = 0i64;
        for p in &mut self.players {
            if !p.bankrupt && p.id != receiver_id {
                let paid = p.cash.min(per_player);
                p.cash -= paid;
                collected += paid;
            }
        }
        self.players[receiver_id].cash += collected;
        collected
    }

    fn next_active_player_after(&self, player_id: usize) -> Option<usize> {
        let n = self.players.len();
        for step in 1..n {
            let cand = (player_id + step) % n;
            if !self.players[cand].bankrupt {
                return Some(cand);
            }
        }
        None
    }

    fn charge_player(
        &mut self,
        debtor_id: usize,
        creditor: Creditor,
        amount: i64,
        reason: String,
        feed_bonus_pot: bool,
    ) {
        if amount <= 0 {
            return;
        }
        if self.players[debtor_id].cash >= amount {
            self.players[debtor_id].cash -= amount;
            self.players[debtor_id].stats.paid_out += amount;
            match creditor {
                Creditor::Bank => {
                    if feed_bonus_pot {
                        self.bonus_pot += amount;
                    }
                }
                Creditor::Player { player_id } => {
                    self.players[player_id].cash += amount;
                }
            }
        } else {
            self.phase = TurnPhase::DebtResolution(DebtState {
                debtor_id,
                creditor,
                amount,
                reason,
                feed_bonus_pot,
                resume_steps: None,
                is_rent: false,
            });
        }
    }

    pub fn buy_property(&mut self, player_id: usize) -> Result<(), String> {
        let tile_id = match self.phase {
            TurnPhase::AwaitingBuyDecision { tile_id } => tile_id,
            _ => return Err("Tidak ada properti yang sedang ditawarkan untuk dibeli.".into()),
        };
        if self.current_turn != player_id {
            return Err("Bukan giliran kamu.".into());
        }
        if self.players[player_id].laps_completed == 0 {
            return Err("Selesaikan minimal 1 putaran (gajian di Mulai) sebelum membeli tanah.".into());
        }
        let price = self.effective_buy_price(player_id, tile_id);
        if self.players[player_id].cash < price {
            return Err(format!(
                "Uang tunai tidak cukup (butuh {}). Jika tidak dibeli, tanah wajib dilelang.",
                format_rp(price)
            ));
        }

        let used_discount = self.players[player_id].land_discount_pct;
        self.players[player_id].land_discount_pct = 0;
        self.players[player_id].cash -= price;
        self.tile_states[tile_id].owner = Some(player_id);
        let pname = self.players[player_id].name.clone();
        let tname = self.board[tile_id].name.clone();
        if used_discount > 0 {
            self.push_log(
                "pemutihan",
                format!(
                    "{pname} membeli {tname} dengan diskon {used_discount}% seharga {}.",
                    format_rp(price)
                ),
            );
        } else {
            self.push_log(
                "money",
                format!("{pname} membeli {tname} seharga {}.", format_rp(price)),
            );
        }
        self.announce_ownership(
            player_id,
            &[tile_id],
            Some(
                Moment::new(MomentKind::Buy, player_id)
                    .at(tile_id)
                    .money(-price),
            ),
        );
        self.finish_move_phase();
        Ok(())
    }

    pub fn start_auction(&mut self, player_id: usize) -> Result<(), String> {
        let tile_id = match self.phase {
            TurnPhase::AwaitingBuyDecision { tile_id } => tile_id,
            _ => return Err("Tidak ada properti yang sedang ditawarkan.".into()),
        };
        if self.current_turn != player_id {
            return Err("Bukan giliran kamu.".into());
        }

        let bidders = self.active_bidders_from(player_id);
        let tname = self.board[tile_id].name.clone();
        let price = self.board[tile_id].purchase_price().unwrap_or(0);
        let starting_bid = price.max(MIN_AUCTION_INCREMENT);
        self.push_log(
            "info",
            format!(
                "{tname} tidak dibeli dan wajib dilelang. Penawaran mulai dari {}.",
                format_rp(starting_bid)
            ),
        );
        self.phase = TurnPhase::Auction(AuctionState {
            tile_ids: vec![tile_id],
            label: tname,
            is_bankruptcy_package: false,
            original_value: price,
            starting_bid,
            current_bid: 0,
            highest_bidder: None,
            bidders,
            active_bidder_idx: 0,
            resume_next_turn: false,
        });
        Ok(())
    }

    fn active_bidders_from(&self, start_pid: usize) -> Vec<usize> {
        let mut bidders = Vec::new();
        let n = self.players.len();
        for offset in 0..n {
            let pid = (start_pid + offset) % n;
            if !self.players[pid].bankrupt {
                bidders.push(pid);
            }
        }
        bidders
    }

    fn start_next_pending_bank_auction(&mut self, resume_next_turn: bool) -> bool {
        if self.pending_auctions.is_empty() {
            return false;
        }
        let pkg = self.pending_auctions.remove(0);
        let bidders = self.active_bidders_from((self.current_turn + 1) % self.players.len());
        let names: Vec<String> = pkg
            .tile_ids
            .iter()
            .map(|&tid| self.board[tid].name.clone())
            .collect();
        self.push_log(
            "info",
            format!(
                "Lelang sitaan Bank, diskon 70%: {} ({}). Harga normal {}, mulai dari {}.",
                pkg.label,
                names.join(", "),
                format_rp(pkg.original_value),
                format_rp(pkg.starting_bid)
            ),
        );
        self.phase = TurnPhase::Auction(AuctionState {
            tile_ids: pkg.tile_ids,
            label: pkg.label,
            is_bankruptcy_package: true,
            original_value: pkg.original_value,
            starting_bid: pkg.starting_bid,
            current_bid: 0,
            highest_bidder: None,
            bidders,
            active_bidder_idx: 0,
            resume_next_turn,
        });
        true
    }

    pub fn place_bid(&mut self, player_id: usize, amount: i64) -> Result<(), String> {
        let (tile_ids, label, only_one, resume_next_turn) = {
            let auction = match &mut self.phase {
                TurnPhase::Auction(a) => a,
                _ => return Err("Tidak ada lelang yang sedang berlangsung.".into()),
            };
            if auction.active_bidder() != Some(player_id) {
                return Err("Belum giliran kamu untuk menawar.".into());
            }
            let min_bid = auction.min_next_bid();
            if amount < min_bid {
                return Err(format!("Tawaran minimal {}.", format_rp(min_bid)));
            }
            if self.players[player_id].cash < amount {
                return Err("Uang tunai kamu tidak cukup untuk tawaran ini.".into());
            }

            auction.current_bid = amount;
            auction.highest_bidder = Some(player_id);
            let only_one = auction.bidders.len() == 1;
            if !only_one {
                auction.active_bidder_idx = (auction.active_bidder_idx + 1) % auction.bidders.len();
            }
            (
                auction.tile_ids.clone(),
                auction.label.clone(),
                only_one,
                auction.resume_next_turn,
            )
        };

        let pname = self.players[player_id].name.clone();
        self.push_log(
            "info",
            format!("{pname} menawar {label} sebesar {}.", format_rp(amount)),
        );

        if only_one {
            self.finalize_auction(tile_ids, label, Some((player_id, amount)), resume_next_turn);
        }
        Ok(())
    }

    pub fn pass_auction(&mut self, player_id: usize) -> Result<(), String> {
        let (tile_ids, label, resume_next_turn, result_opt) = {
            let auction = match &mut self.phase {
                TurnPhase::Auction(a) => a,
                _ => return Err("Tidak ada lelang yang sedang berlangsung.".into()),
            };
            if auction.active_bidder() != Some(player_id) {
                return Err("Belum giliran kamu untuk memilih mundur.".into());
            }
            let idx = auction.active_bidder_idx;
            auction.bidders.remove(idx);
            if !auction.bidders.is_empty() {
                auction.active_bidder_idx = idx % auction.bidders.len();
            } else {
                auction.active_bidder_idx = 0;
            }
            let done = if auction.bidders.is_empty() {
                Some(auction.highest_bidder.map(|w| (w, auction.current_bid)))
            } else if auction.bidders.len() == 1
                && auction.highest_bidder == Some(auction.bidders[0])
            {
                Some(Some((auction.bidders[0], auction.current_bid)))
            } else {
                None
            };
            (
                auction.tile_ids.clone(),
                auction.label.clone(),
                auction.resume_next_turn,
                done,
            )
        };

        let pname = self.players[player_id].name.clone();
        self.push_log("info", format!("{pname} mundur dari lelang."));

        if let Some(winner) = result_opt {
            self.finalize_auction(tile_ids, label, winner, resume_next_turn);
        }
        Ok(())
    }

    fn finalize_auction(
        &mut self,
        tile_ids: Vec<usize>,
        label: String,
        winner: Option<(usize, i64)>,
        resume_next_turn: bool,
    ) {
        if let Some((wid, price)) = winner {
            self.players[wid].cash -= price;
            for &tid in &tile_ids {
                self.tile_states[tid].owner = Some(wid);
                self.tile_states[tid].mortgaged = false;
                self.tile_states[tid].houses = 0;
                self.tile_states[tid].double_rent_turns = 0;
                self.tile_states[tid].broken_road_turns = 0;
            }
            let wname = self.players[wid].name.clone();
            self.push_log(
                "money",
                format!(
                    "{wname} memenangkan lelang {label} ({} properti) seharga {}.",
                    tile_ids.len(),
                    format_rp(price)
                ),
            );
            self.announce_ownership(
                wid,
                &tile_ids,
                Some(
                    Moment::new(MomentKind::Auction, wid)
                        .at(tile_ids[0])
                        .money(-price)
                        .titled(label),
                ),
            );
        } else {
            self.push_log(
                "info",
                format!("Tidak ada penawar untuk {label}. Properti tetap milik Bank."),
            );
        }

        if self.start_next_pending_bank_auction(resume_next_turn) {
            return;
        }
        if resume_next_turn {
            self.advance_to_next_player();
        } else {
            self.finish_move_phase();
        }
    }

    pub fn build_house(&mut self, player_id: usize, tile_id: usize) -> Result<(), String> {
        self.ensure_can_build(player_id)?;
        let (group, house_cost) = match self.board.get(tile_id).map(|t| &t.kind) {
            Some(TileKind::Property {
                group, house_cost, ..
            }) => (*group, *house_cost),
            _ => return Err("Hanya properti kawasan berwarna yang dapat dibangun rumah/hotel.".into()),
        };

        if !self.owns_full_group(player_id, group) {
            return Err("Kamu harus memiliki seluruh kawasan dalam 1 warna yang sama sebelum membangun.".into());
        }
        if self.group_has_mortgaged(group) {
            return Err("Tidak bisa membangun saat ada properti di grup warna ini yang sedang digadai.".into());
        }
        let current_houses = self.tile_states[tile_id].houses;
        if current_houses >= 5 {
            return Err("Kawasan ini sudah memiliki Hotel (tingkat maksimal).".into());
        }
        let min_in_group = group
            .tiles()
            .iter()
            .map(|&tid| self.tile_states[tid].houses)
            .min()
            .unwrap_or(0);
        if current_houses > min_in_group {
            return Err(
                "Pembangunan harus merata. Bangun dulu di kawasan lain dalam warna yang sama."
                    .into(),
            );
        }

        let using_free_ticket = self.players[player_id].free_upgrades > 0;
        if !using_free_ticket && self.players[player_id].cash < house_cost {
            return Err(format!(
                "Uang tunai tidak cukup (butuh {}).",
                format_rp(house_cost)
            ));
        }

        if current_houses == 4 {
            if self.hotels_remaining == 0 {
                return Err("Stok Hotel di Bank sedang habis.".into());
            }
        } else if self.houses_remaining == 0 {
            return Err("Stok Rumah di Bank sedang habis.".into());
        }

        if using_free_ticket {
            self.players[player_id].free_upgrades -= 1;
        } else {
            self.players[player_id].cash -= house_cost;
        }
        self.tile_states[tile_id].houses += 1;
        self.sync_building_stock();

        let pname = self.players[player_id].name.clone();
        let tname = self.board[tile_id].name.clone();
        let building = if self.tile_states[tile_id].houses == 5 {
            self.push_moment(Moment::new(MomentKind::Hotel, player_id).at(tile_id));
            "Hotel".to_string()
        } else {
            format!("Rumah ke-{}", self.tile_states[tile_id].houses)
        };
        if using_free_ticket {
            self.push_log(
                "bonus",
                format!("{pname} membangun {building} di {tname} secara gratis."),
            );
        } else {
            self.push_log(
                "money",
                format!(
                    "{pname} membangun {building} di {tname} ({}).",
                    format_rp(house_cost)
                ),
            );
        }
        Ok(())
    }

    pub fn sell_house(&mut self, player_id: usize, tile_id: usize) -> Result<(), String> {
        self.ensure_can_manage_assets(player_id)?;
        let (group, house_cost) = match self.board.get(tile_id).map(|t| &t.kind) {
            Some(TileKind::Property {
                group, house_cost, ..
            }) => (*group, *house_cost),
            _ => return Err("Petak ini bukan properti bangunan.".into()),
        };
        if self.tile_states[tile_id].owner != Some(player_id) {
            return Err("Kamu bukan pemilik properti ini.".into());
        }
        let current_houses = self.tile_states[tile_id].houses;
        if current_houses == 0 {
            return Err("Tidak ada bangunan di properti ini.".into());
        }
        let max_in_group = group
            .tiles()
            .iter()
            .map(|&tid| self.tile_states[tid].houses)
            .max()
            .unwrap_or(0);
        if current_houses < max_in_group {
            return Err(
                "Penjualan bangunan harus merata dari kawasan yang bangunannya paling banyak."
                    .into(),
            );
        }

        let refund = house_cost / 2;
        self.tile_states[tile_id].houses -= 1;
        self.sync_building_stock();
        self.players[player_id].cash += refund;
        let pname = self.players[player_id].name.clone();
        let tname = self.board[tile_id].name.clone();
        self.push_log(
            "money",
            format!(
                "{pname} menjual 1 bangunan di {tname} dan menerima {}.",
                format_rp(refund)
            ),
        );
        Ok(())
    }

    pub fn mortgage_property(&mut self, player_id: usize, tile_id: usize) -> Result<(), String> {
        self.ensure_can_manage_assets(player_id)?;
        let tile = self
            .board
            .get(tile_id)
            .ok_or_else(|| "Petak tidak valid.".to_string())?;
        let mortgage = tile
            .mortgage_value()
            .ok_or_else(|| "Petak ini tidak bisa digadaikan.".to_string())?;
        if self.tile_states[tile_id].owner != Some(player_id) {
            return Err("Kamu bukan pemilik properti ini.".into());
        }
        if self.tile_states[tile_id].mortgaged {
            return Err("Properti ini sudah dalam status gadai.".into());
        }
        if let Some(group) = tile.color_group() {
            if self.group_has_buildings(group) {
                return Err(
                    "Jual seluruh rumah/hotel di grup warna ini sebelum menggadaikan.".into(),
                );
            }
        }
        self.tile_states[tile_id].mortgaged = true;
        self.players[player_id].cash += mortgage;
        let pname = self.players[player_id].name.clone();
        let tname = tile.name.clone();
        self.push_log(
            "money",
            format!(
                "{pname} menggadaikan {tname} dan menerima {}.",
                format_rp(mortgage)
            ),
        );
        Ok(())
    }

    pub fn unmortgage_property(&mut self, player_id: usize, tile_id: usize) -> Result<(), String> {
        self.ensure_can_manage_assets(player_id)?;
        // Menggadai/menjual saat lelang boleh (menambah kas), menebus tidak: uangnya bisa sudah ditawarkan.
        self.ensure_assets_unlocked()?;
        let tile = self
            .board
            .get(tile_id)
            .ok_or_else(|| "Petak tidak valid.".to_string())?;
        let cost = tile
            .unmortgage_cost()
            .ok_or_else(|| "Petak ini tidak bisa ditebus.".to_string())?;
        if self.tile_states[tile_id].owner != Some(player_id) {
            return Err("Kamu bukan pemilik properti ini.".into());
        }
        if !self.tile_states[tile_id].mortgaged {
            return Err("Properti ini tidak sedang digadaikan.".into());
        }
        if self.players[player_id].cash < cost {
            return Err(format!(
                "Uang tunai tidak cukup untuk menebus ({}).",
                format_rp(cost)
            ));
        }
        self.players[player_id].cash -= cost;
        self.tile_states[tile_id].mortgaged = false;
        let pname = self.players[player_id].name.clone();
        let tname = tile.name.clone();
        self.push_log(
            "money",
            format!("{pname} menebus gadai {tname} seharga {}.", format_rp(cost)),
        );
        Ok(())
    }

    pub fn pay_debt(&mut self, player_id: usize) -> Result<(), String> {
        let debt = match &self.phase {
            TurnPhase::DebtResolution(d) => d.clone(),
            _ => return Err("Tidak ada utang yang perlu diselesaikan.".into()),
        };
        if debt.debtor_id != player_id {
            return Err("Utang ini bukan milikmu.".into());
        }
        if self.players[player_id].cash < debt.amount {
            return Err(format!(
                "Uang tunai belum cukup (butuh {}, saat ini {}). Jual bangunan, gadai properti, atau lakukan trade.",
                format_rp(debt.amount),
                format_rp(self.players[player_id].cash)
            ));
        }

        self.players[player_id].cash -= debt.amount;
        self.players[player_id].stats.paid_out += debt.amount;
        match debt.creditor {
            Creditor::Bank => {
                if debt.feed_bonus_pot {
                    self.bonus_pot += debt.amount;
                }
            }
            Creditor::Player { player_id: cid } => {
                self.players[cid].cash += debt.amount;
                if debt.is_rent {
                    self.players[cid].stats.rent_received += debt.amount;
                }
            }
        }

        let pname = self.players[player_id].name.clone();
        self.push_log(
            "money",
            format!(
                "{pname} melunasi kewajiban {} ({}).",
                format_rp(debt.amount),
                debt.reason
            ),
        );
        match debt.resume_steps {
            Some(steps) => self.advance_player_steps(player_id, steps, steps),
            None => self.finish_move_phase(),
        }
        Ok(())
    }

    pub fn declare_bankruptcy(&mut self, player_id: usize) -> Result<(), String> {
        let debt = match &self.phase {
            TurnPhase::DebtResolution(d) => d.clone(),
            _ => {
                return Err(
                    "Kamu hanya dapat menyatakan bangkrut saat tidak sanggup melunasi utang."
                        .into(),
                )
            }
        };
        if debt.debtor_id != player_id {
            return Err("Hanya pemain yang berutang yang bisa menyatakan bangkrut.".into());
        }

        let remaining_cash = self.players[player_id].cash.max(0);
        if let Creditor::Player { player_id: cid } = debt.creditor {
            self.players[cid].cash += remaining_cash;
            if debt.is_rent {
                self.players[cid].stats.rent_received += remaining_cash;
            }
        }
        self.players[player_id].stats.paid_out += remaining_cash;

        // Kembalikan keep cards ke discard deck
        for _ in 0..self.players[player_id].jail_free_cards {
            self.return_keep_card_to_discard(CardEffect::BebasPenjara);
        }
        for _ in 0..self.players[player_id].tax_waiver_cards {
            self.return_keep_card_to_discard(CardEffect::PemutihanPajak);
        }

        let mut rows: [Vec<usize>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut row_labels: [&str; 4] = ["", "", "", ""];
        for tid in 0..BOARD_SIZE {
            if self.tile_states[tid].owner == Some(player_id) {
                self.tile_states[tid].owner = None;
                self.tile_states[tid].mortgaged = false;
                self.tile_states[tid].houses = 0;
                self.tile_states[tid].double_rent_turns = 0;
                self.tile_states[tid].broken_road_turns = 0;

                if let Some((r_idx, r_label)) = board_row_for_tile(tid) {
                    rows[r_idx].push(tid);
                    row_labels[r_idx] = r_label;
                }
            }
        }

        self.sync_building_stock();
        self.players[player_id].cash = 0;
        self.players[player_id].jail_free_cards = 0;
        self.players[player_id].tax_waiver_cards = 0;
        self.players[player_id].free_upgrades = 0;
        self.players[player_id].bankrupt = true;
        self.bankruptcies.push((player_id, self.round_number));
        self.push_moment(Moment::new(MomentKind::Bankrupt, player_id));

        let pname = self.players[player_id].name.clone();
        self.push_log(
            "jail",
            format!(
                "{pname} bangkrut. Seluruh aset properti disita oleh Bank untuk dilelang paket sebaris (diskon 70%)."
            ),
        );

        for t in &mut self.trades {
            if t.status == TradeStatus::Pending
                && (t.from_player == player_id || t.to_player == player_id)
            {
                t.status = TradeStatus::Cancelled;
            }
        }

        let was_current_turn = player_id == self.current_turn;
        if was_current_turn {
            self.pending_extra_roll = false;
            self.doubles_count = 0;
        }

        let alive: Vec<usize> = self
            .players
            .iter()
            .filter(|p| !p.bankrupt)
            .map(|p| p.id)
            .collect();

        if alive.len() == 1 {
            let wid = alive[0];
            let wname = self.players[wid].name.clone();
            self.pending_auctions.clear();
            self.phase = TurnPhase::Finished {
                winner_id: wid,
                reason: FinishReason::LastStanding,
            };
            self.push_log(
                "win",
                format!("{wname} memenangkan Monopoli Banda Aceh karena semua lawan bangkrut."),
            );
            self.record_worth();
            self.write_summary();
            return Ok(());
        }

        for r_idx in 0..4 {
            if rows[r_idx].is_empty() {
                continue;
            }
            let original_value: i64 = rows[r_idx]
                .iter()
                .map(|&tid| self.board[tid].purchase_price().unwrap_or(0))
                .sum();
            let raw_30 = (original_value * 30) / 100;
            let rounded = ((raw_30 + 25_000) / 50_000) * 50_000;
            let starting_bid = rounded.max(MIN_AUCTION_INCREMENT);

            self.pending_auctions.push(PendingBankAuction {
                label: format!("Paket {}", row_labels[r_idx]),
                tile_ids: rows[r_idx].clone(),
                original_value,
                starting_bid,
            });
        }

        if !self.start_next_pending_bank_auction(was_current_turn) {
            if was_current_turn {
                self.advance_to_next_player();
            } else {
                self.finish_move_phase();
            }
        }
        Ok(())
    }

    pub fn end_turn(&mut self, player_id: usize) -> Result<(), String> {
        if !matches!(self.phase, TurnPhase::AwaitingEndTurn) {
            return Err("Belum bisa mengakhiri giliran pada fase ini.".into());
        }
        if self.current_turn != player_id {
            return Err("Bukan giliran kamu.".into());
        }
        self.advance_to_next_player();
        Ok(())
    }

    fn tick_player_turn_effects(&mut self, pid: usize) {
        self.players[pid].mati_lampu_turns = self.players[pid].mati_lampu_turns.saturating_sub(1);
        self.players[pid].orang_dalam_turns = self.players[pid].orang_dalam_turns.saturating_sub(1);
        for st in &mut self.tile_states {
            if st.owner == Some(pid) {
                st.double_rent_turns = st.double_rent_turns.saturating_sub(1);
                st.broken_road_turns = st.broken_road_turns.saturating_sub(1);
            }
        }
    }

    fn advance_to_next_player(&mut self) {
        let mut cur = self.current_turn;
        // Selalu berhenti: setiap pemain yang dilewati mengurangi `skip_turns` miliknya.
        while let Some(cand) = self.next_active_player_after(cur) {
            if cand <= cur {
                self.record_worth();
                self.round_number += 1;
                if self.round_limit.is_some_and(|limit| self.round_number > limit) {
                    self.finish_by_round_limit();
                    return;
                }
            }
            cur = cand;
            self.tick_player_turn_effects(cand);

            if self.players[cand].skip_turns > 0 {
                self.players[cand].skip_turns -= 1;
                let cname = self.players[cand].name.clone();
                self.push_log(
                    "penghitaman",
                    format!("Giliran {cname} dilewati akibat efek kartu."),
                );
                continue;
            }

            self.current_turn = cand;
            self.doubles_count = 0;
            self.pending_extra_roll = false;
            self.turn_number += 1;
            self.phase = TurnPhase::AwaitingRoll;
            let cname = self.players[cand].name.clone();
            self.push_log("info", format!("Giliran {cname}."));
            return;
        }
    }

    fn finish_by_round_limit(&mut self) {
        let Some(winner_id) = self.ranking().first().map(|entry| entry.player_id) else {
            return;
        };
        let limit = self.round_limit.unwrap_or(self.round_number);
        self.round_number = limit;
        self.phase = TurnPhase::Finished {
            winner_id,
            reason: FinishReason::RoundLimit,
        };
        let text = format!(
            "Ronde {limit} selesai. {} menang dengan kekayaan bersih {}.",
            self.players[winner_id].name,
            format_rp(self.net_worth(winner_id))
        );
        self.push_log("win", text);
        self.write_summary();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn propose_trade(
        &mut self,
        from_player: usize,
        to_player: usize,
        offer_cash: i64,
        offer_tiles: Vec<usize>,
        offer_jail_cards: u8,
        request_cash: i64,
        request_tiles: Vec<usize>,
        request_jail_cards: u8,
    ) -> Result<u64, String> {
        if matches!(self.phase, TurnPhase::Lobby | TurnPhase::Finished { .. }) {
            return Err("Trade hanya bisa dilakukan saat permainan berlangsung.".into());
        }
        if from_player == to_player {
            return Err("Tidak bisa melakukan trade dengan diri sendiri.".into());
        }
        if to_player >= self.players.len()
            || self.players[from_player].bankrupt
            || self.players[to_player].bankrupt
        {
            return Err("Pemain tujuan trade tidak valid atau sudah bangkrut.".into());
        }
        if offer_cash < 0 || request_cash < 0 {
            return Err("Nominal uang trade tidak boleh negatif.".into());
        }
        let offer_empty = offer_cash == 0 && offer_tiles.is_empty() && offer_jail_cards == 0;
        let request_empty = request_cash == 0 && request_tiles.is_empty() && request_jail_cards == 0;
        if offer_empty || request_empty {
            return Err(
                "Kedua sisi penawaran harus menyertakan minimal 1 properti, kartu, atau uang tunai."
                    .into(),
            );
        }

        let pending = self
            .trades
            .iter()
            .filter(|t| t.status == TradeStatus::Pending && t.from_player == from_player)
            .count();
        if pending >= MAX_PENDING_TRADES_PER_PLAYER {
            return Err(format!(
                "Maksimal {MAX_PENDING_TRADES_PER_PLAYER} penawaran trade aktif. Batalkan salah satu dulu."
            ));
        }

        self.validate_trade_side(from_player, offer_cash, &offer_tiles, offer_jail_cards)?;
        self.validate_trade_side(to_player, request_cash, &request_tiles, request_jail_cards)?;
        self.prune_closed_trades();

        let id = self.next_trade_id;
        self.next_trade_id += 1;
        let offer = TradeOffer {
            id,
            from_player,
            to_player,
            offer_cash,
            offer_tiles,
            offer_jail_cards,
            request_cash,
            request_tiles,
            request_jail_cards,
            status: TradeStatus::Pending,
        };
        self.trades.push(offer);
        let fname = self.players[from_player].name.clone();
        let tname = self.players[to_player].name.clone();
        self.push_log(
            "trade",
            format!("{fname} mengirim penawaran trade #{id} kepada {tname}."),
        );
        Ok(id)
    }

    /// Mengirim tawar balik yang menggantikan tawaran lama secara atomik.
    /// Jika validasi tawaran baru gagal, tawaran lama tetap berstatus `Pending`.
    #[allow(clippy::too_many_arguments)]
    pub fn counter_trade(
        &mut self,
        replaces_trade_id: u64,
        from_player: usize,
        to_player: usize,
        offer_cash: i64,
        offer_tiles: Vec<usize>,
        offer_jail_cards: u8,
        request_cash: i64,
        request_tiles: Vec<usize>,
        request_jail_cards: u8,
    ) -> Result<u64, String> {
        let valid_old = self.trades.iter().any(|t| {
            t.id == replaces_trade_id
                && t.status == TradeStatus::Pending
                && t.to_player == from_player
                && t.from_player == to_player
        });
        if !valid_old {
            return Err("Penawaran lama sudah tidak aktif.".into());
        }
        let new_id = self.propose_trade(
            from_player,
            to_player,
            offer_cash,
            offer_tiles,
            offer_jail_cards,
            request_cash,
            request_tiles,
            request_jail_cards,
        )?;
        if let Some(old) = self.trades.iter_mut().find(|t| t.id == replaces_trade_id) {
            old.status = TradeStatus::Rejected;
        }
        let fname = self.players[from_player].name.clone();
        let tname = self.players[to_player].name.clone();
        if let Some(last) = self.logs.last_mut() {
            last.text = format!(
                "{fname} mengirim tawar balik #{new_id} kepada {tname} (menggantikan #{replaces_trade_id})."
            );
        }
        Ok(new_id)
    }

    fn prune_closed_trades(&mut self) {
        let closed = self
            .trades
            .iter()
            .filter(|t| t.status != TradeStatus::Pending)
            .count();
        let mut excess = closed.saturating_sub(MAX_CLOSED_TRADES);
        self.trades.retain(|t| {
            let drop = excess > 0 && t.status != TradeStatus::Pending;
            excess -= usize::from(drop);
            !drop
        });
    }

    /// Pemain yang keputusannya sedang ditunggu, jika ada.
    pub fn waiting_on(&self) -> Option<usize> {
        match &self.phase {
            TurnPhase::Lobby | TurnPhase::Finished { .. } => None,
            TurnPhase::AwaitingTaxDecision(t) => Some(t.player_id),
            TurnPhase::AwaitingCardChoice(c) => Some(c.player_id),
            TurnPhase::Auction(a) => a.active_bidder(),
            TurnPhase::DebtResolution(d) => Some(d.debtor_id),
            TurnPhase::AwaitingRoll
            | TurnPhase::AwaitingBuyDecision { .. }
            | TurnPhase::AwaitingEndTurn => Some(self.current_turn),
        }
    }

    /// Kepemilikan & uang tunai tidak boleh berubah selagi ada tawaran lelang yang mengikat
    /// atau daftar target kartu yang sudah dihitung dari kondisi papan saat ini.
    pub fn assets_locked(&self) -> bool {
        matches!(
            self.phase,
            TurnPhase::Auction(_) | TurnPhase::AwaitingCardChoice(_)
        )
    }

    fn ensure_assets_unlocked(&self) -> Result<(), String> {
        if self.assets_locked() {
            return Err("Tunggu lelang / pilihan kartu selesai dulu ya.".into());
        }
        Ok(())
    }

    fn validate_trade_side(
        &self,
        pid: usize,
        cash: i64,
        tiles: &[usize],
        jail_cards: u8,
    ) -> Result<(), String> {
        let p = &self.players[pid];
        if p.cash < cash {
            return Err(format!("Uang tunai {} tidak cukup untuk trade.", p.name));
        }
        if p.jail_free_cards < jail_cards {
            return Err(format!(
                "{} tidak memiliki cukup Kartu Bebas Penjara.",
                p.name
            ));
        }
        for &tid in tiles {
            if tid >= BOARD_SIZE || self.tile_states[tid].owner != Some(pid) {
                return Err(format!("Properti #{tid} bukan milik {}.", p.name));
            }
            if let Some(group) = self.board[tid].color_group() {
                if self.group_has_buildings(group) {
                    return Err(format!(
                        "Jual dulu rumah/hotel di grup warna {} sebelum menukar propertinya.",
                        group.label()
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn respond_trade(
        &mut self,
        player_id: usize,
        trade_id: u64,
        accept: bool,
    ) -> Result<(), String> {
        if matches!(self.phase, TurnPhase::Finished { .. }) {
            return Err("Permainan sudah selesai.".into());
        }
        let idx = self
            .trades
            .iter()
            .position(|t| t.id == trade_id)
            .ok_or_else(|| "Penawaran trade tidak ditemukan.".to_string())?;
        let trade = self.trades[idx].clone();
        if trade.status != TradeStatus::Pending {
            return Err("Penawaran trade ini sudah tidak aktif.".into());
        }

        if !accept && trade.from_player == player_id {
            self.trades[idx].status = TradeStatus::Cancelled;
            let fname = self.players[player_id].name.clone();
            self.push_log("trade", format!("{fname} membatalkan trade #{trade_id}."));
            return Ok(());
        }

        if trade.to_player != player_id {
            return Err("Hanya penerima trade yang dapat menerima/menolak penawaran ini.".into());
        }

        if !accept {
            self.trades[idx].status = TradeStatus::Rejected;
            let tname = self.players[player_id].name.clone();
            self.push_log("trade", format!("{tname} menolak trade #{trade_id}."));
            return Ok(());
        }

        self.ensure_assets_unlocked()?;
        self.validate_trade_side(
            trade.from_player,
            trade.offer_cash,
            &trade.offer_tiles,
            trade.offer_jail_cards,
        )?;
        self.validate_trade_side(
            trade.to_player,
            trade.request_cash,
            &trade.request_tiles,
            trade.request_jail_cards,
        )?;

        self.players[trade.from_player].cash -= trade.offer_cash;
        self.players[trade.to_player].cash += trade.offer_cash;
        self.players[trade.to_player].cash -= trade.request_cash;
        self.players[trade.from_player].cash += trade.request_cash;

        self.players[trade.from_player].jail_free_cards -= trade.offer_jail_cards;
        self.players[trade.to_player].jail_free_cards += trade.offer_jail_cards;
        self.players[trade.to_player].jail_free_cards -= trade.request_jail_cards;
        self.players[trade.from_player].jail_free_cards += trade.request_jail_cards;

        for tid in &trade.offer_tiles {
            self.tile_states[*tid].owner = Some(trade.to_player);
        }
        for tid in &trade.request_tiles {
            self.tile_states[*tid].owner = Some(trade.from_player);
        }

        self.trades[idx].status = TradeStatus::Accepted;
        let fname = self.players[trade.from_player].name.clone();
        let tname = self.players[trade.to_player].name.clone();
        self.push_log(
            "trade",
            format!("Trade {fname} dan {tname} disepakati."),
        );
        for pid in [trade.from_player, trade.to_player] {
            self.players[pid].stats.trades += 1;
        }
        self.push_moment(
            Moment::new(MomentKind::Trade, trade.from_player).with(trade.to_player),
        );
        self.announce_ownership(trade.to_player, &trade.offer_tiles, None);
        self.announce_ownership(trade.from_player, &trade.request_tiles, None);
        Ok(())
    }

    fn ensure_can_build(&self, player_id: usize) -> Result<(), String> {
        if player_id >= self.players.len() || self.players[player_id].bankrupt {
            return Err("Pemain tidak aktif.".into());
        }
        if self.players[player_id].in_jail {
            return Err("Tidak bisa upgrade rumah/hotel saat sedang berada di Penjara.".into());
        }
        match &self.phase {
            TurnPhase::AwaitingRoll
            | TurnPhase::AwaitingBuyDecision { .. }
            | TurnPhase::AwaitingEndTurn
                if self.current_turn == player_id =>
            {
                Ok(())
            }
            _ => Err("Upgrade rumah/hotel hanya dapat dilakukan saat giliranmu.".into()),
        }
    }

    fn ensure_can_manage_assets(&self, player_id: usize) -> Result<(), String> {
        if player_id >= self.players.len() || self.players[player_id].bankrupt {
            return Err("Pemain tidak aktif.".into());
        }
        match &self.phase {
            TurnPhase::AwaitingCardChoice(_) => {
                Err("Pilih target kartu dulu sebelum mengatur aset.".into())
            }
            TurnPhase::Lobby | TurnPhase::Finished { .. } => {
                Err("Permainan tidak sedang aktif.".into())
            }
            TurnPhase::DebtResolution(d) if d.debtor_id == player_id => Ok(()),
            _ if self.current_turn == player_id => Ok(()),
            _ => Err(
                "Manajemen aset hanya bisa dilakukan saat giliranmu atau saat melunasi utang."
                    .into(),
            ),
        }
    }

    pub fn net_worth(&self, player_id: usize) -> i64 {
        let p = &self.players[player_id];
        if p.bankrupt {
            return 0;
        }
        let mut total = p.cash;
        for (tid, st) in self.tile_states.iter().enumerate() {
            if st.owner == Some(player_id) {
                if st.mortgaged {
                    total += self.board[tid].mortgage_value().unwrap_or(0);
                } else {
                    total += self.board[tid].purchase_price().unwrap_or(0);
                }
                if let TileKind::Property { house_cost, .. } = self.board[tid].kind {
                    total += (st.houses as i64) * house_cost;
                }
            }
        }
        total
    }
}

pub fn format_rp(amount: i64) -> String {
    if amount == 0 {
        return "0".into();
    }
    let neg = amount < 0;
    let abs = amount.abs();
    let (val, suffix) = if abs >= 1_000 {
        (abs / 1_000, "k")
    } else {
        (abs, "")
    };
    let s = val.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if neg {
        format!("-{formatted}{suffix}")
    } else {
        format!("{formatted}{suffix}")
    }
}

pub(crate) fn sanitize_name(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    trimmed.chars().take(20).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{BONUS_TILE, SABANG_FERRY_TICKET, SABANG_TILE};

    fn setup_players(count: usize) -> GameState {
        let mut g = GameState::new_lobby("Rafi".into(), 6);
        g.card_config.tukang_parkir_chance_pct = 0; // deterministik untuk test non-parkir
        for i in 1..count {
            g.add_player(format!("Pemain{}", i + 1), false).unwrap();
        }
        g.start_game(0).unwrap();
        g
    }

    fn find_card(deck: DeckKind, effect: CardEffect) -> CardDef {
        let list = match deck {
            DeckKind::Pemutihan => pemutihan_cards(),
            DeckKind::Penghitaman => penghitaman_cards(),
        };
        list.into_iter().find(|c| c.effect == effect).unwrap()
    }

    #[test]
    fn decks_have_17_cards_each_no_repeat_until_exhausted_and_keep_cards_stay_out() {
        let mut g = setup_players(2);
        assert_eq!(g.pemutihan_draw.len(), 17);
        assert_eq!(g.penghitaman_draw.len(), 17);

        let mut seen = std::collections::HashSet::new();
        for _ in 0..17 {
            let c = g.draw_from_deck(DeckKind::Pemutihan).unwrap();
            assert!(seen.insert(c.id), "Kartu tidak boleh muncul ulang sebelum deck habis");
        }
        assert_eq!(g.pemutihan_draw.len(), 0);
        // 2 keep cards disimpan di held_keep_cards, 15 di discard
        assert_eq!(g.held_keep_cards.len(), 2);
        assert_eq!(g.pemutihan_discard.len(), 15);

        // Ambil kartu ke-18 -> reshuffle hanya 15 kartu non-keep!
        let next = g.draw_from_deck(DeckKind::Pemutihan).unwrap();
        assert!(!next.keep_card);
        assert_eq!(g.pemutihan_draw.len(), 14);
    }

    #[test]
    fn pemutihan_pajak_cancels_tax_and_returns_card_to_discard() {
        let mut g = setup_players(2);
        let card = find_card(DeckKind::Pemutihan, CardEffect::PemutihanPajak);
        g.held_keep_cards.push(card.clone());
        g.apply_card_def(0, card);
        assert_eq!(g.players[0].tax_waiver_cards, 1);

        // Mendarat di Pajak Daerah (tile 4) -> masuk AwaitingTaxDecision
        g.players[0].position = 1;
        g.phase = TurnPhase::AwaitingRoll;
        let cash_before = g.players[0].cash;
        g.roll_dice_with_values(0, 1, 2).unwrap();
        assert!(matches!(g.phase, TurnPhase::AwaitingTaxDecision(_)));

        // Pakai kartu pemutihan pajak -> bebas bayar & kartu kembali ke discard
        g.respond_tax(0, true).unwrap();
        assert_eq!(g.players[0].cash, cash_before);
        assert_eq!(g.players[0].tax_waiver_cards, 0);
        assert!(g
            .pemutihan_discard
            .iter()
            .any(|c| c.effect == CardEffect::PemutihanPajak));
    }

    #[test]
    fn orang_dalam_and_diskon_beli_tanah_and_santet_work() {
        let mut g = setup_players(2);
        // Diskon 50% beli tanah
        g.players[0].laps_completed = 1;
        g.apply_card_def(0, find_card(DeckKind::Pemutihan, CardEffect::DiskonBeliTanah));
        assert_eq!(g.players[0].land_discount_pct, 50);
        g.phase = TurnPhase::AwaitingBuyDecision { tile_id: 39 }; // Kuta Raja 4.000.000 -> 2.000.000
        let cash_before = g.players[0].cash;
        g.buy_property(0).unwrap();
        assert_eq!(g.players[0].cash, cash_before - 2_000_000);
        assert_eq!(g.players[0].land_discount_pct, 0);

        // Santet Orang -> target P1 melewati giliran berikutnya
        g.apply_card_def(0, find_card(DeckKind::Pemutihan, CardEffect::SantetOrang));
        assert!(matches!(g.phase, TurnPhase::AwaitingCardChoice(_)));
        g.resolve_card_choice(0, 1).unwrap();
        assert_eq!(g.players[1].skip_turns, 1);
        g.end_turn(0).unwrap();
        // P1 dilewati -> giliran langsung kembali ke P0!
        assert_eq!(g.current_turn, 0);
        assert_eq!(g.players[1].skip_turns, 0);
    }

    #[test]
    fn penghitaman_memuliakan_tamu_gempa_and_jalan_rusak_work() {
        let mut g = setup_players(2);
        // P1 punya Alue Naga (tile 3, sewa dasar 40.000) + aktifkan Memuliakan Tamu
        g.tile_states[3].owner = Some(1);
        g.players[1].memuliakan_tamu_active = true;

        let p0_before = g.players[0].cash;
        let p1_before = g.players[1].cash;
        g.players[0].position = 0;
        g.roll_dice_with_values(0, 1, 2).unwrap(); // P0 mendarat di Alue Naga (3)
        // P1 justru membayar P0 sebesar 40.000!
        assert_eq!(g.players[0].cash, p0_before + 40_000);
        assert_eq!(g.players[1].cash, p1_before - 40_000);
        assert!(!g.players[1].memuliakan_tamu_active);

        // Gempa Bumi pada tanah kosong milik P0 -> kembali ke Bank
        g.tile_states[1].owner = Some(0);
        g.apply_card_def(0, find_card(DeckKind::Penghitaman, CardEffect::GempaBumi));
        g.resolve_card_choice(0, 1).unwrap();
        assert_eq!(g.tile_states[1].owner, None);

        // Jalan Rusak 2 putaran pada Kuta Raja milik P1 -> P0 mendarat bebas sewa
        g.tile_states[39].owner = Some(1);
        g.tile_states[39].broken_road_turns = 2;
        g.players[0].position = 36;
        g.phase = TurnPhase::AwaitingRoll;
        let p0_cash = g.players[0].cash;
        g.roll_dice_with_values(0, 1, 2).unwrap(); // mendarat di 39
        assert_eq!(g.players[0].cash, p0_cash);
    }

    #[test]
    fn first_lap_sabang_bonus_jail_and_bankruptcy_package_rules_still_pass() {
        let mut g = setup_players(3);
        // Putaran 1: tidak boleh beli tanah
        g.roll_dice_with_values(0, 1, 2).unwrap();
        assert_eq!(g.players[0].laps_completed, 0);
        assert!(matches!(g.phase, TurnPhase::AwaitingEndTurn));

        // Sabang charges ferry & feeds bonus pot
        g.players[0].position = 24;
        g.phase = TurnPhase::AwaitingRoll;
        let pot_before = g.bonus_pot;
        g.roll_dice_with_values(0, 4, 2).unwrap();
        assert_eq!(g.players[0].position, SABANG_TILE);
        assert_eq!(g.bonus_pot, pot_before + SABANG_FERRY_TICKET);

        // Petak Bonus (20) grants pot & free upgrade when holding a full set
        g.tile_states[1].owner = Some(0);
        g.tile_states[3].owner = Some(0);
        g.players[0].position = 15;
        g.phase = TurnPhase::AwaitingRoll;
        g.roll_dice_with_values(0, 2, 3).unwrap();
        assert_eq!(g.players[0].position, BONUS_TILE);
        assert_eq!(g.players[0].free_upgrades, 1);

        // Bankruptcy package auction at 70% discount
        g.tile_states[9].owner = Some(0);
        g.players[0].cash = 0;
        g.phase = TurnPhase::DebtResolution(DebtState {
            debtor_id: 0,
            creditor: Creditor::Bank,
            amount: 5_000_000,
            reason: "Utang".into(),
            feed_bonus_pot: false,
            resume_steps: None,
            is_rent: false,
        });
        g.declare_bankruptcy(0).unwrap();
        match &g.phase {
            TurnPhase::Auction(a) => {
                assert!(a.is_bankruptcy_package);
                assert_eq!(a.tile_ids, vec![1, 3, 9]);
                // 600k + 600k + 1.200k = 2.400k -> 30% = 720k -> dibulatkan 700.000
                assert_eq!(a.starting_bid, 700_000);
            }
            _ => panic!("Harusnya langsung lelang paket bank"),
        }
    }

    #[test]
    fn tukang_parkir_ambush_triggers_on_any_tile_and_never_bankrupts() {
        let mut g = setup_players(2);
        g.card_config.tukang_parkir_chance_pct = 100;
        g.card_config.tukang_parkir_fee = 50_000;

        let cash_before = g.players[0].cash;
        g.roll_dice_with_values(0, 1, 2).unwrap(); // mendarat di Alue Naga (3)
        assert_eq!(g.players[0].cash, cash_before - 50_000);
        let ambush = g.moments.last().expect("Harus memicu tukang parkir");
        assert_eq!(ambush.kind, MomentKind::Parkir);
        assert_eq!(ambush.player_id, 0);
        assert_eq!(ambush.amount, -50_000);
        assert_eq!(ambush.tile_id, Some(3)); // Alue Naga

        // Kasus dompet Rp 0 -> tetap santai, tidak bangkrut / tidak masuk DebtResolution
        g.players[1].cash = 0;
        g.end_turn(0).unwrap();
        g.roll_dice_with_values(1, 1, 2).unwrap();
        assert_eq!(g.players[1].cash, 0);
        assert!(matches!(g.phase, TurnPhase::AwaitingEndTurn));
        assert_eq!(g.moments.last().unwrap().amount, 0);
    }

    fn give_tiles(g: &mut GameState, pid: usize, tiles: &[usize]) {
        for &t in tiles {
            g.tile_states[t].owner = Some(pid);
        }
    }

    #[test]
    fn money_offered_in_an_auction_cannot_be_spent_elsewhere() {
        let mut g = setup_players(3);
        give_tiles(&mut g, 0, &[5]);
        g.tile_states[5].mortgaged = true;
        give_tiles(&mut g, 2, &[1]);
        let cash = g.players[0].cash;
        g.propose_trade(0, 2, cash, vec![], 0, 0, vec![1], 0).unwrap();
        g.phase = TurnPhase::AwaitingBuyDecision { tile_id: 39 };
        g.start_auction(0).unwrap();
        g.place_bid(0, cash).unwrap();

        assert!(g.respond_trade(2, 1, true).is_err());
        assert!(g.unmortgage_property(0, 5).is_err());
        g.pass_auction(1).unwrap();
        g.pass_auction(2).unwrap();
        assert_eq!(g.tile_states[39].owner, Some(0));
        assert_eq!(g.players[0].cash, 0);
        assert!(g.respond_trade(2, 1, true).is_err(), "uangnya sudah habis");
    }

    #[test]
    fn card_target_cannot_be_traded_away_before_it_is_resolved() {
        let mut g = setup_players(2);
        give_tiles(&mut g, 0, &[1]);
        g.propose_trade(0, 1, 0, vec![1], 0, 100_000, vec![], 0).unwrap();
        g.apply_card_def(0, find_card(DeckKind::Penghitaman, CardEffect::GempaBumi));
        assert!(g.respond_trade(1, 1, true).is_err());
        assert!(g.mortgage_property(0, 1).is_err());
        g.resolve_card_choice(0, 1).unwrap();
        assert!(g.respond_trade(1, 1, true).is_err());
        assert_eq!(g.tile_states[1].owner, None);
    }

    #[test]
    fn third_failed_jail_roll_still_moves_after_the_debt_is_paid() {
        let mut g = setup_players(2);
        give_tiles(&mut g, 0, &[5]);
        g.players[0].in_jail = true;
        g.players[0].jail_turns = 2;
        g.players[0].position = JAIL_TILE;
        g.players[0].cash = 0;
        g.roll_dice_with_values(0, 4, 6).unwrap();
        assert_eq!(g.players[0].position, JAIL_TILE);
        g.mortgage_property(0, 5).unwrap();
        g.pay_debt(0).unwrap();
        assert_eq!(g.players[0].position, BONUS_TILE);
        assert!(matches!(g.phase, TurnPhase::AwaitingEndTurn));
    }

    #[test]
    fn building_stock_is_conserved_when_a_hotel_is_sold_during_a_shortage() {
        let mut g = setup_players(2);
        give_tiles(&mut g, 0, &[1, 3, 6, 8, 9, 11, 13, 14, 16, 18, 19]);
        for t in [6, 8, 9, 11, 13, 14, 16, 18] {
            g.tile_states[t].houses = 4;
        }
        g.tile_states[1].houses = 5;
        g.tile_states[3].houses = 5;
        g.sync_building_stock();
        assert_eq!(g.houses_remaining, 0);
        g.sell_house(0, 1).unwrap();
        for _ in 0..2 {
            g.sell_house(0, 3).unwrap();
            g.sell_house(0, 1).unwrap();
        }
        let on_board: u8 = g.tile_states.iter().map(|t| t.houses).sum();
        assert_eq!(g.houses_remaining, MAX_HOUSES_BANK.saturating_sub(on_board));
        assert_eq!(g.hotels_remaining, MAX_HOTELS_BANK);
    }

    #[test]
    fn round_limit_ends_the_game_with_the_richest_player() {
        let mut g = setup_players(3);
        g.round_limit = Some(2);
        give_tiles(&mut g, 1, &[39]);
        g.players[2].skip_turns = 1;
        for pid in [0, 1, 0, 1] {
            assert_eq!(g.current_turn, pid);
            g.phase = TurnPhase::AwaitingEndTurn;
            g.end_turn(pid).unwrap();
        }
        // Ronde 2: pemain 3 sudah tidak kena skip lagi
        assert_eq!((g.current_turn, g.round_number), (2, 2));
        g.phase = TurnPhase::AwaitingEndTurn;
        g.end_turn(2).unwrap();
        assert!(matches!(
            g.phase,
            TurnPhase::Finished {
                winner_id: 1,
                reason: FinishReason::RoundLimit
            }
        ));
        assert_eq!(g.round_number, 2);
    }

    #[test]
    fn trades_cannot_change_the_result_after_the_game_ends() {
        let mut g = setup_players(2);
        let id = g.propose_trade(0, 1, 1_000_000, vec![], 0, 1, vec![], 0).unwrap();
        g.phase = TurnPhase::Finished {
            winner_id: 0,
            reason: FinishReason::RoundLimit,
        };
        let cash: Vec<i64> = g.players.iter().map(|p| p.cash).collect();
        assert!(g.respond_trade(1, id, true).is_err());
        assert_eq!(cash, g.players.iter().map(|p| p.cash).collect::<Vec<_>>());
    }

    #[test]
    fn round_limit_is_host_only_and_bounded() {
        let mut g = GameState::new_lobby("Host".into(), 4);
        g.add_player("Teman".into(), false).unwrap();
        assert!(g.set_round_limit(1, Some(20)).is_err());
        assert!(g.set_round_limit(0, Some(1)).is_err());
        g.set_round_limit(0, Some(20)).unwrap();
        g.set_round_limit(0, None).unwrap();
        g.start_game(0).unwrap();
        assert!(g.set_round_limit(0, Some(20)).is_err());
    }

    #[test]
    fn trades_are_capped_and_old_ones_pruned() {
        let mut g = setup_players(2);
        give_tiles(&mut g, 1, &[1]);
        for _ in 0..MAX_PENDING_TRADES_PER_PLAYER {
            g.propose_trade(0, 1, 1, vec![], 0, 0, vec![1], 0).unwrap();
        }
        assert!(g.propose_trade(0, 1, 1, vec![], 0, 0, vec![1], 0).is_err());
        for id in 1..=40 {
            g.respond_trade(1, id, false).unwrap();
            g.propose_trade(0, 1, 1, vec![], 0, 0, vec![1], 0).unwrap();
        }
        assert!(g.trades.len() <= MAX_CLOSED_TRADES + MAX_PENDING_TRADES_PER_PLAYER + 1);
    }

    #[test]
    fn normal_auction_starts_from_property_base_price() {
        let mut g = setup_players(2);
        // Lamnyong (tile 9) harga awalnya 1.200.000
        g.phase = TurnPhase::AwaitingBuyDecision { tile_id: 9 };
        g.start_auction(0).unwrap();
        match &g.phase {
            TurnPhase::Auction(a) => {
                assert!(!a.is_bankruptcy_package);
                assert_eq!(a.starting_bid, 1_200_000);
                assert_eq!(a.min_next_bid(), 1_200_000);
            }
            _ => panic!("Harusnya masuk fase lelang"),
        }
        // Tawaran di bawah harga awal ditolak
        assert!(g.place_bid(0, 1_100_000).is_err());
        // Tawaran pas harga awal diterima, lalu minimal berikutnya +100k
        g.place_bid(0, 1_200_000).unwrap();
        match &g.phase {
            TurnPhase::Auction(a) => {
                assert_eq!(a.current_bid, 1_200_000);
                assert_eq!(a.min_next_bid(), 1_300_000);
            }
            _ => panic!("Masih harus di fase lelang"),
        }
        // Naik +500k (1.700k) sah
        g.place_bid(1, 1_700_000).unwrap();
        g.pass_auction(0).unwrap();
        assert_eq!(g.tile_states[9].owner, Some(1));
        assert_eq!(g.players[1].cash, STARTING_CASH - 1_700_000);
    }

    #[test]
    fn players_can_pick_unique_tokens_and_keep_them_across_leave_and_rematch() {
        let mut g = GameState::new_lobby("A".into(), 4);
        g.add_player("B".into(), false).unwrap();
        g.add_player("C".into(), false).unwrap();
        assert_eq!(g.players[0].token_id, "king");
        assert_eq!(g.players[1].token_id, "queen");
        assert_eq!(g.players[2].token_id, "rook");

        g.select_token(2, "pawn").unwrap();
        assert_eq!(g.players[2].token_id, "pawn");
        assert_eq!(g.players[2].color, "#db2777");
        assert!(g.select_token(1, "pawn").is_err(), "bidak sudah dipakai");
        assert!(g.select_token(1, "kucing").is_err(), "bidak tidak dikenal");

        // B keluar -> ID C turun jadi 1, tapi bidaknya tetap Pion
        g.remove_lobby_player(1).unwrap();
        assert_eq!(g.players[1].id, 1);
        assert_eq!(g.players[1].token_id, "pawn");
        assert_eq!(g.players[1].color, "#db2777");

        // Pemain baru dapat bidak kosong pertama (queen), bukan bentrok dengan pawn
        let d = g.add_player("D".into(), false).unwrap();
        assert_eq!(g.players[d].token_id, "queen");

        // Main lagi mempertahankan bidak masing-masing
        g.start_game(0).unwrap();
        assert!(g.select_token(0, "rook").is_err(), "tidak boleh ganti saat main");
        g.phase = TurnPhase::Finished {
            winner_id: 0,
            reason: FinishReason::LastStanding,
        };
        g.reset_to_lobby().unwrap();
        assert_eq!(g.players[0].token_id, "king");
        assert_eq!(g.players[1].token_id, "pawn");
        assert_eq!(g.players[2].token_id, "queen");
    }

    #[test]
    fn counter_trade_replaces_pending_offer_atomically() {
        let mut g = setup_players(2);
        g.tile_states[1].owner = Some(0);
        g.tile_states[3].owner = Some(1);
        let old_id = g
            .propose_trade(0, 1, 500_000, vec![1], 0, 0, vec![3], 0)
            .unwrap();

        // Tawar balik tidak valid (uang melebihi kas) tidak boleh menutup tawaran lama
        assert!(g
            .counter_trade(old_id, 1, 0, STARTING_CASH + 1, vec![3], 0, 0, vec![1], 0)
            .is_err());
        assert_eq!(
            g.trades.iter().find(|t| t.id == old_id).unwrap().status,
            TradeStatus::Pending
        );

        // Salah sasaran ditolak
        assert!(g
            .counter_trade(old_id, 0, 1, 100_000, vec![1], 0, 0, vec![3], 0)
            .is_err());

        // Tawar balik sah menggantikan tawaran lama
        let new_id = g
            .counter_trade(old_id, 1, 0, 0, vec![3], 0, 900_000, vec![1], 0)
            .unwrap();
        assert_eq!(
            g.trades.iter().find(|t| t.id == old_id).unwrap().status,
            TradeStatus::Rejected
        );
        let fresh = g.trades.iter().find(|t| t.id == new_id).unwrap();
        assert_eq!(fresh.status, TradeStatus::Pending);
        assert_eq!(fresh.from_player, 1);
        assert_eq!(fresh.to_player, 0);
        assert_eq!(fresh.request_cash, 900_000);
    }

    #[test]
    fn fast_start_deals_two_distinct_color_tiles_and_unlocks_first_lap() {
        let mut g = GameState::new_lobby("A".into(), 6);
        for name in ["B", "C", "D", "E", "F"] {
            g.add_player(name.into(), false).unwrap();
        }
        assert!(g.set_fast_start(1, true).is_err(), "hanya host");
        g.set_fast_start(0, true).unwrap();
        g.start_game(0).unwrap();

        for pid in 0..6 {
            assert_eq!(g.players[pid].laps_completed, 1);
            let owned: Vec<usize> = (0..BOARD_SIZE)
                .filter(|&tid| g.tile_states[tid].owner == Some(pid))
                .collect();
            assert_eq!(owned.len(), 2, "tiap pemain dapat tepat 2 tanah");
            assert!(g.board[owned[0]].color_group().is_some());
            assert_ne!(
                g.board[owned[0]].color_group(),
                g.board[owned[1]].color_group(),
                "tidak boleh langsung dapat 1 set warna"
            );
            assert!(g.net_worth(pid) > STARTING_CASH);
        }
        let total_owned = g.tile_states.iter().filter(|st| st.owner.is_some()).count();
        assert_eq!(total_owned, 12);

        // Mode Mulai Cepat ikut terbawa saat Main lagi
        g.phase = TurnPhase::Finished {
            winner_id: 0,
            reason: FinishReason::LastStanding,
        };
        g.reset_to_lobby().unwrap();
        assert!(g.fast_start);
    }
}
