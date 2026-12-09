// Keep streaming sites from covering the ticker with true full screen.
// A site's own full-screen mode puts its player in the browser's top layer, above any overlay.
// Brave already runs in kiosk mode, so the window fills the TV without it.
(() => {
  // Hostnames where the guard breaks the player.
  const SKIP = [];
  if (SKIP.includes(location.hostname)) return;
  const noop = function () { return Promise.resolve(); };
  Element.prototype.requestFullscreen = noop;
  if (Element.prototype.webkitRequestFullscreen) Element.prototype.webkitRequestFullscreen = noop;
})();
