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
    light_blue: "#58b4e3",
    pink: "#cc3f82",
    orange: "#e37b22",
    red: "#c92a2a",
    yellow: "#d9a716",
    green: "#1f7a43",
    dark_blue: "#1e3a8a",
  };

  const state = {
    ws: null,
    roomCode: null,
    playerId: null,
    token: null,
    game: null,
    chat: [],
    serverInfo: null,
    soundOn: true,
    lastPopupSeq: 0,
    lastChatCount: 0,
    activeTab: "props",
    lastDiceKey: "",
  };

  const $ = (id) => document.getElementById(id);

  // ---------- Audio Synth (Zero external assets) ----------
  let audioCtx = null;
  function playTone(freqs, duration = 0.14, type = "triangle", volume = 0.08) {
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

  function playDiceSound() {
    playTone([340, 480, 410], 0.07, "square", 0.04);
  }

  function playSabangHorn() {
    playTone([220, 277.18, 329.63], 0.35, "sawtooth", 0.05);
  }

  function playCoinSound() {
    playTone([660, 880], 0.12, "triangle", 0.06);
  }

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
    if (abs >= 1_000) {
      return Math.round(abs / 1_000) + " Rb";
    }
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

  // ---------- WebSocket Connection ----------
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

    ws.addEventListener("open", () => {
      onOpen();
    });

    ws.addEventListener("message", (ev) => {
      try {
        const msg = JSON.parse(ev.data);
        handleServerMessage(msg);
      } catch (err) {
        console.error("WS parse error", err);
      }
    });

    ws.addEventListener("close", () => {
      if (state.roomCode && state.token) {
        toast("Koneksi terputus. Mencoba menyambung ulang...", true);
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
    ensureSocket(() => {
      state.ws.send(JSON.stringify(payload));
    });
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
      updateHeaderRoom();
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

  // ---------- Invite Link Helper ----------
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
      toast(`Bagikan kode room: ${state.roomCode}`);
    }
  }

  function updateHeaderRoom() {
    if (state.roomCode) {
      $("roomBadge").classList.remove("hidden");
      $("btnLeaveRoom").classList.remove("hidden");
      $("headerRoomCode").textContent = state.roomCode;
    } else {
      $("roomBadge").classList.add("hidden");
      $("btnLeaveRoom").classList.add("hidden");
    }
  }

  // ---------- Board Coordinates (11x11) ----------
  function tileGridPlacement(id) {
    // 0 = Bottom-Right (col 11, row 11)
    // 1..9 = Bottom row (col 10..2, row 11)
    // 10 = Bottom-Left (col 1, row 11)
    // 11..19 = Left col (col 1, row 10..2)
    // 20 = Top-Left (col 1, row 1) -> MASUK PENJARA
    // 21..29 = Top row (col 2..10, row 1)
    // 30 = Top-Right (col 11, row 1) -> SABANG (Pulau Weh)
    // 31..39 = Right col (col 11, row 2..10)
    if (id === 0) return { col: 11, row: 11, side: "corner corner-start" };
    if (id >= 1 && id <= 9) return { col: 11 - id, row: 11, side: "side-bottom" };
    if (id === 10) return { col: 1, row: 11, side: "corner corner-jail" };
    if (id >= 11 && id <= 19) return { col: 1, row: 11 - (id - 10), side: "side-left" };
    if (id === 20) return { col: 1, row: 1, side: "corner corner-gotojail" };
    if (id >= 21 && id <= 29) return { col: 1 + (id - 20), row: 1, side: "side-top" };
    if (id === 30) return { col: 11, row: 1, side: "corner corner-sabang" };
    return { col: 11, row: 1 + (id - 30), side: "side-right" };
  }

  // ---------- Render All ----------
  function renderAll() {
    updateHeaderRoom();
    if (!state.game) {
      $("landingView").classList.remove("hidden");
      $("lobbyView").classList.add("hidden");
      $("gameView").classList.add("hidden");
      return;
    }

    if (state.game.phase.phase === "lobby") {
      $("landingView").classList.add("hidden");
      $("lobbyView").classList.remove("hidden");
      $("gameView").classList.add("hidden");
      renderLobby();
    } else {
      $("landingView").classList.add("hidden");
      $("lobbyView").classList.add("hidden");
      $("gameView").classList.remove("hidden");
      renderBoard();
      renderCenterHub();
      renderSidebar();
    }
  }

  function renderLobby() {
    const g = state.game;
    const isHost = state.playerId === g.host_id;
    $("lobbyRoomCode").textContent = state.roomCode;
    $("inviteUrlInput").value = buildInviteUrl();
    $("lobbyPlayerCount").textContent = g.players.length;

    $("hostBotControls").classList.toggle("hidden", !isHost);
    $("btnAddBot").disabled = g.players.length >= 6;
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
            ? `<button class="btn-chip danger" data-remove-bot="${p.id}">Hapus</button>`
            : "";
        return `
          <div class="lobby-player-item">
            <div class="lobby-player-left">
              <div class="token-avatar" style="background:${p.color}">${icon}</div>
              <div>
                <div style="font-weight:800;font-size:0.9rem">${esc(p.name)}</div>
                <div class="small-muted">${esc(p.token_label)}${tags.length ? " • " + tags.join(", ") : ""}</div>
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
    const g = state.game;
    const container = $("boardContainer");

    // Remove previously rendered tiles while keeping .board-center
    container.querySelectorAll(".tile").forEach((el) => el.remove());

    const activePlayerPos = g.players[g.current_turn]?.position;

    g.board.forEach((tile) => {
      const st = g.tile_states[tile.id];
      const pos = tileGridPlacement(tile.id);
      const el = document.createElement("div");
      el.className = `tile ${pos.side}`;
      if (st.mortgaged) el.classList.add("mortgaged");
      if (tile.id === activePlayerPos) el.classList.add("active-tile");
      el.style.gridColumn = String(pos.col);
      el.style.gridRow = String(pos.row);
      el.title = `${tile.name} — Klik untuk detail`;

      // Build inner content by tile kind
      if (tile.kind === "start") {
        el.innerHTML = `
          <div class="corner-icon">🏁</div>
          <div class="tile-name">MULAI</div>
          <div class="corner-sub">+Rp 2 Jt</div>`;
      } else if (tile.kind === "jail") {
        el.innerHTML = `
          <div class="corner-icon">⛓️</div>
          <div class="tile-name">PENJARA</div>
          <div class="corner-sub">Hanya Lewat</div>`;
      } else if (tile.kind === "go_to_jail") {
        el.innerHTML = `
          <div class="corner-icon">🚔</div>
          <div class="tile-name">MASUK PENJARA</div>
          <div class="corner-sub">Langsung Ditahan</div>`;
      } else if (tile.kind === "sabang") {
        el.innerHTML = `
          <div class="corner-icon">⛵</div>
          <div class="tile-name">SABANG</div>
          <div class="corner-sub">Pulau Weh</div>
          <div class="sabang-fare-pill">Tiket ${formatCompact(tile.ferry_ticket)} → Bank</div>`;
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
        let priceHtml = "";
        if (tile.kind === "property") {
          priceHtml = `<div class="tile-price">${formatCompact(tile.price)}</div>`;
        } else if (tile.kind === "transport") {
          iconHtml = `<div class="tile-icon">${tile.id === 5 ? "⛴️" : tile.id === 25 ? "✈️" : "🚌"}</div>`;
          priceHtml = `<div class="tile-price">${formatCompact(tile.price)}</div>`;
        } else if (tile.kind === "utility") {
          iconHtml = `<div class="tile-icon">${tile.id === 12 ? "💧" : "⚡"}</div>`;
          priceHtml = `<div class="tile-price">${formatCompact(tile.price)}</div>`;
        } else if (tile.kind === "chance") {
          iconHtml = `<div class="tile-icon">✨</div>`;
          priceHtml = `<div class="tile-price">Kartu</div>`;
        } else if (tile.kind === "community_chest") {
          iconHtml = `<div class="tile-icon">🏛️</div>`;
          priceHtml = `<div class="tile-price">Kartu</div>`;
        } else if (tile.kind === "tax") {
          iconHtml = `<div class="tile-icon">💰</div>`;
          priceHtml = `<div class="tile-price">-${formatCompact(tile.amount)}</div>`;
        }

        el.innerHTML = `
          ${bandHtml}
          <div class="tile-inner">
            <div class="tile-name">${esc(tile.name)}</div>
            ${iconHtml}
            ${priceHtml}
          </div>`;
      }

      if (st.owner !== null && st.owner !== undefined) {
        const ownerColor = g.players[st.owner]?.color || "#333";
        const dot = document.createElement("div");
        dot.className = "owner-bar";
        dot.style.background = ownerColor;
        dot.title = `Pemilik: ${g.players[st.owner]?.name || ""}`;
        el.appendChild(dot);
      }

      // Render players standing on this tile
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

      el.addEventListener("click", () => openTileModal(tile.id));
      container.appendChild(el);
    });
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

  function renderCenterHub() {
    const g = state.game;
    const cur = g.players[g.current_turn];
    const isMyTurn = g.current_turn === state.playerId;

    if (g.last_dice) {
      $("die1").textContent = g.last_dice[0];
      $("die2").textContent = g.last_dice[1];
      const sum = g.last_dice[0] + g.last_dice[1];
      const dbl = g.last_dice[0] === g.last_dice[1] ? " (KEMBAR!)" : "";
      $("diceNote").textContent = `Total: ${sum}${dbl} • Putaran #${g.turn_number}`;
    } else {
      $("die1").textContent = "•";
      $("die2").textContent = "•";
      $("diceNote").textContent = `Putaran #${g.turn_number}`;
    }

    $("housesLeft").textContent = g.houses_remaining;
    $("hotelsLeft").textContent = g.hotels_remaining;

    const banner = $("turnBanner");
    const details = $("phaseDetails");
    const btns = $("actionButtons");
    btns.innerHTML = "";

    const ph = g.phase;
    if (ph.phase === "finished") {
      const winner = g.players[ph.winner_id];
      banner.textContent = `🏆 ${winner.name} Menang!`;
      details.textContent = `Selamat kepada ${winner.name} yang berhasil menguasai Banda Aceh!`;
      btns.innerHTML = `<button class="btn btn-gold" id="btnBackToLobby">Main Baru</button>`;
      $("btnBackToLobby").addEventListener("click", leaveRoom);
      return;
    }

    if (ph.phase === "awaiting_roll") {
      banner.textContent = isMyTurn
        ? cur.in_jail
          ? "⛓️ Giliranmu (Di Penjara)"
          : g.pending_extra_roll
            ? "🎲 Dadu Kembar! Lempar Lagi!"
            : "🎲 Giliranmu — Lempar Dadu!"
        : `Giliran ${cur.name}${cur.is_bot ? " (Bot)" : ""}`;

      details.textContent = cur.in_jail
        ? "Keluar Penjara dengan dadu kembar, tebus Rp 500.000, atau pakai kartu bebas."
        : `Posisi saat ini: ${g.board[cur.position].name}`;

      if (isMyTurn) {
        addBtn(btns, "🎲 Lempar Dadu", "btn-primary", () => sendAction({ type: "roll_dice" }));
        if (cur.in_jail) {
          addBtn(
            btns,
            "Bayar Tebusan Rp 500 Rb",
            "btn-gold",
            () => sendAction({ type: "pay_jail_bail" }),
            cur.cash < 500_000
          );
          if (cur.jail_free_cards > 0) {
            addBtn(btns, "Pakai Kartu Bebas", "btn-secondary", () =>
              sendAction({ type: "use_jail_card" })
            );
          }
        }
      }
      return;
    }

    if (ph.phase === "awaiting_buy_decision") {
      const tile = g.board[ph.tile_id];
      const price = tile.price || 0;
      banner.textContent = `${cur.name} mendarat di ${tile.name}`;
      details.textContent = `Harga properti: ${formatRp(price)} • Belum dimiliki siapa pun.`;
      if (isMyTurn) {
        addBtn(
          btns,
          `Beli (${formatCompact(price)})`,
          "btn-primary",
          () => {
            playCoinSound();
            sendAction({ type: "buy_property" });
          },
          cur.cash < price
        );
        addBtn(btns, "🔨 Lelang", "btn-gold", () => sendAction({ type: "start_auction" }));
        addBtn(btns, "Lihat Sertifikat", "btn-secondary", () => openTileModal(tile.id));
      }
      return;
    }

    if (ph.phase === "auction") {
      const tile = g.board[ph.tile_id];
      const activeBidderId = ph.bidders[ph.active_bidder_idx];
      const activeBidder = g.players[activeBidderId];
      const leader =
        ph.highest_bidder !== null && ph.highest_bidder !== undefined
          ? g.players[ph.highest_bidder].name
          : "Belum ada";
      const minBid = ph.highest_bidder !== null && ph.highest_bidder !== undefined
        ? ph.current_bid + 100_000
        : 100_000;

      banner.textContent = `🔨 Lelang: ${tile.name}`;
      details.textContent = `Tawaran tertinggi: ${formatRp(ph.current_bid)} (${leader}) • Giliran tawar: ${activeBidder?.name || "-"}`;

      if (activeBidderId === state.playerId) {
        const me = g.players[state.playerId];
        const row = document.createElement("div");
        row.className = "auction-input-row";
        row.innerHTML = `<input id="bidInput" type="number" min="${minBid}" step="100000" value="${minBid}" />`;
        btns.appendChild(row);
        addBtn(
          row,
          "Tawar",
          "btn-primary btn-sm",
          () => {
            const amt = Number($("bidInput").value);
            sendAction({ type: "place_bid", amount: amt });
          },
          me.cash < minBid
        );
        addBtn(row, "Mundur", "btn-secondary btn-sm", () => sendAction({ type: "pass_auction" }));
      }
      return;
    }

    if (ph.phase === "debt_resolution") {
      const debtor = g.players[ph.debtor_id];
      const isDebtor = ph.debtor_id === state.playerId;
      banner.textContent = `⚠️ ${debtor.name} Harus Melunasi Utang`;
      details.textContent = `${ph.reason} — Butuh ${formatRp(ph.amount)} (Kas saat ini: ${formatRp(debtor.cash)}). Jual bangunan, gadai properti, atau lakukan trade.`;
      if (isDebtor) {
        addBtn(
          btns,
          `Bayar ${formatCompact(ph.amount)}`,
          "btn-primary",
          () => {
            playCoinSound();
            sendAction({ type: "pay_debt" });
          },
          debtor.cash < ph.amount
        );
        addBtn(btns, "Nyatakan Bangkrut", "btn-danger", () => {
          if (confirm("Yakin menyatakan bangkrut? Kamu akan tersingkir dari permainan.")) {
            sendAction({ type: "declare_bankruptcy" });
          }
        });
      }
      return;
    }

    if (ph.phase === "awaiting_end_turn") {
      banner.textContent = isMyTurn
        ? "Giliranmu — Kelola Aset atau Akhiri Giliran"
        : `Menunggu ${cur.name} mengakhiri giliran...`;
      details.textContent = "Klik petak propertimu di papan atau panel kanan untuk bangun/gadai.";
      if (isMyTurn) {
        addBtn(btns, "Akhiri Giliran →", "btn-gold", () => sendAction({ type: "end_turn" }));
      }
    }
  }

  function addBtn(parent, label, cls, onClick, disabled = false) {
    const b = document.createElement("button");
    b.className = `btn ${cls}`;
    b.textContent = label;
    b.disabled = disabled;
    b.addEventListener("click", onClick);
    parent.appendChild(b);
  }

  // ---------- Sidebar ----------
  function renderSidebar() {
    const g = state.game;
    const list = $("playersList");
    list.innerHTML = g.players
      .map((p) => {
        const icon = TOKEN_ICONS[p.token_id] || "●";
        const propCount = g.tile_states.filter((t) => t.owner === p.id).length;
        const statusBits = [`${propCount} aset`];
        if (p.in_jail) statusBits.push("⛓️ Penjara");
        if (p.jail_free_cards > 0) statusBits.push(`🎟️×${p.jail_free_cards}`);
        if (p.is_bot) statusBits.push("Bot");
        if (!p.is_bot && !p.connected) statusBits.push("Offline");
        if (p.bankrupt) statusBits.push("BANGKRUT");

        const classes = ["player-card"];
        if (p.id === g.current_turn && !p.bankrupt) classes.push("active-turn");
        if (p.id === state.playerId) classes.push("is-me");
        if (p.bankrupt) classes.push("bankrupt");

        return `
          <div class="${classes.join(" ")}">
            <div class="player-left">
              <div class="token-avatar" style="background:${p.color}">${icon}</div>
              <div style="min-width:0">
                <div class="player-name">${esc(p.name)}${p.id === state.playerId ? " (Kamu)" : ""}</div>
                <div class="player-meta">${statusBits.join(" • ")}</div>
              </div>
            </div>
            <div class="player-cash">${formatRp(p.cash)}</div>
          </div>`;
      })
      .join("");

    // Pending trades involving me or all pending trades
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
                <button class="btn btn-primary btn-sm" data-trade-accept="${t.id}">Terima</button>
                <button class="btn btn-danger btn-sm" data-trade-reject="${t.id}">Tolak</button>
              </div>`;
          } else if (t.from_player === state.playerId) {
            actions = `<button class="btn btn-secondary btn-sm" data-trade-reject="${t.id}">Batalkan</button>`;
          }
          return `
            <div class="trade-card">
              <div><strong>${esc(from)}</strong> → <strong>${esc(to)}</strong></div>
              <div>Menawarkan: ${esc(offerStr)}</div>
              <div>Meminta: ${esc(reqStr)}</div>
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

  function describeTradeSide(cash, tiles, jail) {
    const parts = [];
    if (cash > 0) parts.push(formatRp(cash));
    (tiles || []).forEach((tid) => {
      parts.push(state.game.board[tid]?.name || `#${tid}`);
    });
    if (jail > 0) parts.push(`${jail}× Kartu Bebas`);
    return parts.length ? parts.join(", ") : "-";
  }

  function renderMyProperties() {
    const g = state.game;
    const container = $("myPropertiesList");
    const owned = g.board.filter((t) => g.tile_states[t.id].owner === state.playerId);
    if (owned.length === 0) {
      container.innerHTML = `<div class="small-muted" style="padding:8px">Belum memiliki kawasan Banda Aceh. Lempar dadu dan mulai beli properti!</div>`;
      return;
    }
    container.innerHTML = owned
      .map((t) => {
        const st = g.tile_states[t.id];
        const swatch = t.group ? GROUP_COLORS[t.group] : t.kind === "transport" ? "#334155" : "#0284c7";
        const bText = st.mortgaged
          ? "DIGADAI"
          : st.houses === 5
            ? "🏨 Hotel"
            : st.houses > 0
              ? `🏠 ×${st.houses}`
              : "Tanah kosong";
        return `
          <div class="prop-row" data-open-tile="${t.id}">
            <div class="prop-swatch" style="background:${swatch}"></div>
            <div class="prop-row-info">
              <div class="prop-row-title">${esc(t.name)}</div>
              <div class="prop-row-sub">${bText}</div>
            </div>
            <span class="small-muted">Detail ›</span>
          </div>`;
      })
      .join("");

    container.querySelectorAll("[data-open-tile]").forEach((row) => {
      row.addEventListener("click", () => openTileModal(Number(row.dataset.openTile)));
    });
  }

  function renderLogs() {
    const container = $("gameLogList");
    const logs = [...state.game.logs].reverse();
    container.innerHTML = logs
      .map((l) => `<div class="log-item ${esc(l.kind)}">${esc(l.text)}</div>`)
      .join("");
  }

  function renderChat() {
    const container = $("chatMessages");
    if (state.chat.length === 0) {
      container.innerHTML = `<div class="small-muted" style="padding:8px">Belum ada pesan obrolan.</div>`;
      return;
    }
    container.innerHTML = state.chat
      .map(
        (m) =>
          `<div class="chat-item"><strong style="color:${esc(m.color)}">${esc(m.sender)}:</strong> ${esc(m.text)}</div>`
      )
      .join("");
    container.scrollTop = container.scrollHeight;
  }

  // ---------- Tile Detail (Title Deed) Modal ----------
  function openTileModal(tileId) {
    const g = state.game;
    if (!g) return;
    const tile = g.board[tileId];
    const st = g.tile_states[tileId];
    const owner = st.owner !== null && st.owner !== undefined ? g.players[st.owner] : null;
    const isOwner = st.owner === state.playerId;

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
      tile.kind === "property" || tile.kind === "transport" || tile.kind === "utility"
        ? `<div style="margin:8px 0;font-size:0.86rem">
            <strong>Pemilik:</strong> ${owner ? esc(owner.name) : "Bank (Belum Dimiliki)"}
            ${st.mortgaged ? ' • <span style="color:#b91c1c;font-weight:800">SEDANG DIGADAI</span>' : ""}
           </div>`
        : "";

    $("tileModalBody").innerHTML = `
      <div class="${bannerClass}" style="${bannerStyle}">
        <div style="font-size:0.75rem;opacity:0.9">${esc(tile.subtitle)}</div>
        <h3>${esc(tile.name)}</h3>
      </div>
      <p class="small-muted" style="line-height:1.45">${esc(tile.description)}</p>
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
          "btn-primary btn-sm",
          () => {
            sendAction({ type: "build_house", tile_id: tileId });
            closeModal("tileModal");
          },
          st.houses >= 5 || st.mortgaged
        );
        if (st.houses > 0) {
          addBtn(box, "Jual Bangunan", "btn-secondary btn-sm", () => {
            sendAction({ type: "sell_house", tile_id: tileId });
            closeModal("tileModal");
          });
        }
      }
      if (!st.mortgaged) {
        addBtn(box, "Gadaikan", "btn-gold btn-sm", () => {
          sendAction({ type: "mortgage", tile_id: tileId });
          closeModal("tileModal");
        });
      } else {
        addBtn(box, "Tebus Gadai", "btn-primary btn-sm", () => {
          sendAction({ type: "unmortgage", tile_id: tileId });
          closeModal("tileModal");
        });
      }
    }

    $("tileModal").classList.remove("hidden");
  }

  // ---------- Trade Modal ----------
  function openTradeModal() {
    const g = state.game;
    if (!g) return;
    const targets = g.players.filter((p) => !p.bankrupt && p.id !== state.playerId);
    if (targets.length === 0) {
      toast("Tidak ada pemain lain yang aktif untuk diajak trade.", true);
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
      const targetId = Number(sel.value);
      renderTileCheckboxList("tradeOfferTiles", state.playerId);
      renderTileCheckboxList("tradeRequestTiles", targetId);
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
      box.innerHTML = `<div class="small-muted">Tidak ada properti.</div>`;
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
    const to_player = Number($("tradeTargetSelect").value);
    const offer_cash = Math.max(0, Number($("tradeOfferCash").value || 0));
    const request_cash = Math.max(0, Number($("tradeRequestCash").value || 0));
    const offer_jail_cards = Math.max(0, Number($("tradeOfferJail").value || 0));
    const request_jail_cards = Math.max(0, Number($("tradeRequestJail").value || 0));
    const offer_tiles = Array.from(
      $("tradeOfferTiles").querySelectorAll("input:checked")
    ).map((i) => Number(i.value));
    const request_tiles = Array.from(
      $("tradeRequestTiles").querySelectorAll("input:checked")
    ).map((i) => Number(i.value));

    sendAction({
      type: "propose_trade",
      to_player,
      offer_cash,
      offer_tiles,
      offer_jail_cards,
      request_cash,
      request_tiles,
      request_jail_cards,
    });
    closeModal("tradeModal");
  }

  // ---------- Event Popup (Sabang Ferry & Cards) ----------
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
        <h3 style="text-align:center;font-family:Georgia,serif;color:#084d59">Berlayar ke SABANG (Pulau Weh)!</h3>
        <p style="text-align:center;margin-top:8px;line-height:1.5">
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
        <div class="small-caps" style="text-align:center">${isChance ? "KARTU KESEMPATAN" : "KARTU DANA UMUM"} • ${esc(pname)}</div>
        <h3 style="text-align:center;font-family:Georgia,serif;margin:6px 0;color:#0b2d22">${esc(popup.title)}</h3>
        <p style="text-align:center;line-height:1.5">${esc(popup.text)}</p>`;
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
      $("reconnectInfo").textContent = `Room ${saved.roomCode} sebagai ${saved.name}`;
    } else {
      $("reconnectBanner").classList.add("hidden");
    }
  }

  // ---------- Wire Events & Init ----------
  function init() {
    fetch("/api/info")
      .then((r) => r.json())
      .then((info) => {
        state.serverInfo = info;
        $("lanHintBox").innerHTML = info.lan_url
          ? `🌐 <strong>Mabar LAN 1 Wi-Fi:</strong> Temanmu di HP atau laptop lain bisa langsung buka <strong>${esc(info.lan_url)}</strong>`
          : `🌐 Server berjalan di <strong>${esc(info.local_url)}</strong>`;
      })
      .catch(() => {});

    const params = new URLSearchParams(location.search);
    const urlRoom = params.get("room");
    if (urlRoom) {
      $("inputRoomCode").value = urlRoom.toUpperCase().slice(0, 5);
    }

    const saved = loadSavedSession();
    if (saved?.name) {
      $("inputPlayerName").value = saved.name;
    }
    checkReconnectBanner();

    $("btnCreateRoom").addEventListener("click", () => {
      const name = $("inputPlayerName").value.trim() || "Pemain 1";
      sendAction({ type: "create_room", name });
    });

    $("btnJoinRoom").addEventListener("click", () => {
      const name = $("inputPlayerName").value.trim() || "Pemain";
      const code = $("inputRoomCode").value.trim().toUpperCase();
      if (code.length < 4) {
        toast("Masukkan kode room 5 huruf terlebih dahulu.", true);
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
    $("btnCopyInviteHeader").addEventListener("click", copyInvite);
    $("btnLeaveRoom").addEventListener("click", () => {
      if (confirm("Keluar dari room saat ini?")) leaveRoom();
    });

    $("btnSoundToggle").addEventListener("click", () => {
      state.soundOn = !state.soundOn;
      $("btnSoundToggle").textContent = state.soundOn ? "🔊" : "🔇";
    });

    $("btnRules").addEventListener("click", () => $("rulesModal").classList.remove("hidden"));
    $("btnOpenTrade").addEventListener("click", openTradeModal);
    $("btnSubmitTrade").addEventListener("click", submitTrade);

    $("chatForm").addEventListener("submit", (e) => {
      e.preventDefault();
      const text = $("chatInput").value.trim();
      if (!text) return;
      sendAction({ type: "chat", text });
      $("chatInput").value = "";
    });

    document.querySelectorAll(".tab-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        const tab = btn.dataset.tab;
        state.activeTab = tab;
        document.querySelectorAll(".tab-btn").forEach((b) => b.classList.remove("active"));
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
