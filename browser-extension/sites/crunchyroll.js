// Crunchyroll: the player may sit in an iframe (static.crunchyroll.com) that cannot see the page.
// So no title here unless the browser gives one: the background worker fills it from the tab's title and address,
// and attaches the page's own picture, which the page (top frame) sends from here.
const SITE = {
  read(meta) {
    const top_ = window === top;
    return { title: (meta && meta.title) || "", artist: meta && meta.artist, thumbnail: artwork(meta), url: top_ ? location.origin + location.pathname : "" };
  },
  tick() {
    const art = window === top && document.querySelector('meta[property="og:image"]');
    if (art && art.content) chrome.runtime.sendMessage({ pageArt: art.content }).catch(() => {});
  },
};
