// Picks one tab to report: a playing one over a paused one, then the most recent. Sends it to the app.
const PORT = 47831;
const STALE_MS = 10000;
const states = new Map(); // "tab id:frame id" -> { state, at }; Crunchyroll plays in an iframe next to the page

// the streaming sites share what you watch, so they start off
const DEFAULT_PREFS = { youtube: true, music: true, crunchyroll: false, netflix: false, prime: false, paused: true, links: true };
const SOURCE_PREF = {
  "www.youtube.com": "youtube",
  "music.youtube.com": "music",
  "www.crunchyroll.com": "crunchyroll",
  "static.crunchyroll.com": "crunchyroll",
  "www.netflix.com": "netflix",
  "www.primevideo.com": "prime",
};

async function loadPrefs() {
  const { prefs } = await chrome.storage.local.get("prefs");
  return { ...DEFAULT_PREFS, ...prefs };
}

function pick(prefs) {
  const now = Date.now();
  let best = null;
  for (const entry of states.values()) {
    if (now - entry.at > STALE_MS) continue;
    const s = entry.state;
    if (!prefs[SOURCE_PREF[s.source]] || (s.paused && !prefs.paused)) continue;
    if (!best || (!entry.state.paused && best.state.paused) || (entry.state.paused === best.state.paused && entry.at > best.at)) {
      best = entry;
    }
  }
  if (!best) return { clear: true };
  // without links the app has no video to show and falls back to its own cover lookup
  return prefs.links ? best.state : { ...best.state, thumbnail: "", url: "" };
}

async function post(payload) {
  const { token } = await chrome.storage.local.get("token");
  if (!token) return null;
  return fetch(`http://127.0.0.1:${PORT}/state`, {
    method: "POST",
    headers: { "X-Token": token, "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  }).then((r) => r.status).catch(() => null); // null: the app is not running; the next report tries again
}

// Stores one frame's reading. The player iframe has no title of its own, so the page's tab title stands in.
// shortcut: the tab title is cleaned for Crunchyroll's "Watch ... - Crunchyroll" shape only; check it against real pages.
const pageArt = new Map(); // tab id -> the page's own picture (Crunchyroll)

function record(tab, frameId, state) {
  const key = `${tab.id}:${frameId}`;
  if (state.clear) return states.delete(key);
  if (!state.thumbnail && pageArt.has(tab.id)) state = { ...state, thumbnail: pageArt.get(tab.id) };
  if (!state.title) {
    const title = (tab.title || "").replace(/^Watch\s+/i, "").replace(/\s+[-|]\s+Crunchyroll$/i, "").trim();
    if (!title) return states.delete(key);
    state = { ...state, title, url: state.url || (tab.url || "").split(/[?#]/)[0] };
  }
  states.set(key, { state, at: Date.now() });
}

chrome.runtime.onMessage.addListener((msg, sender) => {
  if (msg.pageArt) return void (sender.tab && pageArt.set(sender.tab.id, msg.pageArt));
  record(sender.tab || { id: 0 }, sender.frameId || 0, msg);
  loadPrefs().then((prefs) => publish(pick(prefs)));
});

chrome.tabs.onRemoved.addListener(async (id) => {
  pageArt.delete(id);
  for (const key of states.keys()) if (key.startsWith(`${id}:`)) states.delete(key);
  publish(pick(await loadPrefs()));
});

// a changed option applies at once instead of at the next 2-second report
chrome.storage.onChanged.addListener(async (changes, area) => {
  if (area === "local" && changes.prefs) publish(pick(await loadPrefs()));
});

// What was detected goes to the options page; the app gets the same payload, or null when it is not running.
async function publish(payload) {
  await chrome.storage.session.set({ detected: { ...payload, at: Date.now() } });
  return post(payload);
}
