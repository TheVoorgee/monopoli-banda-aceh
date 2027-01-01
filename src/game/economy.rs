use super::*;

impl GameState {
    pub(super) fn charge_player(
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

    pub(super) fn active_bidders_from(&self, start_pid: usize) -> Vec<usize> {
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

    pub(super) fn start_next_pending_bank_auction(&mut self, resume_next_turn: bool) -> bool {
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

    pub(super) fn finalize_auction(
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


    pub(super) fn ensure_can_build(&self, player_id: usize) -> Result<(), String> {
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

    pub(super) fn ensure_can_manage_assets(&self, player_id: usize) -> Result<(), String> {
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

}
