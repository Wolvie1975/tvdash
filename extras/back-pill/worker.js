const BASE = 'http://127.0.0.1:47800';
// This script's own version. Keep it equal to manifest.json's "version" (a test in
// crates/player/src/browser.rs checks). Chromium keeps running an old copy of this worker after an
// update (tvdash now loads each version from its own folder to avoid that); pill.js asks for this
// to notice, since the manifest itself is always read fresh.
const VERSION = '1.4';
chrome.runtime.onMessage.addListener((msg, _sender, reply) => {
  if (msg?.t === 'ver?') {
    reply(VERSION);
    return;
  }
  if (msg === 'home') {
    fetch(BASE + '/home', { method: 'POST' }).catch(() => {});
    return;
  }
  if (msg?.t === 'sleep?') {
    fetch(BASE + '/sleep').then((r) => r.json()).then(reply, () => reply(null));
    return true;
  }
  if (msg?.t === 'sleep') {
    fetch(BASE + '/sleep', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: msg.action }),
    }).catch(() => {});
  }
  if (msg?.t === 'quick?') {
    fetch(BASE + '/quick').then((r) => r.json()).then(reply, () => reply(null));
    return true;
  }
  if (msg?.t === 'quick') {
    fetch(BASE + '/quick', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id: msg.id }),
    }).catch(() => {});
  }
  if (msg?.t === 'ticker?') {
    fetch(BASE + '/ticker').then((r) => r.json()).then(reply, () => reply(null));
    return true;
  }
  if (msg?.t === 'ticker') {
    fetch(BASE + '/ticker', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: msg.action, site: msg.site }),
    }).catch(() => {});
  }
  if (msg?.t === 'weather?') {
    fetch(BASE + '/weather').then((r) => r.json()).then(reply, () => reply(null));
    return true;
  }
  if (msg?.t === 'weather') {
    fetch(BASE + '/weather', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id: msg.id, action: msg.action }),
    }).catch(() => {});
  }
});
