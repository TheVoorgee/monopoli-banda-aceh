use crate::board::{ColorGroup, TileKind, BOARD_SIZE, JAIL_BAIL};
use crate::cards::CardEffect;
use crate::game::{GameState, TradeOffer, TradeStatus, TurnPhase};

/// Bot minta harga berlipat untuk properti yang melengkapi set warna lawan.
const MONOPOLY_PREMIUM: i64 = 2;

/// Menjalankan tepat 1 langkah keputusan Bot AI jika saat ini ada Bot yang perlu bertindak.
pub fn step_bot(game: &mut GameState) -> bool {
    if !game.assets_locked() {
        if let Some((bot_id, trade_id, accept)) = evaluate_pending_bot_trade(game) {
            // Tawaran bisa basi (aset/uang pengirim sudah berubah); tolak supaya tidak dievaluasi
            // ulang selamanya dan menahan giliran bot.
            return game.respond_trade(bot_id, trade_id, accept).is_ok()
                || game.respond_trade(bot_id, trade_id, false).is_ok();
        }
    }

    match &game.phase {
        TurnPhase::Lobby | TurnPhase::Finished { .. } => false,
        TurnPhase::AwaitingTaxDecision(t) => {
            let pid = t.player_id;
            if !game.players[pid].is_automated() {
                return false;
            }
            // Bot selalu memakai Kartu Pemutihan Pajak jika pajak >= Rp 500.000 atau kas menipis
            let use_waiver = t.amount >= 500_000 || game.players[pid].cash < t.amount + 2_000_000;
            game.respond_tax(pid, use_waiver).is_ok()
        }
        TurnPhase::AwaitingCardChoice(c) => {
            let pid = c.player_id;
            if !game.players[pid].is_automated() || c.valid_targets.is_empty() {
                return false;
            }
            let target = pick_bot_card_target(game, pid, c.effect, &c.valid_targets);
            game.resolve_card_choice(pid, target).is_ok()
        }
        TurnPhase::Auction(a) => {
            let Some(bidder_id) = a.active_bidder() else {
                return false;
            };
            if !game.players[bidder_id].is_automated() {
                return false;
            }
            let next_bid = a.min_next_bid();
            let base_value = a.original_value.max(1_000_000);
            let max_willing = if a.is_bankruptcy_package {
                ((base_value as f64) * 0.85) as i64
            } else {
                ((base_value as f64) * 1.1) as i64
            };
            let cash = game.players[bidder_id].cash;
            if next_bid <= max_willing && cash - next_bid >= 1_000_000 {
                game.place_bid(bidder_id, next_bid).is_ok()
            } else {
                game.pass_auction(bidder_id).is_ok()
            }
        }
        TurnPhase::DebtResolution(d) => {
            let debtor_id = d.debtor_id;
            if !game.players[debtor_id].is_automated() {
                return false;
            }
            let amount = d.amount;
            if game.players[debtor_id].cash >= amount {
                return game.pay_debt(debtor_id).is_ok();
            }
            if let Some(tid) = find_sellable_house(game, debtor_id) {
                return game.sell_house(debtor_id, tid).is_ok();
            }
            if let Some(tid) = find_mortgageable_tile(game, debtor_id) {
                return game.mortgage_property(debtor_id, tid).is_ok();
            }
            game.declare_bankruptcy(debtor_id).is_ok()
        }
        TurnPhase::AwaitingRoll => {
            let pid = game.current_turn;
            if !game.players[pid].is_automated() {
                return false;
            }
            if game.players[pid].in_jail {
                if game.players[pid].jail_free_cards > 0 {
                    return game.use_jail_free_card(pid).is_ok();
                }
                if game.players[pid].cash >= JAIL_BAIL + 2_000_000
                    && game.players[pid].jail_turns >= 1
                {
                    return game.pay_jail_bail(pid).is_ok();
                }
            }
            game.roll_dice(pid).is_ok()
        }
        TurnPhase::AwaitingBuyDecision { tile_id } => {
            let pid = game.current_turn;
            if !game.players[pid].is_automated() {
                return false;
            }
            let tid = *tile_id;
            let price = game.effective_buy_price(pid, tid);
            if game.players[pid].cash >= price + 1_500_000 {
                game.buy_property(pid).is_ok()
            } else {
                game.start_auction(pid).is_ok()
            }
        }
        TurnPhase::AwaitingEndTurn => {
            let pid = game.current_turn;
            if !game.players[pid].is_automated() {
                return false;
            }
            if !game.players[pid].in_jail {
                if let Some(tid) = find_unmortgageable_tile(game, pid) {
                    return game.unmortgage_property(pid, tid).is_ok();
                }
                if let Some(tid) = find_buildable_tile(game, pid) {
                    return game.build_house(pid, tid).is_ok();
                }
            }
            game.end_turn(pid).is_ok()
        }
    }
}

