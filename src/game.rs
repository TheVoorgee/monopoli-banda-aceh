use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::board::{
    board_row_for_tile, build_board, ColorGroup, TileDef, TileKind, BOARD_SIZE, BONUS_BASE_REWARD,
    JAIL_BAIL, JAIL_TILE, MAX_HOTELS_BANK, MAX_HOUSES_BANK, PASS_START_REWARD, STARTING_CASH,
    START_TILE,
};
use crate::cards::{chance_cards, community_chest_cards, CardDef, CardEffect, DeckKind};

pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 6;
pub const MIN_AUCTION_INCREMENT: i64 = 100_000;

/// 6 bidak catur untuk pemain Monopoli Banda Aceh
pub const TOKEN_PRESETS: [(&str, &str, &str); 6] = [
    ("king", "Raja Catur", "#d97706"),
    ("queen", "Ratu Catur", "#059669"),
    ("rook", "Benteng Catur", "#0284c7"),
    ("bishop", "Gajah Catur", "#dc2626"),
    ("knight", "Kuda Catur", "#7c3aed"),
    ("pawn", "Pion Catur", "#ea580c"),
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
    /// Jumlah putaran melewati MULAI; baru boleh membeli tanah jika >= 1
    pub laps_completed: u32,
    /// Tiket upgrade rumah/hotel gratis dari Petak Bonus (Kiri Atas)
    pub free_upgrades: u8,
    pub in_jail: bool,
    pub jail_turns: u8,
    pub jail_free_cards: u8,
    pub bankrupt: bool,
    pub is_bot: bool,
    pub connected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TileState {
    pub owner: Option<usize>,
    /// 0 = tanah kosong, 1..=4 = jumlah rumah, 5 = hotel
    pub houses: u8,
    pub mortgaged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Creditor {
    Bank,
    Player { player_id: usize },
    AllOthers { per_player: i64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtState {
    pub debtor_id: usize,
    pub creditor: Creditor,
    pub amount: i64,
    pub reason: String,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum TurnPhase {
    Lobby,
    AwaitingRoll,
    AwaitingBuyDecision { tile_id: usize },
    Auction(AuctionState),
    DebtResolution(DebtState),
    AwaitingEndTurn,
    Finished { winner_id: usize },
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
#[serde(tag = "event", rename_all = "snake_case")]
pub enum GamePopup {
    Card {
        player_id: usize,
        deck: DeckKind,
        title: String,
        text: String,
    },
    SabangFerry {
        player_id: usize,
        amount: i64,
    },
    BonusCorner {
        player_id: usize,
        amount: i64,
        got_free_upgrade: bool,
    },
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
    /// Pot uang akumulasi di Petak Bonus (Kiri Atas) dari pajak, denda, & tiket kapal Sabang
    pub bonus_pot: i64,
    pub pending_auctions: Vec<PendingBankAuction>,
    pub trades: Vec<TradeOffer>,
    pub logs: Vec<LogEntry>,
    pub last_popup: Option<GamePopup>,
    pub popup_seq: u64,
    pub turn_number: u32,
    #[serde(skip)]
    pub chance_deck: Vec<CardDef>,
    #[serde(skip)]
    pub community_deck: Vec<CardDef>,
    #[serde(skip)]
    next_log_id: u64,
    #[serde(skip)]
    next_trade_id: u64,
    #[serde(skip)]
    next_move_seq: u64,
}

impl GameState {
    pub fn new_lobby(host_name: String, max_players: usize) -> Self {
        let capacity = max_players.clamp(MIN_PLAYERS, MAX_PLAYERS);
        let mut rng = rand::thread_rng();
        let mut chance = chance_cards();
        let mut community = community_chest_cards();
        chance.shuffle(&mut rng);
        community.shuffle(&mut rng);

        let (token_id, token_label, color) = TOKEN_PRESETS[0];
        let host = Player {
            id: 0,
            name: sanitize_name(&host_name, "Pemain 1"),
            token_id: token_id.into(),
            token_label: token_label.into(),
            color: color.into(),
            cash: STARTING_CASH,
            position: START_TILE,
            laps_completed: 0,
            free_upgrades: 0,
            in_jail: false,
            jail_turns: 0,
            jail_free_cards: 0,
            bankrupt: false,
            is_bot: false,
            connected: true,
        };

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
            pending_auctions: Vec::new(),
            trades: Vec::new(),
            logs: Vec::new(),
            last_popup: None,
            popup_seq: 0,
            turn_number: 0,
            chance_deck: chance,
            community_deck: community,
            next_log_id: 1,
            next_trade_id: 1,
            next_move_seq: 1,
        };
        gs.push_log(
            "info",
            "Room Monopoli Banda Aceh dibuat. Menunggu pemain bergabung...",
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

    fn set_popup(&mut self, popup: GamePopup) {
        self.popup_seq += 1;
        self.last_popup = Some(popup);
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
        let (token_id, token_label, color) = TOKEN_PRESETS[id % TOKEN_PRESETS.len()];
        let fallback = if is_bot {
            format!("Bot Aceh {}", id)
        } else {
            format!("Pemain {}", id + 1)
        };
        let clean = sanitize_name(&name, &fallback);
        self.players.push(Player {
            id,
            name: clean.clone(),
            token_id: token_id.into(),
            token_label: token_label.into(),
            color: color.into(),
            cash: STARTING_CASH,
            position: START_TILE,
            laps_completed: 0,
            free_upgrades: 0,
            in_jail: false,
            jail_turns: 0,
            jail_free_cards: 0,
            bankrupt: false,
            is_bot,
            connected: true,
        });
        let tag = if is_bot { " (Bot AI)" } else { "" };
        self.push_log("info", format!("{clean}{tag} bergabung ke room."));
        Ok(id)
    }

    pub fn remove_bot(&mut self, requester_id: usize, bot_id: usize) -> Result<(), String> {
        if requester_id != self.host_id {
            return Err("Hanya host yang dapat menghapus Bot.".into());
        }
        if !matches!(self.phase, TurnPhase::Lobby) {
            return Err("Tidak bisa menghapus pemain setelah game dimulai.".into());
        }
        let Some(p) = self.players.get(bot_id) else {
            return Err("Pemain tidak ditemukan.".into());
        };
        if !p.is_bot {
            return Err("Hanya Bot AI yang dapat dihapus dari tombol ini.".into());
        }
        let removed_name = p.name.clone();
        self.players.remove(bot_id);
        for (idx, pl) in self.players.iter_mut().enumerate() {
            pl.id = idx;
            let (tid, tlabel, col) = TOKEN_PRESETS[idx % TOKEN_PRESETS.len()];
            pl.token_id = tid.into();
            pl.token_label = tlabel.into();
            pl.color = col.into();
        }
        self.push_log("info", format!("{removed_name} dikeluarkan dari lobby."));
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
        self.phase = TurnPhase::AwaitingRoll;
        let first_name = self.players[0].name.clone();
        self.push_log(
            "info",
            format!(
                "Permainan dimulai! Giliran pertama: {first_name}. Selesaikan 1 putaran (gajian di MULAI) untuk membuka izin membeli tanah."
            ),
        );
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

        // Kasus 1: Pemain sedang di Penjara
        if self.players[player_id].in_jail {
            if is_double {
                self.players[player_id].in_jail = false;
                self.players[player_id].jail_turns = 0;
                self.pending_extra_roll = false;
                self.push_log(
                    "jail",
                    format!("{pname} melempar dadu kembar ({d1} + {d2}) dan bebas dari Penjara!"),
                );
                self.advance_player_steps(player_id, total, total, false);
                return Ok((d1, d2));
            } else {
                self.players[player_id].jail_turns += 1;
                if self.players[player_id].jail_turns >= 3 {
                    self.players[player_id].in_jail = false;
                    self.players[player_id].jail_turns = 0;
                    self.push_log(
                        "jail",
                        format!(
                            "{pname} melempar ({d1} + {d2}) pada giliran ke-3 di Penjara. Wajib bayar denda Rp 500.000 dan bergerak!"
                        ),
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        JAIL_BAIL,
                        "Denda keluar Penjara (giliran ke-3)".into(),
                        true,
                    );
                    if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                        self.advance_player_steps(player_id, total, total, false);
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

        // Kasus 2: Pemain bebas
        if is_double {
            self.doubles_count += 1;
            if self.doubles_count >= 3 {
                self.push_log(
                    "jail",
                    format!(
                        "{pname} melempar dadu kembar ({d1} + {d2}) 3× berturut-turut! Langsung masuk Penjara."
                    ),
                );
                self.send_to_jail(player_id);
                return Ok((d1, d2));
            }
            self.pending_extra_roll = true;
            self.push_log(
                "info",
                format!(
                    "{pname} melempar dadu kembar ({d1} + {d2} = {total})! Dapat lemparan ekstra."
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

        self.advance_player_steps(player_id, total, total, false);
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
            return Err("Uang tunai tidak cukup untuk bayar tebusan Rp 500.000.".into());
        }
        self.players[player_id].cash -= JAIL_BAIL;
        self.bonus_pot += JAIL_BAIL;
        self.players[player_id].in_jail = false;
        self.players[player_id].jail_turns = 0;
        let pname = self.players[player_id].name.clone();
        self.push_log(
            "jail",
            format!("{pname} membayar tebusan Rp 500.000 (masuk ke Pot Bonus) dan bebas dari Penjara!"),
        );
        Ok(())
    }

    pub fn use_jail_free_card(&mut self, player_id: usize) -> Result<(), String> {
        if !matches!(self.phase, TurnPhase::AwaitingRoll) || self.current_turn != player_id {
            return Err("Hanya bisa memakai kartu bebas penjara di awal giliranmu.".into());
        }
        if !self.players[player_id].in_jail {
            return Err("Kamu tidak sedang di dalam Penjara.".into());
        }
        if self.players[player_id].jail_free_cards == 0 {
            return Err("Kamu tidak punya Kartu Bebas Penjara.".into());
        }
        self.players[player_id].jail_free_cards -= 1;
        self.players[player_id].in_jail = false;
        self.players[player_id].jail_turns = 0;
        let pname = self.players[player_id].name.clone();
        self.push_log(
            "jail",
            format!("{pname} memakai Kartu Bebas Penjara! Silakan lempar dadu."),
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
                    "{pname} menyelesaikan putaran pertama & menerima gaji Rp 2.000.000! Sekarang sudah boleh membeli tanah."
                ),
            );
        } else {
            self.push_log(
                "money",
                format!("{pname} melewati MULAI dan menerima gaji Rp 2.000.000."),
            );
        }
    }

    fn advance_player_steps(
        &mut self,
        player_id: usize,
        steps: usize,
        dice_total: usize,
        double_transport_rent: bool,
    ) {
        let old_pos = self.players[player_id].position;
        let new_pos = (old_pos + steps) % BOARD_SIZE;
        if old_pos + steps >= BOARD_SIZE {
            self.grant_start_payday(player_id);
        }
        self.players[player_id].position = new_pos;
        self.record_move(player_id, old_pos, new_pos, false);
        self.resolve_landing(player_id, dice_total, double_transport_rent);
    }

    fn move_player_to(
        &mut self,
        player_id: usize,
        target_tile: usize,
        collect_start: bool,
        dice_total: usize,
        double_transport_rent: bool,
    ) {
        let old_pos = self.players[player_id].position;
        if collect_start && target_tile <= old_pos {
            self.grant_start_payday(player_id);
        }
        self.players[player_id].position = target_tile;
        self.record_move(player_id, old_pos, target_tile, false);
        self.resolve_landing(player_id, dice_total, double_transport_rent);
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

    fn resolve_landing(
        &mut self,
        player_id: usize,
        dice_total: usize,
        double_transport_rent: bool,
    ) {
        let tile_id = self.players[player_id].position;
        let tile = self.board[tile_id].clone();
        let pname = self.players[player_id].name.clone();

        match tile.kind {
            TileKind::Start => {
                self.push_log("info", format!("{pname} mendarat di petak MULAI."));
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
                            "🎁 {pname} mendarat di PETAK BONUS! Terima Pot {} + 1× Tiket Upgrade Rumah/Hotel GRATIS!",
                            format_rp(reward)
                        ),
                    );
                } else {
                    self.push_log(
                        "bonus",
                        format!(
                            "🎁 {pname} mendarat di PETAK BONUS! Terima Pot {} (belum punya 1 set warna lengkap untuk tiket upgrade gratis).",
                            format_rp(reward)
                        ),
                    );
                }
                self.set_popup(GamePopup::BonusCorner {
                    player_id,
                    amount: reward,
                    got_free_upgrade: has_set,
                });
                self.finish_move_phase();
            }
            TileKind::Sabang { ferry_ticket } => {
                // ATURAN KHUSUS: Sudut kanan atas = SABANG (Pulau Weh).
                // Wajib bayar Tiket Kapal ke Bank terlepas siapa pemilik daerah mana pun.
                // Uang tiket juga menambah Pot Petak Bonus!
                self.push_log(
                    "sabang",
                    format!(
                        "⛵ {pname} tiba di SABANG (Pulau Weh)! Wajib membayar Tiket Kapal {} ke Bank (masuk ke Pot Bonus).",
                        format_rp(ferry_ticket)
                    ),
                );
                self.set_popup(GamePopup::SabangFerry {
                    player_id,
                    amount: ferry_ticket,
                });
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
                        "{pname} mendarat di {} dan membayar {} (masuk ke Pot Bonus).",
                        tile.name,
                        format_rp(amount)
                    ),
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    amount,
                    format!("Pembayaran {}", tile.name),
                    true,
                );
                if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                    self.finish_move_phase();
                }
            }
            TileKind::Chance => {
                self.draw_card(player_id, DeckKind::Chance, dice_total);
            }
            TileKind::CommunityChest => {
                self.draw_card(player_id, DeckKind::CommunityChest, dice_total);
            }
            TileKind::Property { .. } | TileKind::Transport { .. } | TileKind::Utility { .. } => {
                let state = self.tile_states[tile_id].clone();
                match state.owner {
                    None => {
                        // ATURAN PUTARAN PERTAMA:
                        // Hanya bisa membeli tanah setelah melewati MULAI minimal 1x (gajian pertama).
                        // Jika belum 1 putaran, tanah dilewati saja (tidak dibeli & tidak dilelang).
                        if self.players[player_id].laps_completed == 0 {
                            self.push_log(
                                "info",
                                format!(
                                    "{pname} mendarat di {} — belum menyelesaikan 1 putaran (gajian pertama), tanah dilewati.",
                                    tile.name
                                ),
                            );
                            self.finish_move_phase();
                            return;
                        }
                        self.push_log(
                            "info",
                            format!(
                                "{pname} mendarat di {} (harga {}). Beli atau wajib dilelang!",
                                tile.name,
                                format_rp(tile.purchase_price().unwrap_or(0))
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
                        let mut rent = self.calculate_rent(tile_id, owner_id, dice_total);
                        if double_transport_rent && matches!(tile.kind, TileKind::Transport { .. }) {
                            rent *= 2;
                        }
                        let owner_name = self.players[owner_id].name.clone();
                        self.push_log(
                            "money",
                            format!(
                                "{pname} mendarat di {} milik {owner_name} — sewa {}.",
                                tile.name,
                                format_rp(rent)
                            ),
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
                        if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                            self.finish_move_phase();
                        }
                    }
                }
            }
        }
    }

    pub fn calculate_rent(&self, tile_id: usize, owner_id: usize, dice_total: usize) -> i64 {
        let tile = &self.board[tile_id];
        let state = &self.tile_states[tile_id];
        if state.mortgaged {
            return 0;
        }
        match tile.kind {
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
        }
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

    fn draw_card(&mut self, player_id: usize, deck: DeckKind, dice_total: usize) {
        let card = match deck {
            DeckKind::Chance => {
                if self.chance_deck.is_empty() {
                    let mut fresh = chance_cards();
                    fresh.shuffle(&mut rand::thread_rng());
                    self.chance_deck = fresh;
                }
                let c = self.chance_deck.remove(0);
                self.chance_deck.push(c.clone());
                c
            }
            DeckKind::CommunityChest => {
                if self.community_deck.is_empty() {
                    let mut fresh = community_chest_cards();
                    fresh.shuffle(&mut rand::thread_rng());
                    self.community_deck = fresh;
                }
                let c = self.community_deck.remove(0);
                self.community_deck.push(c.clone());
                c
            }
        };

        let deck_label = match deck {
            DeckKind::Chance => "Kesempatan",
            DeckKind::CommunityChest => "Dana Umum",
        };
        let pname = self.players[player_id].name.clone();
        self.push_log(
            "card",
            format!(
                "{pname} mengambil kartu {deck_label}: \"{}\" — {}",
                card.title, card.text
            ),
        );
        self.set_popup(GamePopup::Card {
            player_id,
            deck,
            title: card.title.clone(),
            text: card.text.clone(),
        });

        match card.effect {
            CardEffect::GainMoney(amt) => {
                self.players[player_id].cash += amt;
                self.finish_move_phase();
            }
            CardEffect::PayMoney(amt) => {
                self.charge_player(player_id, Creditor::Bank, amt, card.title, true);
                if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                    self.finish_move_phase();
                }
            }
            CardEffect::MoveTo {
                tile,
                collect_start,
            } => {
                self.move_player_to(player_id, tile, collect_start, dice_total, false);
            }
            CardEffect::MoveRelative(delta) => {
                let old_pos = self.players[player_id].position;
                let cur = old_pos as i32;
                let target = (cur + delta).rem_euclid(BOARD_SIZE as i32) as usize;
                self.players[player_id].position = target;
                self.record_move(player_id, old_pos, target, true);
                self.resolve_landing(player_id, dice_total, false);
            }
            CardEffect::MoveNearestTransport { double_rent } => {
                let pos = self.players[player_id].position;
                let transports = [5usize, 15, 25, 35];
                let target = transports
                    .iter()
                    .copied()
                    .find(|&t| t > pos)
                    .unwrap_or(transports[0]);
                self.move_player_to(player_id, target, true, dice_total, double_rent);
            }
            CardEffect::MoveNearestUtility => {
                let pos = self.players[player_id].position;
                let target = if pos < 12 || pos >= 28 { 12 } else { 28 };
                self.move_player_to(player_id, target, true, dice_total, false);
            }
            CardEffect::GoToJail => {
                self.send_to_jail(player_id);
            }
            CardEffect::GetOutOfJailFree => {
                self.players[player_id].jail_free_cards += 1;
                self.finish_move_phase();
            }
            CardEffect::Repairs {
                per_house,
                per_hotel,
            } => {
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
                let total = houses * per_house + hotels * per_hotel;
                if total > 0 {
                    self.push_log(
                        "money",
                        format!(
                            "{pname} membayar biaya perbaikan {} ({houses} rumah, {hotels} hotel).",
                            format_rp(total)
                        ),
                    );
                    self.charge_player(player_id, Creditor::Bank, total, card.title, true);
                    if !matches!(self.phase, TurnPhase::DebtResolution(_)) {
                        self.finish_move_phase();
                    }
                } else {
                    self.push_log(
                        "info",
                        format!("{pname} belum memiliki rumah/hotel, bebas biaya perbaikan."),
                    );
                    self.finish_move_phase();
                }
            }
            CardEffect::PayEachPlayer(per_player) => {
                let others: Vec<usize> = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.id != player_id)
                    .map(|p| p.id)
                    .collect();
                let total = per_player * (others.len() as i64);
                if total == 0 {
                    self.finish_move_phase();
                    return;
                }
                if self.players[player_id].cash >= total {
                    self.players[player_id].cash -= total;
                    for oid in others {
                        self.players[oid].cash += per_player;
                    }
                    self.finish_move_phase();
                } else {
                    self.phase = TurnPhase::DebtResolution(DebtState {
                        debtor_id: player_id,
                        creditor: Creditor::AllOthers { per_player },
                        amount: total,
                        reason: card.title,
                    });
                }
            }
            CardEffect::CollectFromEachPlayer(per_player) => {
                let mut collected = 0i64;
                for p in &mut self.players {
                    if !p.bankrupt && p.id != player_id {
                        let paid = p.cash.min(per_player);
                        p.cash -= paid;
                        collected += paid;
                    }
                }
                self.players[player_id].cash += collected;
                self.finish_move_phase();
            }
        }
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
            match creditor {
                Creditor::Bank => {
                    if feed_bonus_pot {
                        self.bonus_pot += amount;
                    }
                }
                Creditor::Player { player_id } => {
                    self.players[player_id].cash += amount;
                }
                Creditor::AllOthers { .. } => {}
            }
        } else {
            self.phase = TurnPhase::DebtResolution(DebtState {
                debtor_id,
                creditor,
                amount,
                reason,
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
            return Err("Selesaikan minimal 1 putaran (gajian di MULAI) sebelum membeli tanah.".into());
        }
        let price = self.board[tile_id]
            .purchase_price()
            .ok_or_else(|| "Petak ini tidak dapat dibeli.".to_string())?;
        if self.players[player_id].cash < price {
            return Err(format!(
                "Uang tunai tidak cukup (butuh {}). Jika tidak dibeli, tanah wajib dilelang.",
                format_rp(price)
            ));
        }

        self.players[player_id].cash -= price;
        self.tile_states[tile_id].owner = Some(player_id);
        let pname = self.players[player_id].name.clone();
        let tname = self.board[tile_id].name.clone();
        self.push_log(
            "money",
            format!("{pname} membeli {tname} seharga {}.", format_rp(price)),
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
        self.push_log(
            "info",
            format!("🔨 {tname} tidak dibeli — WAJIB DILELANG! Penawaran mulai dari Rp 100.000."),
        );
        self.phase = TurnPhase::Auction(AuctionState {
            tile_ids: vec![tile_id],
            label: tname,
            is_bankruptcy_package: false,
            original_value: price,
            starting_bid: MIN_AUCTION_INCREMENT,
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

    fn start_next_pending_bank_auction(&mut self) -> bool {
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
                "🏦 LELANG SITAAN BANK (DISKON 70%): {} [{}] — Harga normal {}, mulai dari {}!",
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
            resume_next_turn: true,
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
            }
            let wname = self.players[wid].name.clone();
            self.push_log(
                "money",
                format!(
                    "🔨 {wname} memenangkan lelang {label} ({} properti) seharga {}!",
                    tile_ids.len(),
                    format_rp(price)
                ),
            );
        } else {
            self.push_log(
                "info",
                format!("Tidak ada penawar untuk {label}. Properti tetap milik Bank."),
            );
        }

        if self.start_next_pending_bank_auction() {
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
                "Pembangunan harus merata! Bangun dulu di kawasan lain dalam warna yang sama."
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
            self.hotels_remaining -= 1;
            self.houses_remaining = self.houses_remaining.saturating_add(4).min(MAX_HOUSES_BANK);
        } else {
            if self.houses_remaining == 0 {
                return Err("Stok Rumah di Bank sedang habis.".into());
            }
            self.houses_remaining -= 1;
        }

        if using_free_ticket {
            self.players[player_id].free_upgrades -= 1;
        } else {
            self.players[player_id].cash -= house_cost;
        }
        self.tile_states[tile_id].houses += 1;

        let pname = self.players[player_id].name.clone();
        let tname = self.board[tile_id].name.clone();
        let building = if self.tile_states[tile_id].houses == 5 {
            "Hotel".to_string()
        } else {
            format!("Rumah ke-{}", self.tile_states[tile_id].houses)
        };
        if using_free_ticket {
            self.push_log(
                "bonus",
                format!("🎁 {pname} membangun {building} di {tname} secara GRATIS (Tiket Petak Bonus)!"),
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

        if current_houses == 5 {
            self.hotels_remaining = self.hotels_remaining.saturating_add(1).min(MAX_HOTELS_BANK);
            self.houses_remaining = self.houses_remaining.saturating_sub(4);
        } else {
            self.houses_remaining = self.houses_remaining.saturating_add(1).min(MAX_HOUSES_BANK);
        }

        let refund = house_cost / 2;
        self.tile_states[tile_id].houses -= 1;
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
        match debt.creditor {
            Creditor::Bank => {
                self.bonus_pot += debt.amount;
            }
            Creditor::Player { player_id: cid } => {
                self.players[cid].cash += debt.amount;
            }
            Creditor::AllOthers { per_player } => {
                for p in &mut self.players {
                    if !p.bankrupt && p.id != player_id {
                        p.cash += per_player;
                    }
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
        self.finish_move_phase();
        Ok(())
    }

    /// ATURAN BANGKRUT USER:
    /// - Menang hanya jika semua pemain lain bangkrut.
    /// - Saat bangkrut, SEMUA aset properti pemain masuk ke Bank (bangunan dibongkar),
    ///   lalu Bank melelangnya kepada pemain yang masih aktif secara PAKET SEBARIS
    ///   (per sisi papan) mulai dari harga murah (DISKON 70% = 30% harga normal).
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

        // Jika berutang ke pemain lain, serahkan sisa uang tunai yang ada saja
        let remaining_cash = self.players[player_id].cash.max(0);
        if let Creditor::Player { player_id: cid } = debt.creditor {
            self.players[cid].cash += remaining_cash;
        }

        // Kumpulkan semua properti milik pemain bangkrut -> sita ke Bank & kelompokkan per sisi
        let mut rows: [Vec<usize>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut row_labels: [&str; 4] = ["", "", "", ""];
        for tid in 0..BOARD_SIZE {
            if self.tile_states[tid].owner == Some(player_id) {
                let h = self.tile_states[tid].houses;
                if h == 5 {
                    self.hotels_remaining =
                        self.hotels_remaining.saturating_add(1).min(MAX_HOTELS_BANK);
                } else if h > 0 {
                    self.houses_remaining =
                        self.houses_remaining.saturating_add(h).min(MAX_HOUSES_BANK);
                }
                self.tile_states[tid].owner = None;
                self.tile_states[tid].mortgaged = false;
                self.tile_states[tid].houses = 0;

                if let Some((r_idx, r_label)) = board_row_for_tile(tid) {
                    rows[r_idx].push(tid);
                    row_labels[r_idx] = r_label;
                }
            }
        }

        self.players[player_id].cash = 0;
        self.players[player_id].jail_free_cards = 0;
        self.players[player_id].free_upgrades = 0;
        self.players[player_id].bankrupt = true;

        let pname = self.players[player_id].name.clone();
        self.push_log(
            "jail",
            format!(
                "💥 {pname} BANGKRUT! Seluruh aset properti disita oleh Bank untuk dilelang paket sebaris (diskon 70%)."
            ),
        );

        // Batalkan semua trade pending milik pemain bangkrut
        for t in &mut self.trades {
            if t.status == TradeStatus::Pending
                && (t.from_player == player_id || t.to_player == player_id)
            {
                t.status = TradeStatus::Cancelled;
            }
        }

        self.pending_extra_roll = false;
        self.doubles_count = 0;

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
            self.phase = TurnPhase::Finished { winner_id: wid };
            self.push_log(
                "win",
                format!("🏆 {wname} memenangkan Monopoli Banda Aceh karena semua lawan bangkrut!"),
            );
            return Ok(());
        }

        // Susun paket lelang sebaris (diskon 70% -> mulai dari 30% total harga normal)
        for r_idx in 0..4 {
            if rows[r_idx].is_empty() {
                continue;
            }
            let original_value: i64 = rows[r_idx]
                .iter()
                .map(|&tid| self.board[tid].purchase_price().unwrap_or(0))
                .sum();
            // Diskon 70% = 30% dari harga asli, dibulatkan ke Rp 50.000 terdekat, min Rp 100.000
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

        if !self.start_next_pending_bank_auction() {
            self.advance_to_next_player();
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

    fn advance_to_next_player(&mut self) {
        let n = self.players.len();
        for step in 1..=n {
            let cand = (self.current_turn + step) % n;
            if !self.players[cand].bankrupt {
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
            return Err("Kedua sisi penawaran harus menyertakan minimal 1 properti, kartu, atau uang tunai.".into());
        }

        self.validate_trade_side(from_player, offer_cash, &offer_tiles, offer_jail_cards)?;
        self.validate_trade_side(to_player, request_cash, &request_tiles, request_jail_cards)?;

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
            format!("🤝 Trade #{trade_id} disepakati antara {fname} dan {tname}!"),
        );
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

    #[allow(dead_code)]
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
    let neg = amount < 0;
    let abs_str = amount.abs().to_string();
    let mut out = String::new();
    for (i, ch) in abs_str.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if neg {
        format!("-Rp {formatted}")
    } else {
        format!("Rp {formatted}")
    }
}

fn sanitize_name(raw: &str, fallback: &str) -> String {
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
        for i in 1..count {
            g.add_player(format!("Pemain{}", i + 1), false).unwrap();
        }
        g.start_game(0).unwrap();
        g
    }

    #[test]
    fn first_lap_blocks_buying_until_passing_start_once() {
        let mut g = setup_players(2);
        // Lap 0 -> mendarat di Gampong Jawa (tile 1) -> dilewati, tidak ditawarkan beli/lelang
        g.players[0].position = 0;
        g.roll_dice_with_values(0, 1, 2).unwrap(); // mendarat di Alue Naga (3)
        assert_eq!(g.players[0].position, 3);
        assert_eq!(g.players[0].laps_completed, 0);
        assert!(matches!(g.phase, TurnPhase::AwaitingEndTurn));
        assert_eq!(g.tile_states[3].owner, None);

        // Lewati MULAI sekali -> laps_completed = 1 -> mendarat di Alue Naga bisa beli!
        g.players[0].position = 38;
        g.phase = TurnPhase::AwaitingRoll;
        g.roll_dice_with_values(0, 2, 3).unwrap(); // 38 + 5 = 43 % 40 = 3 (Alue Naga)
        assert_eq!(g.players[0].laps_completed, 1);
        assert!(matches!(
            g.phase,
            TurnPhase::AwaitingBuyDecision { tile_id: 3 }
        ));
    }

    #[test]
    fn sabang_always_charges_ferry_and_feeds_bonus_pot() {
        let mut g = setup_players(2);
        g.tile_states[5].owner = Some(0);
        g.players[0].position = 24;
        let pot_before = g.bonus_pot;
        let cash_before = g.players[0].cash;

        g.roll_dice_with_values(0, 4, 2).unwrap();
        assert_eq!(g.players[0].position, SABANG_TILE);
        assert_eq!(g.players[0].cash, cash_before - SABANG_FERRY_TICKET);
        assert_eq!(g.bonus_pot, pot_before + SABANG_FERRY_TICKET);
    }

    #[test]
    fn bonus_corner_gives_pot_and_free_upgrade_only_with_full_color_set() {
        let mut g = setup_players(2);
        g.bonus_pot = 2_500_000;
        g.tile_states[1].owner = Some(0);
        g.tile_states[3].owner = Some(0);
        g.players[0].position = 15;
        let cash_before = g.players[0].cash;

        g.roll_dice_with_values(0, 2, 3).unwrap(); // mendarat di BONUS_TILE (20)
        assert_eq!(g.players[0].position, BONUS_TILE);
        assert_eq!(g.players[0].cash, cash_before + 2_500_000);
        assert_eq!(g.players[0].free_upgrades, 1);
        assert_eq!(g.bonus_pot, BONUS_BASE_REWARD);

        // Bangun rumah di Gampong Jawa -> GRATIS (kas tidak berkurang!)
        let cash_after_bonus = g.players[0].cash;
        g.build_house(0, 1).unwrap();
        assert_eq!(g.players[0].cash, cash_after_bonus);
        assert_eq!(g.players[0].free_upgrades, 0);
        assert_eq!(g.tile_states[1].houses, 1);
    }

    #[test]
    fn cannot_build_in_jail_but_can_build_before_rolling_outside_jail() {
        let mut g = setup_players(2);
        g.tile_states[1].owner = Some(0);
        g.tile_states[3].owner = Some(0);
        // Fase AwaitingRoll (belum jalan) di luar penjara -> BOLEH upgrade!
        assert!(g.build_house(0, 1).is_ok());
        // Masuk penjara -> TIDAK BOLEH upgrade!
        g.players[0].in_jail = true;
        assert!(g.build_house(0, 3).is_err());
    }

    #[test]
    fn bankruptcy_seizes_assets_to_bank_and_auctions_by_row_at_70_percent_discount() {
        let mut g = setup_players(3);
        // Pemain 0 punya 2 tanah di baris bawah: Gampong Jawa (600k) + Lamnyong (1.200k) = 1.800k
        // Diskon 70% = 30% dari 1.800k = 540k -> dibulatkan ke 50k terdekat = 550.000
        g.tile_states[1].owner = Some(0);
        g.tile_states[9].owner = Some(0);
        // Plus 1 tanah di baris kanan: Kuta Raja (4.000k) -> 30% = 1.200.000
        g.tile_states[39].owner = Some(0);

        g.players[0].cash = 100_000;
        g.phase = TurnPhase::DebtResolution(DebtState {
            debtor_id: 0,
            creditor: Creditor::Player { player_id: 1 },
            amount: 5_000_000,
            reason: "Sewa".into(),
        });

        g.declare_bankruptcy(0).unwrap();
        assert!(g.players[0].bankrupt);
        // Properti sitaan jadi milik Bank dulu, bukan milik kreditur P1
        assert_eq!(g.tile_states[1].owner, None);
        assert_eq!(g.tile_states[9].owner, None);
        assert_eq!(g.tile_states[39].owner, None);

        // Lelang pertama: Paket Jalur Bawah (tiles [1, 9], diskon 70% -> start 550.000)
        match &g.phase {
            TurnPhase::Auction(a) => {
                assert!(a.is_bankruptcy_package);
                assert_eq!(a.tile_ids, vec![1, 9]);
                assert_eq!(a.starting_bid, 550_000);
            }
            _ => panic!("Seharusnya langsung masuk fase lelang paket bank"),
        }
        // Masih ada 1 paket lagi di antrean (Jalur Kanan: Kuta Raja)
        assert_eq!(g.pending_auctions.len(), 1);
        assert_eq!(g.pending_auctions[0].tile_ids, vec![39]);
        assert_eq!(g.pending_auctions[0].starting_bid, 1_200_000);

        // P1 menawar 550k, P2 mundur -> P1 dapat kedua tanah di Jalur Bawah!
        g.place_bid(1, 550_000).unwrap();
        g.pass_auction(2).unwrap();
        assert_eq!(g.tile_states[1].owner, Some(1));
        assert_eq!(g.tile_states[9].owner, Some(1));

        // Otomatis lanjut ke paket ke-2 (Jalur Kanan: Kuta Raja)
        match &g.phase {
            TurnPhase::Auction(a) => {
                assert_eq!(a.tile_ids, vec![39]);
                assert_eq!(a.starting_bid, 1_200_000);
            }
            _ => panic!("Seharusnya lanjut ke paket lelang ke-2"),
        }
    }

    #[test]
    fn auction_and_trade_require_both_sides() {
        let mut g = setup_players(2);
        g.players[0].laps_completed = 1;
        g.players[0].position = 6;
        g.phase = TurnPhase::AwaitingBuyDecision { tile_id: 6 };
        g.start_auction(0).unwrap();

        g.place_bid(0, 500_000).unwrap();
        g.place_bid(1, 700_000).unwrap();
        g.pass_auction(0).unwrap();
        assert_eq!(g.tile_states[6].owner, Some(1));

        // Trade harus punya minimal 1 item/kas di kedua sisi
        assert!(g
            .propose_trade(0, 1, 1_000_000, vec![], 0, 0, vec![], 0)
            .is_err());
        let tid = g
            .propose_trade(0, 1, 1_000_000, vec![], 0, 0, vec![6], 0)
            .unwrap();
        g.respond_trade(1, tid, true).unwrap();
        assert_eq!(g.tile_states[6].owner, Some(0));
    }
}
