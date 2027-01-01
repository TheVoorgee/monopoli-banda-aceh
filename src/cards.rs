use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckKind {
    Pemutihan,
    Penghitaman,
}

impl DeckKind {
    pub fn label(&self) -> &'static str {
        match self {
            DeckKind::Pemutihan => "Pemutihan",
            DeckKind::Penghitaman => "Penghitaman",
        }
    }
}

/// Konfigurasi balancing terpusat untuk semua nominal & persentase sistem kartu.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CardConfig {
    // --- PEMUTIHAN ---
    pub rezeki_min: i64,
    pub rezeki_max: i64,
    pub rezeki_step: i64,
    pub santunan_pemerintah: i64,
    pub warisan_per_property: i64,
    pub warisan_fallback: i64,
    pub investasi_fallback: i64,
    pub diskon_beli_tanah_pct: u8,
    pub ganti_rugi: i64,
    pub gotong_royong_per_player: i64,
    pub kenduri_per_player: i64,
    pub dana_desa_base: i64,
    pub dana_desa_per_property: i64,
    pub malaikat_penolong_fallback: i64,
    pub harga_tanah_naik_fallback: i64,

    // --- PENGHITAMAN ---
    pub tilang_simpang_5: i64,
    pub ormas_per_property: i64,
    pub ormas_min: i64,
    pub bayar_parkir: i64,
    pub perpanjang_sim: i64,
    pub razia_per_die_pip: i64,
    pub menyantuni_miskin_pct: u8,
    pub berkas_hilang_fee: i64,
    pub pajak_mendadak_pct: u8,
    pub pajak_mendadak_fallback: i64,
    pub salah_transfer_amount: i64,
    pub bangkrut_mendadak_pct: u8,
    pub denda_admin_per_house: i64,
    pub denda_admin_per_hotel: i64,
    pub denda_admin_fallback: i64,
    pub gempa_fallback: i64,
    pub gusur_fallback: i64,
    pub kebakaran_fallback: i64,
    pub jalan_rusak_fallback: i64,
    pub mati_lampu_rounds: u8,
    pub jalan_rusak_rounds: u8,

    // --- EVENT ACAK: TUKANG PARKIR MENDADAK ---
    pub tukang_parkir_chance_pct: u8,
    pub tukang_parkir_fee: i64,
}