fn pick_bot_card_target(
    game: &GameState,
    pid: usize,
    effect: CardEffect,
    targets: &[usize],
) -> usize {
    match effect {
        // Positif: pilih properti sewa tertinggi / harga tertinggi, atau lawan terkaya untuk Santet
        CardEffect::InvestasiBerhasil | CardEffect::HargaTanahNaik | CardEffect::RenovasiGratis => {
            *targets
                .iter()
                .max_by_key(|&&tid| game.calculate_rent(tid, pid, 7))
                .unwrap_or(&targets[0])
        }
        CardEffect::SantetOrang => *targets
            .iter()
            .max_by_key(|&&oid| game.players[oid].cash)
            .unwrap_or(&targets[0]),
        CardEffect::MalaikatPenolong => targets
            .iter()
            .copied()
            .find(|&oid| oid == pid)
            .unwrap_or(targets[0]),
        // Negatif: pilih properti paling murah / kerugian terkecil
        CardEffect::GempaBumi
        | CardEffect::KenaGusur
        | CardEffect::KebakaranRumah
        | CardEffect::JalanRusak => *targets
            .iter()
            .min_by_key(|&&tid| {
                (
                    game.tile_states[tid].houses,
                    game.board[tid].purchase_price().unwrap_or(0),
                )
            })
            .unwrap_or(&targets[0]),
        _ => targets[0],
    }
}

fn evaluate_pending_bot_trade(game: &GameState) -> Option<(usize, u64, bool)> {
    for trade in &game.trades {
        if trade.status != TradeStatus::Pending {
            continue;
        }
        let bot_id = trade.to_player;
        if !game.players[bot_id].is_bot || game.players[bot_id].bankrupt {
            continue;
        }
        let mut incoming_val = trade.offer_cash + (trade.offer_jail_cards as i64) * 500_000;
        for &tid in &trade.offer_tiles {
            let base = game.board[tid].purchase_price().unwrap_or(0);
            incoming_val += if game.tile_states[tid].mortgaged {
                base / 2
            } else {
                base
            };
        }
        let mut outgoing_val = trade.request_cash + (trade.request_jail_cards as i64) * 500_000;
        for &tid in &trade.request_tiles {
            let base = game.board[tid].purchase_price().unwrap_or(0);
            let value = if game.tile_states[tid].mortgaged {
                base / 2
            } else {
                base
            };
            outgoing_val += if completes_group(game, trade, tid) {
                value * MONOPOLY_PREMIUM
            } else {
                value
            };
        }
        let can_afford = game.players[bot_id].cash >= trade.request_cash + 1_000_000;
        let accept = can_afford && incoming_val >= (outgoing_val as f64 * 0.95) as i64;
        return Some((bot_id, trade.id, accept));
    }
    None
}

/// Apakah melepas `tile_id` membuat pengirim tawaran memiliki 1 set warna lengkap?
fn completes_group(game: &GameState, trade: &TradeOffer, tile_id: usize) -> bool {
    game.board[tile_id].color_group().is_some_and(|group| {
        group.tiles().iter().all(|t| {
            trade.request_tiles.contains(t)
                || (game.tile_states[*t].owner == Some(trade.from_player)
                    && !trade.offer_tiles.contains(t))
        })
    })
}

fn find_buildable_tile(game: &GameState, pid: usize) -> Option<usize> {
    let has_free = game.players[pid].free_upgrades > 0;
    let groups = [
        ColorGroup::Orange,
        ColorGroup::Red,
        ColorGroup::Yellow,
        ColorGroup::Pink,
        ColorGroup::LightBlue,
        ColorGroup::Green,
        ColorGroup::DarkBlue,
        ColorGroup::Brown,
    ];
    for g in groups {
        if !game.owns_full_group(pid, g) {
            continue;
        }
        if g.tiles().iter().any(|&tid| game.tile_states[tid].mortgaged) {
            continue;
        }
        let min_h = g
            .tiles()
            .iter()
            .map(|&tid| game.tile_states[tid].houses)
            .min()
            .unwrap_or(5);
        let bank_has_stock = match min_h {
            0..=3 => game.houses_remaining > 0,
            4 => game.hotels_remaining > 0,
            _ => false,
        };
        if !bank_has_stock {
            continue;
        }
        for &tid in g.tiles() {
            if game.tile_states[tid].houses == min_h {
                if let TileKind::Property { house_cost, .. } = game.board[tid].kind {
                    if has_free || game.players[pid].cash >= house_cost + 2_500_000 {
                        return Some(tid);
                    }
                }
            }
        }
    }
    None
}

fn find_unmortgageable_tile(game: &GameState, pid: usize) -> Option<usize> {
    for tid in 0..BOARD_SIZE {
        if game.tile_states[tid].owner == Some(pid) && game.tile_states[tid].mortgaged {
            if let Some(cost) = game.board[tid].unmortgage_cost() {
                if game.players[pid].cash >= cost + 3_000_000 {
                    return Some(tid);
                }
            }
        }
    }
    None
}

