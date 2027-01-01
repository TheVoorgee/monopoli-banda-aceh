(() => {
  const STORAGE_KEY = "monopoli_banda_aceh_session_v1";
  // Penanda per-tab: refresh langsung masuk lagi, tapi tab baru tidak merebut kursi tab lama.
  const TAB_KEY = "monopoli_banda_aceh_tab_token";
  const PAGE_TITLE = document.title;
  const AUTO_CLOSE_POPUP_MS = 4500;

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

  // ---------- Bespoke Banda Aceh Region Mini SVG Artwork ----------
  function tileArtSvg(art, size = 22) {
    const map = {
      mosque: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 4c-3.5 2.5-6 5-6 8h12c0-3-2.5-5.5-6-8Z" fill="#1e3a8a"/><rect x="6" y="12" width="16" height="10" rx="1" fill="#e2e8f0" stroke="#1e3a8a" stroke-width="1.4"/><path d="M12 22v-5a2 2 0 0 1 4 0v5" fill="#1e3a8a"/><rect x="3" y="9" width="2.5" height="13" fill="#d97706"/><rect x="22.5" y="9" width="2.5" height="13" fill="#d97706"/></svg>`,
      gunongan: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 4l3 5-2 1 4 5-2 1 5 6H6l5-6-2-1 4-5-2-1 3-5Z" fill="#f8fafc" stroke="#1e3a8a" stroke-width="1.5"/><rect x="4" y="22" width="20" height="3" rx="1" fill="#c89b3c"/></svg>`,
      seulawah: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 4l2.5 7 8 3v2.5l-8-1.5v5l3 2v1.8l-4.2-1-4.3 1V22l3-2v-5l-8 1.5V14l8-3L14 4Z" fill="#1e7c44"/><circle cx="14" cy="14" r="11" fill="none" stroke="#c89b3c" stroke-width="1" stroke-dasharray="3 2"/></svg>`,
      pltd: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M3 17h22l-3 6H6l-3-6Z" fill="#991b1b"/><rect x="7" y="10" width="14" height="7" fill="#334155"/><rect x="10" y="6" width="3" height="4" fill="#d97706"/><rect x="15" y="6" width="3" height="4" fill="#d97706"/><path d="M3 24c4-1 8 1 11 0s7-1 11 0" stroke="#0284c7" stroke-width="1.5" fill="none"/></svg>`,
      boat: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 5v11h8L14 5Z" fill="#c89b3c"/><path d="M13 7L7 16h6V7Z" fill="#7c4a2d"/><path d="M4 18h20l-3 4H7l-3-4Z" fill="#334155"/><path d="M3 24c4-1.2 8 1.2 11 0s7-1.2 11 0" stroke="#0284c7" stroke-width="1.5" fill="none"/></svg>`,
      bridge_sea: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M3 17q11-9 22 0" fill="none" stroke="#7c4a2d" stroke-width="2.2"/><path d="M3 18h22" stroke="#334155" stroke-width="2"/><path d="M8 15v5M14 13v7M20 15v5" stroke="#7c4a2d" stroke-width="1.4"/><path d="M3 23c4-1 8 1 11 0s7-1 11 0" stroke="#0284c7" stroke-width="1.6" fill="none"/></svg>`,
      campus: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 5 3 10l11 5 11-5-11-5Z" fill="#0369a1"/><path d="M7 13v6c0 2 3.5 3.5 7 3.5s7-1.5 7-3.5v-6" fill="none" stroke="#0369a1" stroke-width="2"/><path d="M23 11v7" stroke="#d97706" stroke-width="2"/></svg>`,
      coffee: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M6 11h12v7a5 5 0 0 1-5 5h-2a5 5 0 0 1-5-5v-7Z" fill="#7c4a2d"/><path d="M18 12h3a2.5 2.5 0 0 1 0 5h-3" fill="none" stroke="#7c4a2d" stroke-width="2"/><path d="M10 6c0 2 2 2 2 4M14 5c0 2 2 2 2 4" stroke="#d97706" stroke-width="1.5" fill="none"/></svg>`,
      bridge: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M2 19h24M6 19V9l8 6 8-6v10" fill="none" stroke="#0284c7" stroke-width="2"/><path d="M4 23h20" stroke="#38bdf8" stroke-width="1.6"/></svg>`,
      stadium: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><ellipse cx="14" cy="15" rx="11" ry="6" fill="#16a34a" stroke="#9d174d" stroke-width="2"/><ellipse cx="14" cy="15" rx="6" ry="3" fill="none" stroke="#fff" stroke-width="1.2"/></svg>`,
      culinary: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M5 14h18a9 9 0 0 1-18 0Z" fill="#be185d"/><path d="M9 11c0-2 2-2 2-4M14 10c0-2 2-2 2-4M19 11c0-2 2-2 2-4" stroke="#f59e0b" stroke-width="1.5" fill="none"/><rect x="8" y="22" width="12" height="2" rx="1" fill="#334155"/></svg>`,
      skyline: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><rect x="4" y="11" width="6" height="13" fill="#9d174d"/><rect x="11" y="5" width="7" height="19" fill="#334155"/><rect x="19" y="9" width="5" height="15" fill="#be185d"/><path d="M13 8h3M13 12h3M13 16h3" stroke="#fde68a" stroke-width="1.5"/></svg>`,
      market: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M4 11 6 5h16l2 6H4Z" fill="#ea580c"/><rect x="6" y="11" width="16" height="12" fill="#fed7aa" stroke="#c2410c" stroke-width="1.5"/><rect x="11" y="15" width="6" height="8" fill="#c2410c"/></svg>`,
      lantern: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><ellipse cx="14" cy="14" rx="7" ry="8" fill="#dc2626" stroke="#f59e0b" stroke-width="1.6"/><path d="M14 6v16M9 10h10M9 18h10" stroke="#fde68a" stroke-width="1.2"/><rect x="11" y="4" width="6" height="2" fill="#f59e0b"/><rect x="11" y="22" width="6" height="2" fill="#f59e0b"/></svg>`,
      shophouse: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><rect x="4" y="9" width="9" height="14" fill="#ea580c"/><rect x="15" y="7" width="9" height="16" fill="#c2410c"/><path d="M6 12h5M6 16h5M17 10h5M17 14h5" stroke="#fff7ed" stroke-width="1.5"/></svg>`,
      sunset: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><circle cx="14" cy="15" r="6" fill="#f97316"/><path d="M3 18h22" stroke="#dc2626" stroke-width="2"/><path d="M4 22c4-1.5 8 1.5 10 0s6-1.5 10 0" stroke="#0284c7" stroke-width="1.8" fill="none"/></svg>`,
      river: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><circle cx="9" cy="10" r="4.5" fill="#16a34a"/><rect x="8.2" y="14" width="1.8" height="6" fill="#7c4a2d"/><path d="M3 22c6-4 14 2 22-3" stroke="#0284c7" stroke-width="2.5" fill="none"/></svg>`,
      highway: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M10 5h8l5 19H5L10 5Z" fill="#334155"/><path d="M14 7v4M14 13v4M14 19v4" stroke="#facc15" stroke-width="2"/></svg>`,
      office: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><rect x="7" y="4" width="14" height="20" rx="1.5" fill="#1e293b" stroke="#ca8a04" stroke-width="1.4"/><path d="M10 8h3M15 8h3M10 12h3M15 12h3M10 16h3M15 16h3" stroke="#fde047" stroke-width="1.6"/></svg>`,
      villa: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 5 4 13h20L14 5Z" fill="#ca8a04"/><rect x="6" y="13" width="16" height="10" fill="#fef3c7" stroke="#a16207" stroke-width="1.4"/><rect x="12" y="17" width="4" height="6" fill="#a16207"/></svg>`,
      park: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><circle cx="10" cy="11" r="5" fill="#15803d"/><circle cx="18" cy="12" r="4.5" fill="#16a34a"/><rect x="9" y="15" width="2" height="7" fill="#7c4a2d"/><rect x="17" y="16" width="2" height="6" fill="#7c4a2d"/><path d="M3 23h22" stroke="#15803d" stroke-width="2"/></svg>`,
      roundabout: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><circle cx="14" cy="14" r="9" fill="none" stroke="#334155" stroke-width="3.2"/><circle cx="14" cy="14" r="3.5" fill="#15803d" stroke="#facc15" stroke-width="1.4"/></svg>`,
      ferry: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M4 17h20l-2.5 5h-15L4 17Z" fill="#0369a1"/><rect x="7" y="10" width="14" height="7" rx="1.5" fill="#e0f2fe" stroke="#0369a1" stroke-width="1.5"/><rect x="12" y="6" width="4" height="4" fill="#d97706"/></svg>`,
      bus: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><rect x="4" y="7" width="20" height="13" rx="3" fill="#1e293b"/><rect x="6" y="9" width="16" height="5" rx="1" fill="#bae6fd"/><circle cx="9" cy="21" r="2.2" fill="#0f172a"/><circle cx="19" cy="21" r="2.2" fill="#0f172a"/></svg>`,
      citybus: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><rect x="4" y="7" width="20" height="13" rx="3" fill="#0284c7"/><rect x="6" y="9" width="16" height="5" rx="1" fill="#e0f2fe"/><circle cx="9" cy="21" r="2.2" fill="#0f172a"/><circle cx="19" cy="21" r="2.2" fill="#0f172a"/></svg>`,
      plane: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 4l2.5 7.5 7.5 2.5v2.2l-7.5-1.2v5l2.8 2v1.6l-5.3-1-5.3 1V22l2.8-2v-5L4 16.2V14l7.5-2.5L14 4Z" fill="#0f172a"/></svg>`,
      water: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 4c5 7 8 10.5 8 14a8 8 0 1 1-16 0c0-3.5 3-7 8-14Z" fill="#0284c7"/></svg>`,
      bolt: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M15 3 6 15h7l-2 10 11-13h-7l0-9Z" fill="#eab308" stroke="#854d0e" stroke-width="1"/></svg>`,
      pemutihan: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><circle cx="14" cy="14" r="10.5" fill="#ecfdf5" stroke="#15803d" stroke-width="1.6"/><path d="M14 5.5l2.3 5.2 5.7.6-4.3 3.7 1.3 5.6L14 17.6 9 20.6l1.3-5.6-4.3-3.7 5.7-.6L14 5.5Z" fill="#d97706"/></svg>`,
      penghitaman: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><circle cx="14" cy="14" r="10.5" fill="#18181b" stroke="#dc2626" stroke-width="1.8"/><path d="M15.5 5 8.5 15h5.2L12.5 23l7-10h-5.2L15.5 5Z" fill="#ef4444" stroke="#fca5a5" stroke-width="0.6"/></svg>`,
      tax: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><circle cx="14" cy="14" r="10" fill="#1e293b" stroke="#d97706" stroke-width="1.8"/><text x="14" y="18.5" text-anchor="middle" fill="#fde68a" font-size="11" font-weight="900">Rp</text></svg>`,
      sabang: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 4v11h8L14 4Z" fill="#f5d68a"/><path d="M13 6L7 15h6V6Z" fill="#bae6fd"/><path d="M4 17h20l-2.5 4.5h-15L4 17Z" fill="#fff"/><path d="M3 24c4-1.5 8 1.5 11 0s7-1.5 11 0" stroke="#7dd3fc" stroke-width="1.8" fill="none"/></svg>`,
      bonus: `<svg viewBox="0 0 28 28" width="${size}" height="${size}"><path d="M14 3l2.9 6 6.6.9-4.8 4.6 1.2 6.5L14 17.8 8.1 21l1.2-6.5L4.5 9.9l6.6-.9L14 3Z" fill="#f59e0b" stroke="#78350f" stroke-width="1.3"/></svg>`,
    };
    return map[art] || map.shophouse;
  }

  const state = {
    ws: null,
    roomCode: null,
    playerId: null,
    token: null,
    game: null,
    previewBoard: null,
    chat: [],
    serverInfo: null,
    capacity: 4,
    // Di layar HP papan datar jauh lebih terbaca; 3D tetap bisa dinyalakan dari toolbar
    camera3D: !window.matchMedia("(max-width: 700px)").matches,
    cam: { rotX: 28, rotZ: -7, zoom: 0.96, panX: 0, panY: 0 },
    soundOn: true,
    selectedTileId: null,
    playersCollapsed: false,
    activityOpen: false,
    activeActTab: "log",
    lastPopupSeq: 0,
    lastParkingSeq: 0,
    lastDiceSeq: 0,
    lastPlacedDiceSeq: -1,
    lastMoveSeq: 0,
    lastChatCount: 0,
    displayedPos: {},
    prevCash: {},
    pendingCashFloats: [],
    hoppingPlayer: null,
    diceAnimating: false,
    tradeTargetId: null,
  };

  const $ = (id) => document.getElementById(id);

  // ---------- Online SFX Audio Assets (0ms AudioBuffer for CORS assets + Pre-warmed HTMLAudio Pool) ----------
  const SFX_URLS = {
    dice: "https://actions.google.com/sounds/v1/cartoon/wood_plank_flicks.ogg",
    step: "https://actions.google.com/sounds/v1/cartoon/pop.ogg",
    card: "https://assets.mixkit.co/active_storage/sfx/2002/2002-preview.mp3",
    gain: "https://assets.mixkit.co/active_storage/sfx/1999/1999-preview.mp3",
    spend: "https://assets.mixkit.co/active_storage/sfx/1993/1993-preview.mp3",
    loss: "https://assets.mixkit.co/active_storage/sfx/2042/2042-preview.mp3",
    bonus: "https://assets.mixkit.co/active_storage/sfx/600/600-preview.mp3",
    sabang: "https://actions.google.com/sounds/v1/transportation/ship_bell.ogg",
    whistle: "https://assets.mixkit.co/active_storage/sfx/615/615-preview.mp3",
    win: "https://assets.mixkit.co/active_storage/sfx/462/462-preview.mp3",
  };

  const SFX_VOLUMES = {
    dice: 0.5,
    step: 0.32,
    card: 0.55,
    gain: 0.45,
    spend: 0.42,
    loss: 0.42,
    bonus: 0.5,
    sabang: 0.5,
    whistle: 0.48,
    win: 0.55,
  };

  // Web Audio buffer cache for CORS-enabled online assets (dice, step, sabang) -> 0ms exact sync!
  let sfxAudioCtx = null;
  const sfxBuffers = {};
  const sfxPool = {};

  function getSfxCtx() {
    try {
      sfxAudioCtx = sfxAudioCtx || new (window.AudioContext || window.webkitAudioContext)();
      if (sfxAudioCtx.state === "suspended") sfxAudioCtx.resume().catch(() => {});
      return sfxAudioCtx;
    } catch {
      return null;
    }
  }

  function preloadOnlineSfx() {
    Object.entries(SFX_URLS).forEach(([key, url]) => {
      // Pre-warm a pool of 3 HTMLAudioElements for instant zero-clone playback
      sfxPool[key] = [0, 1, 2].map(() => {
        const a = new Audio(url);
        a.preload = "auto";
        a.volume = SFX_VOLUMES[key] ?? 0.45;
        return a;
      });
      // For CORS-enabled Google Actions assets, also decode into AudioBuffer for 0ms step/bounce sync
      if (url.includes("actions.google.com")) {
        fetch(url)
          .then((r) => (r.ok ? r.arrayBuffer() : null))
          .then((buf) => {
            if (!buf) return;
            const ctx = getSfxCtx();
            if (ctx) {
              ctx.decodeAudioData(buf, (decoded) => {
                sfxBuffers[key] = decoded;
              }, () => {});
            }
          })
          .catch(() => {});
      }
    });
  }

  const sfxPoolCursor = {};

  function playSfx(name, rate = 1.0) {
    if (!state.soundOn) return;
    // Prefer decoded AudioBuffer for sample-accurate 0ms sync!
    if (sfxBuffers[name]) {
      const ctx = getSfxCtx();
      if (ctx) {
        try {
          const src = ctx.createBufferSource();
          const gain = ctx.createGain();
          src.buffer = sfxBuffers[name];
          src.playbackRate.value = rate;
          gain.gain.value = SFX_VOLUMES[name] ?? 0.45;
          src.connect(gain);
          gain.connect(ctx.destination);
          src.start(0);
          return;
        } catch (_) {}
      }
    }
    const pool = sfxPool[name];
    if (!pool || !pool.length) return;
    try {
      const idx = (sfxPoolCursor[name] || 0) % pool.length;
      sfxPoolCursor[name] = idx + 1;
      const clip = pool[idx];
      clip.volume = SFX_VOLUMES[name] ?? 0.45;
      clip.playbackRate = rate;
      clip.currentTime = 0;
      const p = clip.play();
      if (p && typeof p.catch === "function") p.catch(() => {});
    } catch (_) {}
  }

  const playDiceRattle = () => playSfx("dice", 1.0);
  const playStepTap = (stepIdx = 0) => playSfx("step", 0.96 + (stepIdx % 4) * 0.04);
  const playSabangHorn = () => playSfx("sabang", 1.0);
  const playBonusChime = () => playSfx("bonus", 1.0);
  const playCoinSound = () => playSfx("spend", 1.0);
  const playGainSound = () => playSfx("gain", 1.0);
  const playLossSound = () => playSfx("loss", 1.0);
  const playCardFlip = () => playSfx("card", 1.0);
  const playWhistleSound = () => playSfx("whistle", 1.0);
  const playWinSound = () => playSfx("win", 1.0);

  // ---------- Floating +Rp / -Rp Cash Delta Notifications ----------
  function showCashDeltaPill(playerName, delta, isMe) {
    const area = $("cashDeltaArea");
    if (!area || !delta) return;
    const positive = delta > 0;
    const pill = document.createElement("div");
    pill.className = `cash-delta-pill ${positive ? "plus" : "minus"}`;
    const sign = positive ? "+" : "-";
    const icon = positive ? "💰" : "💸";
    const who = isMe ? "Kas Kamu" : esc(playerName);
    pill.innerHTML = `
      <span>${icon}</span>
      <span>${who}</span>
      <span class="delta-amt">${sign}${formatRp(Math.abs(delta))}</span>`;
    area.appendChild(pill);
    setTimeout(() => pill.remove(), 3000);
  }

  function flushCardCashFloats() {
    if (!state.pendingCashFloats.length) return;
    const batch = state.pendingCashFloats.splice(0);
    batch.forEach(({ playerId, delta }) => {
      const card = document.querySelector(`[data-player-card-id="${playerId}"]`);
      if (!card) return;
      const positive = delta > 0;
      const badge = document.createElement("div");
      badge.className = `card-cash-float ${positive ? "plus" : "minus"}`;
      badge.textContent = `${positive ? "+" : "-"}${formatRp(Math.abs(delta))}`;
      card.appendChild(badge);
      setTimeout(() => badge.remove(), 2500);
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

  function showParkingAmbushBanner(ambush) {
    playWhistleSound();
    const player = state.game?.players[ambush.player_id];
    const pname = player ? player.name : "Pemain";
    const el = document.createElement("div");
    el.className = "toast parkir-toast";
    const feeText =
      ambush.amount > 0
        ? `<strong style="color:#facc15">-${formatRp(ambush.amount)}</strong> ke Tukang Parkir`
        : `<span style="color:#fde68a">Dompet kosong — diikhlaskan dulu!</span>`;
    el.innerHTML = `
      <div style="font-size:1.65rem;line-height:1">🦺</div>
      <div style="font-size:0.79rem;line-height:1.4">
        <div style="font-weight:900;color:#facc15;letter-spacing:0.4px">TUKANG PARKIR MENDADAK • ${esc(ambush.tile_name)}</div>
        <div><strong>${esc(pname)}</strong> bayar ${feeText}</div>
        <div style="color:#d6d3c4;font-style:italic;margin-top:2px">"${esc(ambush.quip)}"</div>
      </div>`;
    $("toastArea").appendChild(el);
    setTimeout(() => el.remove(), 5800);
  }

  function toast(msg, isError = false) {
    const el = document.createElement("div");
    el.className = "toast" + (isError ? " error" : "");
    el.textContent = msg;
    $("toastArea").appendChild(el);
    setTimeout(() => el.remove(), 4000);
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
    if (state.camera3D) {
      slab.style.transform = `translate3d(${panX}px, ${panY}px, 0) scale(${zoom}) rotateX(${rotX}deg) rotateZ(${rotZ}deg)`;
      slab.style.setProperty("--pawn-counter-x", `${-Math.round(rotX * 0.7)}deg`);
      const depth = Math.max(4, Math.round(rotX * 0.42));
      slab.style.boxShadow = `${-Math.round(depth * 0.45)}px ${depth}px 0 #7b5b1e, ${-Math.round(depth * 0.8)}px ${depth + 7}px 0 #45310f, 0 ${depth + 26}px 68px rgba(0,0,0,0.82)`;
    } else {
      slab.style.transform = `translate3d(${panX}px, ${panY}px, 0) scale(${zoom}) rotateX(0deg) rotateZ(0deg)`;
      slab.style.setProperty("--pawn-counter-x", "0deg");
      slab.style.boxShadow = `0 20px 55px rgba(0, 0, 0, 0.68)`;
    }
  }

  function resetCamera(forPlaying = false) {
    if (state.camera3D) {
      state.cam = forPlaying
        ? { rotX: 25, rotZ: -5, zoom: 0.98, panX: 0, panY: 0 }
        : { rotX: 30, rotZ: -8, zoom: 0.94, panX: 0, panY: 0 };
    } else {
      state.cam = { rotX: 0, rotZ: 0, zoom: 0.98, panX: 0, panY: 0 };
    }
    applyCameraTransform();
  }

  const clamp = (val, lo, hi) => Math.max(lo, Math.min(hi, val));

  function setZoom(zoom) {
    state.cam.zoom = clamp(zoom, 0.65, 2.6);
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
          ".floating-toolbar, .hud-top-left, .hud-top-center, .hud-right-players, .property-drawer, .activity-dock, .action-dock, .modal"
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
      panMode = e.button === 2 || e.shiftKey || !state.camera3D;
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

    const endPointer = (e) => {
      touches.delete(e.pointerId);
      const wasPinching = Boolean(pinch);
      if (touches.size < 2) pinch = null;
      if (!dragging && !wasPinching) return;
      dragging = false;
      stage.classList.remove("dragging");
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
        toast("Koneksi terputus. Menyambung ulang...", true);
        setTimeout(() => {
          if (state.roomCode && state.token) {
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
      state.token = msg.token;
      const nameInput = $("inputPlayerName").value.trim() || loadSavedSession()?.name || "Pemain";
      saveSession(msg.room_code, msg.token, nameInput);
      history.replaceState(null, "", `?room=${encodeURIComponent(msg.room_code)}`);
      return;
    }
    if (msg.type === "state") {
      const hadState = Boolean(state.game);
      const wasPlaying = Boolean(state.game && state.game.phase.phase !== "lobby");
      const wasFinished = Boolean(state.game && state.game.phase.phase === "finished");
      const prevPopupSeq = state.lastPopupSeq;
      const prevParkingSeq = state.lastParkingSeq;
      const prevDiceSeq = state.lastDiceSeq;
      const prevMoveSeq = state.lastMoveSeq;

      state.roomCode = msg.room_code;
      state.game = msg.state;
      state.chat = msg.chat || [];

      const isNowPlaying = state.game.phase.phase !== "lobby";
      if (!wasPlaying && isNowPlaying) {
        resetCamera(true);
      }
      if (wasPlaying && !isNowPlaying) {
        // "Main Lagi": room yang sama kembali ke lobby, semua nomor urut event mulai dari nol
        resetGameTracking();
        closePropertyDrawer();
        ["tradeModal", "eventModal", "leaderboardModal", "cardChoiceModal"].forEach(closeModal);
        resetCamera(false);
      }
      if (!wasFinished && state.game.phase.phase === "finished") {
        playWinSound();
        openLeaderboardModal();
      }

      // Sinkronisasi awal (baru masuk / reconnect room): jangan putar ulang animasi lama!
      if (!hadState) {
        cancelAllPawnAnims();
        state.lastDiceSeq = state.game.dice_seq || 0;
        state.lastMoveSeq = state.game.last_move?.seq || 0;
        state.lastPopupSeq = state.game.popup_seq || 0;
        state.lastParkingSeq = state.game.last_parking_ambush?.seq || 0;
        state.lastChatCount = state.chat.length;
        state.game.players.forEach((p) => {
          state.displayedPos[p.id] = p.position;
          state.prevCash[p.id] = p.cash;
        });
        renderAll();
        return;
      }

      // Collect cash deltas (+k / -k) to play AFTER pawn finishes stepping (or immediately if no move)
      const cashEvents = [];
      state.game.players.forEach((p) => {
        const oldCash = state.prevCash[p.id];
        if (isNowPlaying && oldCash !== undefined && p.cash !== oldCash) {
          cashEvents.push({ playerId: p.id, name: p.name, delta: p.cash - oldCash });
        }
        state.prevCash[p.id] = p.cash;
      });

      const triggerCashFeedback = () => {
        if (!cashEvents.length) return;
        let anyGain = false;
        let anySpend = false;
        cashEvents.forEach(({ playerId, name, delta }) => {
          state.pendingCashFloats.push({ playerId, delta });
          showCashDeltaPill(name, delta, playerId === state.playerId);
          if (delta > 0) anyGain = true;
          else anySpend = true;
        });
        flushCardCashFloats();
        if (anyGain) playGainSound();
        else if (anySpend) playCoinSound();
      };

      const hasNewMove = Boolean(state.game.last_move && state.game.last_move.seq !== prevMoveSeq);
      const hasNewPopup = Boolean(state.game.popup_seq && state.game.popup_seq !== prevPopupSeq && state.game.last_popup);
      const hasNewParking = Boolean(state.game.last_parking_ambush && state.game.last_parking_ambush.seq !== prevParkingSeq);

      const popupCopy = hasNewPopup ? state.game.last_popup : null;
      const ambushCopy = hasNewParking ? state.game.last_parking_ambush : null;
      if (hasNewPopup) state.lastPopupSeq = state.game.popup_seq;
      if (hasNewParking) state.lastParkingSeq = state.game.last_parking_ambush.seq;

      const triggerArrivalEffects = () => {
        triggerCashFeedback();
        if (ambushCopy) showParkingAmbushBanner(ambushCopy);
        if (popupCopy) showEventPopup(popupCopy);
      };

      // Trigger Dice Throw Animation on new roll
      if (state.game.dice_seq && state.game.dice_seq !== prevDiceSeq && state.game.last_dice) {
        state.lastDiceSeq = state.game.dice_seq;
        runDiceShakeAnimation(state.game.last_dice[0], state.game.last_dice[1]);
      }

      // Trigger Step-by-Step Pawn Animation ONLY on a genuinely new move,
      // then fire cash SFX / popup / parkir RIGHT WHEN the pawn lands!
      if (hasNewMove) {
        state.lastMoveSeq = state.game.last_move.seq;
        const movingPid = state.game.last_move.player_id;
        state.game.players.forEach((p) => {
          if (p.id !== movingPid && !moveAnims[p.id]) {
            state.displayedPos[p.id] = p.position;
          }
        });
        runPawnStepAnimation(state.game.last_move, triggerArrivalEffects);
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
        triggerArrivalEffects();
      }

      if (state.chat.length > state.lastChatCount && (!state.activityOpen || state.activeActTab !== "chat")) {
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

  async function copyInvite() {
    const url = buildInviteUrl();
    try {
      await navigator.clipboard.writeText(url);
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

  // ---------- Master Render ----------
  function renderAll() {
    const inRoom = Boolean(state.game);
    const isPlaying = inRoom && state.game.phase.phase !== "lobby";

    const app = $("app");
    app.classList.toggle("mode-setup", !isPlaying);
    app.classList.toggle("mode-playing", isPlaying);

    $("landingPanel").classList.toggle("hidden", inRoom);
    $("lobbyPanel").classList.toggle("hidden", !inRoom || isPlaying);
    $("btnLeaveRoom").classList.toggle("hidden", !inRoom);

    // Full-Bleed Gameplay HUD visibility
    $("hudTopLeft").classList.toggle("hidden", !isPlaying);
    $("hudTopCenter").classList.toggle("hidden", !isPlaying);
    $("hudRightPlayers").classList.toggle("hidden", !isPlaying);
    $("activityDock").classList.toggle("hidden", !isPlaying);
    $("actionDock").classList.toggle("hidden", !isPlaying);
    $("btnOpenTrade").classList.toggle("hidden", !isPlaying);

    applyCameraTransform();
    renderBoard();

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
        ? "Minimal 2 orang ya buat mulai — ajak teman atau tambah Bot AI."
        : "Udah siap nih! Klik Mulai Main kapan aja."
      : "Nunggu host mulai main...";

    $("lobbyPlayersList").innerHTML = g.players
      .map((p) => {
        const tags = [];
        if (p.id === g.host_id) tags.push("Host");
        if (p.is_bot) tags.push("Bot AI");
        if (p.id === state.playerId) tags.push("Kamu");
        if (!p.connected) tags.push("📴 Terputus");
        const removeBtn =
          isHost && p.id !== state.playerId
            ? `<button class="btn-danger-sm" data-kick="${p.id}">${p.is_bot ? "Hapus" : "Keluarkan"}</button>`
            : "";
        return `
          <div class="hud-player-card" style="padding:8px 10px">
            <div class="hud-p-top">
              <div class="chess-avatar" style="background:${p.color};width:32px;height:32px">${chessSvg(p.token_id, 17)}</div>
              <div style="flex:1;min-width:0">
                <div class="hud-p-name">${esc(p.name)}</div>
                <div class="muted-xs">${esc(p.token_label)}${tags.length ? " • " + tags.join(", ") : ""}</div>
              </div>
              ${removeBtn}
            </div>
          </div>`;
      })
      .join("");

    $("lobbyPlayersList").querySelectorAll("[data-kick]").forEach((btn) => {
      btn.addEventListener("click", () => kickPlayer(Number(btn.dataset.kick)));
    });

    $("roundLimitLabel").textContent = g.round_limit ? `${g.round_limit} Ronde` : "Sampai Bangkrut";
    document.querySelectorAll("[data-rounds]").forEach((pill) => {
      pill.classList.toggle("active", (Number(pill.dataset.rounds) || null) === (g.round_limit ?? null));
      pill.disabled = !isHost;
    });
  }

  function kickPlayer(pid) {
    const p = state.game?.players[pid];
    if (!p) return;
    const inLobby = state.game.phase.phase === "lobby";
    const question = inLobby
      ? `Keluarkan ${p.name} dari lobby?`
      : `Keluarkan ${p.name}? Kursinya diteruskan Bot dan dia tidak bisa masuk lagi.`;
    if (p.is_bot || confirm(question)) sendAction({ type: "kick_player", player_id: pid });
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
        const sum = g.last_dice[0] + g.last_dice[1];
        const roller =
          g.last_dice_player !== null && g.last_dice_player !== undefined
            ? g.players[g.last_dice_player]?.name
            : "";
        $("centerStatusPill").textContent = `🎲 ${roller ? roller + ": " : ""}${g.last_dice[0]} + ${g.last_dice[1]} = ${sum}${g.last_dice[0] === g.last_dice[1] ? " (Kembar!)" : ""}`;
      } else {
        placeDieStatic($("die1"), 5, -30, -6);
        placeDieStatic($("die2"), 4, 30, 10);
        $("centerStatusPill").textContent = "⛵ Sabang (Kanan Atas) 1.000k • 🎁 Bonus (Kiri Atas)";
      }
    }

    if (g) {
      const pc = $("deckPemutihanCount");
      const hc = $("deckPenghitamanCount");
      if (pc) pc.textContent = String(g.pemutihan_remaining ?? 17);
      if (hc) hc.textContent = String(g.penghitaman_remaining ?? 17);
    }

    const activePlayerPos =
      g && g.phase.phase !== "lobby"
        ? state.displayedPos[g.current_turn] ?? g.players[g.current_turn]?.position
        : -1;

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
      if (st.double_rent_turns > 0) el.classList.add("tile-boosted");
      if (st.broken_road_turns > 0) el.classList.add("tile-broken");
      if (tile.id === activePlayerPos) el.classList.add("active-tile");
      if (tile.id === state.selectedTileId) el.classList.add("selected-tile");
      el.style.gridColumn = String(pos.col);
      el.style.gridRow = String(pos.row);
      el.title = `${tile.name} — Klik untuk Sertifikat`;

      if (tile.kind === "start") {
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-name" style="font-size:0.74rem;color:#14532d">MULAI</div>
            <div style="font-size:1.35rem;line-height:1;color:#16a34a;font-weight:900">←</div>
          </div>
          <div class="corner-banner">+2.000k</div>`;
      } else if (tile.kind === "jail") {
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-name">PENJARA</div>
            <div style="font-size:1.25rem;line-height:1">⛓️</div>
          </div>
          <div class="corner-banner">HANYA LEWAT</div>`;
      } else if (tile.kind === "bonus") {
        const potTxt = g ? formatCompact(g.bonus_pot) : "500k";
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-art">${tileArtSvg("bonus", 24)}</div>
            <div class="tile-name">BONUS</div>
            <div class="corner-sub">Upgrade Gratis</div>
          </div>
          <div class="corner-banner">POT ${potTxt}</div>`;
      } else if (tile.kind === "sabang") {
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-art">${tileArtSvg("sabang", 24)}</div>
            <div class="tile-name">SABANG</div>
            <div class="corner-sub">Pulau Weh</div>
          </div>
          <div class="corner-banner">TIKET 1.000k → BANK</div>`;
      } else {
        let bandHtml = "";
        if (tile.kind === "property") {
          const color = GROUP_COLORS[tile.group] || "#888";
          let buildings = "";
          if (st.houses === 5) {
            buildings = `<span class="hotel-pip" title="Hotel"></span>`;
          } else if (st.houses > 0) {
            buildings = Array.from({ length: st.houses })
              .map(() => `<span class="house-pip" title="Rumah"></span>`)
              .join("");
          }
          bandHtml = `<div class="color-band" style="background:${color}">${buildings}</div>`;
        }

        let barHtml = "";
        if (tile.kind === "property" || tile.kind === "transport" || tile.kind === "utility") {
          barHtml = `<div class="tile-price-bar">${formatCompact(tile.price)}</div>`;
        } else if (tile.kind === "pemutihan") {
          barHtml = `<div class="tile-price-bar accent-pemutihan">POSITIF</div>`;
        } else if (tile.kind === "penghitaman") {
          barHtml = `<div class="tile-price-bar accent-penghitaman">NEGATIF</div>`;
        } else if (tile.kind === "tax") {
          barHtml = `<div class="tile-price-bar accent-red">-${formatCompact(tile.amount)}</div>`;
        }

        el.innerHTML = `
          ${bandHtml}
          <div class="tile-inner">
            <div class="tile-name">${esc(tile.name)}</div>
            <div class="tile-art">${tileArtSvg(tile.art, 20)}</div>
            ${barHtml}
          </div>`;
      }

      if (g && st.owner !== null && st.owner !== undefined) {
        const dot = document.createElement("div");
        dot.className = "owner-dot";
        dot.style.background = g.players[st.owner]?.color || "#333";
        dot.title = `Pemilik: ${g.players[st.owner]?.name || ""}`;
        el.appendChild(dot);
      }

      if (st.double_rent_turns > 0) {
        const tag = document.createElement("div");
        tag.className = "tile-status-tag boost";
        tag.textContent = "2×";
        tag.title = "Harga Tanah Naik: Sewa 2× lipat!";
        el.appendChild(tag);
      } else if (st.broken_road_turns > 0) {
        const tag = document.createElement("div");
        tag.className = "tile-status-tag broken";
        tag.textContent = "🚧";
        tag.title = `Jalan Rusak: Bebas sewa (${st.broken_road_turns} putaran)`;
        el.appendChild(tag);
      }

      if (g && g.phase.phase !== "lobby") {
        const standing = g.players.filter(
          (p) => !p.bankrupt && (state.displayedPos[p.id] ?? p.position) === tile.id
        );
        if (standing.length > 0) {
          const pawns = document.createElement("div");
          pawns.className = "pawns-layer";
          standing.forEach((p) => {
            const pawn = document.createElement("div");
            pawn.className =
              "pawn-3d" +
              (p.id === g.current_turn ? " current-turn-pawn" : "") +
              (state.hoppingPlayer === p.id ? " hopping" : "");
            pawn.style.setProperty("--pawn-color", p.color);
            pawn.innerHTML = `
              <div class="pawn-shadow"></div>
              <div class="pawn-base">
                <div class="pawn-figure">${chessSvg(p.token_id, 15)}</div>
              </div>`;
            pawns.appendChild(pawn);
          });
          el.appendChild(pawns);
        }
      }

      el.addEventListener("click", (e) => {
        if (suppressNextTileClick) return;
        e.stopPropagation();
        openPropertyDrawer(tile.id);
      });
      container.appendChild(el);
    });
  }

  // ---------- Gameplay Floating HUD ----------
  function renderGameplayHud() {
    const g = state.game;
    const cur = g.players[g.current_turn];
    const isMyTurn = g.current_turn === state.playerId;

    $("hudRoomCode").textContent = state.roomCode;
    $("hudRoundPill").textContent = g.round_limit
      ? `Ronde ${g.round_number}/${g.round_limit}`
      : `Ronde ${g.round_number}`;
    $("hudPotAmount").textContent = formatRp(g.bonus_pot);

    // Top-center turn pill
    const ph = g.phase;
    let phaseLabel = "Bermain";
    if (ph.phase === "awaiting_roll") phaseLabel = "Kocok Dadu";
    else if (ph.phase === "awaiting_buy_decision") phaseLabel = "Beli / Lelang";
    else if (ph.phase === "awaiting_card_choice") phaseLabel = "Pilih Target Kartu";
    else if (ph.phase === "awaiting_tax_decision") phaseLabel = "Pemutihan Pajak?";
    else if (ph.phase === "auction") phaseLabel = ph.is_bankruptcy_package ? "Lelang Bank -70%" : "Lelang";
    else if (ph.phase === "debt_resolution") phaseLabel = "Lunasi Utang";
    else if (ph.phase === "awaiting_end_turn") phaseLabel = "Akhiri Giliran";
    else if (ph.phase === "finished") phaseLabel = "Selesai";

    $("hudTurnLabel").textContent =
      ph.phase === "finished"
        ? `🏆 ${g.players[ph.winner_id]?.name} Menang!`
        : isMyTurn
          ? "Giliranmu"
          : `Giliran ${cur.name}`;
    $("hudPhaseChip").textContent = phaseLabel;
    document.title = isMyTurn && ph.phase !== "finished" ? `🔔 Giliranmu! — ${PAGE_TITLE}` : PAGE_TITLE;

    const me = g.players[state.playerId];
    const canAutopilot = Boolean(me && !me.bankrupt && ph.phase !== "finished");
    $("btnAutopilot").classList.toggle("hidden", !canAutopilot);
    $("btnAutopilot").classList.toggle("active", Boolean(me?.autopilot));
    $("hudTurnDot").style.background = isMyTurn ? "#38bdf8" : cur.color;

    // Right Floating Players Panel
    $("hudPlayerCount").textContent = g.players.length;
    $("playersList").innerHTML = g.players
      .map((p) => {
        const ownedTiles = g.board.filter((t) => g.tile_states[t.id].owner === p.id);
        const worth = calcNetWorth(g, p);
        const cls = ["hud-player-card"];
        if (p.id === g.current_turn && !p.bankrupt) cls.push("active-turn");
        if (p.bankrupt) cls.push("bankrupt");

        const badges = [];
        if (p.laps_completed === 0 && !p.bankrupt) badges.push("⏳ Putaran 1");
        if (p.in_jail) badges.push("⛓️ Penjara");
        if (p.tax_waiver_cards > 0) badges.push(`🛡️×${p.tax_waiver_cards} Pajak`);
        if (p.jail_free_cards > 0) badges.push(`🗝️×${p.jail_free_cards} Bebas`);
        if (p.free_upgrades > 0) badges.push(`🎁×${p.free_upgrades} Upgrade`);
        if (p.land_discount_pct > 0) badges.push(`🏷️ Diskon ${p.land_discount_pct}%`);
        if (p.orang_dalam_turns > 0) badges.push("🕶️ Orang Dalam");
        if (p.memuliakan_tamu_active) badges.push("🍽️ Muliakan Tamu");
        if (p.mati_lampu_turns > 0) badges.push("🔌 Mati Lampu");
        if (p.skip_turns > 0) badges.push(`⏭️ Skip×${p.skip_turns}`);
        if (p.is_bot) badges.push("Bot");
        if (!p.connected) badges.push("📴 Terputus");
        if (p.autopilot) badges.push("🤖 Otomatis");
        if (p.bankrupt) badges.push("BANGKRUT");

        const chips = ownedTiles.length
          ? `<div class="hud-p-props">${ownedTiles
              .map((t) => {
                const col = t.group ? GROUP_COLORS[t.group] : t.kind === "transport" ? "#64748b" : "#38bdf8";
                const h = g.tile_states[t.id].houses;
                const hMark = h === 5 ? " 🏨" : h > 0 ? ` 🏠${h}` : "";
                return `<span class="mini-prop-chip" style="border-left-color:${col}" data-inspect-tile="${t.id}">${esc(t.name)}${hMark}</span>`;
              })
              .join("")}</div>`
          : "";

        const tradeBtn =
          p.id !== state.playerId && !p.bankrupt
            ? `<button class="hud-p-trade-icon" data-quick-trade="${p.id}" title="Tawar Trade ke ${esc(p.name)}">⇄</button>`
            : "";

        const canModerate =
          state.playerId === g.host_id &&
          p.id !== state.playerId &&
          !p.is_bot &&
          !p.bankrupt &&
          ph.phase !== "finished";
        const hostBtns = canModerate
          ? `<span class="hud-p-host-btns">${p.autopilot ? "" : `<button class="hud-p-trade-icon" data-afk="${p.id}" title="Pemain AFK: jalankan gilirannya otomatis">🤖</button>`}
             <button class="hud-p-trade-icon" data-kick="${p.id}" title="Keluarkan ${esc(p.name)}">✕</button></span>`
          : "";

        return `
          <div class="${cls.join(" ")}" data-player-card-id="${p.id}">
            <div class="hud-p-top">
              <div class="chess-avatar" style="background:${p.color}">${chessSvg(p.token_id, 20)}</div>
              <div style="flex:1;min-width:0">
                <div class="hud-p-name-row">
                  <span class="hud-p-name">${esc(p.name)}</span>
                  ${p.id === state.playerId ? `<span class="you-tag">KAMU</span>` : ""}
                </div>
                <div class="hud-p-cash">${formatRp(p.cash)}</div>
                <div class="hud-p-sub">
                  <span>Net ${formatCompact(worth)}</span>
                  <span>📍 ${esc(g.board[p.position]?.name || "")}</span>
                </div>
              </div>
              ${tradeBtn}
            </div>
            <div class="hud-p-foot">
              <span class="muted-xs">${badges.join(" • ")}</span>
              ${hostBtns}
            </div>
            ${chips}
          </div>`;
      })
      .join("");

    document.querySelectorAll("[data-inspect-tile]").forEach((el) => {
      el.addEventListener("click", () => openPropertyDrawer(Number(el.dataset.inspectTile)));
    });
    document.querySelectorAll("[data-quick-trade]").forEach((btn) => {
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

    // Pending trades
    const pending = g.trades.filter((t) => t.status === "pending");
    const tp = $("pendingTradesPanel");
    if (pending.length === 0) {
      tp.classList.add("hidden");
    } else {
      tp.classList.remove("hidden");
      $("pendingTradesList").innerHTML = pending
        .map((t) => {
          const from = g.players[t.from_player]?.name || "?";
          const to = g.players[t.to_player]?.name || "?";
          const offerStr = describeTradeSide(t.offer_cash, t.offer_tiles, t.offer_jail_cards);
          const reqStr = describeTradeSide(t.request_cash, t.request_tiles, t.request_jail_cards);
          let actions = "";
          if (t.to_player === state.playerId) {
            actions = `<div class="btn-row">
              <button class="btn-emerald-sm" data-trade-accept="${t.id}">Terima</button>
              <button class="btn-danger-sm" data-trade-reject="${t.id}">Tolak</button>
            </div>`;
          } else if (t.from_player === state.playerId) {
            actions = `<button class="btn-ghost-sm" data-trade-reject="${t.id}">Batalkan</button>`;
          }
          return `
            <div class="trade-card">
              <div><strong>${esc(from)}</strong> → <strong>${esc(to)}</strong></div>
              <div class="muted-xs">Tawar: ${esc(offerStr)}</div>
              <div class="muted-xs">Minta: ${esc(reqStr)}</div>
              ${actions}
            </div>`;
        })
        .join("");

      document.querySelectorAll("[data-trade-accept]").forEach((b) => {
        b.addEventListener("click", () =>
          sendAction({ type: "respond_trade", trade_id: Number(b.dataset.tradeAccept), accept: true })
        );
      });
      document.querySelectorAll("[data-trade-reject]").forEach((b) => {
        b.addEventListener("click", () =>
          sendAction({ type: "respond_trade", trade_id: Number(b.dataset.tradeReject), accept: false })
        );
      });
    }

    // Activity Pill & Logs/Chat
    $("activityCount").textContent = g.logs.length;
    const latest = g.logs[g.logs.length - 1];
    $("activityLatestText").textContent = latest ? latest.text : "Permainan dimulai";
    $("gameLogList").innerHTML = [...g.logs]
      .reverse()
      .map((l) => `<div class="log-item ${esc(l.kind)}">${esc(l.text)}</div>`)
      .join("");
    renderChat();

    // Bottom-Center Action Dock & Card Choice Modal
    renderActionDock();
    renderCardChoiceModal();
    flushCardCashFloats();
  }

  function renderCardChoiceModal() {
    const g = state.game;
    const modal = $("cardChoiceModal");
    if (!g || g.phase.phase !== "awaiting_card_choice" || g.phase.player_id !== state.playerId) {
      modal.classList.add("hidden");
      return;
    }
    const c = g.phase;
    const card = $("cardChoiceCard");
    card.className =
      "modal-card choice-modal-card " +
      (c.deck === "pemutihan" ? "pemutihan-choice" : "penghitaman-choice");

    $("cardChoiceHeader").innerHTML = `
      <span style="font-size:1.7rem">${esc(c.card_icon || "🎴")}</span>
      <div>
        <div class="micro-label" style="color:${c.deck === "pemutihan" ? "#86efac" : "#fca5a5"}">
          DECK ${c.deck === "pemutihan" ? "PEMUTIHAN" : "PENGHITAMAN"}
        </div>
        <h3 style="font-size:1.08rem;color:#fff">${esc(c.card_title)}</h3>
      </div>`;
    $("cardChoicePrompt").textContent = c.prompt;

    const list = $("cardChoiceList");
    list.innerHTML = c.valid_targets
      .map((tid) => {
        if (c.target_kind === "property") {
          const tile = g.board[tid];
          const st = g.tile_states[tid];
          const col = tile.group ? GROUP_COLORS[tile.group] : "#38bdf8";
          const bStr = st.houses === 5 ? "🏨 Hotel" : st.houses > 0 ? `🏠 ×${st.houses}` : "Tanah kosong";
          return `
            <button type="button" class="choice-btn" data-card-target="${tid}" style="border-left:4px solid ${col}">
              <div style="display:flex;align-items:center;gap:9px">
                <span>${tileArtSvg(tile.art, 22)}</span>
                <div>
                  <div style="font-weight:800;font-size:0.88rem">${esc(tile.name)}</div>
                  <div class="muted-xs">${bStr} • Harga ${formatCompact(tile.price || 0)}</div>
                </div>
              </div>
              <span class="gold-label">Pilih →</span>
            </button>`;
        } else {
          const pl = g.players[tid];
          return `
            <button type="button" class="choice-btn" data-card-target="${tid}">
              <div style="display:flex;align-items:center;gap:10px">
                <span class="chess-avatar" style="background:${pl.color};width:30px;height:30px">${chessSvg(pl.token_id, 16)}</span>
                <div>
                  <div style="font-weight:800;font-size:0.88rem">${esc(pl.name)}</div>
                  <div class="muted-xs">Kas ${formatRp(pl.cash)}${pl.in_jail ? " • ⛓️ Di Penjara" : ""}</div>
                </div>
              </div>
              <span class="gold-label">Pilih →</span>
            </button>`;
        }
      })
      .join("");

    list.querySelectorAll("[data-card-target]").forEach((btn) => {
      btn.addEventListener("click", () => {
        sendAction({ type: "resolve_card_choice", target_id: Number(btn.dataset.cardTarget) });
      });
    });

    modal.classList.remove("hidden");
  }

  function renderActionDock() {
    const g = state.game;
    const cur = g.players[g.current_turn];
    const isMyTurn = g.current_turn === state.playerId;
    const left = $("actionDockLeft");
    const right = $("actionDockRight");
    // Dock digambar ulang setiap ada update (misal chat masuk); jangan hapus tawaran yang sedang diketik
    const oldBid = $("bidInput");
    const typedBid = oldBid && document.activeElement === oldBid ? oldBid.value : null;
    left.innerHTML = "";
    right.innerHTML = "";

    const ph = g.phase;
    if (ph.phase === "finished") {
      const w = g.players[ph.winner_id];
      const isHost = state.playerId === g.host_id;
      const why =
        ph.reason === "round_limit"
          ? `Batas ${g.round_limit} ronde tercapai. Kekayaan bersih ${formatRp(calcNetWorth(g, w))}.`
          : "Semua pemain lain telah bangkrut.";
      left.innerHTML = `<div><strong>🏆 ${esc(w.name)} Memenangkan Monopoli Banda Aceh!</strong><div class="muted-xs">${why}${isHost ? "" : " Nunggu host buat main lagi..."}</div></div>`;
      addDockBtn(right, "Keluar", "dock-btn-dark", "", leaveRoom);
      if (isHost) {
        addDockBtn(right, "🔁 Main Lagi", "dock-btn-gold", "", () => sendAction({ type: "rematch" }));
      }
      return;
    }

    if (ph.phase === "awaiting_roll") {
      const lapHint =
        cur.laps_completed === 0
          ? " • Putaran 1: keliling dulu sampai gajian ya"
          : cur.free_upgrades > 0
            ? ` • 🎁 Ada ${cur.free_upgrades}× Upgrade Gratis`
            : "";
      left.innerHTML = `
        <div>
          <div style="font-weight:700;font-size:0.95rem">
            ${isMyTurn ? (cur.in_jail ? "⛓️ Lagi di Penjara nih." : g.pending_extra_roll ? "🎲 Dadu kembar! Lempar lagi!" : "Giliranmu nih! Lempar dadu dulu.") : `Nunggu ${esc(cur.name)} lempar dadu...`}
          </div>
          <div class="muted-xs">Di ${esc(g.board[cur.position].name)}${lapHint}</div>
        </div>`;
      if (isMyTurn) {
        if (cur.in_jail) {
          addDockBtn(
            right,
            "Tebus 500k",
            "dock-btn-dark",
            "",
            () => sendAction({ type: "pay_jail_bail" }),
            cur.cash < 500_000
          );
          if (cur.jail_free_cards > 0) {
            addDockBtn(right, "Kartu Bebas", "dock-btn-dark", "", () =>
              sendAction({ type: "use_jail_card" })
            );
          }
        }
        addDockBtn(right, "🎲 Lempar Dadu", "dock-btn-gold", "R", () =>
          sendAction({ type: "roll_dice" })
        );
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
      const swatch = tile.group ? GROUP_COLORS[tile.group] : "#38bdf8";
      const setCount = tile.group
        ? `${GROUP_TILES[tile.group].filter((tid) => g.tile_states[tid].owner === cur.id).length} dari ${GROUP_TILES[tile.group].length}`
        : tile.subtitle;
      const discBadge = disc > 0 ? `<span class="discount-pill" style="background:#15803d">DISKON ${disc}%</span>` : "";

      left.innerHTML = `
        <div style="width:6px;height:40px;border-radius:4px;background:${swatch};flex-shrink:0"></div>
        <div>
          <div style="font-weight:800;font-size:0.92rem">${discBadge}${esc(tile.name)} <span class="prop-status-pill">${esc(setCount)}</span></div>
          <div class="muted-xs">Harga: <strong>${formatRp(price)}</strong>${baseRent ? ` • Sewa: ${formatRp(baseRent)}` : ""} • Sisa Kas: <strong>${formatRp(after)}</strong></div>
        </div>`;
      if (isMyTurn) {
        addDockBtn(right, "🔨 Lelang", "dock-btn-dark", "A", () =>
          sendAction({ type: "start_auction" })
        );
        addDockBtn(
          right,
          `🛍️ Beli ${formatCompact(price)}`,
          "dock-btn-gold",
          "B",
          () => {
            playCoinSound();
            sendAction({ type: "buy_property" });
          },
          cur.cash < price
        );
      }
      return;
    }

    if (ph.phase === "awaiting_tax_decision") {
      const targetP = g.players[ph.player_id];
      const isTarget = ph.player_id === state.playerId;
      left.innerHTML = `
        <div>
          <div style="font-weight:800;font-size:0.9rem">🛡️ ${esc(targetP.name)} Kena ${esc(ph.reason)} (${formatRp(ph.amount)})</div>
          <div class="muted-xs">Kamu punya Kartu Pemutihan Pajak! Pakai untuk membatalkan pajak ini?</div>
        </div>`;
      if (isTarget) {
        addDockBtn(right, `Bayar ${formatCompact(ph.amount)}`, "dock-btn-dark", "", () =>
          sendAction({ type: "respond_tax", use_waiver: false })
        );
        addDockBtn(right, "🛡️ Pakai Pemutihan Pajak", "dock-btn-gold", "", () =>
          sendAction({ type: "respond_tax", use_waiver: true })
        );
      }
      return;
    }

    if (ph.phase === "awaiting_card_choice") {
      const targetP = g.players[ph.player_id];
      const isTarget = ph.player_id === state.playerId;
      left.innerHTML = `
        <div>
          <div style="font-weight:800;font-size:0.9rem">${esc(ph.card_icon || "🎴")} ${esc(ph.card_title)} — ${esc(targetP.name)}</div>
          <div class="muted-xs">${esc(ph.prompt)}</div>
        </div>`;
      if (isTarget) {
        addDockBtn(right, "Pilih Target", "dock-btn-gold", "", () => renderCardChoiceModal());
      }
      return;
    }

    if (ph.phase === "auction") {
      const activeId = ph.bidders[ph.active_bidder_idx];
      const activeP = g.players[activeId];
      const leader =
        ph.highest_bidder !== null && ph.highest_bidder !== undefined
          ? g.players[ph.highest_bidder].name
          : "Belum ada";
      const minBid =
        ph.highest_bidder !== null && ph.highest_bidder !== undefined
          ? ph.current_bid + 100_000
          : ph.starting_bid;
      const tileNames = ph.tile_ids.map((tid) => g.board[tid]?.name || `#${tid}`).join(", ");
      const pkgBadge = ph.is_bankruptcy_package
        ? `<span class="discount-pill">DISKON 70%</span>`
        : "";

      left.innerHTML = `
        <div>
          <div style="font-weight:800;font-size:0.88rem">${pkgBadge}🔨 ${esc(ph.label)}</div>
          <div class="muted-xs">Isi: ${esc(tileNames)} • Tertinggi: <strong style="color:#f5d68a">${formatRp(ph.current_bid)}</strong> (${esc(leader)}) • Giliran: <strong>${esc(activeP?.name || "-")}</strong></div>
        </div>`;

      if (activeId === state.playerId) {
        const me = g.players[state.playerId];
        const minBidK = Math.max(100, Math.round(minBid / 1000));
        const wrap = document.createElement("div");
        wrap.className = "dock-bid-wrap";
        const inp = document.createElement("input");
        inp.id = "bidInput";
        inp.type = "number";
        inp.className = "dock-auction-input";
        inp.min = String(minBidK);
        inp.step = "100";
        inp.value = String(minBidK);
        const suf = document.createElement("span");
        suf.textContent = "k";
        wrap.appendChild(inp);
        wrap.appendChild(suf);
        right.appendChild(wrap);

        if (typedBid !== null) {
          inp.value = typedBid;
          inp.focus();
        }

        addDockBtn(
          right,
          "Tawar",
          "dock-btn-gold",
          "",
          () => sendAction({ type: "place_bid", amount: Math.round(Number(inp.value) * 1000) }),
          me.cash < minBid
        );
        addDockBtn(right, "Mundur", "dock-btn-dark", "", () =>
          sendAction({ type: "pass_auction" })
        );
      }
      return;
    }

    if (ph.phase === "debt_resolution") {
      const debtor = g.players[ph.debtor_id];
      const isDebtor = ph.debtor_id === state.playerId;
      left.innerHTML = `
        <div>
          <div style="font-weight:800;font-size:0.9rem;color:#fca5a5">⚠️ ${esc(debtor.name)} Wajib Lunasi Utang</div>
          <div class="muted-xs">${esc(ph.reason)} — Butuh <strong>${formatRp(ph.amount)}</strong> (Kas: ${formatRp(debtor.cash)}). Jual bangunan, gadai, atau trade.</div>
        </div>`;
      if (isDebtor) {
        addDockBtn(
          right,
          `Bayar ${formatCompact(ph.amount)}`,
          "dock-btn-gold",
          "",
          () => {
            playCoinSound();
            sendAction({ type: "pay_debt" });
          },
          debtor.cash < ph.amount
        );
        addDockBtn(right, "Bangkrut", "btn-danger-sm", "", () => {
          if (confirm("Yakin menyatakan bangkrut? Semua asetmu akan disita Bank dan dilelang paket sebaris diskon 70%.")) {
            sendAction({ type: "declare_bankruptcy" });
          }
        });
      }
      return;
    }

    if (ph.phase === "awaiting_end_turn") {
      const d = g.last_dice;
      const sum = d ? d[0] + d[1] : "";
      left.innerHTML = `
        <div>
          <div style="font-weight:700;font-size:0.94rem">${d ? `🎲 ${d[0]} + ${d[1]} = ${sum} • ` : ""}${esc(cur.name)} sampai di ${esc(g.board[cur.position].name)}</div>
          <div class="muted-xs">Mau bangun rumah atau gadai dulu? Klik petaknya, atau langsung lanjut.</div>
        </div>`;
      if (isMyTurn) {
        addDockBtn(right, "Lanjut Giliran →", "dock-btn-gold", "E", () =>
          sendAction({ type: "end_turn" })
        );
      }
    }
  }

  function addDockBtn(parent, label, cls, kbd, onClick, disabled = false) {
    const b = document.createElement("button");
    b.className = cls;
    b.disabled = disabled;
    b.innerHTML = `<span>${label}</span>${kbd ? `<span class="kbd-badge">${kbd}</span>` : ""}`;
    b.addEventListener("click", onClick);
    parent.appendChild(b);
  }

  function renderChat() {
    const box = $("chatMessages");
    if (state.chat.length === 0) {
      box.innerHTML = `<div class="muted-xs" style="padding:10px">Belum ada obrolan nih, sapa temanmu dulu!</div>`;
      return;
    }
    box.innerHTML = state.chat
      .map(
        (m) =>
          `<div class="chat-item"><strong style="color:${esc(m.color)}">${esc(m.sender)}:</strong> ${esc(m.text)}</div>`
      )
      .join("");
    box.scrollTop = box.scrollHeight;
  }

  // ---------- Left Slide-Over Property Card Drawer (Screenshots #2 & #5) ----------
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

    let headerBg = "#14382f";
    if (tile.kind === "property") headerBg = GROUP_COLORS[tile.group] || "#14382f";
    else if (tile.kind === "sabang") headerBg = "linear-gradient(90deg, #074652, #0e6f80)";
    else if (tile.kind === "bonus") headerBg = "linear-gradient(90deg, #b45309, #d97706)";

    const statusLabel =
      tile.kind === "sabang"
        ? "Tiket Wajib ke Bank"
        : tile.kind === "bonus"
          ? "Sudut Bonus"
          : owner
            ? st.mortgaged
              ? "Digadai"
              : owner.id === state.playerId
                ? "Milikmu"
                : `Milik ${owner.name}`
            : tile.price
              ? "Tersedia"
              : "Petak Khusus";

    let statsHtml = "";
    let buildingHtml = "";
    let warningHtml = "";
    let tableHtml = "";

    if (tile.kind === "property") {
      const grpTiles = GROUP_TILES[tile.group] || [];
      const ownedInGroup = g
        ? grpTiles.filter((tid) => g.tile_states[tid].owner === (owner ? owner.id : state.playerId)).length
        : 0;
      const ownsFull = isOwner && ownedInGroup === grpTiles.length;
      const hasFreeTicket = Boolean(me && me.free_upgrades > 0);

      statsHtml = `
        <div class="prop-stat-grid">
          <div class="prop-stat-box"><div class="micro-label">HARGA</div><div class="prop-stat-val">${formatRp(tile.price)}</div></div>
          <div class="prop-stat-box"><div class="micro-label">SEWA DASAR</div><div class="prop-stat-val">${formatRp(tile.rents[0])}</div></div>
          <div class="prop-stat-box"><div class="micro-label">BIAYA RUMAH</div><div class="prop-stat-val">${formatRp(tile.house_cost)}</div></div>
          <div class="prop-stat-box"><div class="micro-label">NILAI GADAI</div><div class="prop-stat-val">${formatRp(tile.mortgage)}</div></div>
          <div class="prop-stat-box"><div class="micro-label">SET WARNA</div><div class="prop-stat-val">${ownedInGroup} dari ${grpTiles.length}</div></div>
          <div class="prop-stat-box"><div class="micro-label">PEMILIK</div><div class="prop-stat-val" style="font-size:0.84rem">${owner ? esc(owner.name) : "Bank"}</div></div>
        </div>`;

      const slots = [1, 2, 3, 4, 5]
        .map((n) => {
          if (st.houses === 5 && n === 5) return `<span class="b-slot filled-hotel" title="Hotel">🏨</span>`;
          if (st.houses < 5 && n <= st.houses) return `<span class="b-slot filled-house" title="Rumah">🏠</span>`;
          return `<span class="b-slot"></span>`;
        })
        .join("");
      const bLabel = st.houses === 5 ? "1 Hotel" : st.houses > 0 ? `${st.houses} Rumah` : "Belum ada bangunan";
      buildingHtml = `<div class="building-slots">${slots}<span class="muted-xs" style="margin-left:4px">${bLabel}</span></div>`;

      tableHtml = `
        <table class="deed-table">
          <tr><td>Sewa Monopoli (0 Rumah)</td><td>${formatRp(tile.rents[0] * 2)}</td></tr>
          <tr><td>1 Rumah / 2 Rumah</td><td>${formatRp(tile.rents[1])} / ${formatRp(tile.rents[2])}</td></tr>
          <tr><td>3 Rumah / 4 Rumah</td><td>${formatRp(tile.rents[3])} / ${formatRp(tile.rents[4])}</td></tr>
          <tr><td>1 Hotel</td><td>${formatRp(tile.rents[5])}</td></tr>
        </table>`;

      if (isOwner) {
        if (me?.in_jail) {
          warningHtml = `<div class="drawer-warning">⚠️ Tidak bisa membangun rumah/hotel saat sedang berada di Penjara.</div>`;
        } else if (!ownsFull) {
          warningHtml = `<div class="drawer-warning">⚠️ Kamu harus memiliki seluruh kawasan 1 warna yang sama sebelum membangun rumah.</div>`;
        } else if (hasFreeTicket) {
          warningHtml = `<div class="sabang-mini-note" style="padding:7px 9px">🎁 Kamu punya <strong>${me.free_upgrades}× Tiket Upgrade GRATIS</strong> dari Petak Bonus!</div>`;
        }
      }
    } else if (tile.kind === "transport") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Harga Beli</td><td>${formatRp(tile.price)}</td></tr>
          <tr><td>1 / 2 Transportasi</td><td>250k / 500k</td></tr>
          <tr><td>3 / 4 Transportasi</td><td>1.000k / 2.000k</td></tr>
          <tr><td>Nilai Gadai</td><td>${formatRp(tile.mortgage)}</td></tr>
        </table>`;
    } else if (tile.kind === "utility") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Harga Beli</td><td>${formatRp(tile.price)}</td></tr>
          <tr><td>1 Utilitas</td><td>4× dadu × 10k</td></tr>
          <tr><td>2 Utilitas (PDAM + PLN)</td><td>10× dadu × 10k</td></tr>
          <tr><td>Nilai Gadai</td><td>${formatRp(tile.mortgage)}</td></tr>
        </table>`;
    } else if (tile.kind === "sabang") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Status Wilayah</td><td>Wisata Publik (Tidak Dijual)</td></tr>
          <tr><td>Tiket Kapal Wajib</td><td>${formatRp(tile.ferry_ticket)} → Bank</td></tr>
          <tr><td>Kontribusi Pot</td><td>Masuk ke Pot Petak Bonus</td></tr>
        </table>`;
    } else if (tile.kind === "bonus") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Isi Pot Saat Ini</td><td>${formatRp(g ? g.bonus_pot : 500_000)}</td></tr>
          <tr><td>Bonus Tambahan</td><td>+1× Upgrade Gratis (jika punya 1 set)</td></tr>
        </table>`;
    }

    $("propertyDrawerContent").innerHTML = `
      <div class="prop-drawer-header" style="background:${headerBg}">
        <span class="micro-label" style="color:rgba(255,255,255,0.92)">${esc(tile.subtitle)}</span>
        <button class="modal-close-inline" id="btnCloseDrawer" aria-label="Tutup">✕</button>
      </div>
      <div class="prop-drawer-body">
        <div class="prop-drawer-title-row">
          <div class="prop-art-badge">${tileArtSvg(tile.art, 28)}</div>
          <div>
            <div style="font-size:1.1rem;font-weight:800;color:#fff">${esc(tile.name)}</div>
            <div class="muted-xs">Banda Aceh <span class="prop-status-pill">${esc(statusLabel)}</span></div>
          </div>
        </div>
        <div class="muted-xs" style="line-height:1.45">${esc(tile.description)}</div>
        ${statsHtml}
        ${buildingHtml}
        <div id="drawerActions" class="dark-list"></div>
        ${warningHtml}
        ${tableHtml}
        ${g ? `<div class="muted-xs" style="display:flex;justify-content:space-between;padding-top:4px"><span>Stok Bank</span><span>🏠 ${g.houses_remaining} Rumah • 🏨 ${g.hotels_remaining} Hotel</span></div>` : ""}
      </div>`;

    $("btnCloseDrawer").addEventListener("click", closePropertyDrawer);

    if (isOwner) {
      const box = $("drawerActions");
      if (tile.kind === "property") {
        const free = me && me.free_upgrades > 0;
        const label = free
          ? st.houses === 4
            ? "🎁 Bangun Hotel GRATIS"
            : "🎁 Bangun Rumah GRATIS"
          : st.houses === 4
            ? `🏨 Bangun Hotel (${formatCompact(tile.house_cost)})`
            : `🔨 Bangun Rumah (${formatCompact(tile.house_cost)})`;
        const bBtn = document.createElement("button");
        bBtn.className = "btn-gold-hero";
        bBtn.style.padding = "10px 12px";
        bBtn.textContent = label;
        bBtn.disabled = st.houses >= 5 || st.mortgaged || Boolean(me?.in_jail);
        bBtn.addEventListener("click", () => sendAction({ type: "build_house", tile_id: tileId }));
        box.appendChild(bBtn);

        if (st.houses > 0) {
          const sBtn = document.createElement("button");
          sBtn.className = "btn-ghost-sm";
          sBtn.textContent = `Jual 1 Bangunan (+${formatCompact(tile.house_cost / 2)})`;
          sBtn.addEventListener("click", () => sendAction({ type: "sell_house", tile_id: tileId }));
          box.appendChild(sBtn);
        }
      }
      if (!st.mortgaged) {
        const mBtn = document.createElement("button");
        mBtn.className = "btn-dark-hero btn-sm-h";
        mBtn.textContent = `🏛️ Gadai (+${formatCompact(tile.mortgage)})`;
        mBtn.addEventListener("click", () => sendAction({ type: "mortgage", tile_id: tileId }));
        box.appendChild(mBtn);
      } else {
        const rawUn = tile.mortgage + Math.floor(tile.mortgage / 10);
        const uCost = Math.floor((rawUn + 5000) / 10000) * 10000;
        const uBtn = document.createElement("button");
        uBtn.className = "btn-emerald-sm";
        uBtn.textContent = `Tebus Gadai (${formatCompact(uCost)})`;
        uBtn.addEventListener("click", () => sendAction({ type: "unmortgage", tile_id: tileId }));
        box.appendChild(uBtn);
      }
    } else if (isPlaying && owner && owner.id !== state.playerId && !owner.bankrupt) {
      const tBtn = document.createElement("button");
      tBtn.className = "btn-gold-sm";
      tBtn.textContent = `⇄ Tawar Trade ke ${owner.name}`;
      tBtn.addEventListener("click", () => openTradeModal(owner.id, tileId));
      $("drawerActions").appendChild(tBtn);
    }
  }

  // ---------- Trade Modal (Screenshot #3 Style) ----------
  function openTradeModal(preselectTargetId = null, preselectRequestTile = null) {
    const g = state.game;
    if (!g) return;
    const targets = g.players.filter((p) => !p.bankrupt && p.id !== state.playerId);
    if (targets.length === 0) {
      toast("Tidak ada pemain aktif lain untuk diajak trade.", true);
      return;
    }
    state.tradeTargetId =
      preselectTargetId !== null && targets.some((t) => t.id === preselectTargetId)
        ? preselectTargetId
        : targets[0].id;

    $("tradeOfferCash").value = "0";
    $("tradeRequestCash").value = "0";
    $("tradeOfferJail").value = "0";
    $("tradeRequestJail").value = "0";

    const renderTargets = () => {
      $("tradeTargetPills").innerHTML = targets
        .map(
          (p) => `
          <button type="button" class="target-pill${p.id === state.tradeTargetId ? " active" : ""}" data-trade-target="${p.id}">
            <span class="chess-avatar" style="background:${p.color};width:22px;height:22px">${chessSvg(p.token_id, 13)}</span>
            <span>${esc(p.name)}</span>
          </button>`
        )
        .join("");

      document.querySelectorAll("[data-trade-target]").forEach((b) => {
        b.addEventListener("click", () => {
          state.tradeTargetId = Number(b.dataset.tradeTarget);
          renderTargets();
          renderPickers(null);
        });
      });

      const targetObj = g.players[state.tradeTargetId];
      $("tradeTargetColLabel").textContent = `${(targetObj?.name || "LAWAN").toUpperCase()} BERI`;
    };

    const renderPickers = (autoTileId) => {
      renderTileCheckboxList("tradeOfferTiles", state.playerId, null);
      renderTileCheckboxList("tradeRequestTiles", state.tradeTargetId, autoTileId);
    };

    renderTargets();
    renderPickers(preselectRequestTile);
    $("tradeModal").classList.remove("hidden");
  }

  function renderTileCheckboxList(elId, ownerId, autoCheckId) {
    const g = state.game;
    const owned = g.board.filter((t) => g.tile_states[t.id].owner === ownerId);
    const box = $(elId);
    if (owned.length === 0) {
      box.innerHTML = `<div class="muted-xs" style="padding:4px 0">Belum memiliki properti.</div>`;
      return;
    }
    box.innerHTML = owned
      .map((t) => {
        const st = g.tile_states[t.id];
        const col = t.group ? GROUP_COLORS[t.group] : "#64748b";
        const checked = autoCheckId === t.id ? "checked" : "";
        return `
          <label class="trade-tile-opt" style="border-left:3px solid ${col}">
            <input type="checkbox" value="${t.id}" ${checked} />
            <span>${esc(t.name)}${st.mortgaged ? " (Gadai)" : ""}</span>
          </label>`;
      })
      .join("");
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

  // ---------- Animated 3D Flip Card / Sabang / Bonus Popup ----------
  let popupTimer = null;

  function showEventPopup(popup) {
    // Popup milik pemain lain menutup sendiri supaya tidak perlu diklik di setiap giliran orang
    clearTimeout(popupTimer);
    if (popup.player_id !== state.playerId) {
      popupTimer = setTimeout(() => closeModal("eventModal"), AUTO_CLOSE_POPUP_MS);
    }
    const card = $("eventModalCard");
    card.className = "event-flip-card";
    const player = state.game?.players[popup.player_id];
    const pname = player ? player.name : "Pemain";

    if (popup.event === "sabang_ferry") {
      playSabangHorn();
      card.classList.add("sabang-event");
      $("eventModalBody").innerHTML = `
        <div class="event-big-icon">⛵</div>
        <div class="micro-label" style="text-align:center;color:#7dd3fc">Sudut Kanan Atas • Pulau Weh</div>
        <h3 style="text-align:center;font-family:'Fredoka',sans-serif;color:#f5d68a;margin:8px 0;font-size:1.3rem">Berlayar ke Sabang!</h3>
        <p style="text-align:center;line-height:1.6;font-size:0.9rem">
          <strong>${esc(pname)}</strong> bayar tiket kapal <strong>${formatRp(popup.amount)}</strong> ke Bank. Uangnya langsung masuk ke Pot Bonus!
        </p>`;
      $("eventModal").classList.remove("hidden");
    } else if (popup.event === "bonus_corner") {
      playBonusChime();
      card.classList.add("bonus-event");
      $("eventModalBody").innerHTML = `
        <div class="event-big-icon">🎁</div>
        <div class="micro-label" style="text-align:center;color:#f5d68a">Sudut Kiri Atas • Petak Bonus</div>
        <h3 style="text-align:center;font-family:'Fredoka',sans-serif;color:#fff;margin:8px 0;font-size:1.3rem">Rezeki Banda Aceh!</h3>
        <p style="text-align:center;line-height:1.6;font-size:0.9rem">
          <strong>${esc(pname)}</strong> dapat Pot Bonus <strong style="color:#f5d68a">${formatRp(popup.amount)}</strong>!
          ${popup.got_free_upgrade ? "<br/>✨ Plus <strong>1× Upgrade Gratis</strong> buat set warnamu!" : "<br/>Kumpulin 1 set warna biar lain kali dapat bonus Upgrade Gratis!"}
        </p>`;
      $("eventModal").classList.remove("hidden");
    } else if (popup.event === "card") {
      playCardFlip();
      const isPemutihan = popup.deck === "pemutihan";
      if (!isPemutihan) {
        setTimeout(() => playLossSound(), 220);
      }
      card.classList.add(isPemutihan ? "pemutihan-event" : "penghitaman-event");
      const deckEl = $(isPemutihan ? "deckPemutihanEl" : "deckPenghitamanEl");
      if (deckEl) {
        deckEl.classList.remove("deck-pulse");
        void deckEl.offsetWidth;
        deckEl.classList.add("deck-pulse");
      }
      const badgeColor = isPemutihan ? "#86efac" : "#fca5a5";
      $("eventModalBody").innerHTML = `
        <div class="event-big-icon">${esc(popup.icon || (isPemutihan ? "✦" : "⚡"))}</div>
        <div class="micro-label" style="text-align:center;color:${badgeColor}">Deck ${isPemutihan ? "Pemutihan (Positif)" : "Penghitaman (Negatif)"} • ${esc(pname)}</div>
        <h3 style="text-align:center;font-family:'Fredoka',sans-serif;margin:8px 0;color:${isPemutihan ? "#f5d68a" : "#fecaca"};font-size:1.28rem">${esc(popup.title)}</h3>
        <p style="text-align:center;line-height:1.6;font-size:0.9rem;color:#e5eeec">${esc(popup.text)}</p>
        ${popup.result_note ? `<div class="event-result-pill">${esc(popup.result_note)}</div>` : ""}`;
      $("eventModal").classList.remove("hidden");
    }
  }

  function openLeaderboardModal() {
    const body = $("leaderboardBody");
    if (!state.game) {
      body.innerHTML = `<div class="muted-xs">Buat atau gabung room terlebih dahulu untuk melihat peringkat kekayaan pemain.</div>`;
    } else {
      const g = state.game;
      const sorted = [...g.players].sort((a, b) => calcNetWorth(g, b) - calcNetWorth(g, a));
      body.innerHTML = sorted
        .map(
          (p, i) => `
          <div class="hud-player-card" style="padding:9px 11px">
            <div class="hud-p-top">
              <strong class="gold-inline">#${i + 1}</strong>
              <div class="chess-avatar" style="background:${p.color};width:32px;height:32px">${chessSvg(p.token_id, 17)}</div>
              <div style="flex:1">
                <div class="hud-p-name">${esc(p.name)}</div>
                <div class="muted-xs">Kas: ${formatRp(p.cash)}</div>
              </div>
              <div class="gold-label">${formatRp(calcNetWorth(g, p))}</div>
            </div>
          </div>`
        )
        .join("");
    }
    $("leaderboardModal").classList.remove("hidden");
  }

  function closeModal(id) {
    $(id).classList.add("hidden");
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
    state.pendingCashFloats = [];
    state.lastPopupSeq = 0;
    state.lastParkingSeq = 0;
    state.lastDiceSeq = 0;
    state.lastPlacedDiceSeq = -1;
    state.lastMoveSeq = 0;
    document.title = PAGE_TITLE;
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
    state.token = null;
    state.game = null;
    state.chat = [];
    state.lastChatCount = 0;
    closePropertyDrawer();
    ["tradeModal", "eventModal", "leaderboardModal", "cardChoiceModal"].forEach(closeModal);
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
      if (e.target.closest("input, textarea, select")) return;
      if (e.key === "Escape") {
        closePropertyDrawer();
        ["tradeModal", "eventModal", "rulesModal", "leaderboardModal"].forEach(closeModal);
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
    preloadOnlineSfx();
    $("landingAvatar").innerHTML = chessSvg("king", 22);
    setupCodeBoxes();
    setupInteractiveCamera();
    setupKeyboardShortcuts();
    resetCamera(false);
    $("btnToggle3D").classList.toggle("active", state.camera3D);

    fetch("/api/board")
      .then((r) => r.json())
      .then((tiles) => {
        state.previewBoard = tiles;
        renderAll();
      })
      .catch(() => {});

    fetch("/api/info")
      .then((r) => r.json())
      .then((info) => {
        state.serverInfo = info;
        $("lanHintBox").innerHTML =
          `🌐 Alamat buat teman: <strong style="color:#f5d68a">${esc(shareBaseUrl())}</strong>`;
        if (state.game) renderAll();
      })
      .catch(() => {});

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

    document.querySelectorAll("[data-rounds]").forEach((pill) => {
      pill.addEventListener("click", () =>
        sendAction({ type: "set_round_limit", rounds: Number(pill.dataset.rounds) || null })
      );
    });

    document.querySelectorAll("[data-cap]").forEach((pill) => {
      pill.addEventListener("click", () => {
        state.capacity = Number(pill.dataset.cap);
        document.querySelectorAll("[data-cap]").forEach((p) => p.classList.remove("active"));
        pill.classList.add("active");
        $("capacityLabel").textContent = `${state.capacity} Pemain`;
        $("btnCreateLabel").textContent = `Buat Room (${state.capacity} Pemain)`;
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
        toast("Masukkan kode room 5 huruf terlebih dahulu.", true);
        document.querySelector(".code-box")?.focus();
        return;
      }
      sendAction({ type: "join_room", room_code: code, name, token: null });
    });

    $("btnReconnect").addEventListener("click", reconnectSaved);

    $("btnAddBot").addEventListener("click", () => sendAction({ type: "add_bot", name: null }));
    $("btnStartGame").addEventListener("click", () => sendAction({ type: "start_game" }));
    $("btnCopyInviteLobby").addEventListener("click", copyInvite);
    $("hudRoomPill").addEventListener("click", copyInvite);

    const confirmLeave = () => {
      const running = state.game && !["lobby", "finished"].includes(state.game.phase.phase);
      const question = running
        ? "Keluar permanen? Kursimu diteruskan Bot dan kamu tidak bisa masuk lagi.\n\nKalau cuma mau pergi sebentar, pakai tombol 🤖 Otomatis."
        : "Keluar dari room saat ini?";
      if (confirm(question)) leaveRoom();
    };
    $("btnLeaveRoom").addEventListener("click", confirmLeave);
    $("btnLeaveLobby").addEventListener("click", confirmLeave);

    $("btnResetCam").addEventListener("click", () => {
      resetCamera(Boolean(state.game && state.game.phase.phase !== "lobby"));
      toast("Sudut kamera 3D direset.");
    });

    $("btnToggle3D").addEventListener("click", () => {
      state.camera3D = !state.camera3D;
      $("btnToggle3D").classList.toggle("active", state.camera3D);
      resetCamera(Boolean(state.game && state.game.phase.phase !== "lobby"));
      toast(state.camera3D ? "Kamera: 3D Meja (bisa digeser)" : "Kamera: 2D Datar");
    });

    $("btnSoundToggle").addEventListener("click", () => {
      state.soundOn = !state.soundOn;
      $("btnSoundToggle").classList.toggle("active", state.soundOn);
      $("soundIconOn").classList.toggle("hidden", !state.soundOn);
      $("soundIconOff").classList.toggle("hidden", state.soundOn);
    });

    $("btnAutopilot").addEventListener("click", () => {
      const me = state.game?.players[state.playerId];
      if (!me) return;
      sendAction({ type: "set_autopilot", player_id: me.id, enabled: !me.autopilot });
      toast(me.autopilot ? "Kamu main sendiri lagi." : "🤖 Giliranmu dijalankan otomatis dulu ya.");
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

    // Right players collapse toggle
    $("btnTogglePlayersPanel").addEventListener("click", () => {
      state.playersCollapsed = !state.playersCollapsed;
      $("hudPlayersBody").classList.toggle("hidden", state.playersCollapsed);
      $("app").classList.toggle("players-collapsed", state.playersCollapsed);
      $("btnTogglePlayersPanel").textContent = state.playersCollapsed ? "‹" : "›";
    });

    // Bottom-left activity drawer toggle
    $("activityToggleBtn").addEventListener("click", () => {
      state.activityOpen = !state.activityOpen;
      $("activityExpanded").classList.toggle("hidden", !state.activityOpen);
      $("activityChevron").textContent = state.activityOpen ? "⌄" : "⌃";
      if (state.activityOpen && state.activeActTab === "chat") {
        $("chatDot").classList.add("hidden");
      }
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
