(() => {
  const STORAGE_KEY = "monopoli_banda_aceh_session_v1";
  // Penanda per-tab: refresh langsung masuk lagi, tapi tab baru tidak merebut kursi tab lama.
  const TAB_KEY = "monopoli_banda_aceh_tab_token";
  const PAGE_TITLE = document.title;

  // Daftar yang sama ada di `src/game.rs` (`TOKEN_PRESETS`)
  const TOKEN_PRESETS = [
    { id: "king", label: "Raja", color: "#d97706" },
    { id: "queen", label: "Ratu", color: "#059669" },
    { id: "rook", label: "Benteng", color: "#0284c7" },
    { id: "bishop", label: "Gajah", color: "#dc2626" },
    { id: "knight", label: "Kuda", color: "#7c3aed" },
    { id: "pawn", label: "Pion", color: "#db2777" },
  ];

  // Daftar yang sama ada di `src/room.rs`; server menolak teks lain
  const REACTIONS = ['Bayar!', 'Sabar dulu', 'Nego dong', 'Jangan dibeli', 'Hoki kali', 'Apes', 'Cepat sikit', 'Mantap'];
  const REACTION_COOLDOWN_MS = 2000;
  const BUBBLE_MS = 3000;

  const GROUP_COLORS = {
    brown: "#7c4a2d",
    light_blue: "#46a8dc",
    pink: "#c93b7e",
    orange: "#e37b22",
    red: "#c92a2a",
    yellow: "#d9a416",
    green: "#1e7c44",
    dark_blue: "#1e3a8a",
  };

  const GROUP_TILES = {
    brown: [1, 3],
    light_blue: [6, 8, 9],
    pink: [11, 13, 14],
    orange: [16, 18, 19],
    red: [21, 23, 24],
    yellow: [26, 27, 29],
    green: [31, 32, 34],
    dark_blue: [37, 39],
  };

  const DICE_PIPS = {
    1: [0, 0, 0, 0, 1, 0, 0, 0, 0],
    2: [1, 0, 0, 0, 0, 0, 0, 0, 1],
    3: [1, 0, 0, 0, 1, 0, 0, 0, 1],
    4: [1, 0, 1, 0, 0, 0, 1, 0, 1],
    5: [1, 0, 1, 0, 1, 0, 1, 0, 1],
    6: [1, 0, 1, 1, 0, 1, 1, 0, 1],
  };

  // ---------- 6 Crisp Chess Piece SVGs ----------
  function chessSvg(pieceId, size = 18) {
    const paths = {
      king: `<path d="M12 2v3M10 3.5h4M7 9c0-2 2.2-3 5-3s5 1 5 3l-1.5 6h-7L7 9Zm-.5 8h11v2H6.5v-2Zm-1.5 3h14v2H5v-2Z"/>`,
      queen: `<path d="M4 7l3 6 3-7 2 6 2-6 3 7 3-6-2 10H6L4 7Zm2 11h12v2H6v-2Zm-1 3h14v1.5H5V21Z"/>`,
      rook: `<path d="M6 4h3v2h2V4h2v2h2V4h3v4l-2 1v7l2 2v2H6v-2l2-2V9L6 8V4Zm-1 17h14v1.5H5V21Z"/>`,
      bishop: `<path d="M12 2a2 2 0 1 1 0 4 2 2 0 0 1 0-4Zm-1 5c-2.5 1.5-4 4-4 7l2 3h6l2-3c0-3-1.5-5.5-4-7h-2Zm-4 11h10v2H7v-2Zm-2 3h14v1.5H5V21Z"/>`,
      knight: `<path d="M16 17H7l1-5 2-2-2-1 2-4 3-1 1 2c2.5 1 4 3.5 4 7l-2 4Zm-9 1h10v2H7v-2Zm-2 3h14v1.5H5V21Z"/>`,
      pawn: `<path d="M12 3a3 3 0 1 1 0 6 3 3 0 0 1 0-6Zm-3 7h6l-1 4 2 3H8l2-3-1-4Zm-2 8h10v2H7v-2Zm-2 3h14v1.5H5V21Z"/>`,
    };
    const p = paths[pieceId] || paths.pawn;
    return `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="currentColor" aria-hidden="true">${p}</svg>`;
  }

  // ---------- Ilustrasi editorial 40 petak Banda Aceh (gaya garis cetak seragam) ----------
  function tileArtSvg(art, size = 28) {
    const k = 'stroke="#1f2722" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"';
    const map = {
      // Masjid Raya Baiturrahman: 3 kubah hitam-biru, fasad putih, 2 menara & halaman
      mosque: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="3" y="29" width="30" height="3" rx="1" fill="#d9cbb0" ${k}/><path d="M12 15c0-4.5 2.7-7 6-9 3.3 2 6 4.5 6 9Z" fill="#1e293b" ${k}/><path d="M6 19c0-3 1.7-4.5 3.8-6 2 1.5 3.7 3 3.7 6Z" fill="#334155" ${k}/><path d="M22.5 19c0-3 1.7-4.5 3.7-6 2.1 1.5 3.8 3 3.8 6Z" fill="#334155" ${k}/><rect x="6" y="18" width="24" height="11" fill="#f8f4ea" ${k}/><path d="M15.5 29v-6a2.5 2.5 0 0 1 5 0v6" fill="#1d5a44" ${k}/><path d="M10 29v-4a1.5 1.5 0 0 1 3 0v4M23 29v-4a1.5 1.5 0 0 1 3 0v4" fill="#334155"/><rect x="3" y="10" width="3" height="19" fill="#f0d99e" ${k}/><rect x="30" y="10" width="3" height="19" fill="#f0d99e" ${k}/><path d="M4.5 6.5v3.5M31.5 6.5v3.5M18 3.5V6" stroke="#b17f22" stroke-width="1.5" stroke-linecap="round"/></svg>`,
      // Gunongan: taman berundak putih khas Sultan Iskandar Muda
      gunongan: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="4" y="28" width="28" height="4" rx="1" fill="#c89b3c" ${k}/><path d="M7 28l3-6h16l3 6Z" fill="#f8f4ea" ${k}/><path d="M10 22l2.5-6h11l2.5 6Z" fill="#f0ede4" ${k}/><path d="M13 16l2.2-5h5.6l2.2 5Z" fill="#f8f4ea" ${k}/><path d="M18 4l3 7h-6Z" fill="#f5e6c4" ${k}/><path d="M15.5 28v-4.2a2.5 2.5 0 0 1 5 0V28" fill="#1d5a44" ${k}/><circle cx="18" cy="4" r="1.4" fill="#b17f22"/></svg>`,
      // Monumen Pesawat Seulawah RI-001 di Blang Padang
      seulawah: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="18" cy="18" r="14" fill="#e5efdf" stroke="#b17f22" stroke-width="1.2" stroke-dasharray="2.5 2.5"/><path d="M18 5l2.8 8.5L31 17v2.8l-10.2-1.8v6.2l3.8 2.6v2.1L19.4 27.6h-2.8L11.4 28.9v-2.1l3.8-2.6V18L5 19.8V17l10.2-3.5Z" fill="#1d5a44" ${k}/><path d="M18 7.5v18" stroke="#f0d99e" stroke-width="1.1"/></svg>`,
      // PLTD Apung: kapal pembangkit listrik raksasa terdampar
      pltd: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="3" y="27" width="30" height="4" rx="1" fill="#d9cbb0" ${k}/><path d="M3 19h30l-4 8H7Z" fill="#991b1b" ${k}/><rect x="7" y="12" width="22" height="7" rx="1" fill="#475569" ${k}/><rect x="11" y="6.5" width="4.5" height="5.5" fill="#d97706" ${k}/><rect x="20.5" y="6.5" width="4.5" height="5.5" fill="#d97706" ${k}/><path d="M10 15.5h3M16.5 15.5h3M23 15.5h3" stroke="#fef3c7" stroke-width="1.5" stroke-linecap="round"/><path d="M13 4.5q2-1.5 3 0M22.5 4.5q2-1.5 3 0" stroke="#94a3b8" stroke-width="1.2" fill="none" stroke-linecap="round"/></svg>`,
      // Perahu nelayan tradisional Gampong Jawa
      boat: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M18 5v15h10L18 5Z" fill="#e9c46a" ${k}/><path d="M16 8L7 20h9V8Z" fill="#a45a35" ${k}/><path d="M4 22h28l-4 6H8Z" fill="#334155" ${k}/><path d="M4 31c4.5-1.6 9 1.6 14 0s9.5-1.6 14 0" stroke="#0284c7" stroke-width="1.8" fill="none" stroke-linecap="round"/></svg>`,
      // Jembatan muara Alue Naga
      bridge_sea: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M4 22Q18 9 32 22" fill="none" stroke="#8b4d2b" stroke-width="2.4" stroke-linecap="round"/><path d="M3 22h30" stroke="#334155" stroke-width="2.4" stroke-linecap="round"/><path d="M10 17.5V27M18 14.5V27M26 17.5V27" stroke="#8b4d2b" stroke-width="1.6"/><path d="M3 30c4.5-1.5 9.5 1.5 15 0s10.5-1.5 15 0" stroke="#0284c7" stroke-width="1.8" fill="none" stroke-linecap="round"/></svg>`,
      // Kampus Darussalam (USK & UIN): toga & menara pendidikan
      campus: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M18 6 4 13l14 7 14-7Z" fill="#0369a1" ${k}/><path d="M9 15.5v8.5c0 2.5 4 4.5 9 4.5s9-2 9-4.5v-8.5" fill="#bae6fd" ${k}/><path d="M29 14.5v8.5" stroke="#d97706" stroke-width="2.2" stroke-linecap="round"/><circle cx="29" cy="24" r="2" fill="#d97706" ${k}/></svg>`,
      // Kopi sanger khas warkop Rukoh
      coffee: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="6" y="29" width="20" height="3" rx="1.5" fill="#d9cbb0" ${k}/><path d="M8 14h16v9a6 6 0 0 1-6 6h-4a6 6 0 0 1-6-6Z" fill="#6f3e21" ${k}/><path d="M9 14h14v3.5H9Z" fill="#f3dfc1"/><path d="M24 16h3.5a3 3 0 0 1 0 6H24" fill="none" stroke="#6f3e21" stroke-width="2.2"/><path d="M12.5 10.5c0-2 2-2.5 2-4.5M17.5 10c0-2 2-2.5 2-4.5" stroke="#b17f22" stroke-width="1.5" fill="none" stroke-linecap="round"/></svg>`,
      // Jembatan Krueng Aceh / Lamnyong
      bridge: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M3 23h30" stroke="#334155" stroke-width="2.6" stroke-linecap="round"/><path d="M9 23V10l9 9 9-9v13" fill="none" stroke="#0284c7" stroke-width="2" stroke-linejoin="round"/><path d="M9 10l-5 13M27 10l5 13" stroke="#0284c7" stroke-width="1.4"/><path d="M4 29c4.5-1.5 9.5 1.5 14 0s9.5-1.5 14 0" stroke="#38bdf8" stroke-width="1.8" fill="none" stroke-linecap="round"/></svg>`,
      // Stadion Harapan Bangsa Lhong Raya
      stadium: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><ellipse cx="18" cy="21" rx="14.5" ry="8.5" fill="#cbd5e1" ${k}/><ellipse cx="18" cy="19" rx="11.5" ry="6" fill="#16a34a" ${k}/><ellipse cx="18" cy="19" rx="5.5" ry="2.8" fill="none" stroke="#f8fafc" stroke-width="1.3"/><path d="M18 13v12" stroke="#f8fafc" stroke-width="1.1"/><path d="M7 10h2.5M26.5 10H29" stroke="#f59e0b" stroke-width="2.2" stroke-linecap="round"/><path d="M8.2 10v6M27.8 10v6" stroke="#334155" stroke-width="1.4"/></svg>`,
      // Mangkuk Mie Aceh panas dengan sumpit
      culinary: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M5 18h26a13 13 0 0 1-26 0Z" fill="#be185d" ${k}/><ellipse cx="18" cy="18" rx="12.5" ry="3.5" fill="#f59e0b" ${k}/><path d="M11 17.5q3-2.5 7 0t7 0" stroke="#92400e" stroke-width="1.4" fill="none"/><path d="M22 14.5 31 7M24 16l8-6" stroke="#7c4a2d" stroke-width="1.8" stroke-linecap="round"/><rect x="11" y="29" width="14" height="3" rx="1.2" fill="#334155" ${k}/><path d="M12 12c0-2 1.8-2.5 1.8-4.5M17 11c0-2 1.8-2.5 1.8-4.5" stroke="#d97706" stroke-width="1.4" fill="none" stroke-linecap="round"/></svg>`,
      // Kawasan niaga & hotel modern Banda Aceh
      skyline: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="4" y="15" width="8.5" height="16" rx="1" fill="#9d174d" ${k}/><rect x="13.5" y="7" width="9.5" height="24" rx="1" fill="#334155" ${k}/><rect x="24" y="12" width="8" height="19" rx="1" fill="#be185d" ${k}/><path d="M16.2 11h4M16.2 15.5h4M16.2 20h4M6.5 19h3.5M6.5 23.5h3.5M26.5 16h3M26.5 20.5h3" stroke="#fde68a" stroke-width="1.6" stroke-linecap="round"/><path d="M2 31h32" stroke="#1f2722" stroke-width="1.4" stroke-linecap="round"/></svg>`,
      // Pasar Aceh tradisional beratap tenda belang
      market: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="6" y="15" width="24" height="16" fill="#fde6c4" ${k}/><path d="M4 15 7.5 6h21L32 15Z" fill="#ea580c" ${k}/><path d="M12.5 6 11 15M18 6v9M23.5 6l1.5 9" stroke="#fff7ed" stroke-width="1.8"/><rect x="13.5" y="21" width="9" height="10" rx="1" fill="#9a3412" ${k}/><path d="M4 31h28" stroke="#1f2722" stroke-width="1.4" stroke-linecap="round"/></svg>`,
      // Lampion Pecinan Peunayong
      lantern: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><ellipse cx="18" cy="18" rx="9" ry="10" fill="#dc2626" ${k}/><path d="M18 8v20M11 14h14M11 22h14" stroke="#fde047" stroke-width="1.3"/><rect x="14" y="4.5" width="8" height="3.5" rx="1" fill="#f59e0b" ${k}/><rect x="14" y="28" width="8" height="3.5" rx="1" fill="#f59e0b" ${k}/><path d="M18 31.5V34" stroke="#f59e0b" stroke-width="1.8" stroke-linecap="round"/></svg>`,
      // Deretan ruko niaga Lampaseh/Merduati
      shophouse: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="4" y="12" width="13" height="19" fill="#ea580c" ${k}/><rect x="19" y="8" width="13" height="23" fill="#c2410c" ${k}/><path d="M7 16h7M7 21h7M22 12.5h7M22 17.5h7M22 22.5h7" stroke="#fff7ed" stroke-width="1.7" stroke-linecap="round"/><path d="M2 31h32" stroke="#1f2722" stroke-width="1.4" stroke-linecap="round"/></svg>`,
      // Matahari terbenam Pantai Ulee Lheue
      sunset: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="3" y="5" width="30" height="18" rx="3" fill="#fde68a" stroke="#d97706" stroke-width="1.1"/><circle cx="18" cy="20" r="7.5" fill="#f97316" ${k}/><path d="M3 23h30" stroke="#991b1b" stroke-width="2" stroke-linecap="round"/><path d="M4 27.5c4.5-1.6 9 1.6 14 0s9.5-1.6 14 0" stroke="#0284c7" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M7 31.5c3.5-1.2 7.5 1.2 11 0s7.5-1.2 11 0" stroke="#38bdf8" stroke-width="1.4" fill="none" stroke-linecap="round"/></svg>`,
      // Sungai & pepohonan rimbun Lamdom
      river: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="11.5" cy="12" r="6" fill="#16a34a" ${k}/><rect x="10.2" y="18" width="2.6" height="8" fill="#7c4a2d" ${k}/><circle cx="25" cy="14" r="4.5" fill="#15803d" ${k}/><rect x="24" y="18.5" width="2" height="6.5" fill="#7c4a2d" ${k}/><path d="M3 28.5c7-5 15 3 30-4" stroke="#0284c7" stroke-width="3.6" fill="none" stroke-linecap="round"/><path d="M5 29c6.5-4 14 2.5 26-3" stroke="#bae6fd" stroke-width="1.2" fill="none" stroke-linecap="round"/></svg>`,
      // Jalan utama Batoh
      highway: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M12 6h12l8 24H4Z" fill="#334155" ${k}/><path d="M18 9v5M18 17v5M18 25v4" stroke="#facc15" stroke-width="2.2" stroke-linecap="round"/><path d="M7 30 14 6M29 30 22 6" stroke="#e2e8f0" stroke-width="1" stroke-opacity="0.5"/></svg>`,
      // Gedung perkantoran Lueng Bata
      office: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="9" y="5" width="18" height="26" rx="2" fill="#1e293b" ${k}/><path d="M13 10h4M19 10h4M13 15h4M19 15h4M13 20h4M19 20h4" stroke="#fde047" stroke-width="1.8" stroke-linecap="round"/><rect x="15.5" y="25" width="5" height="6" fill="#ca8a04" ${k}/><path d="M4 31h28" stroke="#1f2722" stroke-width="1.4" stroke-linecap="round"/></svg>`,
      // Villa mewah asri Lampineung
      villa: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M18 5 4 17h28Z" fill="#ca8a04" ${k}/><rect x="7" y="17" width="22" height="13" fill="#fef3c7" ${k}/><rect x="15" y="21" width="6" height="9" fill="#92400e" ${k}/><rect x="9.5" y="20.5" width="3.5" height="4" fill="#bae6fd" ${k}/><rect x="23" y="20.5" width="3.5" height="4" fill="#bae6fd" ${k}/></svg>`,
      // Taman Putroe Phang / Neusu Jaya
      park: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="12.5" cy="13.5" r="6.5" fill="#15803d" ${k}/><circle cx="23.5" cy="15" r="5.5" fill="#16a34a" ${k}/><rect x="11.2" y="20" width="2.6" height="9" fill="#7c4a2d" ${k}/><rect x="22.3" y="20.5" width="2.4" height="8.5" fill="#7c4a2d" ${k}/><path d="M3 29h30" stroke="#15803d" stroke-width="2.6" stroke-linecap="round"/></svg>`,
      // Bundaran Simpang Lima: 5 jalur & tugu tengah
      roundabout: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M18 3v30M3 18h30M7 7l22 22" stroke="#64748b" stroke-width="3.2" stroke-linecap="round" stroke-opacity="0.45"/><circle cx="18" cy="18" r="10.5" fill="#f8f4ea" stroke="#334155" stroke-width="3.5"/><circle cx="18" cy="18" r="4.8" fill="#15803d" ${k}/><circle cx="18" cy="18" r="1.8" fill="#facc15"/></svg>`,
      // Kapal feri Pelabuhan Ulee Lheue
      ferry: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M4 21h28l-3.5 7h-21Z" fill="#0369a1" ${k}/><rect x="8" y="13" width="20" height="8" rx="2" fill="#e0f2fe" ${k}/><rect x="15" y="7.5" width="6" height="5.5" rx="1" fill="#d97706" ${k}/><path d="M11 17h3M16.5 17h3M22 17h3" stroke="#0369a1" stroke-width="1.6" stroke-linecap="round"/><path d="M4 31.5c4.5-1.4 9 1.4 14 0s9.5-1.4 14 0" stroke="#38bdf8" stroke-width="1.6" fill="none" stroke-linecap="round"/></svg>`,
      // Terminal Bus Batoh
      bus: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="5" y="8" width="26" height="17" rx="4" fill="#1e293b" ${k}/><rect x="8" y="11" width="20" height="7" rx="1.5" fill="#bae6fd" ${k}/><circle cx="11.5" cy="27" r="3" fill="#0f172a" ${k}/><circle cx="24.5" cy="27" r="3" fill="#0f172a" ${k}/><circle cx="11.5" cy="27" r="1.1" fill="#e2e8f0"/><circle cx="24.5" cy="27" r="1.1" fill="#e2e8f0"/><path d="M10 21h3M23 21h3" stroke="#fde047" stroke-width="1.8" stroke-linecap="round"/></svg>`,
      // Trans Koetaradja
      citybus: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="5" y="8" width="26" height="17" rx="4" fill="#0284c7" ${k}/><rect x="8" y="11" width="20" height="7" rx="1.5" fill="#e0f2fe" ${k}/><circle cx="11.5" cy="27" r="3" fill="#0f172a" ${k}/><circle cx="24.5" cy="27" r="3" fill="#0f172a" ${k}/><circle cx="11.5" cy="27" r="1.1" fill="#e2e8f0"/><circle cx="24.5" cy="27" r="1.1" fill="#e2e8f0"/><path d="M10 21h3M23 21h3" stroke="#fef08a" stroke-width="1.8" stroke-linecap="round"/></svg>`,
      // Bandara Sultan Iskandar Muda
      plane: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="18" cy="18" r="13.5" fill="#e0f2fe" stroke="#0369a1" stroke-width="1.2"/><path d="M18 5l3 9 9.5 3.2v2.8L21 18.4v6.2l3.5 2.5v2L18 27.6l-6.5 1.5v-2l3.5-2.5v-6.2L5.5 20v-2.8L15 14Z" fill="#0f172a" ${k}/></svg>`,
      // PDAM Tirta Daroy
      water: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M18 4c6.5 9.5 11 14 11 19a11 11 0 1 1-22 0c0-5 4.5-9.5 11-19Z" fill="#0284c7" ${k}/><path d="M13 23a5 5 0 0 0 5 5" fill="none" stroke="#bae6fd" stroke-width="2" stroke-linecap="round"/></svg>`,
      // PLN Banda Aceh
      bolt: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="18" cy="18" r="13.5" fill="#fef3c7" stroke="#ca8a04" stroke-width="1.2"/><path d="M19.5 4.5 8 19.5h8.5L14 31.5l14-16h-8.5Z" fill="#eab308" ${k}/></svg>`,
      // Kartu Pemutihan
      pemutihan: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="18" cy="18" r="13.5" fill="#ecfdf5" stroke="#1d5a44" stroke-width="1.8"/><path d="M18 6.5l3 6.8 7.4.8-5.5 4.8 1.7 7.2L18 22.3l-6.6 3.8 1.7-7.2-5.5-4.8 7.4-.8Z" fill="#d97706" ${k}/></svg>`,
      // Kartu Penghitaman
      penghitaman: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="18" cy="18" r="13.5" fill="#18181b" stroke="#dc2626" stroke-width="2"/><path d="M20.5 6 10 19.5h7L15 30l11-14h-7Z" fill="#ef4444" stroke="#fca5a5" stroke-width="0.9" stroke-linejoin="round"/></svg>`,
      // Pajak Daerah / Kota
      tax: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="18" cy="18" r="13" fill="#1e293b" stroke="#d97706" stroke-width="2.2"/><circle cx="18" cy="18" r="9.5" fill="none" stroke="#fde68a" stroke-width="0.9" stroke-dasharray="2 2"/><text x="18" y="22.5" text-anchor="middle" fill="#fde68a" font-size="13" font-weight="900">Rp</text></svg>`,
      // Sudut Sabang (Pulau Weh)
      sabang: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><path d="M18 5v14h10.5L18 5Z" fill="#f5d68a" ${k}/><path d="M16.5 8 8.5 19h8V8Z" fill="#bae6fd" ${k}/><path d="M4 21h28l-3.5 6h-21Z" fill="#fffaf0" ${k}/><path d="M4 30.5c4.5-1.6 9.5 1.6 14 0s9.5-1.6 14 0" stroke="#7dd3fc" stroke-width="2.2" fill="none" stroke-linecap="round"/></svg>`,
      // Sudut Mulai
      start: `<svg viewBox="0 0 36 36" width="${size}" height="${size}" fill="none" stroke="#b3261e" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"><path d="M31 18H6M15 8 5 18l10 10"/></svg>`,
      // Sudut Penjara
      jail: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><rect x="5" y="5" width="26" height="26" rx="2.5" fill="#f0a040" ${k}/><circle cx="18" cy="15" r="5" fill="#3a2a1c"/><path d="M9.5 31c0-6.5 3.8-9 8.5-9s8.5 2.5 8.5 9Z" fill="#3a2a1c"/><path d="M11.5 5v26M18 5v26M24.5 5v26" stroke="#2c3438" stroke-width="2.2"/></svg>`,
      // Sudut Petak Bonus
      bonus: `<svg viewBox="0 0 36 36" width="${size}" height="${size}"><circle cx="18" cy="18" r="14" fill="#fde68a" stroke="#b45309" stroke-width="1.3"/><path d="M18 6.5l3.3 6.8 7.6 1.1-5.5 5.3 1.3 7.5L18 23.6l-6.7 3.6 1.3-7.5-5.5-5.3 7.6-1.1Z" fill="#f59e0b" ${k}/></svg>`,
    };
    return map[art] || map.shophouse;
  }

  const state = {
    ws: null,
    roomCode: null,
    playerId: null,
    /** Terisi kalau kita menonton; saat itu playerId kosong */
    spectatorId: null,
    spectators: [],
    watcherBubble: null,
    pageVersion: null,
    token: null,
    game: null,
    previewBoard: null,
    chat: [],
    serverInfo: null,
    capacity: 4,
    // Papan datar saat main supaya semua petak terbaca; pilihan 3D diingat per perangkat
    camera3D: localStorage.getItem("monopoli_camera") === "3d",
    cam: { rotX: 28, rotZ: -7, zoom: 0.96, panX: 0, panY: 0 },
    selectedTileId: null,
    // Di HP: petak yang diketuk untuk dijelaskan di strip, berlaku sampai giliran berganti
    stripTileId: null,
    stripTurn: null,
    openPlayerCard: null,
    activityOpen: false,
    activeActTab: "log",
    lastMomentId: 0,
    lastTradeId: 0,
    turnEndsAt: null,
    // Keputusan yang sudah ditandai dengan bunyi dan getar, supaya tidak berbunyi dua kali
    alerted: new Set(),
    lastDiceSeq: 0,
    lastPlacedDiceSeq: -1,
    lastMoveSeq: 0,
    lastChatCount: 0,
    displayedPos: {},
    prevCash: {},
    cashNotes: {},
    bubbles: {},
    hoppingPlayer: null,
    diceAnimating: false,
    tradeTargetId: null,
    counterTradeId: null,
    toggledPropPlayers: new Set(),
    auctionDraft: { key: "", valueK: 0 },
  };

  const $ = (id) => document.getElementById(id);
  const isPhone = () => window.matchMedia("(max-width: 760px)").matches;
  const isShortLaptop = () => window.matchMedia("(min-width: 761px) and (max-height: 860px)").matches;

  function icon(name, size = 18) {
    return `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${window.ICONS[name] || ""}</svg>`;
  }

  // ---------- Suara ----------
  const playSfx = (name, rate) => window.GameAudio.play(name, rate);
  const playDiceRattle = () => playSfx("dice", 1.0);
  const playStepTap = (stepIdx = 0) => playSfx("step", 0.96 + (stepIdx % 4) * 0.04);
  const playSabangHorn = () => playSfx("sabang", 1.0);
  const playBonusChime = () => playSfx("bonus", 1.0);
  const playCoinSound = () => playSfx("spend", 1.0);
  const playGainSound = () => playSfx("gain", 1.0);
  const playLossSound = () => playSfx("loss", 1.0);
  const playCardFlip = () => playSfx("card", 1.0);
  const playWhistleSound = () => playSfx("whistle", 1.0);
  const playGong = () => playSfx("turn", 1.0);
  const playWinSound = () => playSfx("win", 1.0);

  // ---------- Perubahan kas, tampil di baris pemainnya ----------
  const CASH_NOTE_MS = 3200;

  /** Disimpan di state, bukan ditempel ke DOM, karena daftar pemain digambar ulang tiap ada update. */
  function noteCashChange(playerId, delta) {
    const now = performance.now();
    const prev = state.cashNotes[playerId];
    const total = (prev && prev.until > now ? prev.delta : 0) + delta;
    state.cashNotes[playerId] = { delta: total, until: now + CASH_NOTE_MS, fresh: true };
    setTimeout(() => {
      if (state.game) renderPlayersList(state.game);
    }, CASH_NOTE_MS + 20);
  }

  function cashNoteHtml(playerId) {
    const note = state.cashNotes[playerId];
    if (!note || !note.delta || note.until <= performance.now()) return "";
    const cls = `hud-p-delta ${note.delta > 0 ? "plus" : "minus"}${note.fresh ? " fresh" : ""}`;
    note.fresh = false;
    return `<div class="${cls}">${note.delta > 0 ? "+" : "-"}${formatRp(Math.abs(note.delta))}</div>`;
  }

  // ---------- Reaksi cepat: balon sebentar di baris pemainnya ----------
  function showBubble(playerId, text) {
    state.bubbles[playerId] = { text, until: performance.now() + BUBBLE_MS, fresh: true };
    renderPlayersList(state.game);
    setTimeout(() => {
      if (state.game) renderPlayersList(state.game);
    }, BUBBLE_MS + 20);
  }

  function bubbleHtml(playerId) {
    const b = state.bubbles[playerId];
    if (!b || b.until <= performance.now()) return "";
    const cls = `hud-bubble${b.fresh ? " fresh" : ""}`;
    b.fresh = false;
    return `<div class="${cls}">${esc(b.text)}</div>`;
  }

  /** Penonton tidak punya baris sendiri, jadi balonnya keluar dari tombol penonton. */
  function showWatcherBubble(spectatorId, text) {
    const who = state.spectators.find((s) => s.id === spectatorId);
    if (!who) return;
    state.watcherBubble = { text: `${who.name}: ${text}`, until: performance.now() + BUBBLE_MS, fresh: true };
    renderWatchersPill();
    setTimeout(() => state.game && renderWatchersPill(), BUBBLE_MS + 20);
  }

  function toggleReactMenu(open) {
    $("reactMenu").classList.toggle("hidden", !open);
    $("btnReact").setAttribute("aria-expanded", String(open));
  }

  function setupReactions() {
    $("reactMenu").innerHTML = REACTIONS.map((text) => `<button type="button" class="react-option">${esc(text)}</button>`).join("");
    $("btnReact").addEventListener("click", () => toggleReactMenu($("reactMenu").classList.contains("hidden")));
    $("reactMenu").addEventListener("click", (e) => {
      const option = e.target.closest(".react-option");
      if (!option) return;
      sendAction({ type: "react", text: option.textContent });
      toggleReactMenu(false);
      $("btnReact").disabled = true;
      setTimeout(() => ($("btnReact").disabled = false), REACTION_COOLDOWN_MS);
    });
    document.addEventListener("pointerdown", (e) => {
      if (!e.target.closest("#reactMenu, #btnReact")) toggleReactMenu(false);
    });
  }

  // ---------- Format Helpers (Ringkas pakai simbol 'k', contoh: 100k, 1.500k, 15.000k) ----------
  function formatKNumber(n) {
    const val = Number(n || 0);
    if (val === 0) return "0";
    const neg = val < 0;
    const abs = Math.abs(Math.round(val));
    if (abs >= 1_000) {
      const kVal = Math.round(abs / 1_000);
      const str = kVal.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ".");
      return (neg ? "-" : "") + str + "k";
    }
    return (neg ? "-" : "") + String(abs);
  }

  function formatRp(n) {
    return formatKNumber(n);
  }

  function formatCompact(n) {
    return formatKNumber(n);
  }

  function esc(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function toast(msg, isError = false) {
    const el = document.createElement("div");
    el.className = "toast" + (isError ? " error" : "");
    el.textContent = msg;
    showToast(el, 4000);
  }

  function showToast(el, ms) {
    const area = $("toastArea");
    // Saat main pesan tampil di bilah atas yang hanya muat satu, supaya papan tidak pernah tertutup
    if (state.game && state.game.phase.phase !== "lobby") area.replaceChildren(el);
    else area.appendChild(el);
    setTimeout(() => el.remove(), ms);
  }

  function calcNetWorth(g, p) {
    if (!g || p.bankrupt) return 0;
    let total = p.cash;
    g.tile_states.forEach((st, tid) => {
      if (st.owner === p.id) {
        const tile = g.board[tid];
        total += st.mortgaged ? tile.mortgage || 0 : tile.price || 0;
        if (tile.kind === "property") total += (st.houses || 0) * (tile.house_cost || 0);
      }
    });
    return total;
  }

  // ---------- 3D Interactive Camera (Drag Orbit + Shift/Right Pan + Wheel Zoom) ----------
  function applyCameraTransform() {
    const slab = $("boardSlab");
    if (!slab) return;
    const { rotX, rotZ, zoom, panX, panY } = state.cam;
    slab.style.transform = `translate3d(${panX}px, ${panY}px, 0) scale(${zoom}) rotateX(${rotX}deg) rotateZ(${rotZ}deg)`;
    slab.style.setProperty("--pawn-counter-x", `${-Math.round(rotX * 0.7)}deg`);
    // Tebal papan ikut terlihat hanya saat meja dimiringkan
    const depth = Math.round(rotX * 0.42);
    slab.style.boxShadow =
      depth > 0
        ? `${-Math.round(depth * 0.3)}px ${depth}px 0 #0f3528, 0 ${depth + 24}px 56px rgba(0,0,0,0.55)`
        : "0 2px 0 #0f3528, 0 18px 44px rgba(0,0,0,0.5)";
  }

  function resetCamera(forPlaying = false) {
    // Halaman awal memamerkan papan miring; saat main papan datar supaya semua petak terbaca
    const tilted = forPlaying ? state.camera3D : !isPhone();
    if (!tilted) state.cam = { rotX: 0, rotZ: 0, zoom: 1, panX: 0, panY: 0 };
    else if (forPlaying) state.cam = { rotX: 28, rotZ: 0, zoom: 0.94, panX: 0, panY: -12 };
    else state.cam = { rotX: 38, rotZ: -14, zoom: 0.94, panX: 0, panY: 0 };
    $("btnToggle3D").classList.toggle("active", forPlaying && state.camera3D);
    applyCameraTransform();
  }

  const clamp = (val, lo, hi) => Math.max(lo, Math.min(hi, val));

  function setZoom(zoom) {
    state.cam.zoom = clamp(zoom, 0.7, 1.9);
    applyCameraTransform();
  }

  let suppressNextTileClick = false;

  function setupInteractiveCamera() {
    const stage = $("tableStage");
    let dragging = false;
    let panMode = false;
    let startX = 0;
    let startY = 0;
    let movedDist = 0;
    let baseCam = null;
    // Cubit dua jari untuk zoom di layar sentuh
    const touches = new Map();
    let pinch = null;
    const touchGap = () => {
      const [a, b] = [...touches.values()];
      return Math.hypot(a.x - b.x, a.y - b.y);
    };

    stage.addEventListener("contextmenu", (e) => {
      if (!e.target.closest("input, textarea")) e.preventDefault();
    });

    stage.addEventListener("pointerdown", (e) => {
      // Ignore drags starting on HUD panels / buttons / modals
      if (
        e.target.closest(
          ".hud-top-bar, .hud-right-players, .property-drawer, .activity-dock, .action-dock, .modal"
        )
      ) {
        return;
      }
      touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (touches.size === 2) {
        dragging = false;
        suppressNextTileClick = true;
        pinch = { gap: touchGap(), zoom: state.cam.zoom };
        return;
      }
      dragging = true;
      const isPlaying = Boolean(state.game && state.game.phase.phase !== "lobby");
      panMode = e.button === 2 || e.shiftKey || (isPlaying ? !state.camera3D : isPhone());
      startX = e.clientX;
      startY = e.clientY;
      movedDist = 0;
      baseCam = { ...state.cam };
    });

    window.addEventListener("pointermove", (e) => {
      if (touches.has(e.pointerId)) touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (pinch && touches.size === 2) {
        setZoom((pinch.zoom * touchGap()) / Math.max(1, pinch.gap));
        return;
      }
      if (!dragging || !baseCam) return;
      const dx = e.clientX - startX;
      const dy = e.clientY - startY;
      movedDist = Math.hypot(dx, dy);
      if (movedDist > 6) {
        stage.classList.add("dragging");
        suppressNextTileClick = true;
      }
      if (panMode) {
        const reach = Math.max(1, state.cam.zoom);
        state.cam.panX = clamp(baseCam.panX + dx, -280 * reach, 280 * reach);
        state.cam.panY = clamp(baseCam.panY + dy, -220 * reach, 220 * reach);
      } else {
        state.cam.rotZ = Math.max(-45, Math.min(45, baseCam.rotZ - dx * 0.16));
        state.cam.rotX = Math.max(0, Math.min(54, baseCam.rotX - dy * 0.16));
      }
      applyCameraTransform();
    });

    let lastTap = { time: 0, x: 0, y: 0 };
    const isCameraUi = (target) =>
      target.closest(
        ".hud-top-bar, .hud-right-players, .property-drawer, .activity-dock, .action-dock, .modal, button, input"
      );

    stage.addEventListener("dblclick", (e) => {
      if (isCameraUi(e.target)) return;
      resetCamera(Boolean(state.game && state.game.phase.phase !== "lobby"));
    });

    const endPointer = (e) => {
      touches.delete(e.pointerId);
      const wasPinching = Boolean(pinch);
      if (touches.size < 2) pinch = null;
      if (!dragging && !wasPinching) return;
      dragging = false;
      stage.classList.remove("dragging");
      if (e.pointerType === "touch" && !wasPinching && movedDist <= 6 && !isCameraUi(e.target)) {
        const now = performance.now();
        if (now - lastTap.time < 300 && Math.hypot(e.clientX - lastTap.x, e.clientY - lastTap.y) < 28) {
          suppressNextTileClick = true;
          lastTap = { time: 0, x: 0, y: 0 };
          resetCamera(Boolean(state.game && state.game.phase.phase !== "lobby"));
          setTimeout(() => {
            suppressNextTileClick = false;
          }, 80);
          return;
        }
        lastTap = { time: now, x: e.clientX, y: e.clientY };
      }
      if (movedDist > 6 || wasPinching) {
        setTimeout(() => {
          suppressNextTileClick = false;
        }, 50);
      }
    };
    window.addEventListener("pointerup", endPointer);
    window.addEventListener("pointercancel", endPointer);

    stage.addEventListener(
      "wheel",
      (e) => {
        if (
          e.target.closest(
            ".property-drawer, .hud-right-players, .activity-expanded, .modal"
          )
        ) {
          return;
        }
        e.preventDefault();
        const delta = e.deltaY > 0 ? -0.07 : 0.07;
        setZoom(+(state.cam.zoom + delta).toFixed(2));
      },
      { passive: false }
    );
  }

  // ---------- Real 6-Faced 3D Dice Cubes & Step-by-Step Piece Animations ----------
  const DIE_FACE_ROTATIONS = {
    1: [0, 0],
    2: [-90, 0],
    3: [0, -90],
    4: [0, 90],
    5: [90, 0],
    6: [0, 180],
  };

  function init3DDiceCubes() {
    ["die1", "die2"].forEach((id) => {
      const cube = $(id);
      if (!cube || cube.dataset.built === "1") return;
      cube.dataset.built = "1";
      cube.innerHTML = [1, 2, 3, 4, 5, 6]
        .map((faceVal) => {
          const pips = (DICE_PIPS[faceVal] || DICE_PIPS[1])
            .map((on) => `<span class="pip${on ? "" : " empty"}"></span>`)
            .join("");
          return `<div class="die-face f-${faceVal}">${pips}</div>`;
        })
        .join("");
    });
  }

  const DICE_THROW_MS = 920;
  const PAWN_STEP_MS = 210;

  let diceSpinCount = 0;
  let diceAnimFrame = null;

  // Letakkan kubus dadu 3D rata & tegak lurus (rotateZ = 0deg!) sehingga angka hasil tepat di sisi PALING ATAS (+Z)
  function placeDieStatic(cubeEl, val, posX, posY) {
    if (!cubeEl) return;
    const holder = cubeEl.parentElement;
    const shadow = holder?.querySelector(".die-ground-shadow");
    const [rx, ry] = DIE_FACE_ROTATIONS[val] || [0, 0];
    if (holder) {
      holder.style.opacity = "1";
      holder.style.transform = `translate3d(${posX}px, ${posY}px, 0px)`;
    }
    if (shadow) {
      shadow.style.opacity = "0.7";
      shadow.style.transform = `translateZ(-21px) translate(-3px, 5px) scale(1)`;
    }
    // Urutan: translateZ -> rotateZ(0deg) -> rotateX -> rotateY (TIDAK MIRING!)
    cubeEl.style.transform = `translateZ(0px) rotateZ(0deg) rotateX(${rx}deg) rotateY(${ry}deg)`;
  }

  function bounceHeightZ(t, startZ) {
    // 3 pantulan gravitasi parabola dari lemparan kanan menuju tengah papan
    if (t < 0.42) {
      const u = t / 0.42;
      return Math.max(0, startZ * (1 - u * u) + 34 * Math.sin(Math.PI * u) * (1 - u * 0.4));
    }
    if (t < 0.74) {
      const u = (t - 0.42) / 0.32;
      return 44 * 4 * u * (1 - u);
    }
    if (t < 0.93) {
      const u = (t - 0.74) / 0.19;
      return 14 * 4 * u * (1 - u);
    }
    return 0;
  }

  function runDiceShakeAnimation(finalD1, finalD2) {
    init3DDiceCubes();
    const d1 = $("die1");
    const d2 = $("die2");
    if (!d1 || !d2) return;

    if (diceAnimFrame) {
      cancelAnimationFrame(diceAnimFrame);
      diceAnimFrame = null;
    }

    state.diceAnimating = true;
    diceSpinCount += 1;

    const specs = [finalD1, finalD2].map((val, i) => {
      const [trx, tryy] = DIE_FACE_ROTATIONS[val] || [0, 0];
      const jitterX = (Math.random() - 0.5) * 10;
      const jitterY = (Math.random() - 0.5) * 10;
      return {
        cube: i === 0 ? d1 : d2,
        holder: (i === 0 ? d1 : d2).parentElement,
        shadow: (i === 0 ? d1 : d2).parentElement?.querySelector(".die-ground-shadow"),
        delay: i * 50,
        startX: 215 + i * 32,
        startY: (i === 0 ? 44 : -34) + (Math.random() - 0.5) * 16,
        startZ: 108 + i * 14,
        endX: (i === 0 ? -30 : 30) + jitterX,
        endY: (i === 0 ? -6 : 10) + jitterY,
        // Berputar penuh 360*k lalu mendarat lurus di rotateZ(0deg) dengan angka hasil tepat di sisi ATAS!
        startRx: trx - (720 + i * 180),
        startRy: tryy - (540 + (1 - i) * 180),
        startRz: -(360 + i * 180),
        endRx: trx,
        endRy: tryy,
        endRz: 0,
      };
    });

    const duration = DICE_THROW_MS;
    const t0 = performance.now();
    let playedBounce1 = false;
    let playedBounce2 = false;

    playDiceRattle();

    function frame(now) {
      let allDone = true;
      specs.forEach((s) => {
        const elapsed = now - t0 - s.delay;
        if (elapsed < 0) {
          allDone = false;
          if (s.holder) {
            s.holder.style.opacity = "0";
            s.holder.style.transform = `translate3d(${s.startX}px, ${s.startY}px, 0px)`;
          }
          return;
        }
        const t = Math.min(1, elapsed / duration);
        if (t < 1) allDone = false;

        if (!playedBounce1 && t >= 0.42) {
          playedBounce1 = true;
          playSfx("step", 0.82);
        }
        if (!playedBounce2 && t >= 0.74) {
          playedBounce2 = true;
          playSfx("step", 0.92);
        }

        const easeMove = 1 - Math.pow(1 - t, 3);
        const easeSpin = 1 - Math.pow(1 - t, 4);

        const x = s.startX + (s.endX - s.startX) * easeMove;
        const y = s.startY + (s.endY - s.startY) * easeMove;
        const z = bounceHeightZ(t, s.startZ);

        const rx = s.startRx + (s.endRx - s.startRx) * easeSpin;
        const ry = s.startRy + (s.endRy - s.startRy) * easeSpin;
        const rz = s.startRz + (s.endRz - s.startRz) * easeSpin;

        if (s.holder) {
          s.holder.style.opacity = String(Math.min(1, t / 0.08));
          s.holder.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0px)`;
        }
        if (s.shadow) {
          const shScale = Math.max(0.58, 1 - z / 240);
          const shOp = Math.max(0.22, 0.72 - z / 210);
          const shOffX = -3 - z * 0.14;
          const shOffY = 5 + z * 0.18;
          s.shadow.style.opacity = shOp.toFixed(2);
          s.shadow.style.transform = `translateZ(-21px) translate(${shOffX.toFixed(1)}px, ${shOffY.toFixed(1)}px) scale(${shScale.toFixed(2)})`;
        }
        // PENTING: rotateZ di KIRI agar putaran yaw tetap pada sumbu vertikal meja & saat berhenti (rz=0) kubus 100% rata!
        s.cube.style.transform = `translateZ(${z.toFixed(1)}px) rotateZ(${rz.toFixed(1)}deg) rotateX(${rx.toFixed(1)}deg) rotateY(${ry.toFixed(1)}deg)`;
      });

      if (!allDone) {
        diceAnimFrame = requestAnimationFrame(frame);
      } else {
        diceAnimFrame = null;
        state.diceAnimating = false;
        state.lastPlacedDiceSeq = state.game?.dice_seq ?? state.lastDiceSeq;
      }
    }

    diceAnimFrame = requestAnimationFrame(frame);
  }

  const moveAnims = {};

  function cancelPawnAnim(pid) {
    const entry = moveAnims[pid];
    if (!entry) return;
    if (entry.timeoutId) clearTimeout(entry.timeoutId);
    if (entry.intervalId) clearInterval(entry.intervalId);
    delete moveAnims[pid];
    if (state.hoppingPlayer === pid) state.hoppingPlayer = null;
  }

  function cancelAllPawnAnims() {
    Object.keys(moveAnims).forEach((k) => cancelPawnAnim(Number(k)));
  }

  /** Akibat sebuah langkah (uang, momen) baru tampil setelah semua bidak berhenti, urut kejadiannya. */
  const arrivals = [];
  function flushArrivals() {
    if (Object.keys(moveAnims).length) return;
    arrivals.splice(0).forEach((fn) => fn());
  }

  function runPawnStepAnimation(move, onArrive) {
    const { player_id, from, to, teleport } = move;
    cancelPawnAnim(player_id);

    const stepsTotal = (to - from + 40) % 40;
    if (teleport || stepsTotal === 0) {
      state.displayedPos[player_id] = to;
      state.hoppingPlayer = player_id;
      playStepTap(0);
      renderBoard();
      const tId = setTimeout(() => {
        if (state.hoppingPlayer === player_id) state.hoppingPlayer = null;
        delete moveAnims[player_id];
        renderBoard();
        if (onArrive) onArrive();
      }, 240);
      moveAnims[player_id] = { timeoutId: tId, intervalId: null, targetPos: to };
      return;
    }

    let cur = from;
    let stepsLeft = stepsTotal;
    let stepIndex = 0;
    state.displayedPos[player_id] = cur;
    renderBoard();

    const entry = { timeoutId: null, intervalId: null, targetPos: to };
    moveAnims[player_id] = entry;

    // Mulai melangkah tepat setelah dadu selesai dilempar & berhenti rata di tengah
    entry.timeoutId = setTimeout(() => {
      entry.timeoutId = null;
      if (moveAnims[player_id] !== entry) return;

      const doOneStep = () => {
        if (moveAnims[player_id] !== entry) {
          if (entry.intervalId) clearInterval(entry.intervalId);
          return;
        }
        cur = (cur + 1) % 40;
        stepsLeft -= 1;
        stepIndex += 1;
        state.displayedPos[player_id] = cur;
        state.hoppingPlayer = player_id;
        // Bunyikan suara langkah sinkron tepat di setiap lompatan petak!
        playStepTap(stepIndex);
        renderBoard();

        if (stepsLeft <= 0 || cur === to) {
          state.displayedPos[player_id] = to;
          if (entry.intervalId) {
            clearInterval(entry.intervalId);
            entry.intervalId = null;
          }
          entry.timeoutId = setTimeout(() => {
            if (state.hoppingPlayer === player_id) state.hoppingPlayer = null;
            if (moveAnims[player_id] === entry) delete moveAnims[player_id];
            renderBoard();
            if (onArrive) onArrive();
          }, 210);
        }
      };

      // Langkah pertama langsung jalan di frame 0 setelah dadu berhenti
      doOneStep();
      if (stepsLeft > 0) {
        entry.intervalId = setInterval(doOneStep, PAWN_STEP_MS);
      }
    }, DICE_THROW_MS + 40);
  }

  // ---------- Session & Room Code Boxes ----------
  function loadSavedSession() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      return raw ? JSON.parse(raw) : null;
    } catch {
      return null;
    }
  }

  function saveSession(roomCode, token, name) {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ roomCode, token, name }));
      sessionStorage.setItem(TAB_KEY, token);
    } catch (_) {}
  }

  function clearSession() {
    try {
      localStorage.removeItem(STORAGE_KEY);
      sessionStorage.removeItem(TAB_KEY);
    } catch (_) {}
  }

  function getRoomCodeFromBoxes() {
    return Array.from(document.querySelectorAll(".code-box"))
      .map((i) => i.value.trim().toUpperCase())
      .join("");
  }

  function setRoomCodeBoxes(code) {
    const clean = (code || "").toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 5);
    document.querySelectorAll(".code-box").forEach((b, idx) => {
      b.value = clean[idx] || "";
    });
  }

  function setupCodeBoxes() {
    const boxes = Array.from(document.querySelectorAll(".code-box"));
    boxes.forEach((box, idx) => {
      box.addEventListener("input", () => {
        box.value = box.value.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 1);
        if (box.value && idx < boxes.length - 1) boxes[idx + 1].focus();
      });
      box.addEventListener("keydown", (e) => {
        if (e.key === "Backspace" && !box.value && idx > 0) boxes[idx - 1].focus();
        else if (e.key === "Enter") $("btnJoinRoom").click();
      });
      box.addEventListener("paste", (e) => {
        e.preventDefault();
        const text = (e.clipboardData || window.clipboardData).getData("text");
        setRoomCodeBoxes(text);
        boxes[Math.min(4, text.trim().length)]?.focus();
      });
    });
  }

  // ---------- WebSocket ----------
  function ensureSocket(onOpen) {
    if (state.ws && state.ws.readyState === WebSocket.OPEN) {
      onOpen();
      return;
    }
    if (state.ws && state.ws.readyState === WebSocket.CONNECTING) {
      state.ws.addEventListener("open", onOpen, { once: true });
      return;
    }
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(`${proto}//${location.host}/ws`);
    state.ws = ws;
    ws.addEventListener("open", () => onOpen());
    ws.addEventListener("message", (ev) => {
      try {
        handleServerMessage(JSON.parse(ev.data));
      } catch (err) {
        console.error("WS parse error", err);
      }
    });
    ws.addEventListener("close", () => {
      if (state.roomCode && state.token) {
        toast("Koneksi terputus, menyambung ulang", true);
        setTimeout(() => {
          if (state.roomCode && state.token) {
            reloadIfUpdated();
            const saved = loadSavedSession();
            sendAction({
              type: "join_room",
              room_code: state.roomCode,
              name: saved?.name || "Pemain",
              token: state.token,
            });
          }
        }, 1600);
      }
    });
  }

  /** Server yang baru diperbarui bisa berbeda bahasa dengan halaman lama yang masih terbuka. */
  function reloadIfUpdated() {
    fetch("/api/info")
      .then((r) => r.json())
      .then((info) => {
        if (state.pageVersion && info.version !== state.pageVersion) location.reload();
      })
      .catch(() => {});
  }

  function sendAction(payload) {
    ensureSocket(() => state.ws.send(JSON.stringify(payload)));
  }

  function handleServerMessage(msg) {
    if (msg.type === "error") {
      toast(msg.message, true);
      return;
    }
    if (msg.type === "removed") {
      exitToLanding();
      toast(msg.message, true);
      return;
    }
    if (msg.type === "joined") {
      state.roomCode = msg.room_code;
      state.playerId = msg.player_id;
      state.spectatorId = msg.spectator_id;
      state.greetWatcher = msg.spectator_id !== null && msg.token !== loadSavedSession()?.token;
      state.token = msg.token;
      const nameInput = $("inputPlayerName").value.trim() || loadSavedSession()?.name || "Pemain";
      saveSession(msg.room_code, msg.token, nameInput);
      history.replaceState(null, "", `?room=${encodeURIComponent(msg.room_code)}`);
      return;
    }
    if (msg.type === "reaction") {
      if (!state.game) return;
      if (msg.player_id === null) showWatcherBubble(msg.spectator_id, msg.text);
      else if (state.game.players[msg.player_id]) showBubble(msg.player_id, msg.text);
      return;
    }
    if (msg.type === "state") {
      const hadState = Boolean(state.game);
      const wasPlaying = Boolean(state.game && state.game.phase.phase !== "lobby");
      const wasFinished = Boolean(state.game && state.game.phase.phase === "finished");
      const wasAutopilot = Boolean(state.game?.players[state.playerId]?.autopilot);
      const prevDiceSeq = state.lastDiceSeq;
      const prevMoveSeq = state.lastMoveSeq;

      state.roomCode = msg.room_code;
      state.game = msg.state;
      state.chat = msg.chat || [];
      state.spectators = msg.spectators || [];
      if (state.greetWatcher) {
        state.greetWatcher = false;
        const why = state.game.phase.phase === "lobby" ? "Kursinya sudah penuh" : "Permainannya sudah berjalan";
        toast(`${why}, kamu masuk sebagai penonton`);
      }
      state.turnEndsAt = msg.turn_ms_left == null ? null : performance.now() + msg.turn_ms_left;
      announceNewTrades(hadState);
      if (hadState && !wasAutopilot && state.game.players[state.playerId]?.autopilot) {
        toast("Giliranmu jalan otomatis. Tekan tombol robot di atas untuk main lagi");
      }

      const isNowPlaying = state.game.phase.phase !== "lobby";
      if (!wasPlaying && isNowPlaying) {
        resetCamera(true);
      }
      if (wasPlaying && !isNowPlaying) {
        // "Main Lagi": room yang sama kembali ke lobby, semua nomor urut event mulai dari nol
        resetGameTracking();
        closePropertyDrawer();
        ["tradeModal", "leaderboardModal", "cardChoiceModal", "watchersModal"].forEach(closeModal);
        resetCamera(false);
      }
      const justFinished = !wasFinished && state.game.phase.phase === "finished";
      announceMyTurn(hadState);

      // Sinkronisasi awal (baru masuk / reconnect room): jangan putar ulang animasi lama!
      if (!hadState) {
        cancelAllPawnAnims();
        state.lastDiceSeq = state.game.dice_seq || 0;
        state.lastMoveSeq = state.game.last_move?.seq || 0;
        state.lastMomentId = newestMomentId();
        state.lastChatCount = state.chat.length;
        state.game.players.forEach((p) => {
          state.displayedPos[p.id] = p.position;
          state.prevCash[p.id] = p.cash;
        });
        renderAll();
        if (justFinished) openLeaderboardModal();
        return;
      }

      // Collect cash deltas (+k / -k) to play AFTER pawn finishes stepping (or immediately if no move)
      const cashEvents = [];
      state.game.players.forEach((p) => {
        const oldCash = state.prevCash[p.id];
        if (isNowPlaying && oldCash !== undefined && p.cash !== oldCash) {
          cashEvents.push({ playerId: p.id, delta: p.cash - oldCash });
        }
        state.prevCash[p.id] = p.cash;
      });

      const triggerCashFeedback = () => {
        if (!cashEvents.length) return;
        let anyGain = false;
        let anySpend = false;
        cashEvents.forEach(({ playerId, delta }) => {
          noteCashChange(playerId, delta);
          if (delta > 0) anyGain = true;
          else anySpend = true;
        });
        renderPlayersList(state.game);
        if (anyGain) playGainSound();
        else if (anySpend) playCoinSound();
      };

      const hasNewMove = Boolean(state.game.last_move && state.game.last_move.seq !== prevMoveSeq);
      const freshMoments = state.game.moments.filter((m) => m.id > state.lastMomentId);
      state.lastMomentId = newestMomentId();

      arrivals.push(() => {
        triggerCashFeedback();
        freshMoments.forEach(queueMoment);
        if (justFinished) setTimeout(showFinalResult, FINISH_PAUSE_MS);
      });

      // Trigger Dice Throw Animation on new roll
      if (state.game.dice_seq && state.game.dice_seq !== prevDiceSeq && state.game.last_dice) {
        state.lastDiceSeq = state.game.dice_seq;
        runDiceShakeAnimation(state.game.last_dice[0], state.game.last_dice[1]);
      }

      // Trigger Step-by-Step Pawn Animation ONLY on a genuinely new move,
      // then fire cash SFX / momen RIGHT WHEN the pawn lands!
      if (hasNewMove) {
        state.lastMoveSeq = state.game.last_move.seq;
        const movingPid = state.game.last_move.player_id;
        state.game.players.forEach((p) => {
          if (p.id !== movingPid && !moveAnims[p.id]) {
            state.displayedPos[p.id] = p.position;
          }
        });
        runPawnStepAnimation(state.game.last_move, flushArrivals);
      } else {
        state.game.players.forEach((p) => {
          const anim = moveAnims[p.id];
          if (!anim) {
            state.displayedPos[p.id] = p.position;
          } else if (anim.targetPos !== p.position) {
            cancelPawnAnim(p.id);
            state.displayedPos[p.id] = p.position;
          }
        });
        // Tidak ada langkah baru -> langsung tampilkan notif kas & event (misal beli/gadai/bangun/trade)
        flushArrivals();
      }

      if (state.chat.length > state.lastChatCount && (!activityVisible() || state.activeActTab !== "chat")) {
        $("chatDot").classList.remove("hidden");
      }
      state.lastChatCount = state.chat.length;
      renderAll();
    }
  }

  // Alamat yang sedang dipakai pasti bisa dijangkau (LAN, domain, atau tunnel).
  // IP LAN dari server hanya dipakai kalau halaman dibuka lewat localhost.
  function shareBaseUrl() {
    const isLocal = ["localhost", "127.0.0.1", "[::1]"].includes(location.hostname);
    return (isLocal && state.serverInfo?.lan_url) || location.origin;
  }

  function buildInviteUrl() {
    return `${shareBaseUrl()}/?room=${encodeURIComponent(state.roomCode || "")}`;
  }

  async function copyText(text) {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return;
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    if (!ok) throw new Error("copy failed");
  }

  async function copyInvite() {
    const url = buildInviteUrl();
    try {
      await copyText(url);
      toast(`Link undangan disalin: ${url}`);
    } catch {
      toast(`Kode room: ${state.roomCode}`);
    }
  }

  function tileGridPlacement(id) {
    if (id === 0) return { col: 11, row: 11, side: "corner corner-start" };
    if (id >= 1 && id <= 9) return { col: 11 - id, row: 11, side: "side-bottom" };
    if (id === 10) return { col: 1, row: 11, side: "corner corner-jail" };
    if (id >= 11 && id <= 19) return { col: 1, row: 11 - (id - 10), side: "side-left" };
    if (id === 20) return { col: 1, row: 1, side: "corner corner-bonus" };
    if (id >= 21 && id <= 29) return { col: 1 + (id - 20), row: 1, side: "side-top" };
    if (id === 30) return { col: 11, row: 1, side: "corner corner-sabang" };
    return { col: 11, row: 1 + (id - 30), side: "side-right" };
  }

  // ---------- Halaman depan ----------
  function loadServerInfo() {
    const first = !state.serverInfo;
    fetch("/api/info")
      .then((r) => r.json())
      .then((info) => {
        state.serverInfo = info;
        state.pageVersion ||= info.version;
        renderServerInfo(info);
        renderLiveRooms(info.rooms || [], info.hidden_rooms || 0);
        // Alamat untuk teman di lobby baru diketahui setelah ini
        if (first && state.game) renderAll();
      })
      .catch(() => {});
  }

  function renderServerInfo(info) {
    const envBadge = $("envBadge");
    if (envBadge) {
      if (info.env_label) {
        envBadge.textContent = info.env_label.toUpperCase();
        envBadge.classList.remove("hidden");
      } else {
        envBadge.classList.add("hidden");
      }
    }
    const mBanner = $("maintenanceBanner");
    if (mBanner) {
      mBanner.classList.toggle("hidden", !info.maintenance);
      $("maintenanceText").textContent = info.maintenance_message || "";
      $("btnCreateRoom").disabled = Boolean(info.maintenance);
    }
    const verParts = [];
    if (info.version) verParts.push(`Versi ${esc(info.version)}`);
    if (typeof info.online_players === "number") {
      verParts.push(`${info.online_players} online`);
    }
    const adminLink = info.admin_enabled
      ? `<a href="/admin" class="admin-link">Admin</a>`
      : "";
    const baseUrl = shareBaseUrl();
    $("lanHintBox").innerHTML = `
      <button type="button" class="share-addr-btn" id="btnCopyBaseUrl" title="Salin alamat untuk teman">
        <span class="share-addr-label">Alamat untuk teman</span>
        <span class="share-addr-row"><strong>${esc(baseUrl)}</strong>${icon("copy", 14)}</span>
      </button>
      <div class="server-meta-row">
        <span>${verParts.join(" • ")}</span>
        ${adminLink}
      </div>`;
    $("btnCopyBaseUrl").addEventListener("click", async () => {
      try {
        await copyText(baseUrl);
        toast("Alamat untuk teman disalin");
      } catch {
        toast(`Alamat: ${baseUrl}`, true);
      }
    });
  }

  function renderLiveRooms(rooms, hidden) {
    $("liveRooms").classList.toggle("hidden", !rooms.length);
    const names = new Intl.ListFormat("id", { type: "conjunction" });
    const span = (secs) => {
      const minutes = Math.max(1, Math.round(secs / 60));
      return minutes < 90 ? `${minutes} menit` : `${Math.round(minutes / 60)} jam`;
    };
    const rows = rooms.map((r) => {
      const where = r.in_lobby ? "Menunggu di lobby" : `Ronde ${r.round_number}`;
      const status = !r.online_count
        ? `ditinggal ${span(r.idle_secs)}`
        : r.idle_secs < 120
          ? `${r.online_count} online`
          : `sepi ${span(r.idle_secs)}`;
      return `
        <li class="live-room${r.online_count && r.idle_secs < 120 ? " active" : ""}">
          <strong>${esc(names.format(r.names))}</strong>
          <span>${where}, ${status}</span>
        </li>`;
    });
    if (hidden) rows.push(`<li class="live-room more"><span>dan ${hidden} room lain</span></li>`);
    $("liveRoomsList").innerHTML = rows.join("");
  }

  // ---------- Master Render ----------
  function renderAll() {
    const inRoom = Boolean(state.game);
    const isPlaying = inRoom && state.game.phase.phase !== "lobby";

    const app = $("app");
    app.classList.toggle("mode-setup", !isPlaying);
    app.classList.toggle("mode-playing", isPlaying);

    const backToLanding = !inRoom && $("landingPanel").classList.contains("hidden");
    $("landingPanel").classList.toggle("hidden", inRoom);
    if (backToLanding) loadServerInfo();
    $("lobbyPanel").classList.toggle("hidden", !inRoom || isPlaying);
    $("btnLeaveRoom").classList.toggle("hidden", !inRoom);

    // Full-Bleed Gameplay HUD visibility
    $("hudTopLeft").classList.toggle("hidden", !isPlaying);
    $("hudTopCenter").classList.toggle("hidden", !isPlaying);
    $("hudRightPlayers").classList.toggle("hidden", !isPlaying);
    $("activityDock").classList.toggle("hidden", !isPlaying);
    $("actionDock").classList.toggle("hidden", !isPlaying);
    $("btnOpenTrade").classList.toggle("hidden", !isPlaying || !canDeal(state.game));
    window.Device.setPlaying(isPlaying && state.game.phase.phase !== "finished");

    if (state.stripTurn !== state.game?.turn_number) {
      state.stripTurn = state.game?.turn_number;
      state.stripTileId = null;
    }

    applyCameraTransform();
    renderBoard();
    syncActivityPanel();

    if (inRoom && !isPlaying) {
      renderLobby();
    } else if (isPlaying) {
      renderGameplayHud();
    }

    if (state.selectedTileId !== null) {
      renderPropertyDrawer(state.selectedTileId);
    }
  }

  function renderLobby() {
    const g = state.game;
    const isHost = state.playerId === g.host_id;
    const watching = state.spectatorId !== null;
    const seatOpen = g.players.length < (g.max_players || 6);
    $("lobbyRoomCode").textContent = state.roomCode;
    $("inviteUrlInput").value = buildInviteUrl();
    $("lobbyPlayerCount").textContent = g.players.length;
    $("lobbyMaxPlayers").textContent = g.max_players || 6;

    $("btnAddBot").classList.toggle("hidden", !isHost);
    $("btnAddBot").disabled = g.players.length >= (g.max_players || 6);
    $("btnStartGame").classList.toggle("hidden", !isHost);
    $("btnStartGame").disabled = g.players.length < 2;
    $("lobbyWaitText").textContent = isHost
      ? g.players.length < 2
        ? "Minimal dua pemain. Ajak teman atau tambah bot"
        : "Semua sudah siap"
      : !watching
        ? "Nunggu host mulai main"
        : seatOpen
          ? "Kamu menonton, tapi masih ada kursi kosong"
          : "Kamu menonton karena kursinya penuh";
    $("btnTakeSeat").classList.toggle("hidden", !watching || !seatOpen);
    $("lobbyWatchers").classList.toggle("hidden", !state.spectators.length);
    renderWatcherRows($("lobbyWatchersList"));

    const canPickToken = state.playerId !== null && !watching;
    $("lobbyTokenField").classList.toggle("hidden", !canPickToken);
    if (canPickToken) {
      const me = g.players[state.playerId];
      $("lobbyTokenPicker").innerHTML = TOKEN_PRESETS.map((t) => {
        const holder = g.players.find((p) => p.token_id === t.id);
        const mine = me?.token_id === t.id;
        const taken = holder && holder.id !== state.playerId;
        const title = taken ? `Dipakai ${holder.name}` : `Pilih ${t.label}`;
        return `<button type="button" class="token-opt${mine ? " active" : ""}" style="--c:${t.color}" data-pick-token="${t.id}" aria-pressed="${mine}" title="${esc(title)}"${taken ? " disabled" : ""}>
          <span class="token-swatch">${chessSvg(t.id, 14)}</span><span>${t.label}</span>
        </button>`;
      }).join("");
      $("lobbyTokenPicker").querySelectorAll("[data-pick-token]").forEach((btn) => {
        btn.addEventListener("click", () => {
          sendAction({ type: "select_token", token_id: btn.dataset.pickToken });
        });
      });
    }

    const seats = g.players.map((p) => {
      const tags = [p.token_label];
      if (p.id === g.host_id) tags.push("Host");
      if (p.is_bot) tags.push("Bot");
      if (!p.connected) tags.push("Terputus");
      const removeBtn =
        isHost && p.id !== state.playerId
          ? `<button class="icon-btn" data-kick="${p.id}" title="Keluarkan ${esc(p.name)}" aria-label="Keluarkan ${esc(p.name)}">${icon("x", 16)}</button>`
          : "";
      return `
        <div class="seat">
          ${avatar(p, 36)}
          <div class="seat-main">
            <div class="seat-name">${esc(p.name)}${p.id === state.playerId ? `<span class="you-tag">Kamu</span>` : ""}</div>
            <div class="muted-xs">${esc(tags.join(", "))}</div>
          </div>
          ${removeBtn}
        </div>`;
    });
    for (let i = g.players.length; i < (g.max_players || 6); i += 1) {
      seats.push(`<div class="seat empty"><div class="seat-hole"></div><div class="muted-xs">Kursi kosong</div></div>`);
    }
    $("lobbyPlayersList").innerHTML = seats.join("");
    $("lobbyPlayersList").querySelectorAll("[data-kick]").forEach((btn) => {
      btn.addEventListener("click", () => kickPlayer(Number(btn.dataset.kick)));
    });

  }

  /** Masih duduk di permainan, jadi boleh trade. Penonton dan yang bangkrut tidak. */
  function canDeal(g) {
    const me = g.players[state.playerId];
    return Boolean(me && !me.bankrupt && g.phase.phase !== "finished");
  }

  function renderWatcherRows(box) {
    const isHost = state.playerId === state.game.host_id;
    box.innerHTML = state.spectators
      .map((s) => {
        const removeBtn = isHost
          ? `<button class="icon-btn" data-kick-watcher="${s.id}" title="Keluarkan ${esc(s.name)}" aria-label="Keluarkan ${esc(s.name)}">${icon("x", 16)}</button>`
          : "";
        return `
        <div class="seat">
          <span class="watcher-eye">${icon("eye", 18)}</span>
          <div class="seat-main">
            <div class="seat-name">${esc(s.name)}${s.id === state.spectatorId ? `<span class="you-tag">Kamu</span>` : ""}</div>
            ${s.connected ? "" : `<div class="muted-xs">Terputus</div>`}
          </div>
          ${removeBtn}
        </div>`;
      })
      .join("");
    box.querySelectorAll("[data-kick-watcher]").forEach((btn) => {
      btn.addEventListener("click", () =>
        sendAction({ type: "kick_spectator", spectator_id: Number(btn.dataset.kickWatcher) })
      );
    });
  }

  function renderWatchersPill() {
    const n = state.spectators.length;
    const pill = $("watchersPill");
    pill.classList.toggle("hidden", !n);
    pill.setAttribute("aria-label", `${n} penonton`);
    $("watchersCount").textContent = n;
    const b = state.watcherBubble;
    const showing = Boolean(b && b.until > performance.now());
    const el = $("watchersBubble");
    el.className = `hud-bubble${showing ? (b.fresh ? " fresh" : "") : " hidden"}`;
    el.textContent = showing ? b.text : "";
    if (showing) b.fresh = false;
    if (n) renderWatcherRows($("watchersList"));
    else closeModal("watchersModal");
  }

  function kickPlayer(pid) {
    const p = state.game?.players[pid];
    if (!p) return;
    const inLobby = state.game.phase.phase === "lobby";
    const question = inLobby
      ? `Keluarkan ${p.name} dari lobby?`
      : `Keluarkan ${p.name}? Kursinya diteruskan Bot, dan dia hanya bisa kembali sebagai penonton.`;
    if (p.is_bot || confirm(question)) sendAction({ type: "kick_player", player_id: pid });
  }

  // Bangunan berbentuk Rumoh Aceh: atap segitiga berornamen dan badan di atas tiang
  const HOUSE_PIP = `<svg class="house-pip" viewBox="0 0 14 14" aria-hidden="true"><path class="posts" d="M3.2 9.2v4.2M7 9.2v4.2M10.8 9.2v4.2"/><rect class="wall" x="2" y="6.4" width="10" height="3.2" rx="0.4"/><rect class="window" x="5.9" y="7.1" width="2.2" height="1.8" rx="0.3"/><path class="roof" d="M7 .8 13.4 6.6H.6Z"/><circle class="crest" cx="7" cy=".9" r=".8"/></svg>`;
  const HOTEL_PIP = `<svg class="hotel-pip" viewBox="0 0 28 14" aria-hidden="true"><path class="posts" d="M4 9.6v4M9 9.6v4M14 9.6v4M19 9.6v4M24 9.6v4"/><rect class="wall" x="2.6" y="6.2" width="22.8" height="3.6" rx="0.5"/><path class="window" d="M6 7.1h2.4v1.8H6ZM10.4 7.1h2.4v1.8h-2.4ZM15.2 7.1h2.4v1.8h-2.4ZM19.6 7.1H22v1.8h-2.4Z"/><path class="roof" d="M4.8 1.2h18.4l4.2 5.2H.6Z"/><path class="roof-top" d="M9.5.4h9l1.8 2.2H7.7Z"/><circle class="crest" cx="14" cy="1.1" r="1"/></svg>`;

  const ownerSeal = (p) => `<span class="owner-seal" style="--c:${p.color}">${chessSvg(p.token_id, 18)}</span>`;

  /** Bidak berjajar satu baris; makin ramai makin rapat supaya tetap di dalam petaknya. Satuan cqw. */
  function pawnStack(g, standing, side, owned) {
    const isCorner = side.startsWith("corner");
    const isSide = side === "side-left" || side === "side-right";
    const phone = isPhone();
    const size = isCorner ? (phone ? 5.4 : 4.2) : phone ? 4.8 : isSide ? 3 : 3.2;
    const room = (isCorner ? 10.6 : isSide ? 8.8 : 7.8) - (owned && !phone ? 3.2 : 0);
    const step = standing.length > 1 ? Math.min(size * 0.82, (room - size) / (standing.length - 1)) : size;
    const ordered = [...standing].sort((a, b) => (a.id === g.current_turn) - (b.id === g.current_turn));
    return `<div class="pawns-layer${standing.length > 1 ? " many" : ""}" style="--pawn:${size}cqw;--tuck:${(step - size).toFixed(2)}cqw">${ordered
      .map(
        (p) => `
        <div class="pawn-3d${p.id === g.current_turn ? " current-turn-pawn" : ""}${state.hoppingPlayer === p.id ? " hopping" : ""}" style="--pawn-color:${p.color}" title="${esc(p.name)}">
          <div class="pawn-shadow"></div>
          <div class="pawn-base"><div class="pawn-figure">${chessSvg(p.token_id, 18)}</div></div>
        </div>`
      )
      .join("")}</div>`;
  }

  function renderBoard() {
    const board = state.game?.board || state.previewBoard;
    if (!board) return;
    const g = state.game;
    const container = $("boardContainer");
    container.querySelectorAll(".tile").forEach((el) => el.remove());

    init3DDiceCubes();
    if (!state.diceAnimating) {
      if (g?.last_dice) {
        if (state.lastPlacedDiceSeq !== g.dice_seq) {
          placeDieStatic($("die1"), g.last_dice[0], -30, -6);
          placeDieStatic($("die2"), g.last_dice[1], 30, 10);
          state.lastPlacedDiceSeq = g.dice_seq;
        }
        const roller = g.players[g.last_dice_player ?? -1]?.name;
        const double = g.last_dice[0] === g.last_dice[1] ? ", kembar" : "";
        $("centerStatusPill").textContent = `${roller ? `${roller} dapat ` : ""}${g.last_dice[0] + g.last_dice[1]}${double}`;
      } else {
        placeDieStatic($("die1"), 5, -30, -6);
        placeDieStatic($("die2"), 4, 30, 10);
        $("centerStatusPill").textContent = "";
      }
    }

    if (g) {
      const updateDeck = (elId, countId, remaining) => {
        const count = Math.max(0, Number(remaining ?? 17));
        $(countId).textContent = String(count);
        const deckEl = $(elId);
        deckEl.style.setProperty("--cards", (Math.min(17, count) / 17).toFixed(3));
        deckEl.classList.toggle("deck-low", count > 0 && count <= 4);
        deckEl.classList.toggle("deck-empty", count === 0);
      };
      updateDeck("deckPemutihanEl", "deckPemutihanCount", g.pemutihan_remaining);
      updateDeck("deckPenghitamanEl", "deckPenghitamanCount", g.penghitaman_remaining);
    }

    const activePlayerPos =
      g && g.phase.phase !== "lobby"
        ? state.displayedPos[g.current_turn] ?? g.players[g.current_turn]?.position
        : -1;

    const selTile = state.selectedTileId !== null ? board[state.selectedTileId] : null;
    const isSameGroup = (a, b) =>
      Boolean(
        a &&
          b &&
          a.id !== b.id &&
          ((a.kind === "property" && b.kind === "property" && a.group === b.group) ||
            (a.kind === "transport" && b.kind === "transport") ||
            (a.kind === "utility" && b.kind === "utility"))
      );

    board.forEach((tile) => {
      const st = g?.tile_states?.[tile.id] || {
        owner: null,
        houses: 0,
        mortgaged: false,
        double_rent_turns: 0,
        broken_road_turns: 0,
      };
      const pos = tileGridPlacement(tile.id);
      const el = document.createElement("div");
      el.className = `tile ${pos.side}`;
      if (tile.kind === "pemutihan") el.classList.add("tile-pemutihan");
      if (tile.kind === "penghitaman") el.classList.add("tile-penghitaman");
      if (st.mortgaged) el.classList.add("mortgaged");
      if (st.broken_road_turns > 0) el.classList.add("tile-broken");
      if (tile.id === activePlayerPos) el.classList.add("active-tile");
      if (tile.id === state.selectedTileId || tile.id === state.stripTileId) el.classList.add("selected-tile");
      else if (isSameGroup(selTile, tile)) el.classList.add("same-group-tile");
      el.style.gridColumn = String(pos.col);
      el.style.gridRow = String(pos.row);
      el.title = tile.name;

      const corner = {
        start: ["Mulai", "Terima 2.000k", "start"],
        jail: ["Penjara", "Hanya lewat", "jail"],
        bonus: ["Bonus", `Pot ${g ? formatCompact(g.bonus_pot) : "500k"}`, "bonus"],
        sabang: ["Sabang", "Tiket 1.000k", "sabang"],
      }[tile.kind];

      const owner = g && st.owner !== null && st.owner !== undefined ? g.players[st.owner] : null;
      if (owner) {
        el.title = `${tile.name}, milik ${owner.name}`;
        if (!corner) {
          el.classList.add("is-owned");
          el.style.setProperty("--owner-c", owner.color);
        }
      }
      const standing =
        g && g.phase.phase !== "lobby"
          ? g.players.filter((p) => !p.bankrupt && (state.displayedPos[p.id] ?? p.position) === tile.id)
          : [];
      // Cap pemilik, ikon, dan bidak berbagi baris tengah, jadi nama dan harga tidak pernah tertutup
      const middle = `
        <div class="tile-mid">
          ${owner ? ownerSeal(owner) : ""}
          ${standing.length ? pawnStack(g, standing, pos.side, Boolean(owner)) : `<div class="tile-art">${tileArtSvg(corner ? corner[2] : tile.art)}</div>`}
        </div>`;

      if (corner) {
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-name">${corner[0]}</div>
            ${middle}
            <div class="tile-price">${corner[1]}</div>
          </div>`;
      } else {
        let bandHtml = "";
        if (tile.kind === "property") {
          const buildings =
            st.houses === 5
              ? HOTEL_PIP
              : HOUSE_PIP.repeat(st.houses || 0);
          bandHtml = `<div class="color-band" style="background:${GROUP_COLORS[tile.group] || "#888"}">${buildings}</div>`;
        }
        const longWord = tile.name.split(" ").some((w) => w.length >= 10);
        let bottomHtml;
        if (owner && tile.price) {
          const info = tileRentBadge(g, tile, st, owner);
          bottomHtml = `<div class="tile-price is-rent tier-${info.tier}" title="Sewa saat ini">${info.label}</div>`;
        } else {
          const price =
            tile.kind === "tax"
              ? formatCompact(tile.amount)
              : tile.price
                ? formatCompact(tile.price)
                : "Ambil kartu";
          bottomHtml = `<div class="tile-price">${st.mortgaged ? "Digadai" : price}</div>`;
        }
        el.innerHTML = `
          ${bandHtml}
          <div class="tile-inner">
            <div class="tile-name${longWord ? " long" : ""}">${esc(tile.name)}</div>
            ${middle}
            ${bottomHtml}
          </div>`;
      }

      if (st.double_rent_turns > 0 || st.broken_road_turns > 0) {
        const boosted = st.double_rent_turns > 0;
        const tag = document.createElement("div");
        tag.className = `tile-status-tag ${boosted ? "boost" : "broken"}`;
        tag.innerHTML = boosted ? "2×" : icon("construction", 12);
        tag.title = boosted ? "Sewa naik dua kali lipat" : `Jalan rusak, bebas sewa ${st.broken_road_turns} putaran lagi`;
        el.appendChild(tag);
      }

      el.addEventListener("click", (e) => {
        if (suppressNextTileClick) return;
        e.stopPropagation();
        // Di HP kartu hak milik menutupi papan, jadi ketukan pertama cukup mengisi strip info
        if (isPhone() && g && g.phase.phase !== "lobby" && state.stripTileId !== tile.id) {
          state.stripTileId = tile.id;
          renderBoard();
        } else if (state.selectedTileId === tile.id) closePropertyDrawer();
        else openPropertyDrawer(tile.id);
      });
      container.appendChild(el);
    });
    // Strip mengikuti bidak yang melangkah petak demi petak
    renderTileStrip();
  }

  /** Lencana sewa aktif pada petak yang sudah terjual, menggantikan harga beli. */
  function tileRentBadge(g, tile, st, owner) {
    if (st.mortgaged) return { label: "Digadai", tier: "pawned" };
    if (st.broken_road_turns > 0 || owner.mati_lampu_turns > 0) return { label: "Bebas", tier: "free" };
    const active = (ids) => ids.filter((id) => g.tile_states[id].owner === owner.id && !g.tile_states[id].mortgaged).length;
    if (tile.kind === "utility") {
      return { label: `${active([12, 28]) >= 2 ? "100k" : "40k"}×d`, tier: "rent" };
    }
    let rent;
    let isFullSet = false;
    if (tile.kind === "transport") {
      rent = [0, 250_000, 500_000, 1_000_000, 2_000_000][active([5, 15, 25, 35])];
    } else if (st.houses > 0) {
      rent = tile.rents[st.houses];
    } else {
      isFullSet = GROUP_TILES[tile.group].every((id) => g.tile_states[id].owner === owner.id);
      rent = tile.rents[0] * (isFullSet ? 2 : 1);
    }
    if (st.double_rent_turns > 0) rent *= 2;
    const tier = st.houses === 5 ? "hotel" : st.houses > 0 || st.double_rent_turns > 0 || isFullSet ? "built" : "rent";
    return { label: formatCompact(rent), tier };
  }

  /** Sewa yang berlaku sekarang, mengikuti calculate_rent di server. */
  function currentRentText(g, tile) {
    const st = g.tile_states[tile.id];
    const owner = g.players[st.owner];
    if (st.broken_road_turns > 0 || owner.mati_lampu_turns > 0) return "bebas sewa";
    const active = (ids) => ids.filter((id) => g.tile_states[id].owner === owner.id && !g.tile_states[id].mortgaged).length;
    if (tile.kind === "utility") return `sewa ${active([12, 28]) >= 2 ? "100k" : "40k"} × dadu`;
    let rent;
    if (tile.kind === "transport") rent = [0, 250_000, 500_000, 1_000_000, 2_000_000][active([5, 15, 25, 35])];
    else if (st.houses > 0) rent = tile.rents[st.houses];
    else rent = tile.rents[0] * (GROUP_TILES[tile.group].every((id) => g.tile_states[id].owner === owner.id) ? 2 : 1);
    return `sewa ${formatRp(st.double_rent_turns > 0 ? rent * 2 : rent)}`;
  }

  function renderTileStrip() {
    const g = state.game;
    const strip = $("tileStrip");
    const show = Boolean(g && g.phase.phase !== "lobby" && isPhone());
    strip.classList.toggle("hidden", !show);
    if (!show) return;
    const cur = g.players[g.current_turn];
    const tile = g.board[state.stripTileId ?? state.displayedPos[cur.id] ?? cur.position];
    const st = g.tile_states[tile.id];
    const owner = st.owner === null || st.owner === undefined ? null : g.players[st.owner];
    const plain = {
      start: "Terima 2.000k tiap lewat",
      jail: "Hanya lewat",
      bonus: `Isi pot ${formatRp(g.bonus_pot)}`,
      sabang: `Tiket kapal ${formatRp(tile.ferry_ticket)}`,
      tax: `Bayar ${formatRp(tile.amount)}`,
    };
    const info = !tile.price
      ? plain[tile.kind] || "Ambil satu kartu"
      : owner
        ? `${owner.id === state.playerId ? "Milikmu" : `Milik ${esc(owner.name)}`}, ${st.mortgaged ? "digadai" : currentRentText(g, tile)}`
        : `Harga ${formatRp(tile.price)}, belum ada pemilik`;
    strip.dataset.tile = tile.id;
    strip.innerHTML = `
      <span class="dock-swatch" style="background:${tile.price ? tileColorDot(tile) : "#1d5a44"}"></span>
      <span class="strip-main"><strong>${esc(tile.name)}</strong><span>${info}</span></span>
      ${owner ? avatar(owner, 28) : ""}
      ${icon("chevron-right", 18)}`;
  }

  // Di laptop riwayat dan obrolan selalu terbuka di bawah daftar pemain; di HP dibuka lewat tombolnya
  const activityVisible = () => !isPhone() || state.activityOpen;

  function syncActivityPanel() {
    $("activityExpanded").classList.toggle("hidden", !activityVisible());
    $("activityChevron").innerHTML = icon(state.activityOpen ? "chevron-down" : "chevron-up", 16);
    if (activityVisible() && state.activeActTab === "chat") $("chatDot").classList.add("hidden");
  }

  function avatar(p, size) {
    return `<div class="chess-avatar" style="background:${p.color};width:${size}px;height:${size}px">${chessSvg(p.token_id, Math.round(size * 0.58))}</div>`;
  }

  // 28 petak yang bisa dimiliki, dikelompokkan per set: sekali lihat ketahuan siapa hampir lengkap
  function deedTracker(g, p) {
    const groups = Object.entries(GROUP_TILES).map(([name, ids]) => [GROUP_COLORS[name], ids]);
    groups.push(["#9c9488", [5, 15, 25, 35]], ["#7fb0c9", [12, 28]]);
    return groups
      .map(([color, ids]) => {
        const pips = ids.map((tid) => {
          const st = g.tile_states[tid];
          const name = esc(g.board[tid].name);
          if (st.owner !== p.id) return `<span class="deed-pip" style="--c:${color}"></span>`;
          const built = st.houses === 5 ? ", hotel" : st.houses > 0 ? `, ${st.houses} rumah` : "";
          return `<button class="deed-pip owned${st.mortgaged ? " pawned" : ""}" style="--c:${color}" data-inspect-tile="${tid}" title="${name}${built}" aria-label="${name}${built}"></button>`;
        });
        return `<span class="deed-set">${pips.join("")}</span>`;
      })
      .join("");
  }

  function tileColorDot(tile) {
    if (tile.kind === "property") return GROUP_COLORS[tile.group] || "#888";
    if (tile.kind === "transport") return "#9c9488";
    if (tile.kind === "utility") return "#7fb0c9";
    return "#888";
  }

  function renderPlayerPropertyList(g, p) {
    const owned = g.board.filter((t) => g.tile_states[t.id].owner === p.id);
    if (owned.length === 0) return "";
    // Di laptop pendek daftarnya tertutup dulu supaya lebih banyak pemain terlihat
    const isOpen = state.toggledPropPlayers.has(p.id) === isShortLaptop();
    const chips = isOpen
      ? `<div class="prop-chip-list">${owned
          .map((tile) => {
            const st = g.tile_states[tile.id];
            const meta = st.mortgaged
              ? "Gadai"
              : st.houses === 5
                ? "Hotel"
                : st.houses > 0
                  ? `${st.houses}R`
                  : "";
            return `
              <button type="button" class="prop-chip${st.mortgaged ? " pawned" : ""}" style="--c:${tileColorDot(tile)}" data-inspect-tile="${tile.id}" title="Lihat detail ${esc(tile.name)}">
                <span class="prop-chip-dot"></span>
                <span class="prop-chip-name">${esc(tile.name)}</span>
                ${meta ? `<span class="prop-chip-meta">${meta}</span>` : ""}
              </button>`;
          })
          .join("")}</div>`
      : "";
    return `
      <div class="player-props-section">
        <button type="button" class="prop-list-toggle" data-toggle-props="${p.id}" aria-expanded="${isOpen}">
          <span>Properti (${owned.length})</span>
          ${icon(isOpen ? "chevron-up" : "chevron-down", 15)}
        </button>
        ${chips}
      </div>`;
  }

  function playerBadges(p) {
    const list = [];
    if (p.bankrupt) return ["Bangkrut"];
    if (!p.connected) list.push("Terputus");
    if (p.in_jail) list.push("Di Penjara");
    if (p.laps_completed === 0) list.push("Putaran pertama");
    if (p.autopilot) list.push("Otomatis");
    if (p.skip_turns > 0) list.push(`Lewat ${p.skip_turns} giliran`);
    if (p.mati_lampu_turns > 0) list.push("Mati lampu");
    if (p.orang_dalam_turns > 0) list.push("Orang dalam");
    if (p.memuliakan_tamu_active) list.push("Memuliakan tamu");
    if (p.land_discount_pct > 0) list.push(`Diskon tanah ${p.land_discount_pct}%`);
    if (p.free_upgrades > 0) list.push(`${p.free_upgrades} upgrade gratis`);
    if (p.tax_waiver_cards > 0) list.push(`${p.tax_waiver_cards} bebas pajak`);
    if (p.jail_free_cards > 0) list.push(`${p.jail_free_cards} bebas penjara`);
    return list;
  }

  function renderPlayersList(g) {
    const ph = g.phase;
    const phone = isPhone();
    const ranked = [...g.players].sort((a, b) => {
      if (a.bankrupt !== b.bankrupt) return Number(a.bankrupt) - Number(b.bankrupt);
      return calcNetWorth(g, b) - calcNetWorth(g, a) || b.cash - a.cash || a.id - b.id;
    });
    const rankOf = {};
    ranked.forEach((p, idx) => {
      rankOf[p.id] = idx + 1;
    });
    const card = (p, asSheet) => {
      const rank = rankOf[p.id];
      const cls = ["hud-player-card"];
      if (p.id === g.current_turn && !p.bankrupt) cls.push("active-turn");
      if (p.bankrupt) cls.push("bankrupt");
      if (asSheet) cls.push("open");
      const flags = phone
        ? [[p.in_jail, "lock", "Di Penjara"], [!p.connected && !p.is_bot, "wifi-off", "Terputus"], [p.autopilot, "bot", "Otomatis"]]
            .filter(([on]) => on)
            .map(([, name, label]) => `<span class="hud-p-flag" title="${label}">${icon(name, 14)}</span>`)
            .join("")
        : "";

      const buttons = [];
      if (p.id !== state.playerId && !p.bankrupt && ph.phase !== "finished") {
        const canModerate = state.playerId === g.host_id && !p.is_bot;
        if (canModerate && !p.autopilot) {
          buttons.push(`<button class="icon-btn" data-afk="${p.id}" title="Jalankan giliran ${esc(p.name)} otomatis" aria-label="Jalankan giliran ${esc(p.name)} otomatis">${icon("bot", 16)}</button>`);
        }
        if (canModerate) {
          buttons.push(`<button class="icon-btn" data-kick="${p.id}" title="Keluarkan ${esc(p.name)}" aria-label="Keluarkan ${esc(p.name)}">${icon("x", 16)}</button>`);
        }
        if (canDeal(g)) buttons.push(`<button class="icon-btn" data-quick-trade="${p.id}" title="Trade dengan ${esc(p.name)}" aria-label="Trade dengan ${esc(p.name)}">${icon("arrow-left-right", 16)}</button>`);
      }

      const where = [g.board[p.position]?.name || "", ...playerBadges(p)];
      return `
        <div class="${cls.join(" ")}" data-player-card-id="${p.id}">
          <div class="hud-p-top"${phone ? ` role="button" tabindex="0" aria-expanded="${state.openPlayerCard === p.id}" data-open-card="${p.id}"` : ""}>
            <div class="avatar-wrap">${avatar(p, 36)}<span class="rank-pill rank-${rank}" title="Peringkat #${rank}">#${rank}</span></div>
            <div class="hud-p-main">
              <div class="hud-p-name-row">
                <span class="hud-p-name">${esc(p.name)}</span>
                ${p.id === state.playerId ? `<span class="you-tag">Kamu</span>` : p.is_bot ? `<span class="you-tag">Bot</span>` : ""}
                ${flags}
              </div>
              <div class="hud-p-sub">${esc(where.join(", "))}</div>
            </div>
            <div class="hud-p-money" title="Kekayaan bersih ${formatRp(calcNetWorth(g, p))}">
              <div class="hud-p-cash">${formatRp(p.cash)}</div>
              ${cashNoteHtml(p.id) || `<div class="hud-p-net">Total ${formatRp(calcNetWorth(g, p))}</div>`}
            </div>
          </div>
          <div class="hud-p-foot">
            <div class="deed-tracker">${deedTracker(g, p)}</div>
            <div class="hud-p-actions">${buttons.join("")}</div>
          </div>
          ${renderPlayerPropertyList(g, p)}
          ${asSheet ? "" : bubbleHtml(p.id)}
        </div>`;
    };
    // Di HP selnya ringkas; rincian pemain yang diketuk turun sebagai lembar di atas papan
    const opened = phone ? g.players[state.openPlayerCard] : null;
    $("playersList").dataset.count = g.players.length;
    $("playersList").innerHTML =
      g.players.map((p) => card(p, false)).join("") + (opened ? card(opened, true) : "");

    $("playersList").querySelectorAll("[data-toggle-props]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const pid = Number(btn.dataset.toggleProps);
        if (state.toggledPropPlayers.has(pid)) state.toggledPropPlayers.delete(pid);
        else state.toggledPropPlayers.add(pid);
        renderPlayersList(g);
      });
    });
    $("playersList").querySelectorAll("[data-inspect-tile]").forEach((el) => {
      el.addEventListener("click", () => openPropertyDrawer(Number(el.dataset.inspectTile)));
    });
    $("playersList").querySelectorAll("[data-open-card]").forEach((el) => {
      const toggle = () => {
        const pid = Number(el.dataset.openCard);
        state.openPlayerCard = state.openPlayerCard === pid ? null : pid;
        renderPlayersList(g);
      };
      el.addEventListener("click", toggle);
      el.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") toggle();
      });
    });
    $("playersList").querySelectorAll("[data-quick-trade]").forEach((btn) => {
      btn.addEventListener("click", () => openTradeModal(Number(btn.dataset.quickTrade)));
    });
    $("playersList").querySelectorAll("[data-kick]").forEach((btn) => {
      btn.addEventListener("click", () => kickPlayer(Number(btn.dataset.kick)));
    });
    $("playersList").querySelectorAll("[data-afk]").forEach((btn) => {
      btn.addEventListener("click", () =>
        sendAction({ type: "set_autopilot", player_id: Number(btn.dataset.afk), enabled: true })
      );
    });
  }

  // ---------- Gameplay Floating HUD ----------
  function renderGameplayHud() {
    const g = state.game;
    const cur = g.players[g.current_turn];
    const isMyTurn = g.current_turn === state.playerId;

    $("hudRoomCode").textContent = state.roomCode;
    $("hudRoundPill").textContent = g.round_limit
      ? `Ronde ${g.round_number} dari ${g.round_limit}`
      : `Ronde ${g.round_number}`;
    $("hudPotAmount").textContent = formatRp(g.bonus_pot);

    const ph = g.phase;
    const phaseLabel =
      {
        awaiting_roll: "Kocok dadu",
        awaiting_buy_decision: "Beli atau lelang",
        awaiting_card_choice: "Pilih target kartu",
        awaiting_tax_decision: "Bayar pajak",
        auction: ph.is_bankruptcy_package ? "Lelang sitaan" : "Lelang",
        debt_resolution: "Lunasi utang",
        awaiting_end_turn: "Akhiri giliran",
        finished: "Selesai",
      }[ph.phase] || "Bermain";

    $("hudTurnLabel").textContent =
      ph.phase === "finished"
        ? `${g.players[ph.winner_id]?.name} menang`
        : isMyTurn
          ? "Giliranmu"
          : `Giliran ${cur.name}`;
    $("hudPhaseChip").textContent = phaseLabel;
    const waiting = Boolean(pendingDecision(g));
    window.Device.setTitle(waiting ? `Giliranmu | ${PAGE_TITLE}` : PAGE_TITLE, waiting);

    const me = g.players[state.playerId];
    const canAutopilot = Boolean(me && !me.bankrupt && ph.phase !== "finished");
    $("btnAutopilot").classList.toggle("hidden", !canAutopilot);
    $("btnAutopilot").classList.toggle("active", Boolean(me?.autopilot));
    $("hudTurnDot").style.background = cur.color;
    renderTurnClock();
    $("actionDock").classList.toggle("my-turn", isMyTurn && ph.phase !== "finished");

    renderPlayersList(g);
    renderWatchersPill();

    // Tawaran trade yang masih menunggu jawaban
    const isHuman = (pid) => !g.players[pid]?.is_bot;
    // Trade antar bot selesai dalam hitungan detik dan sudah tercatat di riwayat
    const pending = g.trades
      .filter((t) => ph.phase !== "finished" && t.status === "pending" && (isHuman(t.from_player) || isHuman(t.to_player)))
      .sort((a, b) => (b.to_player === state.playerId) - (a.to_player === state.playerId));
    $("pendingTradesPanel").classList.toggle("hidden", pending.length === 0);
    $("pendingTradesList").innerHTML = pending
      .map((t) => {
        const from = g.players[t.from_player]?.name || "?";
        const to = g.players[t.to_player]?.name || "?";
        let actions = "";
        if (t.to_player === state.playerId) {
          actions = `<div class="btn-row">
            <button class="btn-secondary btn-sm" data-trade-reject="${t.id}">Tolak</button>
            <button class="btn-secondary btn-sm" data-trade-counter="${t.id}">Tawar balik</button>
            <button class="btn-primary btn-sm" data-trade-accept="${t.id}">Terima</button>
          </div>`;
        } else if (t.from_player === state.playerId) {
          actions = `<div class="btn-row"><button class="btn-secondary btn-sm" data-trade-reject="${t.id}">Batalkan</button></div>`;
        }
        return `
          <div class="trade-card">
            <div class="trade-card-title">${esc(from)} ke ${esc(to)}</div>
            <div class="trade-line"><span>Beri</span><span>${esc(describeTradeSide(t.offer_cash, t.offer_tiles, t.offer_jail_cards))}</span></div>
            <div class="trade-line"><span>Minta</span><span>${esc(describeTradeSide(t.request_cash, t.request_tiles, t.request_jail_cards))}</span></div>
            ${actions}
          </div>`;
      })
      .join("");
    $("pendingTradesList").querySelectorAll("[data-trade-accept], [data-trade-reject]").forEach((b) => {
      const accept = b.dataset.tradeAccept !== undefined;
      b.addEventListener("click", () =>
        sendAction({ type: "respond_trade", trade_id: Number(b.dataset.tradeAccept ?? b.dataset.tradeReject), accept })
      );
    });
    $("pendingTradesList").querySelectorAll("[data-trade-counter]").forEach((b) => {
      b.addEventListener("click", () => {
        const trade = pending.find((t) => t.id === Number(b.dataset.tradeCounter));
        if (trade) openTradeModal(trade.from_player, null, trade);
      });
    });

    const latest = g.logs[g.logs.length - 1];
    $("activityLatestText").textContent = latest ? latest.text : "Permainan dimulai";
    $("gameLogList").innerHTML = [...g.logs]
      .reverse()
      .map((l) => `<div class="log-item ${esc(l.kind)}">${esc(l.text)}</div>`)
      .join("");
    renderChat();

    renderActionDock();
    renderWatchNote(g);
    renderCardChoiceModal();
  }

  function renderCardChoiceModal() {
    const g = state.game;
    const modal = $("cardChoiceModal");
    if (!g || g.phase.phase !== "awaiting_card_choice" || g.phase.player_id !== state.playerId) {
      modal.classList.add("hidden");
      return;
    }
    const c = g.phase;
    $("cardChoiceHeader").innerHTML = `
      <span class="choice-icon ${c.deck}">${icon(c.card_icon, 20)}</span>
      <div>
        <div class="muted-xs">Kartu ${c.deck === "pemutihan" ? "Pemutihan" : "Penghitaman"}</div>
        <h2>${esc(c.card_title)}</h2>
      </div>`;
    $("cardChoicePrompt").textContent = c.prompt;

    const list = $("cardChoiceList");
    list.innerHTML = c.valid_targets
      .map((tid) => {
        let lead, name, sub;
        if (c.target_kind === "property") {
          const tile = g.board[tid];
          const st = g.tile_states[tid];
          lead = `<span class="choice-swatch" style="background:${tile.group ? GROUP_COLORS[tile.group] : "#9c9488"}"></span>`;
          name = tile.name;
          sub = `${st.houses === 5 ? "Hotel" : st.houses > 0 ? `${st.houses} rumah` : "Tanah kosong"}, harga ${formatCompact(tile.price || 0)}`;
        } else {
          const pl = g.players[tid];
          lead = avatar(pl, 32);
          name = pl.name;
          sub = `Kas ${formatRp(pl.cash)}${pl.in_jail ? ", di Penjara" : ""}`;
        }
        return `
          <button type="button" class="choice-btn" data-card-target="${tid}">
            ${lead}
            <span class="choice-main"><strong>${esc(name)}</strong><span class="muted-xs">${sub}</span></span>
            ${icon("chevron-right", 16)}
          </button>`;
      })
      .join("");
    list.querySelectorAll("[data-card-target]").forEach((btn) => {
      btn.addEventListener("click", () =>
        sendAction({ type: "resolve_card_choice", target_id: Number(btn.dataset.cardTarget) })
      );
    });
    modal.classList.remove("hidden");
  }

  /** Sisa waktu dihitung di perangkat ini dari durasi yang dikirim server. */
  function renderTurnClock() {
    const el = $("turnClock");
    el.classList.toggle("hidden", !state.turnEndsAt);
    if (!state.turnEndsAt) return;
    const left = Math.max(0, Math.ceil((state.turnEndsAt - performance.now()) / 1000));
    el.textContent = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
    el.classList.toggle("low", left <= 10);
  }

  /** Keputusan yang sedang menunggu pemain ini, atau null. Nilainya berganti tiap kali ada yang baru. */
  function pendingDecision(g) {
    const me = g.players[state.playerId];
    const ph = g.phase;
    if (!me || me.bankrupt || me.autopilot || ["lobby", "finished"].includes(ph.phase)) return null;
    if (ph.phase === "auction") {
      if (ph.bidders[ph.active_bidder_idx] === me.id) return `lelang ${g.turn_number} ${ph.label} ${ph.current_bid}`;
    } else if (ph.phase === "debt_resolution" && ph.debtor_id === me.id && g.current_turn !== me.id) {
      return `utang ${g.turn_number}`;
    } else if (g.current_turn === me.id) {
      return `giliran ${g.turn_number}`;
    }
    const offer = g.trades.find((t) => t.to_player === me.id && t.status === "pending");
    return offer ? `trade ${offer.id}` : null;
  }

  function announceMyTurn(notify) {
    const decision = pendingDecision(state.game);
    if (!decision || state.alerted.has(decision)) return;
    state.alerted.add(decision);
    if (notify) window.Device.announceTurn();
  }

  function announceNewTrades(notify) {
    const newest = Math.max(0, ...state.game.trades.map((t) => t.id));
    if (notify) {
      state.game.trades
        .filter((t) => t.id > state.lastTradeId && t.to_player === state.playerId && t.status === "pending")
        .forEach((t) => toast(`${state.game.players[t.from_player].name} menawarkan trade untukmu`));
    }
    state.lastTradeId = newest;
  }

  /** Tempat tombol aksi dibiarkan kosong kalau bukan gilirannya; untuk penonton, jelaskan kenapa. */
  function renderWatchNote(g) {
    const right = $("actionDockRight");
    const bankrupt = Boolean(g.players[state.playerId]?.bankrupt);
    if ((state.spectatorId === null && !bankrupt) || right.childElementCount) return;
    const paused = g.players.every((p) => p.is_bot || !p.connected);
    const text = paused
      ? "Dijeda sampai pemainnya kembali"
      : bankrupt
        ? "Kamu bangkrut, sekarang menonton"
        : "Kamu menonton";
    right.innerHTML = `<span class="watch-note">${icon("eye", 16)}${text}</span>`;
  }

  function renderActionDock() {
    const g = state.game;
    const cur = g.players[g.current_turn];
    const isMyTurn = g.current_turn === state.playerId;
    const left = $("actionDockLeft");
    const right = $("actionDockRight");
    // Panel digambar ulang setiap ada update (misal chat masuk); jangan hapus tawaran yang sedang diketik
    const oldBid = $("bidInput");
    const wasBidFocused = Boolean(oldBid && document.activeElement === oldBid);
    const typedBid = wasBidFocused ? oldBid.value : null;
    left.innerHTML = "";
    right.innerHTML = "";
    right.className = "action-dock-right";
    const say = (title, detail = "") => {
      left.innerHTML = `<div class="dock-title">${title}</div>${detail ? `<div class="dock-detail">${detail}</div>` : ""}`;
    };

    const ph = g.phase;
    if (ph.phase === "finished") {
      const w = g.players[ph.winner_id];
      const isHost = state.playerId === g.host_id;
      const why =
        ph.reason === "round_limit"
          ? `${g.round_limit} ronde selesai dengan kekayaan bersih ${formatRp(calcNetWorth(g, w))}`
          : "Semua pemain lain bangkrut";
      say(`${esc(w.name)} memenangkan permainan`, `${why}${isHost ? "" : ". Nunggu host untuk main lagi"}`);
      addDockBtn(right, "Keluar", "btn-secondary", "", leaveRoom);
      addDockBtn(right, "Lihat hasil", isHost ? "btn-secondary" : "btn-primary", "", openLeaderboardModal);
      if (isHost) addDockBtn(right, "Main lagi", "btn-primary", "", () => sendAction({ type: "rematch" }));
      return;
    }

    if (ph.phase === "awaiting_roll") {
      const title = !isMyTurn
        ? `Nunggu ${esc(cur.name)} kocok dadu`
        : cur.in_jail
          ? "Kamu di Penjara"
          : g.pending_extra_roll
            ? "Dadu kembar, kocok lagi"
            : "Kocok dadunya";
      const hint = !isMyTurn
        ? `Sekarang di ${esc(g.board[cur.position].name)}`
        : cur.in_jail
          ? "Dadu kembar bebas tanpa bayar"
          : cur.laps_completed === 0
            ? "Lewati Mulai dulu untuk bisa beli tanah"
            : cur.free_upgrades > 0
              ? `Kamu punya ${cur.free_upgrades} upgrade gratis`
              : `Kamu di ${esc(g.board[cur.position].name)}`;
      say(title, hint);
      if (isMyTurn) {
        if (cur.in_jail) {
          addDockBtn(right, "Tebus 500k", "btn-secondary", "", () => sendAction({ type: "pay_jail_bail" }), cur.cash < 500_000);
          if (cur.jail_free_cards > 0) {
            addDockBtn(right, "Pakai kartu", "btn-secondary", "", () => sendAction({ type: "use_jail_card" }));
          }
        }
        addDockBtn(right, `${icon("dice-5", 18)} Kocok dadu`, "btn-primary", "R", () => sendAction({ type: "roll_dice" }));
      }
      return;
    }

    if (ph.phase === "awaiting_buy_decision") {
      const tile = g.board[ph.tile_id];
      const basePrice = tile.price || 0;
      const disc = cur.land_discount_pct || 0;
      const price = disc > 0 ? Math.max(50_000, Math.floor((basePrice * (100 - disc)) / 100)) : basePrice;
      const baseRent = tile.rents ? tile.rents[0] : tile.kind === "transport" ? 250_000 : 0;
      const after = cur.cash - price;
      const ids = tile.group ? GROUP_TILES[tile.group] : null;
      const owned = ids ? ids.filter((tid) => g.tile_states[tid].owner === cur.id).length : 0;
      const facts = [
        ["Harga", `${formatRp(price)}${disc > 0 ? ` (diskon ${disc}%)` : ""}`],
        ["Sewa dasar", baseRent ? formatRp(baseRent) : "4× dadu"],
        ids ? ["Set warna", `${owned} dari ${ids.length}`] : ["Jenis", tile.kind === "transport" ? "Transportasi" : "Utilitas"],
        [isMyTurn ? "Kas setelah beli" : "Sisa kas", after >= 0 ? formatRp(after) : "Tidak cukup"],
      ];
      left.innerHTML = `
        <div class="dock-deed">
          <span class="dock-swatch" style="background:${tile.group ? GROUP_COLORS[tile.group] : "#9c9488"}"></span>
          <div class="dock-title">${esc(tile.name)}</div>
        </div>
        <div class="dock-facts">${facts.map(([k, v]) => `<div><span>${k}</span><strong>${v}</strong></div>`).join("")}</div>`;
      if (isMyTurn) {
        addDockBtn(right, "Lelang", "btn-secondary", "A", () => sendAction({ type: "start_auction" }));
        addDockBtn(right, `Beli ${formatCompact(price)}`, "btn-primary", "B", () => {
          playCoinSound();
          sendAction({ type: "buy_property" });
        }, cur.cash < price);
      }
      return;
    }

    if (ph.phase === "awaiting_tax_decision") {
      say(
        `${esc(g.players[ph.player_id].name)} kena ${esc(ph.reason)}`,
        `Tagihan ${formatRp(ph.amount)}, bisa dibatalkan dengan Kartu Pemutihan Pajak`
      );
      if (ph.player_id === state.playerId) {
        addDockBtn(right, `Bayar ${formatCompact(ph.amount)}`, "btn-secondary", "", () => sendAction({ type: "respond_tax", use_waiver: false }));
        addDockBtn(right, "Pakai kartu", "btn-primary", "", () => sendAction({ type: "respond_tax", use_waiver: true }));
      }
      return;
    }

    if (ph.phase === "awaiting_card_choice") {
      say(`${esc(g.players[ph.player_id].name)} dapat ${esc(ph.card_title)}`, esc(ph.prompt));
      return;
    }

    if (ph.phase === "auction") {
      const activeId = ph.bidders[ph.active_bidder_idx];
      const hasLeader = ph.highest_bidder !== null && ph.highest_bidder !== undefined;
      const minBid = hasLeader ? ph.current_bid + 100_000 : ph.starting_bid;
      const names = ph.tile_ids.map((tid) => g.board[tid]?.name).join(", ");
      left.innerHTML = `
        <div class="dock-title">${ph.is_bankruptcy_package ? "Lelang sitaan, diskon 70%" : "Lelang"}</div>
        <div class="dock-detail">${esc(names)}</div>
        <div class="dock-facts">
          <div><span>Harga awal</span><strong>${formatRp(ph.starting_bid)}</strong></div>
          <div><span>Tertinggi</span><strong>${hasLeader ? formatRp(ph.current_bid) : "Belum ada"}</strong></div>
          ${hasLeader ? `<div><span>Penawar</span><strong>${esc(g.players[ph.highest_bidder].name)}</strong></div>` : ""}
          <div><span>Giliran</span><strong>${activeId === state.playerId ? "Kamu" : esc(g.players[activeId]?.name || "-")}</strong></div>
        </div>`;

      if (activeId === state.playerId) {
        right.className = "action-dock-right auction-controls";
        const myCash = g.players[state.playerId].cash;
        const myCashK = Math.floor(myCash / 1000);
        const minBidK = Math.max(100, Math.round(minBid / 1000));
        const auctionKey = `${ph.tile_ids.join(",")}|${ph.current_bid}|${ph.highest_bidder ?? "none"}|${activeId}`;

        if (state.auctionDraft.key !== auctionKey) {
          state.auctionDraft = { key: auctionKey, valueK: minBidK };
        }
        const currentValK = typedBid !== null ? Number(typedBid) : Math.max(minBidK, state.auctionDraft.valueK);
        const canAffordMin = myCash >= minBid;

        const quickRow = document.createElement("div");
        quickRow.className = "auction-quick-row";
        [100, 500, 1000].forEach((deltaK) => {
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "auction-quick-btn";
          btn.dataset.bidDelta = String(deltaK);
          btn.textContent = `+${formatKNumber(deltaK * 1000)}`;
          btn.disabled = !canAffordMin || currentValK + deltaK > myCashK;
          quickRow.appendChild(btn);
        });
        const resetBtn = document.createElement("button");
        resetBtn.type = "button";
        resetBtn.className = "auction-quick-btn auction-reset-btn";
        resetBtn.title = `Kembalikan ke tawaran minimal ${formatRp(minBid)}`;
        resetBtn.setAttribute("aria-label", "Kembalikan ke tawaran minimal");
        resetBtn.innerHTML = icon("rotate-ccw", 14);
        resetBtn.disabled = !canAffordMin || currentValK <= minBidK;
        quickRow.appendChild(resetBtn);
        right.appendChild(quickRow);

        const submitRow = document.createElement("div");
        submitRow.className = "auction-submit-row";
        const wrap = document.createElement("div");
        wrap.className = "dock-bid-wrap";
        wrap.innerHTML = `<input id="bidInput" type="number" min="${minBidK}" max="${Math.max(minBidK, myCashK)}" step="100" value="${typedBid !== null ? esc(typedBid) : currentValK}" aria-label="Tawaran dalam ribuan" /><span>k</span>`;
        submitRow.appendChild(wrap);
        addDockBtn(submitRow, "Mundur", "btn-secondary", "", () => sendAction({ type: "pass_auction" }));
        const bidBtn = document.createElement("button");
        bidBtn.className = "btn-primary";
        bidBtn.id = "btnSubmitBid";
        submitRow.appendChild(bidBtn);
        right.appendChild(submitRow);

        const inp = $("bidInput");
        const syncBidUi = () => {
          const valK = Math.max(0, Math.round(Number(inp.value || 0)));
          state.auctionDraft = { key: auctionKey, valueK: valK };
          const amt = valK * 1000;
          bidBtn.disabled = !canAffordMin || amt < minBid || amt > myCash;
          bidBtn.innerHTML = `<span class="btn-label">Tawar ${formatRp(amt || minBid)}</span>`;
          quickRow.querySelectorAll("[data-bid-delta]").forEach((qb) => {
            const d = Number(qb.dataset.bidDelta);
            qb.disabled = !canAffordMin || valK + d > myCashK;
          });
          resetBtn.disabled = !canAffordMin || valK <= minBidK;
        };

        quickRow.querySelectorAll("[data-bid-delta]").forEach((qb) => {
          qb.addEventListener("click", () => {
            const d = Number(qb.dataset.bidDelta);
            const curK = Math.max(minBidK, Math.round(Number(inp.value || minBidK)));
            const nextK = Math.min(myCashK, curK + d);
            inp.value = String(nextK);
            syncBidUi();
          });
        });
        resetBtn.addEventListener("click", () => {
          inp.value = String(minBidK);
          syncBidUi();
        });
        inp.addEventListener("input", syncBidUi);
        bidBtn.addEventListener("click", () => {
          const amt = Math.round(Number(inp.value) * 1000);
          sendAction({ type: "place_bid", amount: amt });
        });
        syncBidUi();
        if (wasBidFocused) inp.focus();
      }
      return;
    }

    if (ph.phase === "debt_resolution") {
      const debtor = g.players[ph.debtor_id];
      say(
        `${ph.debtor_id === state.playerId ? "Kamu" : esc(debtor.name)} berutang ${formatRp(ph.amount)}`,
        `${esc(ph.reason)}. Kas ${formatRp(debtor.cash)}. Jual bangunan, gadai, atau trade untuk melunasi`
      );
      if (ph.debtor_id === state.playerId) {
        addDockBtn(right, "Menyerah", "btn-danger", "", () => {
          if (confirm("Yakin menyatakan bangkrut? Semua asetmu disita Bank dan dilelang dengan diskon 70%.")) {
            sendAction({ type: "declare_bankruptcy" });
          }
        });
        addDockBtn(right, `Bayar ${formatCompact(ph.amount)}`, "btn-primary", "", () => {
          playCoinSound();
          sendAction({ type: "pay_debt" });
        }, debtor.cash < ph.amount);
      }
      return;
    }

    if (ph.phase === "awaiting_end_turn") {
      const where = esc(g.board[cur.position].name);
      if (isMyTurn) {
        say(`Kamu sampai di ${where}`, "Klik petakmu untuk membangun atau gadai, atau akhiri giliran");
        addDockBtn(right, "Akhiri giliran", "btn-primary", "E", () => sendAction({ type: "end_turn" }));
      } else {
        say(`${esc(cur.name)} sampai di ${where}`, "Sebentar lagi giliran berikutnya");
      }
    }
  }

  function addDockBtn(parent, label, cls, kbd, onClick, disabled = false) {
    const b = document.createElement("button");
    b.className = cls;
    b.disabled = disabled;
    b.innerHTML = `<span class="btn-label">${label}</span>${kbd ? `<kbd>${kbd}</kbd>` : ""}`;
    b.addEventListener("click", onClick);
    parent.appendChild(b);
  }

  function renderChat() {
    const box = $("chatMessages");
    box.innerHTML = state.chat.length
      ? state.chat
          .map(
            (m) =>
              `<div class="chat-item"><span class="chat-dot" style="background:${esc(m.color)}"></span><div><strong>${esc(m.sender)}</strong> ${esc(m.text)}</div></div>`
          )
          .join("")
      : `<div class="empty-note">Belum ada obrolan</div>`;
    box.scrollTop = box.scrollHeight;
  }

  // ---------- Left Slide-Over Property Card Drawer ----------
  function openPropertyDrawer(tileId) {
    state.selectedTileId = tileId;
    renderPropertyDrawer(tileId);
    $("propertyDrawer").classList.remove("hidden");
    renderBoard();
  }

  function closePropertyDrawer() {
    state.selectedTileId = null;
    $("propertyDrawer").classList.add("hidden");
    renderBoard();
  }

  function renderPropertyDrawer(tileId) {
    const board = state.game?.board || state.previewBoard;
    if (!board) return;
    const tile = board[tileId];
    const g = state.game;
    const st = g?.tile_states?.[tileId] || { owner: null, houses: 0, mortgaged: false };
    const owner = g && st.owner !== null && st.owner !== undefined ? g.players[st.owner] : null;
    const me = g && state.playerId !== null ? g.players[state.playerId] : null;
    const isPlaying = Boolean(g && g.phase.phase !== "lobby");
    const isOwner = Boolean(isPlaying && st.owner === state.playerId);
    const isMyTurn = Boolean(isPlaying && g.current_turn === state.playerId);

    const headerBg =
      { sabang: "#0e5f70", bonus: "#9a5a10", penghitaman: "#5b1219", jail: "#3a4650", tax: "#3a4650" }[tile.kind] ||
      (tile.kind === "property" ? GROUP_COLORS[tile.group] : "#1d5a44");

    // Baris sewa yang berlaku sekarang ditandai
    let rows = [];
    let costs = [];
    let current = -1;
    if (tile.kind === "property") {
      const grp = GROUP_TILES[tile.group];
      const fullSet = owner && grp.every((tid) => g.tile_states[tid].owner === owner.id);
      if (owner && !st.mortgaged) current = st.houses > 0 ? st.houses + 1 : fullSet ? 1 : 0;
      rows = [
        ["Sewa", tile.rents[0]],
        ["Satu set warna", tile.rents[0] * 2],
        ["1 rumah", tile.rents[1]],
        ["2 rumah", tile.rents[2]],
        ["3 rumah", tile.rents[3]],
        ["4 rumah", tile.rents[4]],
        ["Hotel", tile.rents[5]],
      ].map(([k, v]) => [k, formatRp(v)]);
      costs = [
        ["Harga", formatRp(tile.price)],
        ["Harga rumah", formatRp(tile.house_cost)],
        ["Nilai gadai", formatRp(tile.mortgage)],
      ];
    } else if (tile.kind === "transport") {
      const owned = owner ? [5, 15, 25, 35].filter((tid) => g.tile_states[tid].owner === owner.id).length : 0;
      if (!st.mortgaged) current = owned - 1;
      rows = [["1 transportasi", "250k"], ["2 transportasi", "500k"], ["3 transportasi", "1.000k"], ["4 transportasi", "2.000k"]];
      costs = [["Harga", formatRp(tile.price)], ["Nilai gadai", formatRp(tile.mortgage)]];
    } else if (tile.kind === "utility") {
      const owned = owner ? [12, 28].filter((tid) => g.tile_states[tid].owner === owner.id).length : 0;
      if (!st.mortgaged) current = owned - 1;
      rows = [["1 utilitas", "4× dadu × 10k"], ["2 utilitas", "10× dadu × 10k"]];
      costs = [["Harga", formatRp(tile.price)], ["Nilai gadai", formatRp(tile.mortgage)]];
    } else if (tile.kind === "sabang") {
      rows = [["Tiket kapal", formatRp(tile.ferry_ticket)], ["Masuk ke", "Pot Bonus"]];
    } else if (tile.kind === "bonus") {
      rows = [["Isi pot sekarang", formatRp(g ? g.bonus_pot : 500_000)], ["Kalau punya satu set", "1 upgrade gratis"]];
    } else if (tile.kind === "tax") {
      rows = [["Bayar", formatRp(tile.amount)]];
    }

    const isDeed = Boolean(tile.price);
    const line = ([k, v], i) => `<div class="deed-row${i === current ? " now" : ""}"><span>${k}</span><span>${v}</span></div>`;
    const ownerLine = !isDeed || !g
      ? ""
      : `<div class="deed-owner">${
          owner
            ? `${avatar(owner, 24)}<span>${owner.id === state.playerId ? "Milikmu" : `Milik ${esc(owner.name)}`}${st.mortgaged ? ", digadai" : ""}</span>`
            : "<span>Belum ada pemilik</span>"
        }</div>`;

    $("propertyDrawerContent").innerHTML = `
      <div class="deed">
        <button class="deed-close" id="btnCloseDrawer" aria-label="Tutup">${icon("x", 16)}</button>
        <div class="deed-head${["light_blue", "orange", "yellow"].includes(tile.group) ? " light" : ""}" style="background:${headerBg}">
          <div class="deed-kind">${isDeed ? "Hak milik" : esc(tile.subtitle)}</div>
          <h2>${esc(tile.name)}</h2>
        </div>
        <p class="deed-story">${esc(tile.description)}</p>
        ${rows.length ? `<div class="deed-rows">${rows.map(line).join("")}</div>` : ""}
        ${costs.length ? `<div class="deed-rows deed-costs">${costs.map((r) => line(r, -2)).join("")}</div>` : ""}
        ${ownerLine}
      </div>
      <div id="drawerActions" class="deed-actions"></div>`;

    $("btnCloseDrawer").addEventListener("click", closePropertyDrawer);

    const box = $("drawerActions");
    const addAction = (label, cls, onClick, disabled = false) => {
      const b = document.createElement("button");
      b.className = cls;
      b.textContent = label;
      b.disabled = disabled;
      b.addEventListener("click", onClick);
      box.appendChild(b);
    };

    if (isOwner) {
      const inDebt = g.phase.phase === "debt_resolution" && g.phase.debtor_id === state.playerId;
      const canManage = isMyTurn || inDebt;
      let note = "";
      if (tile.kind === "property") {
        const grp = GROUP_TILES[tile.group].map((tid) => g.tile_states[tid]);
        const free = me.free_upgrades > 0;
        const noun = st.houses === 4 ? "hotel" : "rumah";
        if (st.houses < 5) {
          // Urutan alasan sama dengan pemeriksaan di server
          if (me.in_jail) note = "Tidak bisa membangun selama di Penjara";
          else if (!grp.every((s) => s.owner === state.playerId)) note = "Lengkapi satu set warna untuk membangun";
          else if (grp.some((s) => s.mortgaged)) note = "Tebus gadai di set warna ini untuk membangun";
          else if (grp.some((s) => s.houses < st.houses)) note = "Bangun merata, mulai dari petak lain di set ini";
          else if (!isMyTurn) note = "Membangun hanya bisa di giliranmu";
          else if (!free && me.cash < tile.house_cost) note = "Kas belum cukup untuk membangun";
          addAction(
            free ? `Bangun ${noun} gratis` : `Bangun ${noun}, ${formatCompact(tile.house_cost)}`,
            "btn-primary",
            () => sendAction({ type: "build_house", tile_id: tileId }),
            Boolean(note)
          );
        }
        if (st.houses > 0) {
          addAction(`Jual satu bangunan, +${formatCompact(tile.house_cost / 2)}`, "btn-secondary", () => sendAction({ type: "sell_house", tile_id: tileId }), !canManage);
        }
      }
      if (!st.mortgaged) {
        addAction(`Gadai, +${formatCompact(tile.mortgage)}`, "btn-secondary", () => sendAction({ type: "mortgage", tile_id: tileId }), !canManage);
      } else {
        const rawUn = tile.mortgage + Math.floor(tile.mortgage / 10);
        const cost = Math.floor((rawUn + 5000) / 10000) * 10000;
        addAction(`Tebus gadai, ${formatCompact(cost)}`, "btn-primary", () => sendAction({ type: "unmortgage", tile_id: tileId }), !canManage || me.cash < cost);
      }
      if (note) box.insertAdjacentHTML("beforeend", `<p class="deed-note">${note}</p>`);
    } else if (isPlaying && owner && !owner.bankrupt && canDeal(g)) {
      addAction(`Ajak ${owner.name} trade`, "btn-primary", () => openTradeModal(owner.id, tileId));
    }
  }

  // ---------- Trade Modal ----------
  function openTradeModal(preselectTargetId = null, preselectRequestTile = null, counterTrade = null) {
    const g = state.game;
    if (!g) return;
    const targets = g.players.filter((p) => !p.bankrupt && p.id !== state.playerId);
    if (targets.length === 0) {
      toast("Tidak ada pemain aktif lain untuk diajak trade.", true);
      return;
    }
    state.counterTradeId = counterTrade ? counterTrade.id : null;
    state.tradeTargetId = counterTrade
      ? counterTrade.from_player
      : preselectTargetId !== null && targets.some((t) => t.id === preselectTargetId)
        ? preselectTargetId
        : targets[0].id;

    if (counterTrade) {
      const fromName = g.players[counterTrade.from_player]?.name || "lawan";
      $("tradeTitle").textContent = `Tawar balik ke ${fromName}`;
      $("btnSubmitTrade").textContent = "Kirim tawar balik";
      $("tradeTargetPills").classList.add("hidden");
      $("tradeOfferCash").value = String(Math.round((counterTrade.request_cash || 0) / 1000));
      $("tradeRequestCash").value = String(Math.round((counterTrade.offer_cash || 0) / 1000));
      $("tradeOfferJail").value = String(counterTrade.request_jail_cards || 0);
      $("tradeRequestJail").value = String(counterTrade.offer_jail_cards || 0);
    } else {
      $("tradeTitle").textContent = "Tawaran trade";
      $("btnSubmitTrade").textContent = "Kirim tawaran";
      $("tradeTargetPills").classList.remove("hidden");
      $("tradeOfferCash").value = "0";
      $("tradeRequestCash").value = "0";
      $("tradeOfferJail").value = "0";
      $("tradeRequestJail").value = "0";
    }

    const renderTargets = () => {
      $("tradeTargetPills").innerHTML = targets
        .map(
          (p) => `
          <button type="button" class="seg target-pill${p.id === state.tradeTargetId ? " active" : ""}" data-trade-target="${p.id}">
            ${avatar(p, 24)}
            <span>${esc(p.name)}</span>
          </button>`
        )
        .join("");

      document.querySelectorAll("[data-trade-target]").forEach((b) => {
        b.addEventListener("click", () => {
          state.tradeTargetId = Number(b.dataset.tradeTarget);
          renderTargets();
          renderPickers(null, null);
        });
      });

      const targetObj = g.players[state.tradeTargetId];
      $("tradeTargetColLabel").textContent = `${targetObj?.name || "Lawan"} beri`;
    };

    const renderPickers = (offerIds, requestIds) => {
      renderTileCheckboxList("tradeOfferTiles", state.playerId, offerIds);
      renderTileCheckboxList("tradeRequestTiles", state.tradeTargetId, requestIds);
    };

    renderTargets();
    if (counterTrade) {
      renderPickers(counterTrade.request_tiles || [], counterTrade.offer_tiles || []);
    } else {
      renderPickers(null, preselectRequestTile !== null ? [preselectRequestTile] : null);
    }
    $("tradeModal").classList.remove("hidden");
  }

  function renderTileCheckboxList(elId, ownerId, autoCheckIds) {
    const g = state.game;
    const checked = new Set(Array.isArray(autoCheckIds) ? autoCheckIds : autoCheckIds !== null && autoCheckIds !== undefined ? [autoCheckIds] : []);
    const owned = g.board.filter((t) => g.tile_states[t.id].owner === ownerId);
    $(elId).innerHTML = owned.length
      ? owned
          .map(
            (t) => `
          <label class="trade-tile-opt">
            <input type="checkbox" value="${t.id}" ${checked.has(t.id) ? "checked" : ""} />
            <span class="choice-swatch" style="background:${t.group ? GROUP_COLORS[t.group] : "#9c9488"}"></span>
            <span>${esc(t.name)}${g.tile_states[t.id].mortgaged ? ", digadai" : ""}</span>
          </label>`
          )
          .join("")
      : `<div class="empty-note">Belum punya properti</div>`;
  }

  function submitTrade() {
    if (state.tradeTargetId === null) return;
    sendAction({
      type: "propose_trade",
      to_player: state.tradeTargetId,
      offer_cash: Math.max(0, Math.round(Number($("tradeOfferCash").value || 0) * 1000)),
      offer_tiles: Array.from($("tradeOfferTiles").querySelectorAll("input:checked")).map((i) => Number(i.value)),
      offer_jail_cards: Math.max(0, Number($("tradeOfferJail").value || 0)),
      request_cash: Math.max(0, Math.round(Number($("tradeRequestCash").value || 0) * 1000)),
      request_tiles: Array.from($("tradeRequestTiles").querySelectorAll("input:checked")).map((i) => Number(i.value)),
      request_jail_cards: Math.max(0, Number($("tradeRequestJail").value || 0)),
      replaces_trade_id: state.counterTradeId,
    });
    closeModal("tradeModal");
  }

  function describeTradeSide(cash, tiles, jail) {
    const parts = [];
    if (cash > 0) parts.push(formatRp(cash));
    (tiles || []).forEach((tid) => parts.push(state.game.board[tid]?.name || `#${tid}`));
    if (jail > 0) parts.push(`${jail}× Kartu Bebas`);
    return parts.length ? parts.join(", ") : "-";
  }

  // ---------- Momen: kejadian penting tampil di tengah papan ----------
  const MOMENT_MS = 3000;
  const MOMENT_LONG_MS = 4500;
  // Kalau ada yang mengantre, momen yang tampil cukup selama ini
  const MOMENT_MIN_MS = 1500;
  const MOMENT_LONG_MIN_MS = 2400;
  // Antrean lebih panjang dari ini (misal tab lama tersembunyi) dibuang dari yang paling lama
  const MOMENT_QUEUE_MAX = 3;
  const FINISH_PAUSE_MS = 2600;

  const momentQueue = [];
  let momentTimer = null;
  let momentShown = null;

  const newestMomentId = () => state.game.moments.at(-1)?.id || 0;

  function queueMoment(moment) {
    momentQueue.push(moment);
    if (momentQueue.length > MOMENT_QUEUE_MAX) momentQueue.shift();
    if (!momentShown) {
      nextMoment();
      return;
    }
    const elapsed = performance.now() - momentShown.since;
    clearTimeout(momentTimer);
    momentTimer = setTimeout(nextMoment, Math.max(0, momentShown.min - elapsed));
  }

  function nextMoment() {
    clearTimeout(momentTimer);
    const moment = momentQueue.shift();
    if (!moment || !state.game) {
      clearMoments();
      return;
    }
    const view = describeMoment(state.game, moment);
    const long = view.long;
    momentShown = { since: performance.now(), min: long ? MOMENT_LONG_MIN_MS : MOMENT_MIN_MS };
    const money = moment.amount
      ? `<div class="moment-money">${moment.amount > 0 ? "+" : ""}${formatRp(Math.abs(moment.amount))}</div>`
      : "";
    const stampHtml = view.stamp ? `<span class="moment-stamp">${esc(view.stamp)}</span>` : "";
    $("momentSlot").innerHTML = `
      <div class="moment look-${view.look}${view.stamp ? " has-stamp" : ""}"${view.band ? ` style="--band:${view.band}"` : ""}>
        ${stampHtml}
        <div class="moment-art">${view.art}</div>
        <div class="moment-body">
          <div class="moment-kind">${esc(view.kind)}</div>
          <div class="moment-title">${esc(view.title)}</div>
          ${view.text ? `<div class="moment-text">${esc(view.text)}</div>` : ""}
          ${moment.note ? `<div class="moment-note">${esc(moment.note)}</div>` : ""}
        </div>
        ${money}
      </div>`;
    $("momentSlot").parentElement.classList.add("has-moment");
    view.sound?.();
    const ms = momentQueue.length ? momentShown.min : long ? MOMENT_LONG_MS : MOMENT_MS;
    momentTimer = setTimeout(nextMoment, ms);
  }

  function clearMoments() {
    clearTimeout(momentTimer);
    momentQueue.length = 0;
    momentShown = null;
    $("momentSlot").innerHTML = "";
    $("momentSlot").parentElement.classList.remove("has-moment");
  }

  function pulseDeck(good) {
    const deck = $(good ? "deckPemutihanEl" : "deckPenghitamanEl");
    deck.classList.remove("deck-pulse");
    void deck.offsetWidth;
    deck.classList.add("deck-pulse");
  }

  /** Isi kartu momen. Server hanya mengirim jenis dan angkanya; kalimatnya disusun di sini. */
  function describeMoment(g, m) {
    const name = (id) => (id === state.playerId ? "Kamu" : g.players[id]?.name || "Pemain");
    const who = name(m.player_id);
    const other = m.other_id == null ? "" : name(m.other_id);
    const tile = m.tile_id == null ? null : g.board[m.tile_id];
    const band = tile?.group ? GROUP_COLORS[tile.group] : null;
    const pawn = avatar(g.players[m.player_id], 40);

    switch (m.kind) {
      case "pemutihan":
      case "penghitaman": {
        const good = m.kind === "pemutihan";
        return {
          look: m.kind,
          kind: `Kartu ${good ? "Pemutihan" : "Penghitaman"} untuk ${who === "Kamu" ? "kamu" : who}`,
          title: m.title,
          text: m.text,
          art: icon(m.icon, 32),
          long: true,
          sound: () => {
            playCardFlip();
            if (!good) setTimeout(playLossSound, 220);
            pulseDeck(good);
          },
        };
      }
      case "bonus":
        return {
          look: "bonus",
          kind: "Petak Bonus",
          title: "Rezeki Banda Aceh",
          text: `${who} mengambil seluruh pot`,
          art: icon("gift", 32),
          stamp: (m.amount || 0) >= 2_000_000 ? "JACKPOT" : null,
          sound: playBonusChime,
        };
      case "sabang":
        return { look: "sabang", kind: "Pulau Weh", title: "Berlayar ke Sabang", text: `${who} bayar tiket kapal ke Pot Bonus`, art: tileArtSvg("sabang", 40), sound: playSabangHorn };
      case "jail":
        return { look: "jail", kind: "Dadu kembar tiga kali", title: `${who} masuk Penjara`, art: tileArtSvg("jail", 40), sound: playLossSound };
      case "parkir":
        return {
          look: "parkir",
          kind: `Tukang parkir di ${tile.name}`,
          title: m.amount ? `${who} bayar parkir` : `Dompet ${who === "Kamu" ? "kamu" : who} kosong, diikhlaskan`,
          text: m.text,
          art: `<span class="parkir-sign">P</span>`,
          stamp: "PARKIR!",
          sound: playWhistleSound,
        };
      case "buy":
        return { look: "deed", band, kind: "Terjual", title: tile.name, text: `${who} jadi pemiliknya`, art: tileArtSvg(tile.art, 40) };
      case "rent":
        return {
          look: "deed",
          band,
          kind: `Sewa ${tile.name}`,
          title: `${who} bayar ${other === "Kamu" ? "kamu" : other}`,
          art: pawn,
          stamp: Math.abs(m.amount || 0) >= 1_000_000 ? "SEWA BESAR" : null,
        };
      case "auction":
        return { look: "deed", band, kind: "Lelang selesai", title: m.title, text: `${who} menang`, art: icon("gavel", 32) };
      case "set":
        return {
          look: "set",
          band,
          kind: "Satu set warna lengkap",
          title: m.title,
          text: `${who} bisa membangun rumah, sewa tanah kosongnya jadi 2 kali`,
          art: pawn,
          stamp: "1 SET!",
          long: true,
          sound: playBonusChime,
        };
      case "hotel":
        return { look: "set", band, kind: "Hotel berdiri", title: tile.name, text: `${who} punya sewa tertinggi di sini`, art: HOTEL_PIP, stamp: "HOTEL", sound: playBonusChime };
      case "trade": {
        const deal = [...g.trades]
          .reverse()
          .find((t) => t.status === "accepted" && t.from_player === m.player_id && t.to_player === m.other_id);
        return {
          look: "paper",
          kind: "Trade disepakati",
          title: `${who} dan ${other === "Kamu" ? "kamu" : other}`,
          text: deal
            ? `${who} dapat ${describeTradeSide(deal.request_cash, deal.request_tiles, deal.request_jail_cards)}. ${other} dapat ${describeTradeSide(deal.offer_cash, deal.offer_tiles, deal.offer_jail_cards)}`
            : "",
          art: icon("handshake", 32),
          long: true,
          sound: playGong,
        };
      }
      case "bankrupt":
        return { look: "penghitaman", kind: `Ronde ${g.round_number}`, title: `${who} bangkrut`, text: "Semua propertinya disita Bank", art: pawn, stamp: "BANGKRUT", long: true, sound: playLossSound };
      default:
        return { look: "paper", kind: "", title: m.title, text: m.text, art: pawn };
    }
  }

  // ---------- Peringkat sementara dan hasil akhir ----------
  function launchConfetti() {
    const card = $("rankCard");
    if (!card || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    card.querySelector(".confetti-layer")?.remove();
    const colors = ["#eab308", "#1d5a44", "#f5edd6", "#db2777", "#0284c7"];
    const layer = document.createElement("div");
    layer.className = "confetti-layer";
    layer.setAttribute("aria-hidden", "true");
    for (let i = 0; i < 24; i += 1) {
      const piece = document.createElement("span");
      piece.className = "confetti-piece";
      piece.style.left = `${(i * 4.1 + (i % 3) * 1.4).toFixed(1)}%`;
      piece.style.background = colors[i % colors.length];
      piece.style.setProperty("--drift", `${((i % 7) - 3) * 26}px`);
      piece.style.setProperty("--spin", `${(i % 2 ? 1 : -1) * (360 + (i % 5) * 90)}deg`);
      piece.style.setProperty("--dur", `${(1.8 + (i % 5) * 0.18).toFixed(2)}s`);
      piece.style.setProperty("--delay", `${((i % 6) * 0.08).toFixed(2)}s`);
      layer.appendChild(piece);
    }
    card.appendChild(layer);
    setTimeout(() => layer.remove(), 2800);
  }

  function buildDiscordSummary(g) {
    const { ranking, awards } = g.summary;
    const winner = g.players[ranking[0].player_id];
    const why =
      g.phase.reason === "round_limit"
        ? `Terkaya setelah ${g.round_limit} ronde`
        : `Bertahan sampai semua lawan bangkrut di ronde ${g.round_number}`;
    const lines = [
      `**Monopoli Banda Aceh — ${winner.name} menang!**`,
      why,
      "",
      ...ranking.map((r, i) => {
        const p = g.players[r.player_id];
        const status = r.bankrupt_round === null ? formatRp(r.worth) : `Bangkrut (ronde ${r.bankrupt_round})`;
        const titles = awards.filter((a) => a.player_ids.includes(p.id)).map((a) => a.title);
        const extra = titles.length ? ` | Gelar: ${titles.join(", ")}` : "";
        return `${i + 1}. **${p.name}** — ${status}${extra}`;
      }),
    ];
    return lines.join("\n");
  }

  function showFinalResult() {
    if (state.game?.phase.phase !== "finished") return;
    playWinSound();
    openLeaderboardModal();
    launchConfetti();
  }

  function openLeaderboardModal() {
    const g = state.game;
    const finished = Boolean(g?.summary);
    $("rankCard").classList.toggle("result-card", finished);
    $("rankTitle").textContent = finished ? "Hasil permainan" : "Peringkat kekayaan";
    if (!g) {
      $("leaderboardBody").innerHTML = `<div class="empty-note">Peringkat muncul setelah kamu masuk room</div>`;
    } else if (finished) {
      renderFinalResult(g);
    } else {
      renderLiveRanking(g);
    }
    $("leaderboardModal").classList.remove("hidden");
  }

  function renderLiveRanking(g) {
    const worth = (p) => calcNetWorth(g, p);
    const sorted = [...g.players].sort((a, b) => worth(b) - worth(a));
    const top = Math.max(1, worth(sorted[0]));
    $("leaderboardBody").innerHTML = sorted
      .map(
        (p, i) => `
        <div class="rank-row${i === 0 ? " first" : ""}">
          <span class="rank-no">${i + 1}</span>
          ${avatar(p, 36)}
          <div class="rank-main">
            <div class="rank-line"><span class="seat-name">${esc(p.name)}</span><strong>${formatRp(worth(p))}</strong></div>
            <div class="rank-bar"><span style="width:${Math.round((worth(p) / top) * 100)}%"></span></div>
            <div class="muted-xs">${p.bankrupt ? "Bangkrut" : `Kas ${formatRp(p.cash)}, aset ${formatRp(worth(p) - p.cash)}`}</div>
          </div>
        </div>`
      )
      .join("");
  }

  function renderFinalResult(g) {
    const { ranking, worth, awards } = g.summary;
    const winner = g.players[ranking[0].player_id];
    const isHost = state.playerId === g.host_id;
    const why =
      g.phase.reason === "round_limit"
        ? `Terkaya setelah ${g.round_limit} ronde`
        : `Bertahan sampai semua lawan bangkrut di ronde ${g.round_number}`;
    const rows = ranking.map((r, i) => {
      const p = g.players[r.player_id];
      const won = awards
        .filter((a) => a.player_ids.includes(p.id))
        .map((a) => `<li><strong>${esc(a.title)}</strong> ${esc(a.detail)}</li>`)
        .join("");
      return `
        <li class="result-row${i === 0 ? " first" : ""}" data-rank-player="${p.id}">
          <span class="rank-no">${i + 1}</span>
          ${avatar(p, 36)}
          <div class="rank-main">
            <div class="rank-line">
              <span class="seat-name">${esc(p.name)}${p.id === state.playerId ? `<span class="you-tag">Kamu</span>` : ""}</span>
              <strong>${r.bankrupt_round === null ? formatRp(r.worth) : `<span class="muted-xs">Bangkrut, ronde ${r.bankrupt_round}</span>`}</strong>
            </div>
            ${won ? `<ul class="award-list">${won}</ul>` : ""}
          </div>
        </li>`;
    });
    $("leaderboardBody").innerHTML = `
      <div class="result-winner">${avatar(winner, 56)}<div><div class="result-name">${esc(winner.name)} menang</div><div class="muted-xs">${why}</div></div></div>
      <ol class="result-list">${rows.join("")}</ol>
      <section class="result-chart">
        <h3>Kekayaan per ronde</h3>
        <div id="worthChart"></div>
      </section>
      <div class="modal-foot">
        <span class="muted-xs">${isHost ? "" : "Nunggu host untuk main lagi"}</span>
        <button type="button" class="btn-secondary" id="btnResultCopy">${icon("copy", 16)} Salin untuk Discord</button>
        <button class="btn-secondary" id="btnResultLeave">Keluar</button>
        ${isHost ? `<button class="btn-primary" id="btnResultAgain">Main lagi</button>` : ""}
      </div>`;
    $("btnResultCopy").addEventListener("click", async () => {
      try {
        await copyText(buildDiscordSummary(g));
        toast("Ringkasan hasil disalin untuk Discord");
      } catch {
        toast("Gagal menyalin ringkasan", true);
      }
    });
    $("btnResultLeave").addEventListener("click", leaveRoom);
    $("btnResultAgain")?.addEventListener("click", () => sendAction({ type: "rematch" }));

    const chart = window.WorthChart.render($("worthChart"), {
      players: ranking.map((r) => ({ ...g.players[r.player_id], out: r.bankrupt_round })),
      worth,
      piece: (id, size) => `<g style="color:#fff">${chessSvg(g.players[id].token_id, size)}</g>`,
      format: formatRp,
      escape: esc,
    });
    // Warna Raja dan Pion mirip: menyorot satu baris menonjolkan garisnya sendiri
    $("leaderboardBody").querySelectorAll("[data-rank-player]").forEach((row) => {
      row.addEventListener("pointerenter", () => chart.highlight(Number(row.dataset.rankPlayer)));
      row.addEventListener("pointerleave", () => chart.highlight(null));
    });
  }

  function closeModal(id) {
    $(id).classList.add("hidden");
    if (id === "tradeModal") state.counterTradeId = null;
  }

  function resetGameTracking() {
    cancelAllPawnAnims();
    if (diceAnimFrame) {
      cancelAnimationFrame(diceAnimFrame);
      diceAnimFrame = null;
    }
    state.diceAnimating = false;
    state.displayedPos = {};
    state.prevCash = {};
    state.cashNotes = {};
    state.openPlayerCard = null;
    state.bubbles = {};
    state.lastMomentId = 0;
    state.alerted.clear();
    arrivals.length = 0;
    clearMoments();
    toggleReactMenu(false);
    state.lastDiceSeq = 0;
    state.lastPlacedDiceSeq = -1;
    state.lastMoveSeq = 0;
    state.toggledPropPlayers.clear();
    state.auctionDraft = { key: "", valueK: 0 };
    window.Device.setTitle(PAGE_TITLE, false);
  }

  // Keluar permanen: kursi dilepas di server, lalu kembali ke halaman awal.
  function leaveRoom() {
    if (state.ws?.readyState === WebSocket.OPEN) {
      state.ws.send(JSON.stringify({ type: "leave_room" }));
    }
    exitToLanding();
  }

  function exitToLanding() {
    clearSession();
    resetGameTracking();
    state.roomCode = null;
    state.playerId = null;
    state.spectatorId = null;
    state.spectators = [];
    state.token = null;
    state.game = null;
    state.chat = [];
    state.lastChatCount = 0;
    closePropertyDrawer();
    ["tradeModal", "leaderboardModal", "cardChoiceModal", "watchersModal"].forEach(closeModal);
    if (state.ws) {
      state.ws.close();
      state.ws = null;
    }
    history.replaceState(null, "", "/");
    resetCamera(false);
    renderAll();
    checkReconnectBanner();
  }

  function checkReconnectBanner() {
    const saved = loadSavedSession();
    if (saved && saved.roomCode && saved.token && !state.game) {
      $("reconnectBanner").classList.remove("hidden");
      $("reconnectInfo").textContent = `Room ${saved.roomCode} • ${saved.name}`;
    } else {
      $("reconnectBanner").classList.add("hidden");
    }
  }

  // ---------- Keyboard Shortcuts (R / B / A / E / Escape) ----------
  function setupKeyboardShortcuts() {
    window.addEventListener("keydown", (e) => {
      if (e.target.closest("input:not([type=radio]), textarea, select")) return;
      if (e.key === "Escape") {
        closePropertyDrawer();
        toggleReactMenu(false);
        ["startModal", "tradeModal", "rulesModal", "leaderboardModal", "soundModal", "watchersModal"].forEach(closeModal);
        return;
      }
      if (!state.game || state.game.phase.phase === "lobby") return;
      const g = state.game;
      if (g.current_turn !== state.playerId) return;
      const key = e.key.toLowerCase();
      if (key === "r" && g.phase.phase === "awaiting_roll") {
        sendAction({ type: "roll_dice" });
      } else if (key === "b" && g.phase.phase === "awaiting_buy_decision") {
        sendAction({ type: "buy_property" });
      } else if (key === "a" && g.phase.phase === "awaiting_buy_decision") {
        sendAction({ type: "start_auction" });
      } else if (key === "e" && g.phase.phase === "awaiting_end_turn") {
        sendAction({ type: "end_turn" });
      }
    });
  }

  function reconnectSaved() {
    const s = loadSavedSession();
    if (!s) return;
    sendAction({
      type: "join_room",
      room_code: s.roomCode,
      name: s.name || "Pemain",
      token: s.token,
    });
  }

  // ---------- Init ----------
  function init() {
    document.querySelectorAll("[data-icon]").forEach((el) => {
      el.outerHTML = icon(el.dataset.icon, Number(el.dataset.size) || 18);
    });
    $("landingAvatar").innerHTML = chessSvg("king", 22);
    setupCodeBoxes();
    setupInteractiveCamera();
    setupKeyboardShortcuts();
    setupReactions();
    resetCamera(false);

    fetch("/api/board")
      .then((r) => r.json())
      .then((tiles) => {
        state.previewBoard = tiles;
        renderAll();
      })
      .catch(() => {});

    loadServerInfo();

    const params = new URLSearchParams(location.search);
    const urlRoom = params.get("room");
    if (urlRoom) setRoomCodeBoxes(urlRoom);

    const saved = loadSavedSession();
    if (saved?.name) $("inputPlayerName").value = saved.name;
    checkReconnectBanner();
    let tabToken = null;
    try {
      tabToken = sessionStorage.getItem(TAB_KEY);
    } catch (_) {}
    if (saved?.token && saved.token === tabToken) reconnectSaved();

    document.querySelectorAll("[data-cap]").forEach((pill) => {
      pill.addEventListener("click", () => {
        state.capacity = Number(pill.dataset.cap);
        document.querySelectorAll("[data-cap]").forEach((p) => p.classList.remove("active"));
        pill.classList.add("active");
      });
    });

    $("btnCreateRoom").addEventListener("click", () => {
      const name = $("inputPlayerName").value.trim() || "Pemain 1";
      sendAction({ type: "create_room", name, max_players: state.capacity });
    });

    $("btnJoinRoom").addEventListener("click", () => {
      const name = $("inputPlayerName").value.trim() || "Pemain";
      const code = getRoomCodeFromBoxes();
      if (code.length < 4) {
        toast("Isi dulu 5 huruf kode room", true);
        document.querySelector(".code-box")?.focus();
        return;
      }
      sendAction({ type: "join_room", room_code: code, name, token: null });
    });

    $("btnReconnect").addEventListener("click", reconnectSaved);

    $("btnAddBot").addEventListener("click", () => sendAction({ type: "add_bot", name: null }));
    $("btnTakeSeat").addEventListener("click", () => sendAction({ type: "take_seat" }));
    $("watchersPill").addEventListener("click", () => $("watchersModal").classList.remove("hidden"));
    $("btnStartGame").addEventListener("click", () => $("startModal").classList.remove("hidden"));
    $("startForm")
      .querySelectorAll('input[name="startStyle"]')
      .forEach((radio) => {
        radio.addEventListener("change", () => {
          $("startStyleHint").textContent =
            radio.value === "fast"
              ? "Langsung dapat 2 tanah acak gratis dan boleh membeli tanah sejak putaran pertama"
              : "Wajib 1 putaran dulu sebelum membeli tanah";
        });
      });
    $("startForm").addEventListener("submit", (e) => {
      e.preventDefault();
      const form = new FormData(e.target);
      sendAction({
        type: "start_game",
        rounds: form.get("mode") === "rounds" ? Number(form.get("rounds")) : null,
        turn_seconds: Number(form.get("seconds")) || null,
        fast_start: form.get("startStyle") === "fast",
      });
      closeModal("startModal");
    });
    setInterval(renderTurnClock, 250);
    const refreshLanding = () => {
      if (!state.game && !document.hidden) loadServerInfo();
    };
    setInterval(refreshLanding, 20000);
    document.addEventListener("visibilitychange", refreshLanding);
    $("btnCopyInviteLobby").addEventListener("click", copyInvite);
    $("hudRoomPill").addEventListener("click", copyInvite);

    const confirmLeave = () => {
      const running = state.game && !["lobby", "finished"].includes(state.game.phase.phase);
      let question = "Keluar dari room saat ini?";
      if (state.spectatorId !== null) question = "Berhenti menonton?";
      else if (running && canDeal(state.game)) {
        question =
          "Keluar permanen? Kursimu diteruskan Bot, dan kamu hanya bisa kembali sebagai penonton.\n\nKalau cuma mau pergi sebentar, pakai tombol Giliran otomatis.";
      }
      if (confirm(question)) leaveRoom();
    };
    $("btnLeaveRoom").addEventListener("click", confirmLeave);
    $("btnLeaveLobby").addEventListener("click", confirmLeave);

    $("btnResetCam").addEventListener("click", () => {
      resetCamera(Boolean(state.game && state.game.phase.phase !== "lobby"));
          });

    $("btnToggle3D").addEventListener("click", () => {
      state.camera3D = !state.camera3D;
      localStorage.setItem("monopoli_camera", state.camera3D ? "3d" : "2d");
      resetCamera(Boolean(state.game && state.game.phase.phase !== "lobby"));
    });

    const syncSoundButton = () => {
      const { sfxOn, musicOn } = window.GameAudio;
      const audible = sfxOn || musicOn;
      $("btnSoundToggle").classList.toggle("active", audible);
      $("soundIconOn").classList.toggle("hidden", !audible);
      $("soundIconOff").classList.toggle("hidden", audible);
      $("sfxSwitch").checked = sfxOn;
      $("musicSwitch").checked = musicOn;
      $("alertSwitch").checked = window.Device.alertOn;
      $("awakeSwitch").checked = window.Device.awakeOn;
      $("awakeRow").classList.toggle("hidden", !window.Device.canStayAwake);
    };
    syncSoundButton();
    $("btnSoundToggle").addEventListener("click", () => $("soundModal").classList.remove("hidden"));
    $("sfxSwitch").addEventListener("change", (e) => {
      window.GameAudio.setSfx(e.target.checked);
      syncSoundButton();
    });
    $("musicSwitch").addEventListener("change", (e) => {
      window.GameAudio.setMusic(e.target.checked);
      syncSoundButton();
    });
    $("alertSwitch").addEventListener("change", (e) => {
      window.Device.setAlert(e.target.checked);
      if (e.target.checked) window.Device.announceTurn();
    });
    $("awakeSwitch").addEventListener("change", (e) => window.Device.setAwake(e.target.checked));

    const syncInstall = () => {
      const via = window.Device.installVia;
      $("installBox").classList.toggle("hidden", !via);
      $("btnInstall").classList.toggle("hidden", via !== "button");
      $("installHint").classList.toggle("hidden", via !== "share");
    };
    window.Device.onInstallChange = syncInstall;
    syncInstall();
    $("btnInstall").addEventListener("click", window.Device.install);

    $("tileStrip").addEventListener("click", () => openPropertyDrawer(Number($("tileStrip").dataset.tile)));
    // Putar layar atau ubah ukuran jendela: susunan HP dan laptop digambar berbeda
    window.matchMedia("(max-width: 760px)").addEventListener("change", renderAll);

    $("btnAutopilot").addEventListener("click", () => {
      const me = state.game?.players[state.playerId];
      if (!me) return;
      sendAction({ type: "set_autopilot", player_id: me.id, enabled: !me.autopilot });
      if (me.autopilot) toast("Kamu main sendiri lagi");
    });

    $("btnRules").addEventListener("click", () => $("rulesModal").classList.remove("hidden"));
    $("btnLeaderboard").addEventListener("click", openLeaderboardModal);
    $("btnOpenTrade").addEventListener("click", () => openTradeModal());
    $("btnSubmitTrade").addEventListener("click", submitTrade);

    // Cash stepper buttons (+/-) inside Trade Modal
    document.querySelectorAll("[data-cash-step]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const side = btn.dataset.cashStep;
        const delta = Number(btn.dataset.delta);
        const inp = $(side === "offer" ? "tradeOfferCash" : "tradeRequestCash");
        const next = Math.max(0, Number(inp.value || 0) + delta);
        inp.value = String(next);
      });
    });

    $("activityToggleBtn").addEventListener("click", () => {
      state.activityOpen = !state.activityOpen;
      syncActivityPanel();
    });

    document.querySelectorAll(".act-tab").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.activeActTab = btn.dataset.act;
        document.querySelectorAll(".act-tab").forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
        $("act-log").classList.toggle("hidden", state.activeActTab !== "log");
        $("act-chat").classList.toggle("hidden", state.activeActTab !== "chat");
        if (state.activeActTab === "chat") $("chatDot").classList.add("hidden");
      });
    });

    $("chatForm").addEventListener("submit", (e) => {
      e.preventDefault();
      const text = $("chatInput").value.trim();
      if (!text) return;
      sendAction({ type: "chat", text });
      $("chatInput").value = "";
    });

    document.querySelectorAll("[data-close]").forEach((el) => {
      el.addEventListener("click", () => closeModal(el.dataset.close));
    });
  }

  init();
})();
