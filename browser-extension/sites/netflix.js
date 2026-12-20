// Netflix: no media metadata, so the title shown over the player. Show or film is the title, the episode the artist.
// The player hides that text while its controls are idle, so the last one seen on this page is kept.
let last = { path: "", show: null };

function readShow() {
  const el = document.querySelector('[data-uia="video-title"]');
  if (el) {
    const parts = [...el.children].map((e) => e.textContent.trim()).filter(Boolean);
    const show = parts.length > 1 ? { title: parts[0], artist: parts.slice(1).join(" ") } : { title: el.textContent.trim(), artist: "" };
    if (show.title) last = { path: location.pathname, show };
  }
  return last.path === location.pathname ? last.show : null;
}

const SITE = {
  read(meta) {
    const show = readShow();
    const title = (meta && meta.title) || (show && show.title);
    if (!title) return null;
    return { title, artist: (meta && meta.artist) || (show && show.artist), thumbnail: artwork(meta), url: location.origin + location.pathname };
  },
};
