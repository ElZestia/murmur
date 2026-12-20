// Options page: the token, which sites show on Discord, and what is playing now.
const PORT = 47831;
const TOKEN_SHAPE = /^[0-9a-f]{64}$/;
const PREF_DEFAULTS = { youtube: true, music: true, crunchyroll: false, netflix: false, prime: false, paused: true, links: true };
const SOURCE_NAME = {
  "music.youtube.com": "YouTube Music",
  "www.youtube.com": "YouTube",
  "www.netflix.com": "Netflix",
  "www.primevideo.com": "Prime Video",
  "www.crunchyroll.com": "Crunchyroll",
  "static.crunchyroll.com": "Crunchyroll",
};

const input = document.querySelector("#token");
const status = document.querySelector("#status");
const saveButton = document.querySelector("#save");
const checkButton = document.querySelector("#check");
const toggle = document.querySelector("#toggle");
const now = document.querySelector("#now");
const prefBoxes = document.querySelectorAll("[data-pref]");

function say(text, kind = "") {
  status.textContent = text;
  status.className = kind;
}

// ---- token ----
chrome.storage.local.get("token").then(({ token }) => {
  input.value = token || "";
});

toggle.addEventListener("click", () => {
  const hidden = input.type === "password";
  input.type = hidden ? "text" : "password";
  toggle.textContent = hidden ? "Hide" : "Show";
});

saveButton.addEventListener("click", async () => {
  const token = input.value.trim();
  if (!TOKEN_SHAPE.test(token)) return say("That is not a token. It is 64 characters, from the app's Settings.", "bad");
  await chrome.storage.local.set({ token });
  say("Saved. Check the connection next.", "ok");
});

// Sends a clear, which changes nothing in Discord; the app answers 204 when it accepts the token.
checkButton.addEventListener("click", async () => {
  const token = input.value.trim();
  if (!TOKEN_SHAPE.test(token)) return say("Paste the token first.", "bad");
  checkButton.disabled = true;
  say("Checking...");
  try {
    const res = await fetch(`http://127.0.0.1:${PORT}/state`, {
      method: "POST",
      headers: { "X-Token": token, "Content-Type": "application/json" },
      body: JSON.stringify({ clear: true }),
    });
    if (res.status === 204) say("Connected. The app accepted this token.", "ok");
    else if (res.status === 401) say("The app refused this token. Copy it again from Settings.", "bad");
    else say(`The app answered with ${res.status}. Try again after restarting it.`, "bad");
  } catch {
    say("Can't reach the app. Is it running?", "bad");
  } finally {
    checkButton.disabled = false;
  }
});

// ---- now playing: what the background worker last sent, refreshed every 2 seconds ----
function showNow(detected) {
  now.replaceChildren();
  const fresh = detected && !detected.clear && Date.now() - detected.at < 10000;
  if (!fresh) {
    now.textContent = "Nothing playing in the browser.";
    return;
  }
  const state = detected.paused ? "paused" : "playing";
  now.append(
    Object.assign(document.createElement("div"), { className: "title", textContent: detected.title }),
    Object.assign(document.createElement("div"), {
      className: "meta",
      textContent: `${detected.artist || "Unknown artist"} · ${SOURCE_NAME[detected.source] || "YouTube"} · ${state}`,
    }),
  );
}

async function refreshNow() {
  const { detected } = await chrome.storage.session.get("detected");
  showNow(detected);
}

refreshNow();
setInterval(refreshNow, 2000);

// ---- sites and options: saved on every change; the background worker re-publishes at once ----
chrome.storage.local.get("prefs").then(({ prefs }) => {
  for (const box of prefBoxes) box.checked = { ...PREF_DEFAULTS, ...prefs }[box.dataset.pref];
});

for (const box of prefBoxes) {
  box.addEventListener("change", () => {
    chrome.storage.local.set({ prefs: Object.fromEntries([...prefBoxes].map((b) => [b.dataset.pref, b.checked])) });
  });
}
