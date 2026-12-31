(() => {
  const STORAGE_KEY = "monopoli_banda_aceh_session_v1";

  const TOKEN_ICONS = {
    rencong: "🗡️",
    kupiah: "👑",
    kapal: "⛵",
    pintu: "🕌",
    kopi: "☕",
    perahu: "🛶",
  };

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

  // Standard 3x3 pip grid patterns for dice faces 1..6
  const DICE_PIPS = {
    1: [0, 0, 0, 0, 1, 0, 0, 0, 0],
    2: [1, 0, 0, 0, 0, 0, 0, 0, 1],
    3: [1, 0, 0, 0, 1, 0, 0, 0, 1],
    4: [1, 0, 1, 0, 0, 0, 1, 0, 1],
    5: [1, 0, 1, 0, 1, 0, 1, 0, 1],
    6: [1, 0, 1, 1, 0, 1, 1, 0, 1],
  };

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
    camera3D: true,
    soundOn: true,
    lastPopupSeq: 0,
    lastChatCount: 0,
    activeTab: "props",
    lastDiceKey: "",
  };

  const $ = (id) => document.getElementById(id);

  // ---------- Audio Synth ----------
  let audioCtx = null;
  function playTone(freqs, duration = 0.14, type = "triangle", volume = 0.07) {
    if (!state.soundOn) return;
    try {
      audioCtx = audioCtx || new (window.AudioContext || window.webkitAudioContext)();
      const now = audioCtx.currentTime;
      freqs.forEach((f, idx) => {
        const osc = audioCtx.createOscillator();
        const gain = audioCtx.createGain();
        osc.type = type;
        osc.frequency.setValueAtTime(f, now + idx * 0.07);
        gain.gain.setValueAtTime(volume, now + idx * 0.07);
        gain.gain.exponentialRampToValueAtTime(0.001, now + idx * 0.07 + duration);
        osc.connect(gain);
        gain.connect(audioCtx.destination);
        osc.start(now + idx * 0.07);
        osc.stop(now + idx * 0.07 + duration);
      });
    } catch (_) {}
  }

  const playDiceSound = () => playTone([320, 460, 390], 0.07, "square", 0.04);
  const playSabangHorn = () => playTone([220, 277.18, 329.63], 0.34, "sawtooth", 0.05);
  const playCoinSound = () => playTone([660, 880], 0.12, "triangle", 0.06);

  // ---------- Formatting ----------
  function formatRp(n) {
    const val = Number(n || 0);
    const neg = val < 0;
    const abs = Math.abs(Math.round(val));
    const str = abs.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ".");
    return (neg ? "-Rp " : "Rp ") + str;
  }

  function formatCompact(n) {
    const abs = Math.abs(Number(n || 0));
    if (abs >= 1_000_000) {
      const jt = abs / 1_000_000;
      return (Number.isInteger(jt) ? jt : jt.toFixed(1).replace(".", ",")) + " Jt";
    }
    if (abs >= 1_000) return Math.round(abs / 1_000) + " Rb";
    return String(abs);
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
    $("toastArea").appendChild(el);
    setTimeout(() => el.remove(), 4200);
  }

  // ---------- Dice Pips ----------
  function renderDieFace(el, val) {
    const pattern = DICE_PIPS[val] || DICE_PIPS[5];
    el.innerHTML = pattern
      .map((on) => `<span class="pip${on ? "" : " empty"}"></span>`)
      .join("");
  }

  function animateDice() {
    playDiceSound();
    const d1 = $("die1");
    const d2 = $("die2");
    d1.classList.remove("rolling");
    d2.classList.remove("rolling");
    void d1.offsetWidth;
    d1.classList.add("rolling");
    d2.classList.add("rolling");
  }

  // ---------- Session Persistence ----------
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
    } catch (_) {}
  }

  function clearSession() {
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch (_) {}
  }

  // ---------- Room Code 5-Box Helpers ----------
  function getRoomCodeFromBoxes() {
    return Array.from(document.querySelectorAll(".code-box"))
      .map((i) => i.value.trim().toUpperCase())
      .join("");
  }

  function setRoomCodeBoxes(code) {
    const clean = (code || "").toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 5);
    const boxes = document.querySelectorAll(".code-box");
    boxes.forEach((b, idx) => {
      b.value = clean[idx] || "";
    });
  }

  function setupCodeBoxes() {
    const boxes = Array.from(document.querySelectorAll(".code-box"));
    boxes.forEach((box, idx) => {
      box.addEventListener("input", () => {
        box.value = box.value.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 1);
        if (box.value && idx < boxes.length - 1) {
          boxes[idx + 1].focus();
        }
      });
      box.addEventListener("keydown", (e) => {
        if (e.key === "Backspace" && !box.value && idx > 0) {
          boxes[idx - 1].focus();
        } else if (e.key === "Enter") {
          $("btnJoinRoom").click();
        }
      });
      box.addEventListener("paste", (e) => {
        e.preventDefault();
        const text = (e.clipboardData || window.clipboardData).getData("text");
        setRoomCodeBoxes(text);
        const filled = Math.min(4, text.trim().length);
        boxes[filled]?.focus();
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
      const prevPopupSeq = state.lastPopupSeq;
      state.roomCode = msg.room_code;
      state.game = msg.state;
      state.chat = msg.chat || [];

      if (state.game.last_dice) {
        const key = `${state.game.turn_number}-${state.game.last_dice[0]}-${state.game.last_dice[1]}-${state.game.logs.length}`;
        if (key !== state.lastDiceKey) {
          state.lastDiceKey = key;
          animateDice();
        }
      }

      if (state.game.popup_seq && state.game.popup_seq !== prevPopupSeq) {
        state.lastPopupSeq = state.game.popup_seq;
        if (prevPopupSeq > 0 && state.game.last_popup) {
          showEventPopup(state.game.last_popup);
        }
      }

      if (state.chat.length > state.lastChatCount && state.activeTab !== "chat") {
        $("chatDot").classList.remove("hidden");
      }
      state.lastChatCount = state.chat.length;
      renderAll();
    }
  }

  // ---------- Invite Helper ----------
  function buildInviteUrl() {
    const base = state.serverInfo?.lan_url || `${location.protocol}//${location.host}`;
    return `${base}/?room=${encodeURIComponent(state.roomCode || "")}`;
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

  // ---------- Board Coordinates ----------
  function tileGridPlacement(id) {
    if (id === 0) return { col: 11, row: 11, side: "corner corner-start" };
    if (id >= 1 && id <= 9) return { col: 11 - id, row: 11, side: "side-bottom" };
    if (id === 10) return { col: 1, row: 11, side: "corner corner-jail" };
    if (id >= 11 && id <= 19) return { col: 1, row: 11 - (id - 10), side: "side-left" };
    if (id === 20) return { col: 1, row: 1, side: "corner corner-gotojail" };
    if (id >= 21 && id <= 29) return { col: 1 + (id - 20), row: 1, side: "side-top" };
    if (id === 30) return { col: 11, row: 1, side: "corner corner-sabang" };
    return { col: 11, row: 1 + (id - 30), side: "side-right" };
  }

  // ---------- Master Render ----------
  function renderAll() {
    const inRoom = Boolean(state.game);
    const isPlaying = inRoom && state.game.phase.phase !== "lobby";

    $("btnLeaveRoom").classList.toggle("hidden", !inRoom);
    $("landingPanel").classList.toggle("hidden", inRoom);
    $("lobbyPanel").classList.toggle("hidden", !inRoom || isPlaying);
    $("gamePanel").classList.toggle("hidden", !isPlaying);

    const vp = $("boardViewport");
    vp.classList.toggle("mode-3d", state.camera3D);
    vp.classList.toggle("mode-2d", !state.camera3D);
    vp.classList.toggle("playing", isPlaying);

    renderBoard();

    if (inRoom && !isPlaying) {
      renderLobby();
    } else if (isPlaying) {
      renderGameplayLeft();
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
        ? "Minimal 2 pemain untuk mulai (undang teman atau tambah Bot AI)."
        : "Semua siap! Tekan Mulai Permainan kapan saja."
      : "Menunggu host memulai permainan...";

    $("lobbyPlayersList").innerHTML = g.players
      .map((p) => {
        const icon = TOKEN_ICONS[p.token_id] || "🎲";
        const tags = [];
        if (p.id === g.host_id) tags.push("Host");
        if (p.is_bot) tags.push("Bot AI");
        if (p.id === state.playerId) tags.push("Kamu");
        const removeBtn =
          isHost && p.is_bot
            ? `<button class="btn-danger-sm" data-remove-bot="${p.id}">Hapus</button>`
            : "";
        return `
          <div class="player-row${p.id === state.playerId ? " is-me" : ""}">
            <div class="player-row-left">
              <div class="token-dot" style="background:${p.color}">${icon}</div>
              <div style="min-width:0">
                <div class="player-name">${esc(p.name)}</div>
                <div class="muted-xs">${esc(p.token_label)}${tags.length ? " • " + tags.join(", ") : ""}</div>
              </div>
            </div>
            ${removeBtn}
          </div>`;
      })
      .join("");

    document.querySelectorAll("[data-remove-bot]").forEach((btn) => {
      btn.addEventListener("click", () => {
        sendAction({ type: "remove_bot", bot_id: Number(btn.dataset.removeBot) });
      });
    });
  }

  function renderBoard() {
    const board = state.game?.board || state.previewBoard;
    if (!board) return;
    const g = state.game;
    const container = $("boardContainer");
    container.querySelectorAll(".tile").forEach((el) => el.remove());

    // Update Center Dice & Status Pill
    if (g?.last_dice) {
      renderDieFace($("die1"), g.last_dice[0]);
      renderDieFace($("die2"), g.last_dice[1]);
      const sum = g.last_dice[0] + g.last_dice[1];
      const curName = g.players[g.current_turn]?.name || "";
      $("centerStatusPill").textContent = `🎲 Dadu Terakhir: ${g.last_dice[0]} + ${g.last_dice[1]} = ${sum}${g.last_dice[0] === g.last_dice[1] ? " (Kembar!)" : ""} • Giliran ${curName}`;
    } else {
      renderDieFace($("die1"), 5);
      renderDieFace($("die2"), 4);
      $("centerStatusPill").textContent = "⛵ Sudut Kanan Atas: Sabang — Tiket Rp 1 Jt → Bank";
    }

    const activePlayerPos = g && g.phase.phase !== "lobby" ? g.players[g.current_turn]?.position : -1;

    board.forEach((tile) => {
      const st = g?.tile_states?.[tile.id] || { owner: null, houses: 0, mortgaged: false };
      const pos = tileGridPlacement(tile.id);
      const el = document.createElement("div");
      el.className = `tile ${pos.side}`;
      if (st.mortgaged) el.classList.add("mortgaged");
      if (tile.id === activePlayerPos) el.classList.add("active-tile");
      el.style.gridColumn = String(pos.col);
      el.style.gridRow = String(pos.row);
      el.title = `${tile.name} — Klik untuk Sertifikat`;

      if (tile.kind === "start") {
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-name" style="font-size:0.75rem;color:#14532d">MULAI</div>
            <div class="corner-icon" style="color:#16a34a">←</div>
          </div>
          <div class="corner-banner">+Rp 2 JT</div>`;
      } else if (tile.kind === "jail") {
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-name">PENJARA</div>
            <div class="corner-icon">⛓️</div>
          </div>
          <div class="corner-banner">HANYA LEWAT</div>`;
      } else if (tile.kind === "go_to_jail") {
        el.innerHTML = `
          <div class="corner-body">
            <div class="tile-name" style="color:#991b1b">MASUK PENJARA</div>
            <div class="corner-icon">🚔</div>
          </div>
          <div class="corner-banner">LANGSUNG DITAHAN</div>`;
      } else if (tile.kind === "sabang") {
        el.innerHTML = `
          <div class="corner-body">
            <div class="corner-icon">⛵</div>
            <div class="tile-name">SABANG</div>
            <div class="corner-sub">Pulau Weh</div>
          </div>
          <div class="corner-banner">TIKET 1 JT → BANK</div>`;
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

        let iconHtml = "";
        let barHtml = "";
        if (tile.kind === "property") {
          barHtml = `<div class="tile-price-bar">${formatCompact(tile.price)}</div>`;
        } else if (tile.kind === "transport") {
          iconHtml = `<div class="tile-icon">${tile.id === 5 ? "⛴️" : tile.id === 25 ? "✈️" : "🚌"}</div>`;
          barHtml = `<div class="tile-price-bar">${formatCompact(tile.price)}</div>`;
        } else if (tile.kind === "utility") {
          iconHtml = `<div class="tile-icon">${tile.id === 12 ? "💧" : "⚡"}</div>`;
          barHtml = `<div class="tile-price-bar">${formatCompact(tile.price)}</div>`;
        } else if (tile.kind === "chance") {
          iconHtml = `<div class="tile-icon">✨</div>`;
          barHtml = `<div class="tile-price-bar accent-red">KARTU</div>`;
        } else if (tile.kind === "community_chest") {
          iconHtml = `<div class="tile-icon">🏛️</div>`;
          barHtml = `<div class="tile-price-bar accent-gold">KARTU</div>`;
        } else if (tile.kind === "tax") {
          iconHtml = `<div class="tile-icon">💰</div>`;
          barHtml = `<div class="tile-price-bar accent-red">-${formatCompact(tile.amount)}</div>`;
        }

        el.innerHTML = `
          ${bandHtml}
          <div class="tile-inner">
            <div class="tile-name">${esc(tile.name)}</div>
            ${iconHtml}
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

      if (g && g.phase.phase !== "lobby") {
        const standing = g.players.filter((p) => !p.bankrupt && p.position === tile.id);
        if (standing.length > 0) {
          const pawns = document.createElement("div");
          pawns.className = "pawns-layer";
          standing.forEach((p) => {
            const pawn = document.createElement("div");
            pawn.className = "pawn" + (p.id === g.current_turn ? " current-turn-pawn" : "");
            pawn.style.background = p.color;
            pawn.textContent = TOKEN_ICONS[p.token_id] || "●";
            pawns.appendChild(pawn);
          });
          el.appendChild(pawns);
        }
      }

      el.addEventListener("click", () => openTileModal(tile.id));
      container.appendChild(el);
    });
  }

  function renderGameplayLeft() {
    const g = state.game;
    const cur = g.players[g.current_turn];
    const isMyTurn = g.current_turn === state.playerId;

    $("gameRoomCode").textContent = state.roomCode;
    $("turnCounterText").textContent = `Putaran #${g.turn_number}`;
    $("housesLeft").textContent = g.houses_remaining;
    $("hotelsLeft").textContent = g.hotels_remaining;

    const card = $("commandCard");
    const banner = $("turnBanner");
    const details = $("phaseDetails");
    const btns = $("actionButtons");
    btns.innerHTML = "";

    const ph = g.phase;
    let highlightMe = isMyTurn;
    if (ph.phase === "auction") {
      highlightMe = ph.bidders[ph.active_bidder_idx] === state.playerId;
    } else if (ph.phase === "debt_resolution") {
      highlightMe = ph.debtor_id === state.playerId;
    }
    card.classList.toggle("my-turn", highlightMe);

    if (ph.phase === "finished") {
      const winner = g.players[ph.winner_id];
      banner.textContent = `🏆 ${winner.name} Menang!`;
      details.textContent = `Selamat kepada ${winner.name} yang berhasil menguasai Banda Aceh!`;
      addBtn(btns, "Main Baru", "btn-gold-hero", leaveRoom);
    } else if (ph.phase === "awaiting_roll") {
      banner.textContent = isMyTurn
        ? cur.in_jail
          ? "⛓️ Giliranmu (Di Penjara)"
          : g.pending_extra_roll
            ? "🎲 Dadu Kembar! Lempar Lagi!"
            : "🎲 Giliranmu — Lempar Dadu!"
        : `Giliran ${cur.name}${cur.is_bot ? " (Bot)" : ""}`;
      details.textContent = cur.in_jail
        ? "Keluar Penjara lewat dadu kembar, tebus Rp 500 Rb, atau pakai kartu bebas."
        : `Posisi: ${g.board[cur.position].name}`;

      if (isMyTurn) {
        addBtn(btns, "🎲 Lempar Dadu", "btn-gold-hero", () => sendAction({ type: "roll_dice" }));
        if (cur.in_jail) {
          addBtn(
            btns,
            "Tebus Rp 500 Rb",
            "btn-ghost-sm",
            () => sendAction({ type: "pay_jail_bail" }),
            cur.cash < 500_000
          );
          if (cur.jail_free_cards > 0) {
            addBtn(btns, "Pakai Kartu Bebas", "btn-emerald-sm", () =>
              sendAction({ type: "use_jail_card" })
            );
          }
        }
      }
    } else if (ph.phase === "awaiting_buy_decision") {
      const tile = g.board[ph.tile_id];
      const price = tile.price || 0;
      banner.textContent = `${cur.name} di ${tile.name}`;
      details.textContent = `Harga properti ${formatRp(price)} — belum dimiliki siapa pun.`;
      if (isMyTurn) {
        addBtn(
          btns,
          `Beli (${formatCompact(price)})`,
          "btn-gold-sm",
          () => {
            playCoinSound();
            sendAction({ type: "buy_property" });
          },
          cur.cash < price
        );
        addBtn(btns, "🔨 Lelang", "btn-emerald-sm", () => sendAction({ type: "start_auction" }));
        addBtn(btns, "Sertifikat", "btn-ghost-sm", () => openTileModal(tile.id));
      }
    } else if (ph.phase === "auction") {
      const tile = g.board[ph.tile_id];
      const activeBidderId = ph.bidders[ph.active_bidder_idx];
      const activeBidder = g.players[activeBidderId];
      const leader =
        ph.highest_bidder !== null && ph.highest_bidder !== undefined
          ? g.players[ph.highest_bidder].name
          : "Belum ada";
      const minBid =
        ph.highest_bidder !== null && ph.highest_bidder !== undefined
          ? ph.current_bid + 100_000
          : 100_000;

      banner.textContent = `🔨 Lelang: ${tile.name}`;
      details.textContent = `Tertinggi: ${formatRp(ph.current_bid)} (${leader}) • Giliran: ${activeBidder?.name || "-"}`;

      if (activeBidderId === state.playerId) {
        const me = g.players[state.playerId];
        const row = document.createElement("div");
        row.className = "auction-input-row";
        row.innerHTML = `<input id="bidInput" type="number" min="${minBid}" step="100000" value="${minBid}" />`;
        btns.appendChild(row);
        addBtn(
          row,
          "Tawar",
          "btn-gold-sm",
          () => sendAction({ type: "place_bid", amount: Number($("bidInput").value) }),
          me.cash < minBid
        );
        addBtn(row, "Mundur", "btn-ghost-sm", () => sendAction({ type: "pass_auction" }));
      }
    } else if (ph.phase === "debt_resolution") {
      const debtor = g.players[ph.debtor_id];
      const isDebtor = ph.debtor_id === state.playerId;
      banner.textContent = `⚠️ ${debtor.name} Perlu Lunasi Utang`;
      details.textContent = `${ph.reason} — Butuh ${formatRp(ph.amount)} (Kas: ${formatRp(debtor.cash)}). Jual bangunan, gadai, atau trade.`;
      if (isDebtor) {
        addBtn(
          btns,
          `Bayar ${formatCompact(ph.amount)}`,
          "btn-gold-sm",
          () => {
            playCoinSound();
            sendAction({ type: "pay_debt" });
          },
          debtor.cash < ph.amount
        );
        addBtn(btns, "Bangkrut", "btn-danger-sm", () => {
          if (confirm("Yakin menyatakan bangkrut? Kamu akan tersingkir dari permainan.")) {
            sendAction({ type: "declare_bankruptcy" });
          }
        });
      }
    } else if (ph.phase === "awaiting_end_turn") {
      banner.textContent = isMyTurn
        ? "Giliranmu — Kelola Aset / Akhiri"
        : `Menunggu ${cur.name} selesai...`;
      details.textContent = "Klik propertimu di papan atau tab Aset Saya untuk bangun/gadai.";
      if (isMyTurn) {
        addBtn(btns, "Akhiri Giliran →", "btn-gold-hero", () => sendAction({ type: "end_turn" }));
      }
    }

    // Players list
    $("playersList").innerHTML = g.players
      .map((p) => {
        const icon = TOKEN_ICONS[p.token_id] || "●";
        const propCount = g.tile_states.filter((t) => t.owner === p.id).length;
        const bits = [`${propCount} aset`];
        if (p.in_jail) bits.push("⛓️ Penjara");
        if (p.jail_free_cards > 0) bits.push(`🎟️×${p.jail_free_cards}`);
        if (p.is_bot) bits.push("Bot");
        if (!p.is_bot && !p.connected) bits.push("Offline");
        if (p.bankrupt) bits.push("BANGKRUT");

        const cls = ["player-row"];
        if (p.id === g.current_turn && !p.bankrupt) cls.push("active-turn");
        if (p.id === state.playerId) cls.push("is-me");
        if (p.bankrupt) cls.push("bankrupt");

        return `
          <div class="${cls.join(" ")}">
            <div class="player-row-left">
              <div class="token-dot" style="background:${p.color}">${icon}</div>
              <div style="min-width:0">
                <div class="player-name">${esc(p.name)}${p.id === state.playerId ? " (Kamu)" : ""}</div>
                <div class="muted-xs">${bits.join(" • ")}</div>
              </div>
            </div>
            <div class="player-cash">${formatRp(p.cash)}</div>
          </div>`;
      })
      .join("");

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
            actions = `
              <div class="btn-row">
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

    renderMyProperties();
    renderLogs();
    renderChat();
  }

  function addBtn(parent, label, cls, onClick, disabled = false) {
    const b = document.createElement("button");
    b.className = cls;
    b.textContent = label;
    b.disabled = disabled;
    b.addEventListener("click", onClick);
    parent.appendChild(b);
  }

  function describeTradeSide(cash, tiles, jail) {
    const parts = [];
    if (cash > 0) parts.push(formatRp(cash));
    (tiles || []).forEach((tid) => parts.push(state.game.board[tid]?.name || `#${tid}`));
    if (jail > 0) parts.push(`${jail}× Kartu Bebas`);
    return parts.length ? parts.join(", ") : "-";
  }

  function renderMyProperties() {
    const g = state.game;
    const box = $("myPropertiesList");
    const owned = g.board.filter((t) => g.tile_states[t.id].owner === state.playerId);
    if (owned.length === 0) {
      box.innerHTML = `<div class="muted-xs" style="padding:8px">Belum memiliki kawasan Banda Aceh. Lempar dadu dan mulai beli properti!</div>`;
      return;
    }
    box.innerHTML = owned
      .map((t) => {
        const st = g.tile_states[t.id];
        const swatch = t.group ? GROUP_COLORS[t.group] : t.kind === "transport" ? "#475569" : "#0284c7";
        const bText = st.mortgaged
          ? "DIGADAI"
          : st.houses === 5
            ? "🏨 Hotel"
            : st.houses > 0
              ? `🏠 ×${st.houses}`
              : "Tanah kosong";
        return `
          <div class="prop-item" data-open-tile="${t.id}">
            <div class="prop-swatch" style="background:${swatch}"></div>
            <div style="flex:1;min-width:0">
              <div class="player-name">${esc(t.name)}</div>
              <div class="muted-xs">${bText}</div>
            </div>
            <span class="muted-xs">Detail ›</span>
          </div>`;
      })
      .join("");

    box.querySelectorAll("[data-open-tile]").forEach((row) => {
      row.addEventListener("click", () => openTileModal(Number(row.dataset.openTile)));
    });
  }

  function renderLogs() {
    const logs = [...state.game.logs].reverse();
    $("gameLogList").innerHTML = logs
      .map((l) => `<div class="log-item ${esc(l.kind)}">${esc(l.text)}</div>`)
      .join("");
  }

  function renderChat() {
    const box = $("chatMessages");
    if (state.chat.length === 0) {
      box.innerHTML = `<div class="muted-xs" style="padding:8px">Belum ada pesan obrolan.</div>`;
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

  // ---------- Modals ----------
  function openTileModal(tileId) {
    const board = state.game?.board || state.previewBoard;
    if (!board) return;
    const tile = board[tileId];
    const g = state.game;
    const st = g?.tile_states?.[tileId] || { owner: null, houses: 0, mortgaged: false };
    const owner = g && st.owner !== null && st.owner !== undefined ? g.players[st.owner] : null;
    const isOwner = Boolean(g && st.owner === state.playerId && g.phase.phase !== "lobby");

    let bannerStyle = `background:#124433`;
    let bannerClass = "deed-banner";
    if (tile.kind === "property") {
      bannerStyle = `background:${GROUP_COLORS[tile.group] || "#124433"}`;
    } else if (tile.kind === "sabang") {
      bannerClass = "deed-banner sabang-banner";
      bannerStyle = "";
    }

    let tableHtml = "";
    if (tile.kind === "property") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Harga Beli</td><td>${formatRp(tile.price)}</td></tr>
          <tr><td>Sewa Dasar (Monopoli 2×)</td><td>${formatRp(tile.rents[0])} (${formatRp(tile.rents[0] * 2)})</td></tr>
          <tr><td>Dengan 1 Rumah</td><td>${formatRp(tile.rents[1])}</td></tr>
          <tr><td>Dengan 2 Rumah</td><td>${formatRp(tile.rents[2])}</td></tr>
          <tr><td>Dengan 3 Rumah</td><td>${formatRp(tile.rents[3])}</td></tr>
          <tr><td>Dengan 4 Rumah</td><td>${formatRp(tile.rents[4])}</td></tr>
          <tr><td>Dengan 1 Hotel</td><td>${formatRp(tile.rents[5])}</td></tr>
          <tr><td>Biaya Bangun Rumah/Hotel</td><td>${formatRp(tile.house_cost)}</td></tr>
          <tr><td>Nilai Gadai</td><td>${formatRp(tile.mortgage)}</td></tr>
        </table>`;
    } else if (tile.kind === "transport") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Harga Beli</td><td>${formatRp(tile.price)}</td></tr>
          <tr><td>1 Transportasi</td><td>Rp 250.000</td></tr>
          <tr><td>2 Transportasi</td><td>Rp 500.000</td></tr>
          <tr><td>3 Transportasi</td><td>Rp 1.000.000</td></tr>
          <tr><td>4 Transportasi</td><td>Rp 2.000.000</td></tr>
          <tr><td>Nilai Gadai</td><td>${formatRp(tile.mortgage)}</td></tr>
        </table>`;
    } else if (tile.kind === "utility") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Harga Beli</td><td>${formatRp(tile.price)}</td></tr>
          <tr><td>1 Utilitas</td><td>4× angka dadu × Rp 10.000</td></tr>
          <tr><td>2 Utilitas (PDAM + PLN)</td><td>10× angka dadu × Rp 10.000</td></tr>
          <tr><td>Nilai Gadai</td><td>${formatRp(tile.mortgage)}</td></tr>
        </table>`;
    } else if (tile.kind === "sabang") {
      tableHtml = `
        <table class="deed-table">
          <tr><td>Status Wilayah</td><td>Wisata Publik Pulau Weh (Tidak Dijual)</td></tr>
          <tr><td>Tiket Kapal Wajib</td><td>${formatRp(tile.ferry_ticket)} → Bank</td></tr>
          <tr><td>Berlaku Untuk</td><td>Semua pemain tanpa pengecualian</td></tr>
        </table>`;
    }

    const ownerInfo =
      g && (tile.kind === "property" || tile.kind === "transport" || tile.kind === "utility")
        ? `<div style="margin:8px 0;font-size:0.84rem">
            <strong>Pemilik:</strong> ${owner ? esc(owner.name) : "Bank (Belum Dimiliki)"}
            ${st.mortgaged ? ' • <span style="color:#f87171;font-weight:800">SEDANG DIGADAI</span>' : ""}
           </div>`
        : "";

    $("tileModalBody").innerHTML = `
      <div class="${bannerClass}" style="${bannerStyle}">
        <div style="font-size:0.74rem;opacity:0.9">${esc(tile.subtitle)}</div>
        <h3>${esc(tile.name)}</h3>
      </div>
      <p class="muted-xs" style="line-height:1.5;font-size:0.82rem">${esc(tile.description)}</p>
      ${ownerInfo}
      ${tableHtml}
      <div id="deedActions" class="btn-row" style="margin-top:12px"></div>
    `;

    if (isOwner) {
      const box = $("deedActions");
      if (tile.kind === "property") {
        addBtn(
          box,
          st.houses === 4 ? "🏨 Bangun Hotel" : "🏠 Bangun Rumah",
          "btn-emerald-sm",
          () => {
            sendAction({ type: "build_house", tile_id: tileId });
            closeModal("tileModal");
          },
          st.houses >= 5 || st.mortgaged
        );
        if (st.houses > 0) {
          addBtn(box, "Jual Bangunan", "btn-ghost-sm", () => {
            sendAction({ type: "sell_house", tile_id: tileId });
            closeModal("tileModal");
          });
        }
      }
      if (!st.mortgaged) {
        addBtn(box, "Gadaikan", "btn-gold-sm", () => {
          sendAction({ type: "mortgage", tile_id: tileId });
          closeModal("tileModal");
        });
      } else {
        addBtn(box, "Tebus Gadai", "btn-emerald-sm", () => {
          sendAction({ type: "unmortgage", tile_id: tileId });
          closeModal("tileModal");
        });
      }
    }

    $("tileModal").classList.remove("hidden");
  }

  function openLeaderboardModal() {
    const body = $("leaderboardBody");
    if (!state.game) {
      body.innerHTML = `<div class="muted-xs">Buat atau gabung room terlebih dahulu untuk melihat peringkat kekayaan pemain.</div>`;
    } else {
      const g = state.game;
      const calcWorth = (p) => {
        if (p.bankrupt) return 0;
        let w = p.cash;
        g.tile_states.forEach((st, tid) => {
          if (st.owner === p.id) {
            const tile = g.board[tid];
            w += st.mortgaged ? tile.mortgage || 0 : tile.price || 0;
            if (tile.kind === "property") w += (st.houses || 0) * (tile.house_cost || 0);
          }
        });
        return w;
      };
      const sorted = [...g.players].sort((a, b) => calcWorth(b) - calcWorth(a));
      body.innerHTML = sorted
        .map((p, i) => {
          const worth = calcWorth(p);
          const icon = TOKEN_ICONS[p.token_id] || "●";
          return `
            <div class="player-row">
              <div class="player-row-left">
                <strong class="gold-inline">#${i + 1}</strong>
                <div class="token-dot" style="background:${p.color}">${icon}</div>
                <div>
                  <div class="player-name">${esc(p.name)}</div>
                  <div class="muted-xs">Kas: ${formatRp(p.cash)}</div>
                </div>
              </div>
              <div class="player-cash">${formatRp(worth)}</div>
            </div>`;
        })
        .join("");
    }
    $("leaderboardModal").classList.remove("hidden");
  }

  function openTradeModal() {
    const g = state.game;
    if (!g) return;
    const targets = g.players.filter((p) => !p.bankrupt && p.id !== state.playerId);
    if (targets.length === 0) {
      toast("Tidak ada pemain aktif lain untuk diajak trade.", true);
      return;
    }
    const sel = $("tradeTargetSelect");
    sel.innerHTML = targets
      .map((p) => `<option value="${p.id}">${esc(p.name)} (${formatRp(p.cash)})</option>`)
      .join("");
    $("tradeOfferCash").value = "0";
    $("tradeRequestCash").value = "0";
    $("tradeOfferJail").value = "0";
    $("tradeRequestJail").value = "0";

    const renderPickers = () => {
      renderTileCheckboxList("tradeOfferTiles", state.playerId);
      renderTileCheckboxList("tradeRequestTiles", Number(sel.value));
    };
    sel.onchange = renderPickers;
    renderPickers();
    $("tradeModal").classList.remove("hidden");
  }

  function renderTileCheckboxList(elId, ownerId) {
    const g = state.game;
    const owned = g.board.filter((t) => g.tile_states[t.id].owner === ownerId);
    const box = $(elId);
    if (owned.length === 0) {
      box.innerHTML = `<div class="muted-xs">Tidak ada properti.</div>`;
      return;
    }
    box.innerHTML = owned
      .map((t) => {
        const st = g.tile_states[t.id];
        return `
          <label class="trade-tile-opt">
            <input type="checkbox" value="${t.id}" />
            <span>${esc(t.name)}${st.mortgaged ? " (Gadai)" : ""}</span>
          </label>`;
      })
      .join("");
  }

  function submitTrade() {
    sendAction({
      type: "propose_trade",
      to_player: Number($("tradeTargetSelect").value),
      offer_cash: Math.max(0, Number($("tradeOfferCash").value || 0)),
      offer_tiles: Array.from($("tradeOfferTiles").querySelectorAll("input:checked")).map((i) => Number(i.value)),
      offer_jail_cards: Math.max(0, Number($("tradeOfferJail").value || 0)),
      request_cash: Math.max(0, Number($("tradeRequestCash").value || 0)),
      request_tiles: Array.from($("tradeRequestTiles").querySelectorAll("input:checked")).map((i) => Number(i.value)),
      request_jail_cards: Math.max(0, Number($("tradeRequestJail").value || 0)),
    });
    closeModal("tradeModal");
  }

  function showEventPopup(popup) {
    const card = $("eventModalCard");
    card.classList.remove("sabang-event");
    const player = state.game?.players[popup.player_id];
    const pname = player ? player.name : "Pemain";

    if (popup.event === "sabang_ferry") {
      playSabangHorn();
      card.classList.add("sabang-event");
      $("eventModalBody").innerHTML = `
        <div class="event-big-icon">⛵</div>
        <h3 style="text-align:center;font-family:Georgia,serif;color:#7dd3fc">Berlayar ke SABANG (Pulau Weh)!</h3>
        <p style="text-align:center;margin-top:8px;line-height:1.5;font-size:0.88rem">
          <strong>${esc(pname)}</strong> mendarat di sudut kanan atas <strong>SABANG</strong>.<br/>
          Wajib membayar <strong>Tiket Kapal ${formatRp(popup.amount)}</strong> ke Bank
          (berlaku untuk semua pemain tanpa pengecualian).
        </p>`;
      $("eventModal").classList.remove("hidden");
    } else if (popup.event === "card") {
      playCoinSound();
      const isChance = popup.deck === "chance";
      $("eventModalBody").innerHTML = `
        <div class="event-big-icon">${isChance ? "✨" : "🏛️"}</div>
        <div class="micro-label" style="text-align:center">${isChance ? "KARTU KESEMPATAN" : "KARTU DANA UMUM"} • ${esc(pname)}</div>
        <h3 style="text-align:center;font-family:Georgia,serif;margin:6px 0;color:#f5d68a">${esc(popup.title)}</h3>
        <p style="text-align:center;line-height:1.5;font-size:0.88rem">${esc(popup.text)}</p>`;
      $("eventModal").classList.remove("hidden");
    }
  }

  function closeModal(id) {
    $(id).classList.add("hidden");
  }

  function leaveRoom() {
    clearSession();
    state.roomCode = null;
    state.playerId = null;
    state.token = null;
    state.game = null;
    state.chat = [];
    state.lastPopupSeq = 0;
    if (state.ws) {
      state.ws.close();
      state.ws = null;
    }
    history.replaceState(null, "", "/");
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

  // ---------- Init ----------
  function init() {
    setupCodeBoxes();

    // Load live preview board + LAN info immediately so 3D tabletop is alive from frame 1!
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
        $("lanHintBox").innerHTML = info.lan_url
          ? `🌐 Mabar LAN 1 Wi-Fi: <strong style="color:#f5d68a">${esc(info.lan_url)}</strong>`
          : `🌐 Server aktif di ${esc(info.local_url)}`;
      })
      .catch(() => {});

    const params = new URLSearchParams(location.search);
    const urlRoom = params.get("room");
    if (urlRoom) setRoomCodeBoxes(urlRoom);

    const saved = loadSavedSession();
    if (saved?.name) $("inputPlayerName").value = saved.name;
    checkReconnectBanner();

    // Table capacity buttons
    document.querySelectorAll(".cap-pill").forEach((pill) => {
      pill.addEventListener("click", () => {
        state.capacity = Number(pill.dataset.cap);
        document.querySelectorAll(".cap-pill").forEach((p) => p.classList.remove("active"));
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

    $("btnReconnect").addEventListener("click", () => {
      const s = loadSavedSession();
      if (!s) return;
      sendAction({
        type: "join_room",
        room_code: s.roomCode,
        name: s.name || "Pemain",
        token: s.token,
      });
    });

    $("btnAddBot").addEventListener("click", () => sendAction({ type: "add_bot", name: null }));
    $("btnStartGame").addEventListener("click", () => sendAction({ type: "start_game" }));
    $("btnCopyInviteLobby").addEventListener("click", copyInvite);
    $("btnCopyInviteGame").addEventListener("click", copyInvite);

    const confirmLeave = () => {
      if (confirm("Keluar dari room saat ini?")) leaveRoom();
    };
    $("btnLeaveRoom").addEventListener("click", confirmLeave);
    $("btnLeaveLobby").addEventListener("click", confirmLeave);

    $("btnToggle3D").addEventListener("click", () => {
      state.camera3D = !state.camera3D;
      $("btnToggle3D").classList.toggle("active", state.camera3D);
      renderAll();
      toast(state.camera3D ? "Kamera: 3D Meja" : "Kamera: 2D Datar");
    });

    $("btnSoundToggle").addEventListener("click", () => {
      state.soundOn = !state.soundOn;
      $("btnSoundToggle").classList.toggle("active", state.soundOn);
      $("soundIconOn").classList.toggle("hidden", !state.soundOn);
      $("soundIconOff").classList.toggle("hidden", state.soundOn);
    });

    $("btnRules").addEventListener("click", () => $("rulesModal").classList.remove("hidden"));
    $("btnLeaderboard").addEventListener("click", openLeaderboardModal);
    $("btnOpenTrade").addEventListener("click", openTradeModal);
    $("btnSubmitTrade").addEventListener("click", submitTrade);

    $("chatForm").addEventListener("submit", (e) => {
      e.preventDefault();
      const text = $("chatInput").value.trim();
      if (!text) return;
      sendAction({ type: "chat", text });
      $("chatInput").value = "";
    });

    document.querySelectorAll(".dark-tab").forEach((btn) => {
      btn.addEventListener("click", () => {
        const tab = btn.dataset.tab;
        state.activeTab = tab;
        document.querySelectorAll(".dark-tab").forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
        ["props", "log", "chat"].forEach((t) => {
          $(`tab-${t}`).classList.toggle("hidden", t !== tab);
        });
        if (tab === "chat") $("chatDot").classList.add("hidden");
      });
    });

    document.querySelectorAll("[data-close]").forEach((el) => {
      el.addEventListener("click", () => closeModal(el.dataset.close));
    });
  }

  init();
})();
