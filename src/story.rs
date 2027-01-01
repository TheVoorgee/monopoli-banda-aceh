//! Cerita permainan: kejadian penting yang tampil di tengah papan, statistik tiap pemain,
//! dan hasil akhir (peringkat, grafik kekayaan, gelar).

use serde::{Deserialize, Serialize};

use crate::board::ColorGroup;
use crate::cards::DeckKind;
use crate::game::{format_rp, GameState};

/// Momen ikut terkirim di setiap broadcast, jadi cukup simpan yang terbaru. Satu langkah
/// menghasilkan paling banyak beberapa momen.
const MAX_MOMENTS: usize = 8;
/// Gelar yang nilainya sama dibagi paling banyak sebanyak ini; lebih dari itu tidak istimewa lagi.
const MAX_SHARED_AWARD: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MomentKind {
    Pemutihan,
    Penghitaman,
    Bonus,
    Sabang,
    Jail,
    Parkir,
    Buy,
    Rent,
    Auction,
    /// Satu set warna baru saja lengkap
    Set,
    Hotel,
    Trade,
    Bankrupt,
}

impl From<DeckKind> for MomentKind {
    fn from(deck: DeckKind) -> Self {
        match deck {
            DeckKind::Pemutihan => MomentKind::Pemutihan,
            DeckKind::Penghitaman => MomentKind::Penghitaman,
        }
    }
}

/// Satu kejadian penting. Klien menyusun tampilannya dari `kind`; teks hanya diisi
/// untuk hal yang tidak bisa ditebak klien (isi kartu, celetukan tukang parkir).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Moment {
    /// Selalu naik, supaya klien tahu mana yang belum ditampilkan
    pub id: u64,
    pub kind: MomentKind,
    pub player_id: usize,
    pub other_id: Option<usize>,
    pub tile_id: Option<usize>,
    /// Uang dari sudut pandang `player_id`: negatif = keluar
    pub amount: i64,
    pub title: String,
    pub text: String,
    pub note: String,
    pub icon: String,
}

impl Moment {
    pub fn new(kind: MomentKind, player_id: usize) -> Self {
        Self {
            id: 0,
            kind,
            player_id,
            other_id: None,
            tile_id: None,
            amount: 0,
            title: String::new(),
            text: String::new(),
            note: String::new(),
            icon: String::new(),
        }
    }

    pub fn with(mut self, other_id: usize) -> Self {
        self.other_id = Some(other_id);
        self
    }

    pub fn at(mut self, tile_id: usize) -> Self {
        self.tile_id = Some(tile_id);
        self
    }

    pub fn money(mut self, amount: i64) -> Self {
        self.amount = amount;
        self
    }

    pub fn titled(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }
}

/// Catatan satu pemain selama satu permainan, dipakai untuk membagikan gelar.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerStats {
    pub rent_received: i64,
    /// Sewa, pajak, denda, dan parkir. Belanja properti dan trade tidak termasuk.
    pub paid_out: i64,
    pub jail_visits: u32,
    pub trades: u32,
    pub parking_hits: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankEntry {
    pub player_id: usize,
    pub worth: i64,
    /// Ronde saat pemain bangkrut; `None` = bertahan sampai akhir
    pub bankrupt_round: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Award {
    pub id: String,
    pub title: String,
    pub player_ids: Vec<usize>,
    /// Alasan singkat, misalnya "7 properti"
    pub detail: String,
}

/// Hasil akhir. Baru diisi ketika permainan selesai.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSummary {
    pub ranking: Vec<RankEntry>,
    /// `worth[ronde][pemain]`; indeks 0 adalah modal awal
    pub worth: Vec<Vec<i64>>,
    pub awards: Vec<Award>,
}

impl GameState {
    pub(crate) fn push_moment(&mut self, mut moment: Moment) {
        moment.id = self.next_moment_id;
        self.next_moment_id += 1;
        self.moments.push(moment);
        if self.moments.len() > MAX_MOMENTS {
            self.moments.remove(0);
        }
    }

    /// Melaporkan properti yang baru berpindah ke `player_id`. Set warna yang baru lengkap
    /// lebih penting daripada cara mendapatkannya, jadi `otherwise` hanya dipakai kalau
    /// tidak ada set yang lengkap.
    pub(crate) fn announce_ownership(
        &mut self,
        player_id: usize,
        tiles: &[usize],
        otherwise: Option<Moment>,
    ) {
        let completed: Vec<ColorGroup> = ColorGroup::ALL
            .into_iter()
            .filter(|group| {
                group.tiles().iter().any(|tid| tiles.contains(tid))
                    && self.owns_full_group(player_id, *group)
            })
            .collect();
        if completed.is_empty() {
            if let Some(moment) = otherwise {
                self.push_moment(moment);
            }
            return;
        }
        for group in completed {
            let tile = group.tiles()[0];
            self.push_moment(
                Moment::new(MomentKind::Set, player_id)
                    .at(tile)
                    .titled(group.label()),
            );
        }
    }

