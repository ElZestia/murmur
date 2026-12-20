// Prime Video: no media metadata, so the title shown over the player. Show or film is the title, the episode the artist.
// The player hides that text while its controls are idle, so the last one seen on this page is kept.
let last = { path: "", show: null };

function readShow() {
  const title = document.querySelector(".atvwebplayersdk-title-text");
  const episode = document.querySelector(".atvwebplayersdk-subtitle-text");
  if (title && title.textContent.trim()) {
    last = { path: location.pathname, show: { title: title.textContent.trim(), artist: episode ? episode.textContent.trim() : "" } };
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
