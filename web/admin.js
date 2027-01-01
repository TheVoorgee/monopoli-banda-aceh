(() => {
  const TOKEN_KEY = "monopoli_admin_token_v1";
  const $ = (id) => document.getElementById(id);

  const state = {
    token: sessionStorage.getItem(TOKEN_KEY) || "",
    overview: null,
    pollTimer: null,
  };

  function icon(name, size = 16) {
    return `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${window.ICONS[name] || ""}</svg>`;
  }

  function esc(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function formatDuration(secs) {
    const s = Math.max(0, Math.floor(Number(secs || 0)));
    if (s < 60) return `${s} dtk`;
    const m = Math.floor(s / 60);
    if (m < 60) return `${m} mnt ${s % 60} dtk`;
    const h = Math.floor(m / 60);
    return `${h} jam ${m % 60} mnt`;
  }

  function formatRp(n) {
    const val = Number(n || 0);
    if (val === 0) return "0";
    const neg = val < 0;
    const abs = Math.abs(Math.round(val));
    if (abs >= 1000) {
      const k = Math.round(abs / 1000)
        .toString()
        .replace(/\B(?=(\d{3})+(?!\d))/g, ".");
      return (neg ? "-" : "") + k + "k";
    }
    return (neg ? "-" : "") + String(abs);
  }

  function toast(msg, isError = false) {
    const el = document.createElement("div");
    el.className = "toast" + (isError ? " error" : "");
    el.textContent = msg;
    $("toastArea").appendChild(el);
    setTimeout(() => el.remove(), 4200);
  }

  function setToken(tok) {
    state.token = tok || "";
    if (state.token) sessionStorage.setItem(TOKEN_KEY, state.token);
    else sessionStorage.removeItem(TOKEN_KEY);
  }

  async function api(path, options = {}) {
    const headers = { ...(options.headers || {}) };
    if (state.token) headers.Authorization = `Bearer ${state.token}`;
    if (options.body !== undefined) headers["Content-Type"] = "application/json";
    const res = await fetch(path, {
      method: options.method || "GET",
      headers,
      body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
    });
    const data = await res.json().catch(() => ({}));
    if (res.status === 401 && path !== "/api/admin/login") {
      setToken("");
      stopPolling();
      showView("login");
      toast(data.message || "Sesi admin berakhir, silakan masuk lagi.", true);
      throw new Error("unauthorized");
    }
    if (!res.ok) {
      const msg = data.message || `Permintaan gagal (${res.status})`;
      throw new Error(msg);
    }
    return data;
  }

  function showView(mode) {
    $("adminDisabledCard").classList.toggle("hidden", mode !== "disabled");
    $("adminLoginCard").classList.toggle("hidden", mode !== "login");
    $("adminDashboard").classList.toggle("hidden", mode !== "dashboard");
    $("btnAdminRefresh").classList.toggle("hidden", mode !== "dashboard");
    $("btnAdminLogout").classList.toggle("hidden", mode !== "dashboard");
  }

  function stopPolling() {
    if (state.pollTimer) {
      clearInterval(state.pollTimer);
      state.pollTimer = null;
    }
  }

  function startPolling() {
    stopPolling();
    state.pollTimer = setInterval(() => {
      if (state.token && !document.hidden) loadOverview(true);
    }, 5000);
  }

  function renderHeaderMeta(version, envLabel) {
    $("adminVersionLine").textContent = `Monopoli Banda Aceh • ${version || "-"}`;
    const badge = $("adminEnvBadge");
    if (envLabel) {
      badge.textContent = envLabel.toUpperCase();
      badge.classList.remove("hidden");
    } else {
      badge.classList.add("hidden");
    }
  }

  function renderOverview(ov) {
    state.overview = ov;
    renderHeaderMeta(ov.version, ov.env_label);

    $("statActiveRooms").textContent = String(ov.active_rooms);
    $("statUpdateHint").textContent =
      ov.active_rooms === 0
        ? "Aman — auto-update siap jalan"
        : `Menahan update (${ov.active_rooms} room aktif)`;
    $("statUpdateHint").className = `muted-xs ${ov.active_rooms === 0 ? "text-good" : "text-warn"}`;

    $("statOnlinePlayers").textContent = String(ov.online_players);
    $("statTotalRooms").textContent = `${ov.total_rooms} total room di memori`;

    $("statVersion").textContent = ov.version;
    $("statUptime").textContent = `Aktif ${formatDuration(ov.uptime_secs)}`;

    $("statMaintenance").textContent = ov.maintenance ? "Aktif" : "Mati";
    $("statMaintenance").className = ov.maintenance ? "text-warn" : "";
    $("statMaintenanceSub").textContent = ov.maintenance
      ? ov.maintenance_message || "Pembuatan room baru ditahan"
      : "Pemain bebas membuat room baru";

    const mBtn = $("btnToggleMaintenance");
    mBtn.textContent = ov.maintenance ? "Matikan Maintenance" : "Nyalakan Maintenance";
    mBtn.className = ov.maintenance ? "btn-primary" : "btn-secondary";
    if (ov.maintenance_message && document.activeElement !== $("maintenanceMsgInput")) {
      $("maintenanceMsgInput").value = ov.maintenance_message;
    }

    const nowText = new Date().toLocaleTimeString("id-ID", { hour12: false });
    $("adminLastSync").textContent = `Terakhir diperbarui ${nowText} • auto 5 dtk`;

    const listEl = $("adminRoomsList");
    if (!ov.rooms || ov.rooms.length === 0) {
      listEl.innerHTML = `<div class="empty-note">Tidak ada room aktif saat ini. Server bebas di-update kapan saja.</div>`;
      return;
    }

    listEl.innerHTML = ov.rooms
      .map((r) => {
        const badges = [];
        badges.push(`<span class="admin-pill">${esc(r.phase_label)}</span>`);
        if (r.blocks_update) {
          badges.push(`<span class="admin-pill warn">Menahan update</span>`);
        } else {
          badges.push(`<span class="admin-pill good">Aman update</span>`);
        }
        if (r.empty_for_secs !== null && r.empty_for_secs !== undefined) {
          badges.push(`<span class="admin-pill muted">Kosong ${formatDuration(r.empty_for_secs)}</span>`);
        } else {
          badges.push(`<span class="admin-pill muted">${r.online_count} online</span>`);
        }
        if (r.spectator_count) {
          badges.push(`<span class="admin-pill muted">${r.spectator_count} penonton</span>`);
        }

        const playersHtml = r.players.length
          ? r.players
              .map((p) => {
                const tags = [];
                if (p.is_host) tags.push("Host");
                if (p.is_bot) tags.push("Bot");
                else if (p.connected) tags.push("Online");
                else if (p.disconnected_for_secs != null) tags.push(`Terputus ${formatDuration(p.disconnected_for_secs)}`);
                else tags.push("Terputus");
                if (p.autopilot) tags.push("Otomatis");
                if (p.bankrupt) tags.push("Bangkrut");

                const canKick = !p.is_bot || r.phase === "lobby";
                const kickBtn = canKick
                  ? `<button type="button" class="btn-danger btn-sm" data-kick-room="${esc(r.code)}" data-kick-pid="${p.id}" data-kick-name="${esc(p.name)}">Kick</button>`
                  : `<span class="muted-xs">Bot aktif</span>`;

                return `
                  <div class="admin-player-row">
                    <span class="admin-dot" style="background:${esc(p.color)}"></span>
                    <div class="admin-player-main">
                      <strong>${esc(p.name)}</strong>
                      <span class="muted-xs">${esc(tags.join(" • "))}${r.phase === "playing" ? ` • Kas ${formatRp(p.cash)}` : ""}</span>
                    </div>
                    ${kickBtn}
                  </div>`;
              })
              .join("")
          : `<div class="empty-note">Tidak ada pemain</div>`;

        return `
          <article class="admin-room-card">
            <div class="admin-room-head">
              <div>
                <div class="admin-room-code">#${esc(r.code)}</div>
                <div class="admin-badges">${badges.join("")}</div>
              </div>
              <button type="button" class="btn-danger btn-sm" data-close-room="${esc(r.code)}">
                ${icon("x", 15)} Tutup Room
              </button>
            </div>
            <div class="admin-player-list">${playersHtml}</div>
          </article>`;
      })
      .join("");

    listEl.querySelectorAll("[data-kick-room]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const code = btn.dataset.kickRoom;
        const pid = Number(btn.dataset.kickPid);
        const name = btn.dataset.kickName;
        if (!confirm(`Keluarkan ${name} dari room #${code}?`)) return;
        try {
          const res = await api(`/api/admin/rooms/${encodeURIComponent(code)}/kick`, {
            method: "POST",
            body: { player_id: pid },
          });
          toast(res.message);
          await loadOverview(true);
        } catch (err) {
          if (err.message !== "unauthorized") toast(err.message, true);
        }
      });
    });

    listEl.querySelectorAll("[data-close-room]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const code = btn.dataset.closeRoom;
        if (!confirm(`Tutup paksa room #${code}? Semua pemain di room ini akan dikeluarkan.`)) return;
        try {
          const res = await api(`/api/admin/rooms/${encodeURIComponent(code)}/close`, {
            method: "POST",
            body: { reason: "Room ditutup oleh admin untuk pembaruan server." },
          });
          toast(res.message);
          await loadOverview(true);
        } catch (err) {
          if (err.message !== "unauthorized") toast(err.message, true);
        }
      });
    });
  }

  async function loadOverview(silent = false) {
    try {
      const ov = await api("/api/admin/overview");
      showView("dashboard");
      renderOverview(ov);
    } catch (err) {
      if (!silent && err.message !== "unauthorized") {
        toast(err.message, true);
      }
    }
  }

  async function init() {
    document.querySelectorAll("[data-icon]").forEach((el) => {
      el.outerHTML = icon(el.dataset.icon, Number(el.dataset.size) || 18);
    });

    let info = null;
    try {
      const res = await fetch("/api/info");
      info = await res.json();
      renderHeaderMeta(info.version, info.env_label);
    } catch (_) {}

    if (info && !info.admin_enabled) {
      showView("disabled");
      return;
    }

    if (state.token) {
      await loadOverview(true);
      if (state.token) startPolling();
    } else {
      showView("login");
      $("adminPasswordInput").focus();
    }

    $("adminLoginForm").addEventListener("submit", async (e) => {
      e.preventDefault();
      const password = $("adminPasswordInput").value;
      const btn = $("btnAdminLogin");
      btn.disabled = true;
      try {
        const res = await api("/api/admin/login", {
          method: "POST",
          body: { password },
        });
        setToken(res.token);
        $("adminPasswordInput").value = "";
        toast("Berhasil masuk sebagai Admin.");
        await loadOverview();
        startPolling();
      } catch (err) {
        toast(err.message, true);
      } finally {
        btn.disabled = false;
      }
    });

    $("btnAdminRefresh").addEventListener("click", () => loadOverview());

    $("btnAdminLogout").addEventListener("click", async () => {
      try {
        await api("/api/admin/logout", { method: "POST" });
      } catch (_) {}
      setToken("");
      stopPolling();
      showView("login");
      toast("Keluar dari panel admin.");
    });

    $("btnToggleMaintenance").addEventListener("click", async () => {
      const next = !state.overview?.maintenance;
      const message = $("maintenanceMsgInput").value.trim() || null;
      try {
        const res = await api("/api/admin/maintenance", {
          method: "POST",
          body: { enabled: next, message },
        });
        toast(res.message);
        await loadOverview(true);
      } catch (err) {
        if (err.message !== "unauthorized") toast(err.message, true);
      }
    });

    $("btnCleanupIdle").addEventListener("click", async () => {
      try {
        const res = await api("/api/admin/cleanup", { method: "POST" });
        toast(res.message);
        await loadOverview(true);
      } catch (err) {
        if (err.message !== "unauthorized") toast(err.message, true);
      }
    });

    $("broadcastForm").addEventListener("submit", async (e) => {
      e.preventDefault();
      const message = $("broadcastInput").value.trim();
      if (!message) return;
      try {
        const res = await api("/api/admin/broadcast", {
          method: "POST",
          body: { message },
        });
        $("broadcastInput").value = "";
        toast(res.message);
        await loadOverview(true);
      } catch (err) {
        if (err.message !== "unauthorized") toast(err.message, true);
      }
    });
  }

  init();
})();
