// YouTube and YouTube Music: the browser's media metadata, plus the video's still image and watch page,
// so the app can show the video instead of an Apple Music match.
// The playing video's ID is in the address on a watch page; YouTube Music home and playlist pages have none, so the player bar's title link gives it.
function playingId() {
  const fromUrl = new URL(location.href).searchParams.get("v");
  const link = document.querySelector('ytmusic-player-bar a[href*="watch?v="]');
  const id = fromUrl || (link ? new URL(link.getAttribute("href"), location.href).searchParams.get("v") : null);
  // only letters, digits, - and _ go into the image address, as the app checks too
  return id && /^[\w-]+$/.test(id) ? id : null;
}

const SITE = {
  read(meta) {
    if (!meta || !meta.title) return null;
    const id = playingId();
    return {
      title: meta.title,
      artist: meta.artist,
      album: meta.album,
      thumbnail: id ? `https://i.ytimg.com/vi/${id}/hqdefault.jpg` : artwork(meta),
      url: id ? `https://${location.host}/watch?v=${id}` : "",
    };
  },
};
