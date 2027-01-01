use serde::{Deserialize, Serialize};

pub const BOARD_SIZE: usize = 40;
pub const START_TILE: usize = 0;
pub const JAIL_TILE: usize = 10;
#[allow(dead_code)]
pub const BONUS_TILE: usize = 20;
#[allow(dead_code)]
pub const SABANG_TILE: usize = 30;

pub const STARTING_CASH: i64 = 15_000_000;
pub const PASS_START_REWARD: i64 = 2_000_000;
pub const JAIL_BAIL: i64 = 500_000;
pub const SABANG_FERRY_TICKET: i64 = 1_000_000;
pub const BONUS_BASE_REWARD: i64 = 500_000;

pub const MAX_HOUSES_BANK: u8 = 32;
pub const MAX_HOTELS_BANK: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorGroup {
    Brown,
    LightBlue,
    Pink,
    Orange,
    Red,
    Yellow,
    Green,
    DarkBlue,
}

impl ColorGroup {
    pub const ALL: [ColorGroup; 8] = [
        ColorGroup::Brown,
        ColorGroup::LightBlue,
        ColorGroup::Pink,
        ColorGroup::Orange,
        ColorGroup::Red,
        ColorGroup::Yellow,
        ColorGroup::Green,
        ColorGroup::DarkBlue,
    ];