impl Default for CardConfig {
    fn default() -> Self {
        Self {
            // PEMUTIHAN
            rezeki_min: 300_000,
            rezeki_max: 1_500_000,
            rezeki_step: 100_000,
            santunan_pemerintah: 1_000_000,
            warisan_per_property: 250_000,
            warisan_fallback: 300_000,
            investasi_fallback: 500_000,
            diskon_beli_tanah_pct: 50,
            ganti_rugi: 750_000,
            gotong_royong_per_player: 300_000,
            kenduri_per_player: 250_000,
            dana_desa_base: 500_000,
            dana_desa_per_property: 150_000,
            malaikat_penolong_fallback: 400_000,
            harga_tanah_naik_fallback: 500_000,

            // PENGHITAMAN
            tilang_simpang_5: 500_000,
            ormas_per_property: 200_000,
            ormas_min: 200_000,
            bayar_parkir: 200_000,
            perpanjang_sim: 350_000,
            razia_per_die_pip: 200_000,
            menyantuni_miskin_pct: 10,
            berkas_hilang_fee: 400_000,
            pajak_mendadak_pct: 10,
            pajak_mendadak_fallback: 300_000,
            salah_transfer_amount: 500_000,
            bangkrut_mendadak_pct: 10,
            denda_admin_per_house: 250_000,
            denda_admin_per_hotel: 1_000_000,
            denda_admin_fallback: 200_000,
            gempa_fallback: 300_000,
            gusur_fallback: 350_000,
            kebakaran_fallback: 300_000,
            jalan_rusak_fallback: 250_000,
            mati_lampu_rounds: 1,
            jalan_rusak_rounds: 2,
            tukang_parkir_chance_pct: 4,
            tukang_parkir_fee: 50_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardEffect {
    // --- 17 PEMUTIHAN ---
    PemutihanPajak,
    PulangKampung,
    OrangDalam,
    RezekiAnakSoleh,
    SantunanPemerintah,
    WarisanKeluarga,
    InvestasiBerhasil,
    DiskonBeliTanah,
    RenovasiGratis,
    HargaTanahNaik,
    GantiRugi,
    GotongRoyong,
    Kenduri,
    SantetOrang,
    DanaDesaCair,
    BebasPenjara,
    MalaikatPenolong,

    // --- 17 PENGHITAMAN ---
    KenaTilangSimpang5,
    BayarOrmas,
    BayarParkir,
    MemuliakanTamu,
    GempaBumi,
    MatiLampu,
    PerpanjangSim,
    KenaRazia,
    KenaGusur,
    MenyantuniOrangMiskin,
    BerkasHilang,
    PajakMendadak,
    KebakaranRumah,
    JalanRusak,
    SalahTransfer,
    BangkrutMendadak,
    KenaDendaAdministrasi,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardDef {
    pub id: usize,
    pub deck: DeckKind,
    pub title: String,
    pub text: String,
    /// Nama ikon di `web/icons.js`
    pub icon: String,
    pub keep_card: bool,
    pub effect: CardEffect,
}

pub fn pemutihan_cards() -> Vec<CardDef> {
    vec![
        CardDef {
            id: 1,
            deck: DeckKind::Pemutihan,
            title: "Kartu Pemutihan Pajak".into(),
            text: "Simpan kartu ini. Gunakan untuk membatalkan satu kewajiban pembayaran pajak yang dikenakan kepadamu.".into(),
            icon: "shield".into(),
            keep_card: true,
            effect: CardEffect::PemutihanPajak,
        },
        CardDef {
            id: 2,
            deck: DeckKind::Pemutihan,
            title: "Pulang Kampung".into(),
            text: "Segera pindah ke petak Mulai dan terima gaji Rp 2.000k sebagaimana mestinya!".into(),
            icon: "house".into(),
            keep_card: false,
            effect: CardEffect::PulangKampung,
        },
        CardDef {
            id: 3,
            deck: DeckKind::Pemutihan,
            title: "Orang Dalam".into(),
            text: "Bebas sewa! Kamu tidak perlu membayar sewa saat singgah di properti pemain lain pada giliran berikutnya.".into(),
            icon: "glasses".into(),
            keep_card: false,
            effect: CardEffect::OrangDalam,
        },
        CardDef {
            id: 4,
            deck: DeckKind::Pemutihan,
            title: "Rezeki Anak Soleh".into(),
            text: "Alhamdulillah! Terima uang tunai acak dari Bank antara Rp 300k hingga Rp 1.500k.".into(),
            icon: "coins".into(),
            keep_card: false,
            effect: CardEffect::RezekiAnakSoleh,
        },
        CardDef {
            id: 5,
            deck: DeckKind::Pemutihan,
            title: "Santunan Pemerintah".into(),
            text: "Bantuan daerah cair tepat waktu! Terima uang tunai tetap Rp 1.000k dari Bank.".into(),
            icon: "landmark".into(),
            keep_card: false,
            effect: CardEffect::SantunanPemerintah,
        },
        CardDef {
            id: 6,
            deck: DeckKind::Pemutihan,
            title: "Warisan Keluarga".into(),
            text: "Terima Rp 250k dari Bank untuk setiap properti yang kamu miliki (minimal Rp 300k).".into(),
            icon: "scroll-text".into(),
            keep_card: false,
            effect: CardEffect::WarisanKeluarga,
        },
        CardDef {
            id: 7,
            deck: DeckKind::Pemutihan,
            title: "Investasi Berhasil".into(),
            text: "Pilih satu properti milikmu dan terima uang dari Bank sebesar 2× lipat biaya sewa properti tersebut!".into(),
            icon: "piggy-bank".into(),
            keep_card: false,
            effect: CardEffect::InvestasiBerhasil,
        },
        CardDef {
            id: 8,
            deck: DeckKind::Pemutihan,
            title: "Diskon Beli Tanah".into(),
            text: "Dapatkan potongan harga 50% untuk pembelian satu properti kosong berikutnya!".into(),
            icon: "tag".into(),
            keep_card: false,
            effect: CardEffect::DiskonBeliTanah,
        },
        CardDef {
            id: 9,
            deck: DeckKind::Pemutihan,
            title: "Renovasi Gratis".into(),
            text: "Bangun satu rumah/hotel gratis pada salah satu properti milikmu yang memenuhi syarat pembangunan!".into(),
            icon: "hammer".into(),
            keep_card: false,
            effect: CardEffect::RenovasiGratis,
        },
        CardDef {
            id: 10,
            deck: DeckKind::Pemutihan,
            title: "Harga Tanah Naik".into(),
            text: "Pilih satu properti milikmu. Harga sewanya menjadi 2× lipat hingga giliranmu berikutnya!".into(),
            icon: "trending-up".into(),
            keep_card: false,
            effect: CardEffect::HargaTanahNaik,
        },
        CardDef {
            id: 11,
            deck: DeckKind::Pemutihan,
            title: "Ganti Rugi".into(),
            text: "Terima dana kompensasi tetap sebesar Rp 750k dari Bank.".into(),
            icon: "briefcase".into(),
            keep_card: false,
            effect: CardEffect::GantiRugi,
        },
        CardDef {
            id: 12,
            deck: DeckKind::Pemutihan,
            title: "Gotong Royong".into(),
            text: "Kebersamaan warga gampong! Semua pemain lain membayar Rp 300k kepadamu.".into(),
            icon: "handshake".into(),
            keep_card: false,
            effect: CardEffect::GotongRoyong,
        },
        CardDef {
            id: 13,
            deck: DeckKind::Pemutihan,
            title: "Kenduri".into(),
            text: "Semua pemain lain membayar iuran kenduri Rp 250k kepadamu!".into(),
            icon: "utensils".into(),
            keep_card: false,
            effect: CardEffect::Kenduri,
        },
        CardDef {
            id: 14,
            deck: DeckKind::Pemutihan,
            title: "Santet Orang".into(),
            text: "Pilih satu pemain lawan. Target tersebut harus melewatkan 1 giliran berikutnya!".into(),
            icon: "eye".into(),
            keep_card: false,
            effect: CardEffect::SantetOrang,
        },
        CardDef {
            id: 15,
            deck: DeckKind::Pemutihan,
            title: "Dana Desa Cair".into(),
            text: "Terima Rp 500k dari Bank ditambah bonus Rp 150k untuk setiap properti yang kamu miliki.".into(),
            icon: "wallet".into(),
            keep_card: false,
            effect: CardEffect::DanaDesaCair,
        },
        CardDef {
            id: 16,
            deck: DeckKind::Pemutihan,
            title: "Bebas Penjara".into(),
            text: "Simpan kartu ini. Gunakan untuk keluar dari Penjara gratis tanpa denda atau menunggu giliran.".into(),
            icon: "key".into(),
            keep_card: true,
            effect: CardEffect::BebasPenjara,
        },
        CardDef {
            id: 17,
            deck: DeckKind::Pemutihan,
            title: "Malaikat Penolong".into(),
            text: "Pilih satu pemain yang sedang berada di Penjara untuk dibebaskan secara gratis!".into(),
            icon: "feather".into(),
            keep_card: false,
            effect: CardEffect::MalaikatPenolong,
        },
    ]
}

pub fn penghitaman_cards() -> Vec<CardDef> {
    vec![
        CardDef {
            id: 101,
            deck: DeckKind::Penghitaman,
            title: "Kena Tilang di Simpang 5".into(),
            text: "Terobos lampu merah di Bundaran Simpang Lima! Bayar denda tilang Rp 500k ke Bank.".into(),
            icon: "siren".into(),
            keep_card: false,
            effect: CardEffect::KenaTilangSimpang5,
        },
        CardDef {
            id: 102,
            deck: DeckKind::Penghitaman,
            title: "Bayar Ormas".into(),
            text: "Uang keamanan! Bayar Rp 200k ke Bank untuk setiap properti yang kamu miliki (minimal Rp 200k).".into(),
            icon: "hand-coins".into(),
            keep_card: false,
            effect: CardEffect::BayarOrmas,
        },
        CardDef {
            id: 103,
            deck: DeckKind::Penghitaman,
            title: "Bayar Parkir".into(),
            text: "Juru parkir muncul mendadak saat mau jalan! Bayar biaya parkir Rp 200k ke Bank.".into(),
            icon: "square-parking".into(),
            keep_card: false,
            effect: CardEffect::BayarParkir,
        },
        CardDef {
            id: 104,
            deck: DeckKind::Penghitaman,
            title: "Memuliakan Tamu".into(),
            text: "Pemain berikutnya yang singgah di propertimu justru harus kamu bayar sebesar harga sewa normalnya!".into(),
            icon: "concierge-bell".into(),
            keep_card: false,
            effect: CardEffect::MemuliakanTamu,
        },
        CardDef {
            id: 105,
            deck: DeckKind::Penghitaman,
            title: "Gempa Bumi".into(),
            text: "Pilih satu properti milikmu: turunkan 1 tingkat bangunan, atau jika masih tanah kosong, dikembalikan ke Bank!".into(),
            icon: "activity".into(),
            keep_card: false,
            effect: CardEffect::GempaBumi,
        },
        CardDef {
            id: 106,
            deck: DeckKind::Penghitaman,
            title: "Mati Lampu".into(),
            text: "Pemadaman bergilir! Selama 1 putaran penuh, seluruh properti milikmu tidak menghasilkan uang sewa.".into(),
            icon: "zap-off".into(),
            keep_card: false,
            effect: CardEffect::MatiLampu,
        },
        CardDef {
            id: 107,
            deck: DeckKind::Penghitaman,
            title: "Perpanjang SIM".into(),
            text: "SIM sudah lewat masa berlaku! Bayar biaya perpanjangan Rp 350k ke Bank.".into(),
            icon: "id-card".into(),
            keep_card: false,
            effect: CardEffect::PerpanjangSim,
        },
        CardDef {
            id: 108,
            deck: DeckKind::Penghitaman,
            title: "Kena Razia".into(),
            text: "Lempar 1 dadu, bayar denda ke Bank sebesar angka dadu × Rp 200k!".into(),
            icon: "badge-alert".into(),
            keep_card: false,
            effect: CardEffect::KenaRazia,
        },
        CardDef {
            id: 109,
            deck: DeckKind::Penghitaman,
            title: "Kena Gusur".into(),
            text: "Pilih satu properti milikmu. Seluruh bangunan pada properti tersebut dihapus hingga kembali menjadi tanah kosong!".into(),
            icon: "tractor".into(),
            keep_card: false,
            effect: CardEffect::KenaGusur,
        },
        CardDef {
            id: 110,
            deck: DeckKind::Penghitaman,
            title: "Menyantuni Orang Miskin".into(),
            text: "Berbagi rezeki! Transfer 10% dari seluruh uang tunaimu kepada pemain lain yang uang tunainya paling sedikit.".into(),
            icon: "heart-handshake".into(),
            keep_card: false,
            effect: CardEffect::MenyantuniOrangMiskin,
        },
        CardDef {
            id: 111,
            deck: DeckKind::Penghitaman,
            title: "Berkas Hilang".into(),
            text: "Urus ulang surat-surat! Bayar biaya administrasi Rp 400k ke Bank dan lewatkan 1 giliran berikutnya.".into(),
            icon: "folder-x".into(),
            keep_card: false,
            effect: CardEffect::BerkasHilang,
        },
        CardDef {
            id: 112,
            deck: DeckKind::Penghitaman,
            title: "Pajak Mendadak".into(),
            text: "Pemeriksaan pajak aset! Bayar 10% dari total nilai seluruh properti yang kamu miliki ke Bank.".into(),
            icon: "receipt-text".into(),
            keep_card: false,
            effect: CardEffect::PajakMendadak,
        },
        CardDef {
            id: 113,
            deck: DeckKind::Penghitaman,
            title: "Kebakaran Rumah".into(),
            text: "Salah satu rumah milikmu hancur! Pilih properti berbangunan milikmu untuk diturunkan 1 tingkat.".into(),
            icon: "flame".into(),
            keep_card: false,
            effect: CardEffect::KebakaranRumah,
        },
        CardDef {
            id: 114,
            deck: DeckKind::Penghitaman,
            title: "Jalan Rusak".into(),
            text: "Pilih satu properti milikmu. Properti tersebut tidak bisa menghasilkan sewa selama 2 putaran penuh!".into(),
            icon: "construction".into(),
            keep_card: false,
            effect: CardEffect::JalanRusak,
        },
        CardDef {
            id: 115,
            deck: DeckKind::Penghitaman,
            title: "Salah Transfer".into(),
            text: "Salah ketik nomor rekening! Transfer Rp 500k kepada pemain tepat setelahmu dalam urutan giliran.".into(),
            icon: "smartphone".into(),
            keep_card: false,
            effect: CardEffect::SalahTransfer,
        },
        CardDef {
            id: 116,
            deck: DeckKind::Penghitaman,
            title: "Bangkrut Mendadak".into(),
            text: "Investasi bodong! Bayar denda sebesar 10% dari seluruh uang tunaimu ke Bank.".into(),
            icon: "trending-down".into(),
            keep_card: false,
            effect: CardEffect::BangkrutMendadak,
        },
        CardDef {
            id: 117,
            deck: DeckKind::Penghitaman,
            title: "Kena Denda Administrasi".into(),
            text: "Bayar Rp 250k per rumah dan Rp 1.000k per hotel yang kamu miliki ke Bank.".into(),
            icon: "scale".into(),
            keep_card: false,
            effect: CardEffect::KenaDendaAdministrasi,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nama ikon hanya string bagi compiler, jadi salah ketik baru terlihat sebagai kartu kosong di browser.
    #[test]
    fn setiap_ikon_kartu_ada_di_icons_js() {
        let icons = include_str!("../web/icons.js");
        for card in pemutihan_cards().iter().chain(&penghitaman_cards()) {
            assert!(
                icons.contains(&format!("\n  \"{}\":", card.icon)),
                "ikon {:?} belum ada di web/icons.js",
                card.icon
            );
        }
    }
}
