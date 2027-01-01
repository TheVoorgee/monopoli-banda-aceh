use super::*;

impl GameState {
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

    pub(super) fn prune_closed_trades(&mut self) {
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


    pub(super) fn validate_trade_side(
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

}