    pub fn tiles(&self) -> &'static [usize] {
        match self {
            ColorGroup::Brown => &[1, 3],
            ColorGroup::LightBlue => &[6, 8, 9],
            ColorGroup::Pink => &[11, 13, 14],
            ColorGroup::Orange => &[16, 18, 19],
            ColorGroup::Red => &[21, 23, 24],
            ColorGroup::Yellow => &[26, 27, 29],
            ColorGroup::Green => &[31, 32, 34],
            ColorGroup::DarkBlue => &[37, 39],
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ColorGroup::Brown => "Pesisir Utara",
            ColorGroup::LightBlue => "Kawasan Kampus",
            ColorGroup::Pink => "Kuta Alam & Kuliner",
            ColorGroup::Orange => "Sentra Niaga",
            ColorGroup::Red => "Pantai & Sejarah",
            ColorGroup::Yellow => "Koridor Batoh",
            ColorGroup::Green => "Pusat Kota",
            ColorGroup::DarkBlue => "Ikon Kuta Raja",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TileKind {
    Start,
    Property {
        group: ColorGroup,
        price: i64,
        house_cost: i64,
        /// [sewa dasar, 1 rumah, 2 rumah, 3 rumah, 4 rumah, 1 hotel]
        rents: [i64; 6],
        mortgage: i64,
    },
    Transport {
        price: i64,
        mortgage: i64,
    },
    Utility {
        price: i64,
        mortgage: i64,
    },
    Pemutihan,
    Penghitaman,
    Tax {
        amount: i64,
    },
    Jail,
    /// Sudut Kiri Atas: Petak Bonus Banda Aceh (dapat pot uang + 1x upgrade gratis jika punya set warna)
    Bonus,
    /// Sudut Kanan Atas: Sabang (Pulau Weh).
    /// Setiap pemain yang mendarat di sini WAJIB bayar tiket kapal ke Bank
    /// terlepas dari siapa pemilik daerah/pelabuhan mana pun.
    Sabang {
        ferry_ticket: i64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileDef {
    pub id: usize,
    pub name: String,
    pub subtitle: String,
    pub description: String,
    /// Kunci ilustrasi SVG lokal khas daerah Banda Aceh
    pub art: String,
    #[serde(flatten)]
    pub kind: TileKind,
}

impl TileDef {
    pub fn purchase_price(&self) -> Option<i64> {
        match self.kind {
            TileKind::Property { price, .. }
            | TileKind::Transport { price, .. }
            | TileKind::Utility { price, .. } => Some(price),
            _ => None,
        }
    }

    pub fn mortgage_value(&self) -> Option<i64> {
        match self.kind {
            TileKind::Property { mortgage, .. }
            | TileKind::Transport { mortgage, .. }
            | TileKind::Utility { mortgage, .. } => Some(mortgage),
            _ => None,
        }
    }

    pub fn unmortgage_cost(&self) -> Option<i64> {
        self.mortgage_value().map(|m| {
            let raw = m + (m / 10);
            ((raw + 5_000) / 10_000) * 10_000
        })
    }

    pub fn color_group(&self) -> Option<ColorGroup> {
        match self.kind {
            TileKind::Property { group, .. } => Some(group),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn is_ownable(&self) -> bool {
        self.purchase_price().is_some()
    }
}

/// Mengembalikan (indeks sisi 0..3, nama paket sisi) untuk lelang paket sebaris saat bangkrut.
pub fn board_row_for_tile(tile_id: usize) -> Option<(usize, &'static str)> {
    match tile_id {
        1..=9 => Some((0, "Jalur Bawah (Gampong Jawa – Lamnyong)")),
        11..=19 => Some((1, "Jalur Kiri (Lampineung – Merduati)")),
        21..=29 => Some((2, "Jalur Atas (Ulee Lheue – Lamdom)")),
        31..=39 => Some((3, "Jalur Kanan (Neusu Jaya – Kuta Raja)")),
        _ => None,
    }
}

pub fn build_board() -> Vec<TileDef> {
    vec![
        TileDef {
            id: 0,
            name: "MULAI".into(),
            subtitle: "Tugu Nol Banda Aceh".into(),
            description: "Lewat atau mendarat di sini menerima gaji Rp 2.000k dan membuka izin membeli tanah.".into(),
            art: "start".into(),
            kind: TileKind::Start,
        },
        TileDef {
            id: 1,
            name: "Gampong Jawa".into(),
            subtitle: "Kutaraja • Pesisir".into(),
            description: "Kawasan pesisir bersejarah tempat berlabuhnya perahu nelayan tradisional Banda Aceh.".into(),
            art: "boat".into(),
            kind: TileKind::Property {
                group: ColorGroup::Brown,
                price: 600_000,
                house_cost: 500_000,
                rents: [20_000, 100_000, 300_000, 900_000, 1_600_000, 2_500_000],
                mortgage: 300_000,
            },
        },
        TileDef {
            id: 2,
            name: "Pemutihan".into(),
            subtitle: "Kartu Positif".into(),
            description: "Ambil 1 kartu dari Deck PEMUTIHAN (keuntungan, diskon, perlindungan, dan berkah).".into(),
            art: "pemutihan".into(),
            kind: TileKind::Pemutihan,
        },
        TileDef {
            id: 3,
            name: "Alue Naga".into(),
            subtitle: "Syiah Kuala • Muara".into(),
            description: "Gampong pesisir dengan dermaga muara, jembatan indah, dan semilir angin laut.".into(),
            art: "bridge_sea".into(),
            kind: TileKind::Property {
                group: ColorGroup::Brown,
                price: 600_000,
                house_cost: 500_000,
                rents: [40_000, 200_000, 600_000, 1_800_000, 3_200_000, 4_500_000],
                mortgage: 300_000,
            },
        },
        TileDef {
            id: 4,
            name: "Pajak Daerah".into(),
            subtitle: "Retribusi Kota".into(),
            description: "Bayar Pajak Daerah sebesar Rp 2.000k (mengisi Pot Petak Bonus).".into(),
            art: "tax".into(),
            kind: TileKind::Tax { amount: 2_000_000 },
        },
        TileDef {
            id: 5,
            name: "Pelabuhan Ulee Lheue".into(),
            subtitle: "Transportasi Laut".into(),
            description: "Gerbang utama penyeberangan kapal feri dan ekspres menuju Pulau Weh (Sabang).".into(),
            art: "ferry".into(),
            kind: TileKind::Transport {
                price: 2_000_000,
                mortgage: 1_000_000,
            },
        },
        TileDef {
            id: 6,
            name: "Kopelma Darussalam".into(),
            subtitle: "Kota Pelajar".into(),
            description: "Pusat pendidikan kebanggaan Aceh, rumah bagi USK dan UIN Ar-Raniry.".into(),
            art: "campus".into(),
            kind: TileKind::Property {
                group: ColorGroup::LightBlue,
                price: 1_000_000,
                house_cost: 500_000,
                rents: [60_000, 300_000, 900_000, 2_700_000, 4_000_000, 5_500_000],
                mortgage: 500_000,
            },
        },
        TileDef {
            id: 7,
            name: "Penghitaman".into(),
            subtitle: "Kartu Negatif".into(),
            description: "Ambil 1 kartu dari Deck PENGHITAMAN (tilang, razia, musibah, dan ujian hidup!).".into(),
            art: "penghitaman".into(),
            kind: TileKind::Penghitaman,
        },
        TileDef {
            id: 8,
            name: "Rukoh".into(),
            subtitle: "Syiah Kuala".into(),
            description: "Kawasan kos mahasiswa, warung kopi 24 jam, dan kuliner ramah kantong.".into(),
            art: "coffee".into(),
            kind: TileKind::Property {
                group: ColorGroup::LightBlue,
                price: 1_000_000,
                house_cost: 500_000,
                rents: [60_000, 300_000, 900_000, 2_700_000, 4_000_000, 5_500_000],
                mortgage: 500_000,
            },
        },
        TileDef {
            id: 9,
            name: "Lamnyong".into(),
            subtitle: "Jembatan & Akses Kampus".into(),
            description: "Simpul strategis jembatan penghubung Darussalam dengan pusat kota Banda Aceh.".into(),
            art: "bridge".into(),
            kind: TileKind::Property {
                group: ColorGroup::LightBlue,
                price: 1_200_000,
                house_cost: 500_000,
                rents: [80_000, 400_000, 1_000_000, 3_000_000, 4_500_000, 6_000_000],
                mortgage: 600_000,
            },
        },
        TileDef {
            id: 10,
            name: "PENJARA".into(),
            subtitle: "Hanya Lewat / Ditahan".into(),
            description: "Jika ditahan, tidak boleh membangun rumah. Bebas lewat dadu kembar, tebusan Rp 500k, atau kartu bebas.".into(),
            art: "jail".into(),
            kind: TileKind::Jail,
        },
        TileDef {
            id: 11,
            name: "Lampineung".into(),
            subtitle: "Kuta Alam".into(),
            description: "Kawasan perkantoran, Stadion H. Dimurthala, dan deretan warkop populer.".into(),
            art: "stadium".into(),
            kind: TileKind::Property {
                group: ColorGroup::Pink,
                price: 1_400_000,
                house_cost: 1_000_000,
                rents: [100_000, 500_000, 1_500_000, 4_500_000, 6_250_000, 7_500_000],
                mortgage: 700_000,
            },
        },
        TileDef {
            id: 12,
            name: "PDAM Tirta Daroy".into(),
            subtitle: "Utilitas Air".into(),
            description: "Perusahaan air bersih Banda Aceh. Sewa 4× dadu (1 utilitas) atau 10× dadu (2 utilitas) × Rp 10k.".into(),
            art: "water".into(),
            kind: TileKind::Utility {
                price: 1_500_000,
                mortgage: 750_000,
            },
        },
        TileDef {
            id: 13,
            name: "Beurawe".into(),
            subtitle: "Kuta Alam".into(),
            description: "Kawasan pemukiman nyaman yang dipenuhi kafe modern dan pusat kuliner malam.".into(),
            art: "culinary".into(),
            kind: TileKind::Property {
                group: ColorGroup::Pink,
                price: 1_400_000,
                house_cost: 1_000_000,
                rents: [100_000, 500_000, 1_500_000, 4_500_000, 6_250_000, 7_500_000],
                mortgage: 700_000,
            },
        },
        TileDef {
            id: 14,
            name: "Kuta Alam".into(),
            subtitle: "Jantung Aktivitas".into(),
            description: "Kecamatan padat ekonomi dengan ruko modern, hotel, dan jembatan Pante Pirak.".into(),
            art: "skyline".into(),
            kind: TileKind::Property {
                group: ColorGroup::Pink,
                price: 1_600_000,
                house_cost: 1_000_000,
                rents: [120_000, 600_000, 1_800_000, 5_000_000, 7_000_000, 9_000_000],
                mortgage: 800_000,
            },
        },
        TileDef {
            id: 15,
            name: "Terminal Batoh".into(),
            subtitle: "Transportasi Darat".into(),
            description: "Terminal bus antar-kota utama yang menghubungkan Banda Aceh ke seluruh Sumatera.".into(),
            art: "bus".into(),
            kind: TileKind::Transport {
                price: 2_000_000,
                mortgage: 1_000_000,
            },
        },
        TileDef {
            id: 16,
            name: "Pasar Aceh".into(),
            subtitle: "Sentra Perdagangan".into(),
            description: "Pusat belanja tekstil, emas, dan suvenir Aceh paling legendaris di ibu kota.".into(),
            art: "market".into(),
            kind: TileKind::Property {
                group: ColorGroup::Orange,
                price: 1_800_000,
                house_cost: 1_000_000,
                rents: [140_000, 700_000, 2_000_000, 5_500_000, 7_500_000, 9_500_000],
                mortgage: 900_000,
            },
        },
        TileDef {
            id: 17,
            name: "Pemutihan".into(),
            subtitle: "Kartu Positif".into(),
            description: "Ambil 1 kartu dari Deck PEMUTIHAN (keuntungan, diskon, perlindungan, dan berkah).".into(),
            art: "pemutihan".into(),
            kind: TileKind::Pemutihan,
        },
        TileDef {
            id: 18,
            name: "Peunayong".into(),
            subtitle: "Kuliner & Kopi".into(),
            description: "Kawasan tepi Krueng Aceh yang ramai dengan Rex Peunayong, pasar ikan, dan kopi legendaris.".into(),
            art: "lantern".into(),
            kind: TileKind::Property {
                group: ColorGroup::Orange,
                price: 1_800_000,
                house_cost: 1_000_000,
                rents: [140_000, 700_000, 2_000_000, 5_500_000, 7_500_000, 9_500_000],
                mortgage: 900_000,
            },
        },
        TileDef {
            id: 19,
            name: "Merduati".into(),
            subtitle: "Kutaraja • Perniagaan".into(),
            description: "Kawasan ruko strategis di sepanjang jalan utama menuju pusat kota lama.".into(),
            art: "shophouse".into(),
            kind: TileKind::Property {
                group: ColorGroup::Orange,
                price: 2_000_000,
                house_cost: 1_000_000,
                rents: [160_000, 800_000, 2_200_000, 6_000_000, 8_000_000, 10_000_000],
                mortgage: 1_000_000,
            },
        },
        TileDef {
            id: 20,
            name: "PETAK BONUS".into(),
            subtitle: "Pot & Upgrade Gratis".into(),
            description: "Mendarat di sini memperoleh seluruh Pot Bonus (minimal Rp 500k) serta 1× Upgrade Rumah/Hotel GRATIS jika memiliki 1 set warna lengkap!".into(),
            art: "bonus".into(),
            kind: TileKind::Bonus,
        },
        TileDef {
            id: 21,
            name: "Ulee Lheue".into(),
            subtitle: "Meuraxa • Wisata Senja".into(),
            description: "Kawasan wisata pantai dengan pemandangan matahari terbenam terbaik dan jagung bakar.".into(),
            art: "sunset".into(),
            kind: TileKind::Property {
                group: ColorGroup::Red,
                price: 2_200_000,
                house_cost: 1_500_000,
                rents: [180_000, 900_000, 2_500_000, 7_000_000, 8_750_000, 10_500_000],
                mortgage: 1_100_000,
            },
        },
        TileDef {
            id: 22,
            name: "Penghitaman".into(),
            subtitle: "Kartu Negatif".into(),
            description: "Ambil 1 kartu dari Deck PENGHITAMAN (tilang, razia, musibah, dan ujian hidup!).".into(),
            art: "penghitaman".into(),
            kind: TileKind::Penghitaman,
        },
        TileDef {
            id: 23,
            name: "Lampaseh".into(),
            subtitle: "Kutaraja • Tepian Sungai".into(),
            description: "Gampong tenang dan rindang di jalur menuju pesisir barat Banda Aceh.".into(),
            art: "river".into(),
            kind: TileKind::Property {
                group: ColorGroup::Red,
                price: 2_200_000,
                house_cost: 1_500_000,
                rents: [180_000, 900_000, 2_500_000, 7_000_000, 8_750_000, 10_500_000],
                mortgage: 1_100_000,
            },
        },
        TileDef {
            id: 24,
            name: "Punge Blang Cut".into(),
            subtitle: "Jaya Baru • PLTD Apung".into(),
            description: "Kawasan bersejarah lokasi monumen Kapal PLTD Apung yang dikenal dunia.".into(),
            art: "pltd".into(),
            kind: TileKind::Property {
                group: ColorGroup::Red,
                price: 2_400_000,
                house_cost: 1_500_000,
                rents: [200_000, 1_000_000, 3_000_000, 7_500_000, 9_250_000, 11_000_000],
                mortgage: 1_200_000,
            },
        },
        TileDef {
            id: 25,
            name: "Bandara SIM".into(),
            subtitle: "Transportasi Udara".into(),
            description: "Bandar Udara Internasional Sultan Iskandar Muda, gerbang udara Serambi Mekkah.".into(),
            art: "plane".into(),
            kind: TileKind::Transport {
                price: 2_000_000,
                mortgage: 1_000_000,
            },
        },
        TileDef {
            id: 26,
            name: "Batoh".into(),
            subtitle: "Lueng Bata".into(),
            description: "Kawasan berkembang pesat dengan koridor komersial dan akses tol Sigli–Banda Aceh.".into(),
            art: "highway".into(),
            kind: TileKind::Property {
                group: ColorGroup::Yellow,
                price: 2_600_000,
                house_cost: 1_500_000,
                rents: [220_000, 1_100_000, 3_300_000, 8_000_000, 9_750_000, 11_500_000],
                mortgage: 1_300_000,
            },
        },
        TileDef {
            id: 27,
            name: "Lueng Bata".into(),
            subtitle: "Koridor Bisnis".into(),
            description: "Kawasan strategis di selatan kota dengan pusat perbelanjaan dan perkantoran.".into(),
            art: "office".into(),
            kind: TileKind::Property {
                group: ColorGroup::Yellow,
                price: 2_600_000,
                house_cost: 1_500_000,
                rents: [220_000, 1_100_000, 3_300_000, 8_000_000, 9_750_000, 11_500_000],
                mortgage: 1_300_000,
            },
        },
        TileDef {
            id: 28,
            name: "PLN Banda Aceh".into(),
            subtitle: "Utilitas Listrik".into(),
            description: "Pemasok listrik utama ibu kota. Sewa 4× dadu (1 utilitas) atau 10× dadu (2 utilitas) × Rp 10k.".into(),
            art: "bolt".into(),
            kind: TileKind::Utility {
                price: 1_500_000,
                mortgage: 750_000,
            },
        },
        TileDef {
            id: 29,
            name: "Lamdom".into(),
            subtitle: "Lueng Bata".into(),
            description: "Pemukiman modern berlokasi strategis dekat jalur lingkar dan pusat bisnis.".into(),
            art: "villa".into(),
            kind: TileKind::Property {
                group: ColorGroup::Yellow,
                price: 2_800_000,
                house_cost: 1_500_000,
                rents: [240_000, 1_200_000, 3_600_000, 8_500_000, 10_250_000, 12_000_000],
                mortgage: 1_400_000,
            },
        },
        TileDef {
            id: 30,
            name: "SABANG".into(),
            subtitle: "Pulau Weh • Tiket Kapal".into(),
            description: "Menyeberang ke Sabang (Pulau Weh)! Setiap mendarat di sini WAJIB bayar Tiket Kapal Rp 1.000k ke Bank, terlepas siapa pemilik daerah atau pelabuhan mana pun.".into(),
            art: "sabang".into(),
            kind: TileKind::Sabang {
                ferry_ticket: SABANG_FERRY_TICKET,
            },
        },
        TileDef {
            id: 31,
            name: "Neusu Jaya".into(),
            subtitle: "Baiturrahman".into(),
            description: "Kawasan hunian asri yang dekat dengan pusat olahraga, kuliner, dan perkantoran.".into(),
            art: "park".into(),
            kind: TileKind::Property {
                group: ColorGroup::Green,
                price: 3_000_000,
                house_cost: 2_000_000,
                rents: [260_000, 1_300_000, 3_900_000, 9_000_000, 11_000_000, 12_750_000],
                mortgage: 1_500_000,
            },
        },
        TileDef {
            id: 32,
            name: "Blang Padang".into(),
            subtitle: "Seulawah RI-001".into(),
            description: "Ruang terbuka ikonik di jantung kota, lokasi Monumen Pesawat Seulawah RI-001 & Museum Tsunami.".into(),
            art: "seulawah".into(),
            kind: TileKind::Property {
                group: ColorGroup::Green,
                price: 3_000_000,
                house_cost: 2_000_000,
                rents: [260_000, 1_300_000, 3_900_000, 9_000_000, 11_000_000, 12_750_000],
                mortgage: 1_500_000,
            },
        },
        TileDef {
            id: 33,
            name: "Pemutihan".into(),
            subtitle: "Kartu Positif".into(),
            description: "Ambil 1 kartu dari Deck PEMUTIHAN (keuntungan, diskon, perlindungan, dan berkah).".into(),
            art: "pemutihan".into(),
            kind: TileKind::Pemutihan,
        },
        TileDef {
            id: 34,
            name: "Simpang Lima".into(),
            subtitle: "Bundaran Ikonik".into(),
            description: "Bundaran tersibuk dan pusat denyut nadi komersial serta perbankan Banda Aceh.".into(),
            art: "roundabout".into(),
            kind: TileKind::Property {
                group: ColorGroup::Green,
                price: 3_200_000,
                house_cost: 2_000_000,
                rents: [280_000, 1_500_000, 4_500_000, 10_000_000, 12_000_000, 14_000_000],
                mortgage: 1_600_000,
            },
        },
        TileDef {
            id: 35,
            name: "Trans Koetaradja".into(),
            subtitle: "Transportasi Kota".into(),
            description: "Jaringan bus rapid transit kebanggaan warga Banda Aceh.".into(),
            art: "citybus".into(),
            kind: TileKind::Transport {
                price: 2_000_000,
                mortgage: 1_000_000,
            },
        },
        TileDef {
            id: 36,
            name: "Penghitaman".into(),
            subtitle: "Kartu Negatif".into(),
            description: "Ambil 1 kartu dari Deck PENGHITAMAN (tilang, razia, musibah, dan ujian hidup!).".into(),
            art: "penghitaman".into(),
            kind: TileKind::Penghitaman,
        },
        TileDef {
            id: 37,
            name: "Baiturrahman".into(),
            subtitle: "Kawasan Masjid Raya".into(),
            description: "Kawasan paling bergengsi di sekitar Masjid Raya Baiturrahman dengan payung elektrik ikonik.".into(),
            art: "mosque".into(),
            kind: TileKind::Property {
                group: ColorGroup::DarkBlue,
                price: 3_500_000,
                house_cost: 2_000_000,
                rents: [350_000, 1_750_000, 5_000_000, 11_000_000, 13_000_000, 15_000_000],
                mortgage: 1_750_000,
            },
        },
        TileDef {
            id: 38,
            name: "Pajak Kota".into(),
            subtitle: "PBB Kawasan Inti".into(),
            description: "Bayar Pajak Kota sebesar Rp 1.000k (mengisi Pot Petak Bonus).".into(),
            art: "tax".into(),
            kind: TileKind::Tax { amount: 1_000_000 },
        },
        TileDef {
            id: 39,
            name: "Kuta Raja".into(),
            subtitle: "Pusat Sejarah & Gunongan".into(),
            description: "Kawasan prestisius inti Kesultanan Aceh Darussalam, Taman Sari, dan Gunongan.".into(),
            art: "gunongan".into(),
            kind: TileKind::Property {
                group: ColorGroup::DarkBlue,
                price: 4_000_000,
                house_cost: 2_000_000,
                rents: [500_000, 2_000_000, 6_000_000, 14_000_000, 17_000_000, 20_000_000],
                mortgage: 2_000_000,
            },
        },
    ]
}
