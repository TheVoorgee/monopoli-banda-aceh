use rand::seq::SliceRandom;

use crate::board::{ColorGroup, TileKind, BOARD_SIZE, JAIL_BAIL};
use crate::cards::CardEffect;
use crate::game::{GameState, TradeOffer, TradeStatus, TurnPhase};

/// Bot minta harga berlipat untuk properti yang melengkapi set warna lawan.
const MONOPOLY_PREMIUM: i64 = 2;
/// Jarak antar tawaran trade dari bot yang sama, supaya pemain tidak dihujani tawaran.
const OFFER_COOLDOWN_ROUNDS: u32 = 4;
/// Umur minimal tawaran. Giliran bot berputar dalam belasan detik, terlalu cepat untuk dibaca manusia.
const OFFER_LIFETIME_ROUNDS: u32 = 2;
/// Kas yang selalu disisakan bot setelah menawar.
const OFFER_CASH_RESERVE: i64 = 2_000_000;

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
            if withdraw_stale_offer(game, pid) {
                return true;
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
            if offer_trade(game, pid) {
                return true;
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

/// Menjalankan 1 langkah untuk pemain yang kehabisan waktu. Gilirannya cukup diakhiri:
/// uangnya tidak dipakai untuk membangun atau menebus gadai tanpa seizinnya.
pub fn step_timed_out(game: &mut GameState, pid: usize) -> bool {
    if matches!(game.phase, TurnPhase::AwaitingEndTurn) {
        return game.end_turn(pid).is_ok();
    }
    let was_autopilot = std::mem::replace(&mut game.players[pid].autopilot, true);
    let moved = step_bot(game);
    game.players[pid].autopilot = was_autopilot;
    moved
}

/// Tawaran bot yang lama tidak dijawab dianggap tidak menarik.
fn withdraw_stale_offer(game: &mut GameState, pid: usize) -> bool {
    let p = &game.players[pid];
    let sent_at = p.next_offer_round.saturating_sub(OFFER_COOLDOWN_ROUNDS);
    if !p.is_bot || game.round_number < sent_at + OFFER_LIFETIME_ROUNDS {
        return false;
    }
    let stale = game
        .trades
        .iter()
        .find(|t| t.status == TradeStatus::Pending && t.from_player == pid)
        .map(|t| t.id);
    stale.is_some_and(|id| game.respond_trade(pid, id, false).is_ok())
}

/// Menawar 1 set warna yang sisanya dipegang satu lawan saja. Hanya untuk bot asli:
/// autopilot tidak boleh menjanjikan aset milik pemain yang sedang pergi.
fn offer_trade(game: &mut GameState, pid: usize) -> bool {
    if !game.players[pid].is_bot || game.round_number < game.players[pid].next_offer_round {
        return false;
    }
    let mut wanted: Vec<(usize, Vec<usize>)> = ColorGroup::ALL
        .iter()
        .filter_map(|group| missing_from_one_rival(game, pid, *group))
        .collect();
    wanted.shuffle(&mut rand::thread_rng());
    for (rival, tiles) in wanted {
        let Some((cash, swap)) = price_offer(game, pid, rival, &tiles) else {
            continue;
        };
        if game
            .propose_trade(pid, rival, cash, swap, 0, 0, tiles, 0)
            .is_ok()
        {
            game.players[pid].next_offer_round = game.round_number + OFFER_COOLDOWN_ROUNDS;
            return true;
        }
    }
    false
}

/// Petak yang belum dipunyai bot di `group`, asalkan semuanya milik satu lawan.
fn missing_from_one_rival(
    game: &GameState,
    pid: usize,
    group: ColorGroup,
) -> Option<(usize, Vec<usize>)> {
    let missing: Vec<usize> = group
        .tiles()
        .iter()
        .copied()
        .filter(|&t| game.tile_states[t].owner != Some(pid))
        .collect();
    if missing.is_empty() || missing.len() == group.tiles().len() {
        return None;
    }
    let rival = game.tile_states[missing[0]].owner?;
    missing
        .iter()
        .all(|&t| game.tile_states[t].owner == Some(rival))
        .then_some((rival, missing))
}

/// Tawaran senilai harga yang diminta bot sendiri untuk melepas set warna: uang dulu,
/// lalu properti lepas kalau kasnya tidak cukup. `None` jika tetap tidak terjangkau.
fn price_offer(
    game: &GameState,
    pid: usize,
    rival: usize,
    wanted: &[usize],
) -> Option<(i64, Vec<usize>)> {
    let mut due: i64 = wanted
        .iter()
        .map(|&t| tile_value(game, t) * MONOPOLY_PREMIUM)
        .sum();
    let budget = (game.players[pid].cash - OFFER_CASH_RESERVE).max(0);
    let mut spare: Vec<usize> = (0..BOARD_SIZE)
        .filter(|&t| game.tile_states[t].owner == Some(pid))
        .filter(|&t| match game.board[t].color_group() {
            // Jangan lepas warna yang sedang dikumpulkan, atau yang melengkapi set lawan.
            Some(g) => {
                let mine = g.tiles().iter().filter(|&&x| game.tile_states[x].owner == Some(pid));
                mine.count() == 1
                    && !g.tiles().contains(&wanted[0])
                    && !g
                        .tiles()
                        .iter()
                        .all(|&x| x == t || game.tile_states[x].owner == Some(rival))
            }
            None => true,
        })
        .collect();
    spare.sort_by_key(|&t| tile_value(game, t));
    let mut swap = Vec::new();
    while due > budget && swap.len() < 2 {
        // Cukup tanah termurah yang menutup kekurangan; kalau tidak ada, yang paling mahal.
        let short = due - budget;
        let pick = spare
            .iter()
            .position(|&t| tile_value(game, t) >= short)
            .or_else(|| spare.len().checked_sub(1))?;
        let tile = spare.remove(pick);
        due -= tile_value(game, tile);
        swap.push(tile);
    }
    (due <= budget).then_some((due.max(0), swap))
}

fn tile_value(game: &GameState, tile_id: usize) -> i64 {
    let base = game.board[tile_id].purchase_price().unwrap_or(0);
    if game.tile_states[tile_id].mortgaged {
        base / 2
    } else {
        base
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
            incoming_val += tile_value(game, tid);
        }
        let mut outgoing_val = trade.request_cash + (trade.request_jail_cards as i64) * 500_000;
        for &tid in &trade.request_tiles {
            let value = tile_value(game, tid);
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

    /// Tanpa trade, tanah terbagi rata dan mode "sampai bangkrut" nyaris tidak pernah selesai.
    /// Hasil ukur 1.600 game: 99% selesai sebelum ronde 400, jadi 75% memberi ruang untuk keberuntungan.
    #[test]
    fn bankruptcy_mode_normally_produces_a_winner() {
        const GAMES: usize = 40;
        let finished = (0..GAMES)
            .filter(|_| {
                let mut g = bots(4, Some(400));
                while !matches!(g.phase, TurnPhase::Finished { .. }) {
                    assert!(step_bot(&mut g));
                }
                g.players.iter().filter(|p| !p.bankrupt).count() == 1
            })
            .count();
        assert!(finished * 4 >= GAMES * 3, "hanya {finished} dari {GAMES} selesai");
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
    /// Bot 1 memegang Kuta Raja, pemain 0 memegang Baiturrahman. Giliran bot hampir selesai.
    fn bot_wants_dark_blue() -> GameState {
        let mut g = bots(2, None);
        g.players[0].is_bot = false;
        g.tile_states[39].owner = Some(1);
        g.tile_states[37].owner = Some(0);
        g.current_turn = 1;
        g.phase = TurnPhase::AwaitingEndTurn;
        g
    }

    #[test]
    fn bot_offers_the_same_premium_it_would_ask_for() {
        let mut g = bot_wants_dark_blue();
        assert!(step_bot(&mut g));
        let t = g.trades[0].clone();
        assert_eq!((t.from_player, t.to_player), (1, 0));
        assert_eq!(t.request_tiles, vec![37]);
        assert_eq!(t.offer_cash, tile_value(&g, 37) * MONOPOLY_PREMIUM);
        g.respond_trade(0, t.id, true).unwrap();
        assert!(g.owns_full_group(1, ColorGroup::DarkBlue));
    }

    #[test]
    fn bot_offers_once_then_waits_and_withdraws_when_ignored() {
        let mut g = bot_wants_dark_blue();
        assert!(step_bot(&mut g));
        assert!(step_bot(&mut g), "setelah menawar, giliran tetap diakhiri");
        assert_eq!((g.trades.len(), g.current_turn), (1, 0));
        g.current_turn = 1;
        assert!(step_bot(&mut g));
        assert_eq!(g.trades[0].status, TradeStatus::Pending, "pemain masih sempat membaca");

        g.current_turn = 1;
        g.phase = TurnPhase::AwaitingRoll;
        g.round_number += OFFER_LIFETIME_ROUNDS;
        assert!(step_bot(&mut g));
        assert_eq!(g.trades[0].status, TradeStatus::Cancelled);
        g.phase = TurnPhase::AwaitingEndTurn;
        assert!(step_bot(&mut g));
        assert_eq!(g.trades.len(), 1, "masih dalam jeda tawaran");
    }

    #[test]
    fn bot_adds_a_spare_property_when_cash_is_short() {
        let mut g = bot_wants_dark_blue();
        g.players[1].cash = 8_000_000;
        // Pelabuhan (2.000k) menutup kekurangan 1.000k, jadi Simpang Lima (3.200k) disimpan.
        g.tile_states[5].owner = Some(1);
        g.tile_states[34].owner = Some(1);
        assert!(step_bot(&mut g));
        let t = &g.trades[0];
        assert_eq!(t.offer_tiles, vec![5]);
        assert!(g.players[1].cash - t.offer_cash >= OFFER_CASH_RESERVE);
    }

    #[test]
    fn autopilot_never_offers_trades() {
        let mut g = bot_wants_dark_blue();
        g.players[1].is_bot = false;
        g.players[1].autopilot = true;
        assert!(step_bot(&mut g));
        assert!(g.trades.is_empty());
    }

    #[test]
    fn running_out_of_time_ends_the_turn_without_spending_money() {
        let mut g = bots(2, None);
        g.players[0].is_bot = false;
        g.players[0].cash = 100_000_000;
        for &t in ColorGroup::Orange.tiles() {
            g.tile_states[t].owner = Some(0);
        }
        g.phase = TurnPhase::AwaitingEndTurn;
        assert!(step_timed_out(&mut g, 0));
        assert_eq!((g.players[0].cash, g.current_turn), (100_000_000, 1));
        assert!(!g.players[0].autopilot);
    }
}
