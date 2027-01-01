mod cards;
mod economy;
mod trade;
mod turn;
#[cfg(test)]
mod tests;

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

