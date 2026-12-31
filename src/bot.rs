use crate::board::{ColorGroup, TileKind, BOARD_SIZE, JAIL_BAIL};
use crate::game::{GameState, TradeStatus, TurnPhase, MIN_AUCTION_INCREMENT};

/// Menjalankan tepat 1 langkah keputusan Bot AI jika saat ini ada Bot yang perlu bertindak.
/// Mengembalikan `true` jika Bot melakukan sesuatu (sehingga room perlu broadcast state).
pub fn step_bot(game: &mut GameState) -> bool {
    // 1. Cek apakah ada penawaran trade pending yang ditujukan kepada Bot
    if let Some((bot_id, trade_id, accept)) = evaluate_pending_bot_trade(game) {
        return game.respond_trade(bot_id, trade_id, accept).is_ok();
    }

    match &game.phase {
        TurnPhase::Lobby | TurnPhase::Finished { .. } => false,
        TurnPhase::Auction(a) => {
            let Some(bidder_id) = a.active_bidder() else {
                return false;
            };
            if !game.players[bidder_id].is_bot {
                return false;
            }
            let tile_id = a.tile_id;
            let current_bid = a.current_bid;
            let next_bid = if a.highest_bidder.is_none() {
                MIN_AUCTION_INCREMENT
            } else {
                current_bid + MIN_AUCTION_INCREMENT
            };
            let base_price = game.board[tile_id].purchase_price().unwrap_or(1_000_000);
            let max_willing = ((base_price as f64) * 1.15) as i64;
            let cash = game.players[bidder_id].cash;
            if next_bid <= max_willing && cash - next_bid >= 1_000_000 {
                game.place_bid(bidder_id, next_bid).is_ok()
            } else {
                game.pass_auction(bidder_id).is_ok()
            }
        }
        TurnPhase::DebtResolution(d) => {
            let debtor_id = d.debtor_id;
            if !game.players[debtor_id].is_bot {
                return false;
            }
            let amount = d.amount;
            if game.players[debtor_id].cash >= amount {
                return game.pay_debt(debtor_id).is_ok();
            }
            // Coba jual rumah/hotel dulu
            if let Some(tid) = find_sellable_house(game, debtor_id) {
                return game.sell_house(debtor_id, tid).is_ok();
            }
            // Coba gadai properti
            if let Some(tid) = find_mortgageable_tile(game, debtor_id) {
                return game.mortgage_property(debtor_id, tid).is_ok();
            }
            // Tidak ada cara lagi -> bangkrut
            game.declare_bankruptcy(debtor_id).is_ok()
        }
        TurnPhase::AwaitingRoll => {
            let pid = game.current_turn;
            if !game.players[pid].is_bot {
                return false;
            }
            if game.players[pid].in_jail {
                if game.players[pid].jail_free_cards > 0 {
                    return game.use_jail_free_card(pid).is_ok();
                }
                if game.players[pid].cash >= JAIL_BAIL + 2_000_000 && game.players[pid].jail_turns >= 1 {
                    return game.pay_jail_bail(pid).is_ok();
                }
            }
            game.roll_dice(pid).is_ok()
        }
        TurnPhase::AwaitingBuyDecision { tile_id } => {
            let pid = game.current_turn;
            if !game.players[pid].is_bot {
                return false;
            }
            let tid = *tile_id;
            let price = game.board[tid].purchase_price().unwrap_or(i64::MAX);
            // Bot membeli jika setelah beli masih punya cadangan minimal Rp 1.500.000
            if game.players[pid].cash >= price + 1_500_000 {
                game.buy_property(pid).is_ok()
            } else {
                game.start_auction(pid).is_ok()
            }
        }
        TurnPhase::AwaitingEndTurn => {
            let pid = game.current_turn;
            if !game.players[pid].is_bot {
                return false;
            }
            // Tebus gadai jika kas melimpah
            if let Some(tid) = find_unmortgageable_tile(game, pid) {
                return game.unmortgage_property(pid, tid).is_ok();
            }
            // Bangun rumah jika punya grup lengkap & kas cukup aman
            if let Some(tid) = find_buildable_tile(game, pid) {
                return game.build_house(pid, tid).is_ok();
            }
            game.end_turn(pid).is_ok()
        }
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
            outgoing_val += if game.tile_states[tid].mortgaged {
                base / 2
            } else {
                base
            };
        }
        let can_afford = game.players[bot_id].cash >= trade.request_cash + 1_000_000;
        let accept = can_afford && incoming_val >= (outgoing_val as f64 * 0.95) as i64;
        return Some((bot_id, trade.id, accept));
    }
    None
}

fn find_buildable_tile(game: &GameState, pid: usize) -> Option<usize> {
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
        if min_h >= 5 {
            continue;
        }
        for &tid in g.tiles() {
            if game.tile_states[tid].houses == min_h {
                if let TileKind::Property { house_cost, .. } = game.board[tid].kind {
                    if game.players[pid].cash >= house_cost + 2_500_000 {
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