    /// Mencatat kekayaan semua pemain sebagai satu titik pada grafik.
    pub(crate) fn record_worth(&mut self) {
        let worth = (0..self.players.len()).map(|id| self.net_worth(id)).collect();
        self.worth_history.push(worth);
    }

    /// Yang bertahan diurutkan menurut kekayaan (seri: uang tunai, lalu urutan main),
    /// disusul yang bangkrut dari yang paling lama bertahan.
    pub(crate) fn ranking(&self) -> Vec<RankEntry> {
        let mut alive: Vec<usize> = self
            .players
            .iter()
            .filter(|p| !p.bankrupt)
            .map(|p| p.id)
            .collect();
        alive.sort_by_key(|&id| {
            std::cmp::Reverse((
                self.net_worth(id),
                self.players[id].cash,
                std::cmp::Reverse(id),
            ))
        });
        let survivors = alive.into_iter().map(|player_id| RankEntry {
            player_id,
            worth: self.net_worth(player_id),
            bankrupt_round: None,
        });
        let fallen = self
            .bankruptcies
            .iter()
            .rev()
            .map(|&(player_id, round)| RankEntry {
                player_id,
                worth: 0,
                bankrupt_round: Some(round),
            });
        survivors.chain(fallen).collect()
    }

    pub(crate) fn write_summary(&mut self) {
        self.summary = Some(GameSummary {
            ranking: self.ranking(),
            worth: self.worth_history.clone(),
            awards: self.awards(),
        });
    }