fn find_sellable_house(game: &GameState, pid: usize) -> Option<usize> {
    let mut best: Option<(usize, u8)> = None;
    for tid in 0..BOARD_SIZE {
        if game.tile_states[tid].owner == Some(pid) && game.tile_states[tid].houses > 0 {
            let h = game.tile_states[tid].houses;
            if best.map(|(_, bh)| h > bh).unwrap_or(true) {
                best = Some((tid, h));
            }
        }
    }
    best.map(|(tid, _)| tid)
}

fn find_mortgageable_tile(game: &GameState, pid: usize) -> Option<usize> {
    for tid in 0..BOARD_SIZE {
        if game.tile_states[tid].owner == Some(pid) && !game.tile_states[tid].mortgaged {
            if let Some(group) = game.board[tid].color_group() {
                if group.tiles().iter().any(|&t| game.tile_states[t].houses > 0) {
                    continue;
                }
            }
            return Some(tid);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::MAX_HOUSES_BANK;

    fn bots(count: usize, round_limit: Option<u32>) -> GameState {
        let mut g = GameState::new_lobby("Bot1".into(), count);
        g.players[0].is_bot = true;
        for i in 2..=count {
            g.add_player(format!("Bot{i}"), true).unwrap();
        }
        g.round_limit = round_limit;
        g.start_game(0).unwrap();
        g
    }

    /// Simulasi banyak game penuh: bot tidak boleh macet, kas tidak boleh minus,
    /// dan stok bangunan harus selalu cocok dengan isi papan.
    #[test]
    fn simulated_games_never_stall_and_keep_invariants() {
        const ROUNDS: u32 = 120;
        for game_no in 0..60 {
            let players = 2 + game_no % 5;
            let mut g = bots(players, Some(ROUNDS));
            let mut steps = 0;
            while !matches!(g.phase, TurnPhase::Finished { .. }) {
                assert!(
                    step_bot(&mut g),
                    "bot macet di ronde {} fase {:?}",
                    g.round_number,
                    g.phase
                );
                assert!(g.players.iter().all(|p| p.cash >= 0), "kas minus: {:?}", g.phase);
                let houses: u32 = g
                    .tile_states
                    .iter()
                    .map(|t| u32::from(t.houses % 5))
                    .sum();
                assert_eq!(
                    u32::from(g.houses_remaining),
                    u32::from(MAX_HOUSES_BANK).saturating_sub(houses)
                );
                steps += 1;
                assert!(steps < 200_000, "game tidak pernah selesai");
            }
            assert!(g.round_number <= ROUNDS);
        }
    }

    #[test]
    fn bot_keeps_playing_when_the_bank_runs_out_of_hotels() {
        let mut g = bots(2, None);
        for &t in ColorGroup::Orange.tiles() {
            g.tile_states[t].owner = Some(0);
            g.tile_states[t].houses = 4;
        }
        g.hotels_remaining = 0;
        g.players[0].cash = 100_000_000;
        g.phase = TurnPhase::AwaitingEndTurn;
        assert!(step_bot(&mut g));
        assert_eq!(g.current_turn, 1);
    }

    #[test]
    fn bot_rejects_a_trade_that_became_invalid() {
        let mut g = bots(2, None);
        g.players[0].is_bot = false;
        g.propose_trade(0, 1, 5_000_000, vec![], 0, 1_000_000, vec![], 0)
            .unwrap();
        g.players[0].cash = 0;
        assert!(step_bot(&mut g));
        assert_eq!(g.trades[0].status, TradeStatus::Rejected);
    }

    #[test]
    fn autopilot_plays_turns_but_never_answers_trades() {
        let mut g = bots(2, None);
        for p in &mut g.players {
            p.is_bot = false;
        }
        g.players[1].autopilot = true;
        g.tile_states[1].owner = Some(1);
        g.propose_trade(0, 1, 9_000_000, vec![], 0, 0, vec![1], 0)
            .unwrap();
        assert!(!step_bot(&mut g), "giliran manusia yang aktif tidak disentuh");
        g.current_turn = 1;
        assert!(step_bot(&mut g));
        assert_eq!(g.trades[0].status, TradeStatus::Pending);
        assert!(g.last_dice.is_some());
    }

    #[test]
    fn bot_charges_a_premium_for_completing_a_color_group() {
        let offer = |cash: i64| {
            let mut g = bots(2, None);
            g.players[0].is_bot = false;
            g.tile_states[37].owner = Some(0);
            g.tile_states[39].owner = Some(1);
            g.propose_trade(0, 1, cash, vec![], 0, 0, vec![39], 0).unwrap();
            step_bot(&mut g);
            g.trades[0].status.clone()
        };
        assert_eq!(offer(4_000_000), TradeStatus::Rejected);
        assert_eq!(offer(8_000_000), TradeStatus::Accepted);
    }
}
