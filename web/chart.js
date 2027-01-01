/* Grafik kekayaan per ronde di layar akhir: satu garis per pemain, bidaknya duduk di ujung garis.
   Dua warna pemain (Raja dan Pion) berdekatan, jadi bidak dan tooltip yang membedakan, bukan warna saja. */
window.WorthChart = (() => {
  const MARK = 20; // garis tengah bidak di ujung garis
  const TOP = 14;
  const BOTTOM = 26;
  const LEFT = 64;
  const RIGHT = 44;

  /** Langkah sumbu yang enak dibaca: 1, 2, atau 5 dikali kelipatan sepuluh. */
  function niceStep(span, count) {
    const raw = span / count;
    const unit = 10 ** Math.floor(Math.log10(raw));
    return [1, 2, 5, 10].map((n) => n * unit).find((step) => step >= raw);
  }

  /** Menggeser posisi yang bertumpuk sampai berjarak `gap`, tetap di antara `lo` dan `hi`. */
  function spread(items, gap, lo, hi) {
    items.sort((a, b) => a.pos - b.pos);
    items.forEach((it, i) => {
      it.pos = Math.max(it.pos, i ? items[i - 1].pos + gap : lo);
    });
    for (let i = items.length - 1, limit = hi; i >= 0; i -= 1, limit = items[i + 1].pos - gap) {
      items[i].pos = Math.min(items[i].pos, limit);
    }
  }

  /**
   * players: [{ id, name, color, out }], `out` = ronde bangkrut atau null
   * worth: worth[ronde][id pemain]
   */
  function render(host, { players, worth, piece, format, escape }) {
    const last = Math.max(1, worth.length - 1);
    const endOf = (p) => (p.out === null ? worth.length - 1 : Math.min(p.out, worth.length - 1));
    const top = Math.max(1, ...worth.flat());
    let width = 0;
    let cursor = null;
    let lit = null;

    host.classList.add("worth-chart");
    host.innerHTML = `<div class="chart-plot"></div><div class="chart-tip hidden" role="status"></div>`;
    const plot = host.firstElementChild;
    const tip = host.lastElementChild;

    const height = () => (width < 480 ? 220 : 360);
    const x = (round) => LEFT + (round / last) * (width - LEFT - RIGHT);
    const scaleTop = () => {
      const step = niceStep(top, 5);
      return { step, max: Math.ceil(top / step) * step };
    };
    const y = (value) => TOP + (1 - value / scaleTop().max) * (height() - TOP - BOTTOM);

    function draw() {
      const { step, max } = scaleTop();
      const rows = [];
      for (let v = 0; v <= max + step / 2; v += step) {
        rows.push(
          `<line class="chart-grid${v === 0 ? " base" : ""}" x1="${LEFT}" x2="${width - RIGHT}" y1="${y(v)}" y2="${y(v)}"/>` +
            `<text class="chart-tick" x="${LEFT - 8}" y="${y(v) + 4}" text-anchor="end">${format(v)}</text>`
        );
      }
      const every = Math.max(1, niceStep(last, width < 480 ? 4 : 8));
      for (let r = 0; r <= last; r += every) {
        rows.push(
          `<text class="chart-tick" x="${x(r)}" y="${height() - 6}" text-anchor="middle">${r === 0 ? "Awal" : r}</text>`
        );
      }

      // Yang bertahan berjajar di kanan, yang bangkrut duduk di garis nol pada ronde terakhirnya
      const marks = players.map((p) => ({ p, x: x(endOf(p)), y: y(worth[endOf(p)][p.id]) }));
      const alive = marks.filter((m) => m.p.out === null).map((m) => ({ m, pos: m.y }));
      const fallen = marks.filter((m) => m.p.out !== null).map((m) => ({ m, pos: m.x }));
      spread(alive, MARK + 2, MARK / 2, height() - BOTTOM);
      spread(fallen, MARK + 2, LEFT + MARK / 2, width - RIGHT);

      const lines = players.map((p) => {
        const points = [];
        for (let r = 0; r <= endOf(p); r += 1) points.push(`${x(r).toFixed(1)},${y(worth[r][p.id]).toFixed(1)}`);
        return `<polyline class="chart-line" data-player="${p.id}" points="${points.join(" ")}" stroke="${p.color}"/>`;
      });
      const ends = [
        ...alive.map(({ m, pos }) => ({ m, cx: width - RIGHT + 24, cy: pos })),
        ...fallen.map(({ m, pos }) => ({ m, cx: pos, cy: y(0) })),
      ].map(({ m, cx, cy }) => {
        const leader = m.p.out === null ? `<path class="chart-leader" d="M${m.x} ${m.y}L${cx} ${cy}" stroke="${m.p.color}"/>` : "";
        return (
          `<g class="chart-end" data-player="${m.p.id}">${leader}<circle cx="${cx}" cy="${cy}" r="${MARK / 2}" fill="${m.p.color}"/>` +
          `<g transform="translate(${cx - 7} ${cy - 7})">${piece(m.p.id, 14)}</g></g>`
        );
      });

      const summary = players.map((p) => `${p.name} ${p.out === null ? format(worth[last]?.[p.id] ?? 0) : `bangkrut di ronde ${p.out}`}`);
      plot.innerHTML =
        `<svg width="${width}" height="${height()}" role="img" tabindex="0" aria-label="${escape(`Kekayaan per ronde. ${summary.join(", ")}. Panah kiri dan kanan untuk melihat tiap ronde.`)}">` +
        `${rows.join("")}<line class="chart-cross" y1="${TOP}" y2="${height() - BOTTOM}"/>${lines.join("")}${ends.join("")}<g class="chart-dots"></g></svg>`;
      highlight(lit);
      point(cursor);
    }

    function point(round) {
      cursor = round;
      const svg = plot.firstElementChild;
      const cross = svg.querySelector(".chart-cross");
      const dots = svg.querySelector(".chart-dots");
      tip.classList.toggle("hidden", round === null);
      cross.classList.toggle("on", round !== null);
      dots.innerHTML = "";
      if (round === null) return;

      const at = x(round);
      cross.setAttribute("x1", at);
      cross.setAttribute("x2", at);
      const values = players
        .map((p) => ({ p, value: worth[round][p.id], gone: round > endOf(p) }))
        .sort((a, b) => b.value - a.value);
      dots.innerHTML = values
        .filter((v) => !v.gone)
        .map((v) => `<circle cx="${at}" cy="${y(v.value)}" r="4" fill="${v.p.color}"/>`)
        .join("");
      tip.innerHTML =
        `<div class="chart-tip-title">${round === 0 ? "Modal awal" : `Ronde ${round}`}</div>` +
        values
          .map(
            (v) =>
              `<div class="chart-tip-row"><span class="chart-key" style="background:${v.p.color}"></span><strong>${v.p.out !== null && round >= endOf(v.p) ? "Bangkrut" : format(v.value)}</strong><span>${escape(v.p.name)}</span></div>`
          )
          .join("");
      const side = at > width / 2 ? at - 12 - tip.offsetWidth : at + 12;
      tip.style.left = `${Math.max(0, Math.min(side, width - tip.offsetWidth))}px`;
    }

    /** Menonjolkan satu pemain; `null` menampilkan semuanya lagi. */
    function highlight(id) {
      lit = id;
      plot.querySelectorAll("[data-player]").forEach((el) => {
        el.classList.toggle("dim", id !== null && Number(el.dataset.player) !== id);
      });
    }

    const follow = (e) => {
      const box = plot.getBoundingClientRect();
      const share = (e.clientX - box.left - LEFT) / (width - LEFT - RIGHT);
      const round = Math.round(Math.max(0, Math.min(1, share)) * (worth.length - 1));
      if (round !== cursor) point(round);
    };
    plot.addEventListener("pointermove", follow);
    plot.addEventListener("pointerdown", follow);
    plot.addEventListener("pointerleave", () => point(null));
    plot.addEventListener("focusout", () => point(null));
    plot.addEventListener("keydown", (e) => {
      const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
      if (!step) return;
      e.preventDefault();
      const from = cursor ?? (step > 0 ? -1 : worth.length);
      point(Math.max(0, Math.min(worth.length - 1, from + step)));
    });
    new ResizeObserver(() => {
      if (!host.clientWidth || host.clientWidth === width) return;
      width = host.clientWidth;
      requestAnimationFrame(draw);
    }).observe(host);

    return { highlight };
  }

  return { render };
})();
