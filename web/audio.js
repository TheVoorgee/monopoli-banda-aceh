// Semua efek suara disintesis di sini, jadi game tidak mengambil rekaman dari situs lain.
window.GameAudio = (() => {
  const PREF_SFX = "monopoli_suara";
  const PREF_MUSIC = "monopoli_musik";
  const MUSIC_VOLUME = 0.16;

  const read = (key, fallback) => {
    try {
      const raw = localStorage.getItem(key);
      return raw === null ? fallback : raw === "1";
    } catch {
      return fallback;
    }
  };
  const write = (key, on) => {
    try {
      localStorage.setItem(key, on ? "1" : "0");
    } catch (_) {}
  };

  let sfxOn = read(PREF_SFX, true);
  let musicOn = read(PREF_MUSIC, false);
  let ctx = null;
  let master = null;
  let noise = null;
  let musicBuffer = null;
  let musicNode = null;

  function audio() {
    if (!ctx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return null;
      ctx = new Ctx();
      master = ctx.createDynamicsCompressor();
      master.connect(ctx.destination);
      noise = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
      const data = noise.getChannelData(0);
      for (let i = 0; i < data.length; i += 1) data[i] = Math.random() * 2 - 1;
    }
    if (ctx.state === "suspended") ctx.resume().catch(() => {});
    return ctx;
  }

  /** Amplop naik cepat lalu meluruh; `at` dihitung dari sekarang dalam detik. */
  function envelope(at, length, volume, attack = 0.004) {
    const t = ctx.currentTime + at;
    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, t);
    gain.gain.exponentialRampToValueAtTime(volume, t + attack);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + length);
    gain.connect(master);
    return { t, gain };
  }

  function tone(freq, { at = 0, length = 0.2, volume = 0.2, type = "sine", to = freq, attack } = {}) {
    const { t, gain } = envelope(at, length, volume, attack);
    const osc = ctx.createOscillator();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, t);
    if (to !== freq) osc.frequency.exponentialRampToValueAtTime(to, t + length);
    osc.connect(gain);
    osc.start(t);
    osc.stop(t + length + 0.02);
    return osc;
  }

  function hiss({ at = 0, length = 0.05, volume = 0.2, freq = 1800, to = freq, q = 1.2, attack } = {}) {
    const { t, gain } = envelope(at, length, volume, attack);
    const src = ctx.createBufferSource();
    const filter = ctx.createBiquadFilter();
    src.buffer = noise;
    filter.type = "bandpass";
    filter.Q.value = q;
    filter.frequency.setValueAtTime(freq, t);
    if (to !== freq) filter.frequency.exponentialRampToValueAtTime(to, t + length);
    src.connect(filter);
    filter.connect(gain);
    src.start(t, Math.random() * 0.5, length + 0.05);
  }

  // Ketukan kayu: bunyi utama meja permainan, dipakai dadu dan bidak
  function knock(at, pitch, volume) {
    tone(420 * pitch, { at, length: 0.07, volume, to: 210 * pitch });
    hiss({ at, length: 0.025, volume: volume * 0.7, freq: 2600 * pitch });
  }

  function chime(freq, at, length, volume) {
    tone(freq, { at, length, volume });
    tone(freq * 2.76, { at, length: length * 0.4, volume: volume * 0.28 });
  }

  const SOUNDS = {
    dice() {
      for (let i = 0; i < 6; i += 1) knock(i * 0.055 + Math.random() * 0.02, 1.2 + Math.random() * 0.5, 0.12);
    },
    step: (rate) => knock(0, rate, 0.16),
    card() {
      hiss({ length: 0.14, volume: 0.2, freq: 900, to: 5200, q: 0.8, attack: 0.05 });
      hiss({ at: 0.13, length: 0.03, volume: 0.16, freq: 2400 });
    },
    gain() {
      chime(1319, 0, 0.22, 0.09);
      chime(1760, 0.08, 0.34, 0.1);
    },
    spend() {
      chime(988, 0, 0.16, 0.08);
      chime(740, 0.08, 0.26, 0.08);
    },
    loss() {
      tone(233, { length: 0.28, volume: 0.13, type: "triangle", to: 196 });
      tone(175, { at: 0.22, length: 0.5, volume: 0.14, type: "triangle", to: 123 });
    },
    // Dua ketukan gong kecil: cukup jelas dari tab lain, tidak mirip bunyi uang
    turn() {
      chime(587, 0, 0.5, 0.14);
      chime(880, 0.16, 0.7, 0.14);
    },
    bonus() {
      [523, 659, 784, 1047, 1319].forEach((f, i) => chime(f, i * 0.09, 0.55, 0.1));
    },
    // Klakson kapal: dua nada rendah yang bergesekan
    sabang() {
      [[0, 0.5], [0.65, 1.1]].forEach(([at, length]) => {
        [98, 123.5, 147].forEach((f) => tone(f, { at, length, volume: 0.1, type: "triangle", attack: 0.08 }));
      });
    },
    // Peluit juru parkir: nada tinggi yang bergetar karena biji di dalamnya
    whistle() {
      [[0, 0.16], [0.22, 0.42]].forEach(([at, length]) => {
        const osc = tone(2350, { at, length, volume: 0.09, attack: 0.02 });
        const wobble = ctx.createOscillator();
        const depth = ctx.createGain();
        wobble.frequency.value = 34;
        depth.gain.value = 190;
        wobble.connect(depth);
        depth.connect(osc.frequency);
        wobble.start(ctx.currentTime + at);
        wobble.stop(ctx.currentTime + at + length);
      });
    },
    win() {
      [[523, 0], [523, 0.14], [523, 0.28], [698, 0.42], [659, 0.66], [698, 0.8], [880, 0.94]].forEach(([f, at]) =>
        chime(f, at, at === 0.94 ? 1.3 : 0.3, 0.12)
      );
      [349, 440].forEach((f) => tone(f, { at: 0.94, length: 1.3, volume: 0.07, type: "triangle" }));
    },
  };

  function play(name, rate = 1) {
    if (!sfxOn || !audio()) return;
    // Sebelum ada sentuhan pertama browser menahan suara; jangan menumpuk bunyi yang sudah lewat
    if (ctx.state !== "running") return;
    SOUNDS[name]?.(rate);
  }

  function stopMusic() {
    musicNode?.source.stop();
    musicNode = null;
  }

  async function startMusic() {
    if (!musicOn || musicNode || !audio()) return;
    try {
      // Lagu baru diunduh saat dinyalakan, lalu diulang dari memori supaya sambungannya mulus
      musicBuffer ??= fetch("/audio/musik.mp3")
        .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(String(r.status)))))
        .then((buf) => new Promise((ok, no) => ctx.decodeAudioData(buf, ok, no)));
      const buffer = await musicBuffer;
      if (!musicOn || musicNode) return;
      const source = ctx.createBufferSource();
      const gain = ctx.createGain();
      source.buffer = buffer;
      source.loop = true;
      gain.gain.value = MUSIC_VOLUME;
      source.connect(gain);
      gain.connect(ctx.destination);
      source.start();
      musicNode = { source };
    } catch (_) {
      musicBuffer = null;
    }
  }

  // Browser baru mengizinkan suara setelah pemain menyentuh halaman
  const unlock = () => {
    audio();
    startMusic();
  };
  window.addEventListener("pointerdown", unlock);
  window.addEventListener("keydown", unlock);

  return {
    play,
    get sfxOn() {
      return sfxOn;
    },
    get musicOn() {
      return musicOn;
    },
    setSfx(on) {
      sfxOn = on;
      write(PREF_SFX, on);
      if (on) play("gain");
    },
    setMusic(on) {
      musicOn = on;
      write(PREF_MUSIC, on);
      if (on) startMusic();
      else stopMusic();
    },
  };
})();
