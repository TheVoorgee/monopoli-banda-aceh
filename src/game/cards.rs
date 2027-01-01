use super::*;

impl GameState {
    // ================= SISTEM KARTU PEMUTIHAN & PENGHITAMAN =================
    pub(super) fn trigger_deck_draw(&mut self, player_id: usize, deck: DeckKind) {
        let Some(card) = self.draw_from_deck(deck) else {
            self.push_log(
                "info",
                format!("Deck {} sedang kosong sementara.", deck.label()),
            );
            self.finish_move_phase();
            return;
        };
        self.apply_card_def(player_id, card);
    }

    pub fn apply_card_def(&mut self, player_id: usize, card: CardDef) {
        let cfg = self.card_config.clone();
        let pname = self.players[player_id].name.clone();
        let log_kind = match card.deck {
            DeckKind::Pemutihan => "pemutihan",
            DeckKind::Penghitaman => "penghitaman",
        };
        let mut result_note = String::new();
        let mut needs_choice: Option<CardChoiceState> = None;
        let mut handled_phase_transition = false;

        match card.effect {
            // ================= 17 PEMUTIHAN =================
            CardEffect::PemutihanPajak => {
                self.players[player_id].tax_waiver_cards += 1;
                result_note = "Kartu disimpan di inventaris. Bisa dipakai saat kena pajak.".into();
            }
            CardEffect::PulangKampung => {
                let old_pos = self.players[player_id].position;
                self.players[player_id].position = START_TILE;
                self.record_move(player_id, old_pos, START_TILE, false);
                self.grant_start_payday(player_id);
                result_note = "Berpindah ke petak Mulai dan menerima gaji Rp 2.000k.".into();
            }
            CardEffect::OrangDalam => {
                // 2 => tetap aktif saat giliran sendiri berikutnya (berkurang 1 di awal giliran berikut -> 1)
                self.players[player_id].orang_dalam_turns = 2;
                result_note = "Bebas sewa aktif untuk properti lawan berikutnya.".into();
            }
            CardEffect::RezekiAnakSoleh => {
                let steps = ((cfg.rezeki_max - cfg.rezeki_min) / cfg.rezeki_step).max(0) as u64;
                let pick = rand::thread_rng().gen_range(0..=steps) as i64;
                let amount = cfg.rezeki_min + pick * cfg.rezeki_step;
                self.players[player_id].cash += amount;
                result_note = format!("Alhamdulillah. Terima {} dari Bank.", format_rp(amount));
            }
            CardEffect::SantunanPemerintah => {
                self.players[player_id].cash += cfg.santunan_pemerintah;
                result_note = format!("Terima {} dari Bank.", format_rp(cfg.santunan_pemerintah));
            }
            CardEffect::WarisanKeluarga => {
                let count = self.owned_tiles_of(player_id).len() as i64;
                let amount = if count > 0 {
                    count * cfg.warisan_per_property
                } else {
                    cfg.warisan_fallback
                };
                self.players[player_id].cash += amount;
                result_note = format!(
                    "Terima {} ({count} properti dimiliki).",
                    format_rp(amount)
                );
            }
            CardEffect::InvestasiBerhasil => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    self.players[player_id].cash += cfg.investasi_fallback;
                    result_note = format!(
                        "Belum memiliki properti, terima dana investasi dasar {} dari Bank.",
                        format_rp(cfg.investasi_fallback)
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu untuk menerima dividen 2× lipat sewanya."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::DiskonBeliTanah => {
                self.players[player_id].land_discount_pct = cfg.diskon_beli_tanah_pct;
                result_note = format!(
                    "Diskon {}% aktif untuk pembelian 1 properti kosong berikutnya.",
                    cfg.diskon_beli_tanah_pct
                );
            }
            CardEffect::RenovasiGratis => {
                let buildable = self.buildable_tiles_of(player_id);
                if buildable.is_empty() {
                    self.players[player_id].free_upgrades =
                        self.players[player_id].free_upgrades.saturating_add(1);
                    result_note =
                        "Belum ada set warna siap bangun, 1× Tiket Renovasi Gratis disimpan di inventaris."
                            .into();
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti yang memenuhi syarat untuk dibangun gratis."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: buildable,
                    });
                }
            }
            CardEffect::HargaTanahNaik => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    self.players[player_id].cash += cfg.harga_tanah_naik_fallback;
                    result_note = format!(
                        "Belum memiliki properti, terima kompensasi pasar {}.",
                        format_rp(cfg.harga_tanah_naik_fallback)
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu agar sewanya naik 2× hingga giliranmu berikutnya."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::GantiRugi => {
                self.players[player_id].cash += cfg.ganti_rugi;
                result_note = format!("Terima kompensasi {} dari Bank.", format_rp(cfg.ganti_rugi));
            }
            CardEffect::GotongRoyong => {
                let total = self.collect_from_all_others(player_id, cfg.gotong_royong_per_player);
                result_note = format!("Total terkumpul {} dari semua pemain lain.", format_rp(total));
            }
            CardEffect::Kenduri => {
                let total = self.collect_from_all_others(player_id, cfg.kenduri_per_player);
                result_note = format!("Total iuran kenduri {} diterima.", format_rp(total));
            }
            CardEffect::SantetOrang => {
                let others: Vec<usize> = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.id != player_id)
                    .map(|p| p.id)
                    .collect();
                if others.is_empty() {
                    result_note = "Tidak ada pemain lawan aktif untuk ditarget.".into();
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 pemain lawan yang akan melewatkan 1 giliran berikutnya."
                            .into(),
                        target_kind: CardTargetKind::Player,
                        valid_targets: others,
                    });
                }
            }
            CardEffect::DanaDesaCair => {
                let count = self.owned_tiles_of(player_id).len() as i64;
                let amount = cfg.dana_desa_base + count * cfg.dana_desa_per_property;
                self.players[player_id].cash += amount;
                result_note = format!(
                    "Terima {} (dasar {} + bonus {count} properti).",
                    format_rp(amount),
                    format_rp(cfg.dana_desa_base)
                );
            }
            CardEffect::BebasPenjara => {
                self.players[player_id].jail_free_cards += 1;
                result_note = "Kartu Bebas Penjara disimpan di inventaris.".into();
            }
            CardEffect::MalaikatPenolong => {
                let jailed: Vec<usize> = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.in_jail)
                    .map(|p| p.id)
                    .collect();
                if jailed.is_empty() {
                    self.players[player_id].cash += cfg.malaikat_penolong_fallback;
                    result_note = format!(
                        "Tidak ada pemain di Penjara, terima hadiah kebaikan {} dari Bank.",
                        format_rp(cfg.malaikat_penolong_fallback)
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 pemain di Penjara untuk dibebaskan secara gratis.".into(),
                        target_kind: CardTargetKind::Player,
                        valid_targets: jailed,
                    });
                }
            }

            // ================= 17 PENGHITAMAN =================
            CardEffect::KenaTilangSimpang5 => {
                result_note = format!(
                    "Bayar denda tilang {} ke Bank.",
                    format_rp(cfg.tilang_simpang_5)
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.tilang_simpang_5,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::BayarOrmas => {
                let count = self.owned_tiles_of(player_id).len() as i64;
                let amount = (count * cfg.ormas_per_property).max(cfg.ormas_min);
                result_note = format!(
                    "Bayar {} ({count} properti) ke Bank.",
                    format_rp(amount)
                );
                self.charge_player(player_id, Creditor::Bank, amount, card.title.clone(), true);
            }
            CardEffect::BayarParkir => {
                result_note = format!("Bayar parkir {} ke Bank.", format_rp(cfg.bayar_parkir));
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.bayar_parkir,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::MemuliakanTamu => {
                self.players[player_id].memuliakan_tamu_active = true;
                result_note =
                    "Tamu berikutnya yang singgah di propertimu akan kamu bayar sebesar sewa normal."
                        .into();
            }
            CardEffect::GempaBumi => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    result_note = format!(
                        "Belum memiliki properti, bayar biaya tanggap darurat {} ke Bank.",
                        format_rp(cfg.gempa_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.gempa_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu yang terdampak Gempa Bumi (turun 1 tingkat, atau kembali ke Bank jika tanah kosong)."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::MatiLampu => {
                self.players[player_id].mati_lampu_turns = cfg.mati_lampu_rounds;
                result_note = format!(
                    "Semua propertimu tidak menghasilkan sewa selama {} putaran penuh.",
                    cfg.mati_lampu_rounds
                );
            }
            CardEffect::PerpanjangSim => {
                result_note = format!(
                    "Bayar biaya perpanjangan SIM {} ke Bank.",
                    format_rp(cfg.perpanjang_sim)
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.perpanjang_sim,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::KenaRazia => {
                let roll = rand::thread_rng().gen_range(1..=6) as i64;
                let fine = roll * cfg.razia_per_die_pip;
                result_note = format!(
                    "Dadu Razia keluar angka {roll}, bayar denda {} ke Bank.",
                    format_rp(fine)
                );
                self.charge_player(player_id, Creditor::Bank, fine, card.title.clone(), true);
            }
            CardEffect::KenaGusur => {
                let built: Vec<usize> = self
                    .owned_tiles_of(player_id)
                    .into_iter()
                    .filter(|&tid| self.tile_states[tid].houses > 0)
                    .collect();
                let candidates = if !built.is_empty() {
                    built
                } else {
                    self.owned_tiles_of(player_id)
                };
                if candidates.is_empty() {
                    result_note = format!(
                        "Belum memiliki properti, bayar biaya relokasi {} ke Bank.",
                        format_rp(cfg.gusur_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.gusur_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti milikmu yang Kena Gusur (seluruh bangunan diratakan menjadi tanah kosong)."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: candidates,
                    });
                }
            }
            CardEffect::MenyantuniOrangMiskin => {
                let poorest = self
                    .players
                    .iter()
                    .filter(|p| !p.bankrupt && p.id != player_id)
                    .min_by_key(|p| (p.cash, p.id))
                    .map(|p| (p.id, p.name.clone()));
                if let Some((pid, target_name)) = poorest {
                    let raw = (self.players[player_id].cash.max(0)
                        * cfg.menyantuni_miskin_pct as i64)
                        / 100;
                    let amount = (raw / 10_000) * 10_000;
                    if amount > 0 {
                        self.players[player_id].cash -= amount;
                        self.players[pid].cash += amount;
                        result_note = format!(
                            "Transfer {}% kas ({}) kepada {target_name}.",
                            cfg.menyantuni_miskin_pct,
                            format_rp(amount)
                        );
                    } else {
                        result_note = "Kas terlalu kecil untuk ditransfer (Rp 0).".into();
                    }
                } else {
                    result_note = "Tidak ada pemain lawan aktif.".into();
                }
            }
            CardEffect::BerkasHilang => {
                self.players[player_id].skip_turns =
                    self.players[player_id].skip_turns.saturating_add(1);
                result_note = format!(
                    "Bayar biaya administrasi {} ke Bank dan lewatkan 1 giliran berikutnya.",
                    format_rp(cfg.berkas_hilang_fee)
                );
                self.charge_player(
                    player_id,
                    Creditor::Bank,
                    cfg.berkas_hilang_fee,
                    card.title.clone(),
                    true,
                );
            }
            CardEffect::PajakMendadak => {
                let total_prop_val: i64 = self
                    .owned_tiles_of(player_id)
                    .into_iter()
                    .map(|tid| self.board[tid].purchase_price().unwrap_or(0))
                    .sum();
                let tax_amt = if total_prop_val > 0 {
                    let raw = (total_prop_val * cfg.pajak_mendadak_pct as i64) / 100;
                    (((raw + 5_000) / 10_000) * 10_000).max(50_000)
                } else {
                    cfg.pajak_mendadak_fallback
                };
                result_note = format!(
                    "Tagihan pajak aset {}% sebesar {}.",
                    cfg.pajak_mendadak_pct,
                    format_rp(tax_amt)
                );
                self.push_log(
                    log_kind,
                    format!(
                        "{pname} menarik kartu {} \"{}\": {result_note}",
                        card.deck.label(),
                        card.title
                    ),
                );
                self.push_moment(
                    Moment::new(card.deck.into(), player_id)
                        .titled(card.title.clone())
                        .text(card.text.clone())
                        .icon(card.icon.clone())
                        .note(result_note),
                );
                self.trigger_tax(player_id, tax_amt, "Pajak Mendadak (Kartu Penghitaman)".into());
                return;
            }
            CardEffect::KebakaranRumah => {
                let built: Vec<usize> = self
                    .owned_tiles_of(player_id)
                    .into_iter()
                    .filter(|&tid| self.tile_states[tid].houses > 0)
                    .collect();
                if built.is_empty() {
                    result_note = format!(
                        "Belum memiliki bangunan rumah/hotel, bayar biaya pemadam {} ke Bank.",
                        format_rp(cfg.kebakaran_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.kebakaran_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: "Pilih 1 properti berbangunan milikmu yang terdampak Kebakaran (turun 1 tingkat)."
                            .into(),
                        target_kind: CardTargetKind::Property,
                        valid_targets: built,
                    });
                }
            }
            CardEffect::JalanRusak => {
                let owned = self.owned_tiles_of(player_id);
                if owned.is_empty() {
                    result_note = format!(
                        "Belum memiliki properti, bayar iuran perbaikan jalan {} ke Bank.",
                        format_rp(cfg.jalan_rusak_fallback)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Bank,
                        cfg.jalan_rusak_fallback,
                        card.title.clone(),
                        true,
                    );
                } else {
                    needs_choice = Some(CardChoiceState {
                        player_id,
                        deck: card.deck,
                        card_title: card.title.clone(),
                        card_icon: card.icon.clone(),
                        effect: card.effect,
                        prompt: format!(
                            "Pilih 1 properti milikmu yang Jalan Rusak (tidak menghasilkan sewa selama {} putaran).",
                            cfg.jalan_rusak_rounds
                        ),
                        target_kind: CardTargetKind::Property,
                        valid_targets: owned,
                    });
                }
            }
            CardEffect::SalahTransfer => {
                let next_p = self.next_active_player_after(player_id);
                if let Some(nid) = next_p {
                    let next_name = self.players[nid].name.clone();
                    result_note = format!(
                        "Salah transfer {} kepada {next_name}.",
                        format_rp(cfg.salah_transfer_amount)
                    );
                    self.charge_player(
                        player_id,
                        Creditor::Player { player_id: nid },
                        cfg.salah_transfer_amount,
                        format!("Salah Transfer kepada {next_name}"),
                        false,
                    );
                } else {
                    result_note = "Tidak ada pemain berikutnya.".into();
                }
            }
            CardEffect::BangkrutMendadak => {
                let raw = (self.players[player_id].cash.max(0)
                    * cfg.bangkrut_mendadak_pct as i64)
                    / 100;
                let fine = (raw / 10_000) * 10_000;
                result_note = format!(
                    "Bayar denda {}% uang tunai ({}) ke Bank.",
                    cfg.bangkrut_mendadak_pct,
                    format_rp(fine)
                );
                if fine > 0 {
                    self.charge_player(player_id, Creditor::Bank, fine, card.title.clone(), true);
                }
            }
            CardEffect::KenaDendaAdministrasi => {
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
                let fine = if houses > 0 || hotels > 0 {
                    houses * cfg.denda_admin_per_house + hotels * cfg.denda_admin_per_hotel
                } else {
                    cfg.denda_admin_fallback
                };
                result_note = format!(
                    "Bayar denda administrasi {} ({houses} rumah, {hotels} hotel).",
                    format_rp(fine)
                );
                self.charge_player(player_id, Creditor::Bank, fine, card.title.clone(), true);
            }
        }

        if let Some(choice) = needs_choice {
            let prompt_copy = choice.prompt.clone();
            self.push_log(
                log_kind,
                format!(
                    "{pname} menarik kartu {} \"{}\": {prompt_copy}",
                    card.deck.label(),
                    card.title
                ),
            );
            self.phase = TurnPhase::AwaitingCardChoice(choice);
            handled_phase_transition = true;
        } else {
            self.push_log(
                log_kind,
                format!(
                    "{pname} menarik kartu {} \"{}\": {result_note}",
                    card.deck.label(),
                    card.title
                ),
            );
            self.push_moment(
                Moment::new(card.deck.into(), player_id)
                    .titled(card.title)
                    .text(card.text)
                    .icon(card.icon)
                    .note(result_note),
            );
        }

        if !handled_phase_transition && !matches!(self.phase, TurnPhase::DebtResolution(_)) {
            self.finish_move_phase();
        }
    }

    pub fn resolve_card_choice(
        &mut self,
        player_id: usize,
        target_id: usize,
    ) -> Result<(), String> {
        let choice = match &self.phase {
            TurnPhase::AwaitingCardChoice(c) => c.clone(),
            _ => return Err("Tidak ada pilihan target kartu yang aktif.".into()),
        };
        if choice.player_id != player_id {
            return Err("Bukan giliranmu memilih target kartu ini.".into());
        }
        if !choice.valid_targets.contains(&target_id) {
            return Err("Target yang dipilih tidak valid untuk kartu ini.".into());
        }

        let pname = self.players[player_id].name.clone();
        let cfg = self.card_config.clone();
        let log_kind = match choice.deck {
            DeckKind::Pemutihan => "pemutihan",
            DeckKind::Penghitaman => "penghitaman",
        };
        let note: String;

        match choice.effect {
            CardEffect::InvestasiBerhasil => {
                let rent = self.calculate_rent(target_id, player_id, 7).max(100_000);
                let payout = rent * 2;
                self.players[player_id].cash += payout;
                let tname = self.board[target_id].name.clone();
                note = format!(
                    "{pname} memilih {tname} untuk Investasi Berhasil, terima 2× sewa ({}) dari Bank.",
                    format_rp(payout)
                );
            }
            CardEffect::RenovasiGratis => {
                self.tile_states[target_id].houses += 1;
                let tname = self.board[target_id].name.clone();
                let bld = if self.tile_states[target_id].houses == 5 {
                    "Hotel".to_string()
                } else {
                    format!("Rumah ke-{}", self.tile_states[target_id].houses)
                };
                note = format!("{pname} memakai Renovasi Gratis membangun {bld} di {tname}.");
            }
            CardEffect::HargaTanahNaik => {
                self.tile_states[target_id].double_rent_turns = 1;
                let tname = self.board[target_id].name.clone();
                note = format!(
                    "{pname} menaikkan sewa {tname} menjadi 2× lipat hingga giliran berikutnya."
                );
            }
            CardEffect::SantetOrang => {
                self.players[target_id].skip_turns =
                    self.players[target_id].skip_turns.saturating_add(1);
                let tname = self.players[target_id].name.clone();
                note = format!(
                    "{pname} menggunakan Santet Orang kepada {tname}. {tname} melewatkan 1 giliran berikutnya."
                );
            }
            CardEffect::MalaikatPenolong => {
                self.players[target_id].in_jail = false;
                self.players[target_id].jail_turns = 0;
                let tname = self.players[target_id].name.clone();
                note = format!(
                    "{pname} membebaskan {tname} dari Penjara secara gratis."
                );
            }
            CardEffect::GempaBumi => {
                let tname = self.board[target_id].name.clone();
                let h = self.tile_states[target_id].houses;
                if h > 0 {
                    self.tile_states[target_id].houses -= 1;
                    note = format!(
                        "Gempa Bumi menurunkan 1 tingkat bangunan di {tname} milik {pname}."
                    );
                } else {
                    self.tile_states[target_id].owner = None;
                    self.tile_states[target_id].mortgaged = false;
                    self.tile_states[target_id].double_rent_turns = 0;
                    self.tile_states[target_id].broken_road_turns = 0;
                    note = format!(
                        "Gempa Bumi. {tname} (tanah kosong) dikembalikan ke Bank dan kini bebas dibeli pemain lain."
                    );
                }
            }
            CardEffect::KenaGusur => {
                let tname = self.board[target_id].name.clone();
                self.tile_states[target_id].houses = 0;
                note = format!(
                    "Kena Gusur. Seluruh bangunan di {tname} dihapus dan kembali menjadi tanah kosong."
                );
            }
            CardEffect::KebakaranRumah => {
                let tname = self.board[target_id].name.clone();
                let h = self.tile_states[target_id].houses;
                if h > 0 {
                    self.tile_states[target_id].houses -= 1;
                }
                note = format!("Kebakaran Rumah. 1 tingkat bangunan di {tname} hangus terbakar.");
            }
            CardEffect::JalanRusak => {
                let tname = self.board[target_id].name.clone();
                self.tile_states[target_id].broken_road_turns = cfg.jalan_rusak_rounds;
                note = format!(
                    "Jalan Rusak di {tname}. Properti ini tidak menghasilkan sewa selama {} putaran penuh.",
                    cfg.jalan_rusak_rounds
                );
            }
            _ => return Err("Efek kartu ini tidak membutuhkan pemilihan target.".into()),
        }

        self.sync_building_stock();
        self.push_log(log_kind, note.clone());
        self.push_moment(
            Moment::new(choice.deck.into(), player_id)
                .titled(choice.card_title)
                .icon(choice.card_icon)
                .note(note),
        );
        self.finish_move_phase();
        Ok(())
    }

    pub(super) fn collect_from_all_others(&mut self, receiver_id: usize, per_player: i64) -> i64 {
        let mut collected = 0i64;
        for p in &mut self.players {
            if !p.bankrupt && p.id != receiver_id {
                let paid = p.cash.min(per_player);
                p.cash -= paid;
                collected += paid;
            }
        }
        self.players[receiver_id].cash += collected;
        collected
    }

    pub(super) fn next_active_player_after(&self, player_id: usize) -> Option<usize> {
        let n = self.players.len();
        for step in 1..n {
            let cand = (player_id + step) % n;
            if !self.players[cand].bankrupt {
                return Some(cand);
            }
        }
        None
    }

}