    fn awards(&self) -> Vec<Award> {
        let count = |n: u32| i64::from(n);
        let of = |score: &dyn Fn(usize) -> i64| -> Vec<i64> {
            (0..self.players.len()).map(score).collect()
        };
        let owned = |id: usize| {
            self.tile_states
                .iter()
                .filter(|st| st.owner == Some(id))
                .count() as i64
        };
        let stats = |id: usize| &self.players[id].stats;

        [
            award("juragan_tanah", "Juragan Tanah", of(&owned), |n| {
                format!("{n} properti")
            }),
            award(
                "raja_sewa",
                "Raja Sewa",
                of(&|id| stats(id).rent_received),
                |n| format!("terima {}", format_rp(n)),
            ),
            award(
                "dompet_bocor",
                "Dompet Bocor",
                of(&|id| stats(id).paid_out),
                |n| format!("bayar {}", format_rp(n)),
            ),
            award(
                "langganan_penjara",
                "Langganan Penjara",
                of(&|id| count(stats(id).jail_visits)),
                |n| format!("{n} kali masuk"),
            ),
            award(
                "tukang_nego",
                "Tukang Nego",
                of(&|id| count(stats(id).trades)),
                |n| format!("{n} trade"),
            ),
            award(
                "korban_parkir",
                "Korban Parkir",
                of(&|id| count(stats(id).parking_hits)),
                |n| format!("{n} kali kena parkir"),
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// Gelar untuk nilai tertinggi. Tidak diberikan kalau semua nol atau terlalu banyak yang seri.
fn award(
    id: &str,
    title: &str,
    scores: Vec<i64>,
    detail: impl Fn(i64) -> String,
) -> Option<Award> {
    let best = scores.iter().copied().max().filter(|&best| best > 0)?;
    let player_ids: Vec<usize> = (0..scores.len()).filter(|&i| scores[i] == best).collect();
    (player_ids.len() <= MAX_SHARED_AWARD).then(|| Award {
        id: id.into(),
        title: title.into(),
        player_ids,
        detail: detail(best),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{FinishReason, TurnPhase};

    fn game(players: usize) -> GameState {
        let mut g = GameState::new_lobby("Rafi".into(), 6);
        g.card_config.tukang_parkir_chance_pct = 0;
        for i in 1..players {
            g.add_player(format!("Pemain{}", i + 1), false).unwrap();
        }
        g.start_game(0).unwrap();
        for p in &mut g.players {
            p.laps_completed = 1;
        }
        g
    }

    fn give(g: &mut GameState, player_id: usize, tiles: &[usize]) {
        for &tid in tiles {
            g.tile_states[tid].owner = Some(player_id);
        }
    }

    fn kinds(g: &GameState) -> Vec<MomentKind> {
        g.moments.iter().map(|m| m.kind).collect()
    }

    fn bankrupt(g: &mut GameState, player_id: usize, creditor_id: usize) {
        g.players[player_id].cash = 0;
        g.players[player_id].position = 0;
        g.current_turn = player_id;
        g.phase = TurnPhase::AwaitingRoll;
        give(g, creditor_id, &[3]);
        g.roll_dice_with_values(player_id, 1, 2).unwrap();
        g.declare_bankruptcy(player_id).unwrap();
    }

    #[test]
    fn completing_a_colour_set_replaces_the_purchase_moment() {
        let mut g = game(2);
        g.phase = TurnPhase::AwaitingBuyDecision { tile_id: 1 };
        g.buy_property(0).unwrap();
        assert_eq!(kinds(&g), [MomentKind::Buy]);

        g.phase = TurnPhase::AwaitingBuyDecision { tile_id: 3 };
        g.buy_property(0).unwrap();
        assert_eq!(kinds(&g), [MomentKind::Buy, MomentKind::Set]);
        assert_eq!(g.moments[1].title, "Pesisir Utara");
        assert!(g.moments[1].id > g.moments[0].id);
    }

    #[test]
    fn trade_reports_the_deal_and_the_set_it_completes() {
        let mut g = game(2);
        give(&mut g, 0, &[1, 5]);
        give(&mut g, 1, &[3]);
        let id = g
            .propose_trade(0, 1, 0, vec![5], 0, 0, vec![3], 0)
            .unwrap();
        g.respond_trade(1, id, true).unwrap();
        assert_eq!(kinds(&g), [MomentKind::Trade, MomentKind::Set]);
        assert_eq!(g.moments[1].player_id, 0);
        assert_eq!(g.players[0].stats.trades, 1);
        assert_eq!(g.players[1].stats.trades, 1);
    }

    #[test]
    fn rent_is_counted_for_both_sides_even_when_paid_as_a_debt() {
        let mut g = game(2);
        give(&mut g, 1, &[3]);
        g.players[0].cash = 1_000;
        g.roll_dice_with_values(0, 1, 2).unwrap();
        assert!(matches!(g.phase, TurnPhase::DebtResolution(_)));
        assert_eq!(g.players[1].stats.rent_received, 0);

        let rent = -g.moments.last().unwrap().amount;
        assert!(rent > 0);
        g.players[0].cash = rent;
        g.pay_debt(0).unwrap();
        assert_eq!(g.players[1].stats.rent_received, rent);
        assert_eq!(g.players[0].stats.paid_out, rent);
    }

    #[test]
    fn only_recent_moments_are_kept_and_ids_keep_rising() {
        let mut g = game(2);
        for _ in 0..MAX_MOMENTS + 3 {
            g.push_moment(Moment::new(MomentKind::Jail, 0));
        }
        assert_eq!(g.moments.len(), MAX_MOMENTS);
        assert_eq!(g.moments.last().unwrap().id, MAX_MOMENTS as u64 + 3);
    }

    #[test]
    fn last_standing_ranks_the_fallen_by_how_long_they_survived() {
        let mut g = game(3);
        bankrupt(&mut g, 2, 1);
        while !matches!(g.phase, TurnPhase::AwaitingRoll) {
            let bidder = match &g.phase {
                TurnPhase::Auction(a) => a.active_bidder().unwrap(),
                other => panic!("fase tak terduga: {other:?}"),
            };
            g.pass_auction(bidder).unwrap();
        }
        assert!(g.summary.is_none());
        bankrupt(&mut g, 0, 1);
        assert!(matches!(
            g.phase,
            TurnPhase::Finished {
                winner_id: 1,
                reason: FinishReason::LastStanding
            }
        ));
        let summary = g.summary.as_ref().unwrap();
        let order: Vec<usize> = summary.ranking.iter().map(|r| r.player_id).collect();
        assert_eq!(order, [1, 0, 2]);
        assert_eq!(summary.ranking[0].bankrupt_round, None);
        assert!(summary.ranking[2].bankrupt_round.is_some());
        assert_eq!(kinds(&g).last(), Some(&MomentKind::Bankrupt));
    }

    #[test]
    fn worth_history_has_one_point_per_round_plus_the_start() {
        let mut g = game(2);
        g.round_limit = Some(10);
        while !matches!(g.phase, TurnPhase::Finished { .. }) {
            let current = g.current_turn;
            g.phase = TurnPhase::AwaitingEndTurn;
            g.end_turn(current).unwrap();
        }
        let summary = g.summary.as_ref().unwrap();
        assert_eq!(summary.worth.len(), 11);
        assert!(summary.worth.iter().all(|point| point.len() == 2));
    }

    #[test]
    fn awards_skip_zero_scores_and_crowded_ties() {
        let detail = |n: i64| n.to_string();
        assert!(award("a", "A", vec![0, 0], detail).is_none());
        assert!(award("a", "A", vec![4, 4, 4], detail).is_none());
        assert_eq!(award("a", "A", vec![4, 1, 4], detail).unwrap().player_ids, [0, 2]);
        assert_eq!(award("a", "A", vec![1, 9], detail).unwrap().detail, "9");
    }

    #[test]
    fn rematch_forgets_the_previous_story() {
        let mut g = game(2);
        g.players[0].stats.trades = 3;
        bankrupt(&mut g, 0, 1);
        g.reset_to_lobby().unwrap();
        assert!(g.moments.is_empty() && g.summary.is_none());
        assert_eq!(g.players[0].stats.trades, 0);
    }
}
