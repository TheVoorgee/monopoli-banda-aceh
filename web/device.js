/* Hal yang bergantung pada perangkat: tanda giliran, layar tetap menyala, dan pemasangan ke layar utama.
   Pilihan pemain diingat per perangkat. Yang tidak didukung browser dilewati tanpa pesan galat. */
window.Device = (() => {
  const PREF_ALERT = "monopoli_tanda_giliran";
  const PREF_AWAKE = "monopoli_layar_menyala";
  const BLINK_MS = 1000;

  const read = (key) => {
    try {
      return localStorage.getItem(key) !== "off";
    } catch {
      return true;
    }
  };
  const save = (key, on) => {
    try {
      localStorage.setItem(key, on ? "on" : "off");
    } catch {
      /* mode penyamaran: pilihannya berlaku sampai halaman ditutup */
    }
  };

  // ---------- Tanda giliran ----------
  let alertOn = read(PREF_ALERT);
  let title = document.title;
  let waiting = false;
  let blinkTimer = null;

  /** Judul tab berkedip hanya selagi tab tertutup tab lain, karena di sana bunyi saja mudah terlewat. */
  function syncTitle() {
    const blink = alertOn && waiting && document.hidden;
    if (!blink) {
      clearInterval(blinkTimer);
      blinkTimer = null;
      document.title = title;
    } else if (!blinkTimer) {
      let on = false;
      blinkTimer = setInterval(() => {
        on = !on;
        document.title = on ? "Giliranmu" : title;
      }, BLINK_MS);
    }
  }

  function setTitle(text, isWaiting) {
    title = text;
    waiting = isWaiting;
    syncTitle();
  }

  function announceTurn() {
    if (!alertOn) return;
    window.GameAudio.play("turn", 1);
    // iPhone tidak punya API getar; browser lain menolaknya sebelum halaman pernah disentuh
    if (navigator.userActivation?.hasBeenActive) navigator.vibrate?.([90, 60, 90]);
  }

  function setAlert(on) {
    alertOn = on;
    save(PREF_ALERT, on);
    syncTitle();
  }

  // ---------- Layar tetap menyala ----------
  const canStayAwake = "wakeLock" in navigator;
  let awakeOn = read(PREF_AWAKE);
  let playing = false;
  let lock = null;
  let asking = false;

  /** Browser melepas kuncinya sendiri tiap kali tab disembunyikan, jadi diminta ulang saat kembali. */
  async function syncAwake() {
    const wanted = canStayAwake && awakeOn && playing && !document.hidden;
    if (!wanted) {
      lock?.release().catch(() => {});
      lock = null;
      return;
    }
    if (lock || asking) return;
    asking = true;
    try {
      lock = await navigator.wakeLock.request("screen");
      lock.addEventListener("release", () => (lock = null));
    } catch {
      /* ditolak, misalnya karena mode hemat baterai */
    }
    asking = false;
  }

  function setPlaying(on) {
    playing = on;
    syncAwake();
  }

  function setAwake(on) {
    awakeOn = on;
    save(PREF_AWAKE, on);
    syncAwake();
  }

  document.addEventListener("visibilitychange", () => {
    syncTitle();
    syncAwake();
  });

  // ---------- Pemasangan ke layar utama ----------
  let installPrompt = null;
  let onInstallChange = () => {};
  const isInstalled = () => window.matchMedia("(display-mode: standalone)").matches || navigator.standalone === true;
  // iPhone dan iPad hanya bisa memasang lewat menu Bagikan; `standalone` cuma ada di sana
  const isApple = "standalone" in navigator && navigator.maxTouchPoints > 0;

  window.addEventListener("beforeinstallprompt", (e) => {
    e.preventDefault();
    installPrompt = e;
    onInstallChange();
  });
  window.addEventListener("appinstalled", () => {
    installPrompt = null;
    onInstallChange();
  });

  return {
    canStayAwake,
    get alertOn() {
      return alertOn;
    },
    get awakeOn() {
      return awakeOn;
    },
    /** "button" = bisa dipasang sekarang, "share" = lewat menu Bagikan, null = tidak perlu ditawarkan */
    get installVia() {
      if (isInstalled()) return null;
      return installPrompt ? "button" : isApple ? "share" : null;
    },
    set onInstallChange(fn) {
      onInstallChange = fn;
    },
    install: () => installPrompt?.prompt(),
    setTitle,
    announceTurn,
    setAlert,
    setAwake,
    setPlaying,
  };
})();
