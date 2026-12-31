use serde::{Deserialize, Serialize};

use crate::board::{BONUS_TILE, SABANG_TILE, START_TILE};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckKind {
    Chance,
    CommunityChest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case")]
pub enum CardEffect {
    GainMoney(i64),
    PayMoney(i64),
    MoveTo {
        tile: usize,
        collect_start: bool,
    },
    MoveRelative(i32),
    MoveNearestTransport {
        double_rent: bool,
    },
    MoveNearestUtility,
    GoToJail,
    GetOutOfJailFree,
    Repairs {
        per_house: i64,
        per_hotel: i64,
    },
    PayEachPlayer(i64),
    CollectFromEachPlayer(i64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardDef {
    pub id: usize,
    pub deck: DeckKind,
    pub title: String,
    pub text: String,
    pub effect: CardEffect,
}

pub fn chance_cards() -> Vec<CardDef> {
    vec![
        CardDef {
            id: 1,
            deck: DeckKind::Chance,
            title: "Kembali ke Tugu Nol".into(),
            text: "Maju langsung ke petak MULAI dan terima Rp 2.000.000.".into(),
            effect: CardEffect::MoveTo {
                tile: START_TILE,
                collect_start: true,
            },
        },
        CardDef {
            id: 2,
            deck: DeckKind::Chance,
            title: "Wisata Mendadak ke Pulau Weh!".into(),
            text: "Berlayar langsung ke sudut SABANG! Wajib bayar tiket kapal Rp 1.000.000 ke Bank.".into(),
            effect: CardEffect::MoveTo {
                tile: SABANG_TILE,
                collect_start: true,
            },
        },
        CardDef {
            id: 3,
            deck: DeckKind::Chance,
            title: "Undangan ke Kuta Raja".into(),
            text: "Maju ke Kuta Raja. Jika melewati MULAI, terima Rp 2.000.000.".into(),
            effect: CardEffect::MoveTo {
                tile: 39,
                collect_start: true,
            },
        },
        CardDef {
            id: 4,
            deck: DeckKind::Chance,
            title: "Undangan Pekan Raya Banda Aceh!".into(),
            text: "Maju ke PETAK BONUS (Sudut Kiri Atas) untuk klaim Pot Bonus & 1× Upgrade Gratis!".into(),
            effect: CardEffect::MoveTo {
                tile: BONUS_TILE,
                collect_start: true,
            },
        },
        CardDef {
            id: 5,
            deck: DeckKind::Chance,
            title: "Senja di Ulee Lheue".into(),
            text: "Maju ke Ulee Lheue. Jika melewati MULAI, terima Rp 2.000.000.".into(),
            effect: CardEffect::MoveTo {
                tile: 21,
                collect_start: true,
            },
        },
        CardDef {
            id: 6,
            deck: DeckKind::Chance,
            title: "Kejar Jadwal Transportasi".into(),
            text: "Maju ke titik transportasi terdekat. Jika dimiliki pemain lain, bayar 2× lipat sewa.".into(),
            effect: CardEffect::MoveNearestTransport { double_rent: true },
        },
        CardDef {
            id: 7,
            deck: DeckKind::Chance,
            title: "Cek Jaringan Utilitas".into(),
            text: "Maju ke utilitas terdekat (PDAM Tirta Daroy atau PLN Banda Aceh).".into(),
            effect: CardEffect::MoveNearestUtility,
        },
        CardDef {
            id: 8,
            deck: DeckKind::Chance,
            title: "Dividen Kedai Kopi Sanger".into(),
            text: "Usaha kopi sanger kamu ramai pengunjung! Bank membayar Rp 500.000.".into(),
            effect: CardEffect::GainMoney(500_000),
        },
        CardDef {
            id: 9,
            deck: DeckKind::Chance,
            title: "Surat Bebas Penjara".into(),
            text: "Simpan kartu ini untuk keluar dari Penjara gratis, atau tukar dengan pemain lain.".into(),
            effect: CardEffect::GetOutOfJailFree,
        },
        CardDef {
            id: 10,
            deck: DeckKind::Chance,
            title: "Macet di Bundaran Simpang Lima".into(),
            text: "Jalanan dialihkan saat jam pulang kerja. Mundur 3 langkah!".into(),
            effect: CardEffect::MoveRelative(-3),
        },
        CardDef {
            id: 11,
            deck: DeckKind::Chance,
            title: "Kena Razia Lalu Lintas".into(),
            text: "Masuk langsung ke PENJARA tanpa melewati MULAI dan tanpa menerima gaji.".into(),
            effect: CardEffect::GoToJail,
        },
        CardDef {
            id: 12,
            deck: DeckKind::Chance,
            title: "Perawatan Rumah Adat & Ruko".into(),
            text: "Bayar Rp 250.000 per rumah dan Rp 1.000.000 per hotel yang kamu miliki.".into(),
            effect: CardEffect::Repairs {
                per_house: 250_000,
                per_hotel: 1_000_000,
            },
        },
        CardDef {
            id: 13,
            deck: DeckKind::Chance,
            title: "Traktir Mie Aceh & Kopi Solong".into(),
            text: "Kamu terpilih jadi ketua arisan gampong. Bayar Rp 500.000 ke setiap pemain lain.".into(),
            effect: CardEffect::PayEachPlayer(500_000),
        },
        CardDef {
            id: 14,
            deck: DeckKind::Chance,
            title: "Panen Ekspor Kopi Gayo via Banda Aceh".into(),
            text: "Investasi ekspor berhasil besar! Terima Rp 1.500.000 dari Bank.".into(),
            effect: CardEffect::GainMoney(1_500_000),
        },
        CardDef {
            id: 15,
            deck: DeckKind::Chance,
            title: "Parkir Sembarangan di Peunayong".into(),
            text: "Bayar denda ketertiban kota Rp 150.000 ke Bank.".into(),
            effect: CardEffect::PayMoney(150_000),
        },
        CardDef {
            id: 16,
            deck: DeckKind::Chance,
            title: "Berangkat ke Pelabuhan Ulee Lheue".into(),
            text: "Maju ke Pelabuhan Ulee Lheue. Jika melewati MULAI, terima Rp 2.000.000.".into(),
            effect: CardEffect::MoveTo {
                tile: 5,
                collect_start: true,
            },
        },
    ]
}

pub fn community_chest_cards() -> Vec<CardDef> {
    vec![
        CardDef {
            id: 101,
            deck: DeckKind::CommunityChest,
            title: "Maju ke MULAI".into(),
            text: "Langsung menuju petak MULAI dan terima Rp 2.000.000.".into(),
            effect: CardEffect::MoveTo {
                tile: START_TILE,
                collect_start: true,
            },
        },
        CardDef {
            id: 102,
            deck: DeckKind::CommunityChest,
            title: "Bonus Festival Kopi Banda Aceh".into(),
            text: "Kedai kopimu menang juara favorit! Terima Rp 2.000.000 dari Bank.".into(),
            effect: CardEffect::GainMoney(2_000_000),
        },
        CardDef {
            id: 103,
            deck: DeckKind::CommunityChest,
            title: "Biaya Berobat di RSUDZA".into(),
            text: "Bayar biaya pemeriksaan kesehatan Rp 500.000 ke Bank.".into(),
            effect: CardEffect::PayMoney(500_000),
        },
        CardDef {
            id: 104,
            deck: DeckKind::CommunityChest,
            title: "Laba Penjualan Kue Timphan".into(),
            text: "Pesanan kue timphan dan dodol Aceh membludak! Terima Rp 500.000.".into(),
            effect: CardEffect::GainMoney(500_000),
        },
        CardDef {
            id: 105,
            deck: DeckKind::CommunityChest,
            title: "Surat Bebas Penjara".into(),
            text: "Simpan kartu ini untuk keluar dari Penjara secara gratis.".into(),
            effect: CardEffect::GetOutOfJailFree,
        },
        CardDef {
            id: 106,
            deck: DeckKind::CommunityChest,
            title: "Melanggar Peraturan Pasar".into(),
            text: "Masuk langsung ke PENJARA tanpa melewati MULAI dan tanpa menerima gaji.".into(),
            effect: CardEffect::GoToJail,
        },
        CardDef {
            id: 107,
            deck: DeckKind::CommunityChest,
            title: "Kenduri & Peusijuek Rumah Baru".into(),
            text: "Terima sumbangan sukacita Rp 250.000 dari setiap pemain lain.".into(),
            effect: CardEffect::CollectFromEachPlayer(250_000),
        },
        CardDef {
            id: 108,
            deck: DeckKind::CommunityChest,
            title: "Hasil Sewa Lapak Blang Padang".into(),
            text: "Stan kuliner akhir pekanmu laris manis! Terima Rp 1.000.000.".into(),
            effect: CardEffect::GainMoney(1_000_000),
        },
        CardDef {
            id: 109,
            deck: DeckKind::CommunityChest,
            title: "Pengembalian Kelebihan Pajak".into(),
            text: "Dinas pendapatan mengembalikan kelebihan bayar Rp 200.000.".into(),
            effect: CardEffect::GainMoney(200_000),
        },
        CardDef {
            id: 110,
            deck: DeckKind::CommunityChest,
            title: "Iuran Kebersihan Gampong".into(),
            text: "Bayar iuran perawatan lingkungan Rp 500.000 ke Bank.".into(),
            effect: CardEffect::PayMoney(500_000),
        },
        CardDef {
            id: 111,
            deck: DeckKind::CommunityChest,
            title: "Donasi Perawatan Museum Tsunami".into(),
            text: "Bayar kontribusi pelestarian sejarah Rp 1.000.000 ke Bank.".into(),
            effect: CardEffect::PayMoney(1_000_000),
        },
        CardDef {
            id: 112,
            deck: DeckKind::CommunityChest,
            title: "Honor Pemandu Wisata Kuta Raja".into(),
            text: "Terima bayaran jasa tur wisata sejarah Rp 250.000 dari Bank.".into(),
            effect: CardEffect::GainMoney(250_000),
        },
        CardDef {
            id: 113,
            deck: DeckKind::CommunityChest,
            title: "Renovasi Jalan & Drainase Kota".into(),
            text: "Bayar Rp 400.000 per rumah dan Rp 1.150.000 per hotel yang kamu miliki.".into(),
            effect: CardEffect::Repairs {
                per_house: 400_000,
                per_hotel: 1_150_000,
            },
        },
        CardDef {
            id: 114,
            deck: DeckKind::CommunityChest,
            title: "Juara Lomba Tari Saman".into(),
            text: "Tim kesenianmu menang penghargaan daerah! Terima Rp 100.000.".into(),
            effect: CardEffect::GainMoney(100_000),
        },
        CardDef {
            id: 115,
            deck: DeckKind::CommunityChest,
            title: "Warisan Kebun Pala & Cengkeh".into(),
            text: "Terima hasil kebun keluarga sebesar Rp 1.000.000 dari Bank.".into(),
            effect: CardEffect::GainMoney(1_000_000),
        },
        CardDef {
            id: 116,
            deck: DeckKind::CommunityChest,
            title: "Kirim Paket Oleh-Oleh ke Sabang".into(),
            text: "Biaya ekspedisi kapal laut ke Pulau Weh. Bayar Rp 300.000 ke Bank.".into(),
            effect: CardEffect::PayMoney(300_000),
        },
    ]
}
