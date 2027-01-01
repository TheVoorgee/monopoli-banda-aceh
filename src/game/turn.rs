use super::*;

impl GameState {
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

    pub(super) fn send_to_jail(&mut self, player_id: usize) {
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

    pub(super) fn grant_start_payday(&mut self, player_id: usize) {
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

    pub(super) fn advance_player_steps(&mut self, player_id: usize, steps: usize, dice_total: usize) {
        let old_pos = self.players[player_id].position;
        let new_pos = (old_pos + steps) % BOARD_SIZE;
        if old_pos + steps >= BOARD_SIZE {
            self.grant_start_payday(player_id);
        }
        self.players[player_id].position = new_pos;
        self.record_move(player_id, old_pos, new_pos, false);
        self.resolve_landing(player_id, dice_total);
    }

    pub(super) fn finish_move_phase(&mut self) {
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

    pub(super) fn owned_tiles_of(&self, player_id: usize) -> Vec<usize> {
        (0..BOARD_SIZE)
            .filter(|&tid| self.tile_states[tid].owner == Some(player_id))
            .collect()
    }

    pub(super) fn buildable_tiles_of(&self, player_id: usize) -> Vec<usize> {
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

    pub(super) fn trigger_tax(&mut self, player_id: usize, amount: i64, reason: String) {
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

    pub(super) fn maybe_trigger_tukang_parkir(&mut self, player_id: usize, tile_id: usize) {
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

    pub(super) fn resolve_landing(&mut self, player_id: usize, dice_total: usize) {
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

    pub(super) fn calculate_rent_raw(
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

    pub(super) fn group_has_mortgaged(&self, group: ColorGroup) -> bool {
        group
            .tiles()
            .iter()
            .any(|&tid| self.tile_states[tid].mortgaged)
    }

    pub(super) fn group_has_buildings(&self, group: ColorGroup) -> bool {
        group
            .tiles()
            .iter()
            .any(|&tid| self.tile_states[tid].houses > 0)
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

    pub(super) fn tick_player_turn_effects(&mut self, pid: usize) {
        self.players[pid].mati_lampu_turns = self.players[pid].mati_lampu_turns.saturating_sub(1);
        self.players[pid].orang_dalam_turns = self.players[pid].orang_dalam_turns.saturating_sub(1);
        for st in &mut self.tile_states {
            if st.owner == Some(pid) {
                st.double_rent_turns = st.double_rent_turns.saturating_sub(1);
                st.broken_road_turns = st.broken_road_turns.saturating_sub(1);
            }
        }
    }

    pub(super) fn advance_to_next_player(&mut self) {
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

    pub(super) fn finish_by_round_limit(&mut self) {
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

}
