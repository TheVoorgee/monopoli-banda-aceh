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
