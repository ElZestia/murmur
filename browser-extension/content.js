// Reads the page's media state every 2 seconds and hands it to the background worker.
// What a site calls its title, artist, picture and link is in that site's file under sites/: the manifest loads
// exactly one of them before this script, and it defines SITE = { read(meta), tick?() }.
// read(meta) gets the browser's media metadata (or null) and returns { title, artist, album, thumbnail, url }, or null for nothing playing.
const INTERVAL_MS = 2000;

// the cover the browser shows for this track: the last artwork entry is usually the largest
function artwork(meta) {
  const art = ((meta && meta.artwork) || []).filter((a) => a.src).pop();
  return art ? art.src : "";
}

function readState() {
  // pages can hold several videos (previews); the one with a length is the player
  const videos = [...document.querySelectorAll("video")];
  const video = videos.find((v) => v.readyState > 0 && v.duration > 0) || videos[0];
  // an iframe without a video has nothing to say
  if (!video) return window === top ? { clear: true } : null;
  const found = SITE.read(navigator.mediaSession && navigator.mediaSession.metadata);
  if (!found) return { clear: true };
  return {
    title: found.title,
    artist: found.artist || "",
    album: found.album || "",
    duration: Number.isFinite(video.duration) ? video.duration : 0,
    position: video.currentTime || 0,
    paused: video.paused,
    thumbnail: found.thumbnail || "",
    url: found.url || "",
    source: location.hostname,
  };
}

setInterval(() => {
  if (SITE.tick) SITE.tick();
  const state = readState();
  if (state) chrome.runtime.sendMessage(state).catch(() => {});
}, INTERVAL_MS);
