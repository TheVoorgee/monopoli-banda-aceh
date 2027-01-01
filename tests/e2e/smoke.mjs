import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

function loadPlaywright() {
  const candidates = [
    process.env.PLAYWRIGHT_MODULE,
    "playwright",
    "playwright-core",
  ].filter(Boolean);
  for (const name of candidates) {
    try {
      return require(name);
    } catch {
      // Lanjut ke kandidat berikutnya
    }
  }
  throw new Error(
    "Modul Playwright tidak ditemukan. Pasang `playwright` atau atur PLAYWRIGHT_MODULE/NODE_PATH."
  );
}

const { chromium } = loadPlaywright();
const BASE_URL = (process.env.BASE_URL || "http://127.0.0.1:3000").replace(/\/+$/, "");

function assert(cond, message) {
  if (!cond) {
    throw new Error(`ASSERT GAGAL: ${message}`);
  }
}

function attachErrorTrap(page, label, errors) {
  page.on("pageerror", (err) => {
    errors.push(`[${label} pageerror] ${err.message}`);
  });
  page.on("console", (msg) => {
    if (msg.type() === "error") {
      errors.push(`[${label} console.error] ${msg.text()}`);
    }
  });
}

async function assertNoHorizontalOverflow(page, label) {
  const { scrollWidth, clientWidth } = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
  }));
  assert(
    scrollWidth <= clientWidth,
    `${label} meluber horizontal (${scrollWidth} > ${clientWidth})`
  );
}

async function run() {
  const executablePath = process.env.CHROMIUM_PATH || undefined;
  const browser = await chromium.launch({
    headless: true,
    executablePath,
  });
  const errors = [];

  try {
    // 1. Desktop (1280x720): buat room, pilih bidak, tambah bot, Mulai cepat, kocok dadu
    const desktopCtx = await browser.newContext({ viewport: { width: 1280, height: 720 } });
    const host = await desktopCtx.newPage();
    attachErrorTrap(host, "desktop", errors);

    await host.goto(BASE_URL, { waitUntil: "networkidle" });
    await assertNoHorizontalOverflow(host, "landing desktop");

    await host.fill("#inputPlayerName", "Rafi");
    await host.click("#btnCreateRoom");
    await host.waitForSelector("#lobbyPanel:not(.hidden)", { timeout: 10000 });
    const roomCode = (await host.textContent("#lobbyRoomCode")).trim();
    assert(/^[A-Z0-9]{5}$/.test(roomCode), `kode room tidak valid: "${roomCode}"`);

    await host.click('[data-pick-token="pawn"]');
    await host.waitForSelector('[data-pick-token="pawn"].active', { timeout: 5000 });

    await host.click("#btnAddBot");
    await host.waitForFunction(
      () => document.getElementById("lobbyPlayerCount")?.textContent?.trim() === "2",
      undefined,
      { timeout: 5000 }
    );

    await host.click("#btnStartGame");
    await host.waitForSelector("#startModal:not(.hidden)", { timeout: 5000 });
    await host.click('label.seg:has(input[name="startStyle"][value="fast"])');
    await host.locator("#startForm button[type='submit']").click();
    await host.waitForSelector("#app.mode-playing", { timeout: 10000 });
    await host.waitForFunction(
      () => (document.getElementById("hudRoundPill")?.textContent || "").includes("Ronde 1"),
      undefined,
      { timeout: 5000 }
    );
    await assertNoHorizontalOverflow(host, "playing desktop");

    const beforeLog = (await host.textContent("#gameLogList")) || "";
    const rollBtn = host.locator("#actionDock .btn-primary").first();
    await rollBtn.waitFor({ state: "visible", timeout: 5000 });
    await rollBtn.click();
    await host.waitForFunction(
      (prev) => (document.getElementById("gameLogList")?.textContent || "") !== prev,
      beforeLog,
      { timeout: 10000 }
    );

    // 2. HP (375x812): penonton masuk lewat link undangan, cek layout, kirim obrolan
    const mobileCtx = await browser.newContext({ viewport: { width: 375, height: 812 } });
    const viewer = await mobileCtx.newPage();
    attachErrorTrap(viewer, "mobile", errors);

    await viewer.goto(`${BASE_URL}/?room=${roomCode}`, { waitUntil: "networkidle" });
    await viewer.waitForSelector("#landingPanel:not(.hidden)", { timeout: 10000 });
    await viewer.fill("#inputPlayerName", "Cut Nadia");
    await viewer.click("#btnJoinRoom");
    await viewer.waitForSelector("#app.mode-playing", { timeout: 10000 });
    await viewer.waitForFunction(
      () => document.body.innerText.includes("Kamu menonton"),
      undefined,
      { timeout: 10000 }
    );
    await assertNoHorizontalOverflow(viewer, "spectator mobile");

    const chatInputVisible = await viewer.locator("#chatInput").isVisible();
    if (!chatInputVisible) {
      await viewer.click("#activityToggleBtn");
    }
    await viewer.click('.act-tab[data-act="chat"]');
    await viewer.fill("#chatInput", "semangat!");
    await viewer.locator("#chatForm button[type='submit']").click();

    await host.waitForFunction(
      () => (document.getElementById("chatMessages")?.textContent || "").includes("Cut Nadia (penonton)"),
      undefined,
      { timeout: 10000 }
    );

    await desktopCtx.close();
    await mobileCtx.close();

    assert(errors.length === 0, `Ditemukan error browser:\n${errors.join("\n")}`);
    console.log(`E2E smoke OK (room ${roomCode}, desktop 1280x720 + mobile 375x812, 0 error).`);
  } finally {
    await browser.close();
  }
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
