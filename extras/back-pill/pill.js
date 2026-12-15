(() => {
  const host = document.createElement('div');
  const root = host.attachShadow({ mode: 'closed' });
  root.innerHTML = `
    <style>
      button { position: fixed; top: 54px; right: 96px; z-index: 2147483647; height: 76px;
        padding: 0 16px 0 24px; border-radius: 38px; border: 2px solid rgba(232,234,237,.35);
        background: rgba(11,13,16,.86); color: #E8EAED; font: 600 28px Inter, system-ui, sans-serif;
        display: flex; align-items: center; gap: 16px; transition: opacity .2s; cursor: pointer; }
      button:hover { background: #E8EAED; color: #0B0D10; }
      kbd { border: 2px solid currentColor; border-radius: 10px; padding: 4px 12px; font: 700 18px inherit; }
    </style>
    <button aria-label="Back to tvdash">← Back to tvdash <kbd>F12</kbd></button>
    <button class="sw-btn" aria-label="Quick switch" hidden>Switch <kbd>F9</kbd></button>
    <button class="tk-btn" aria-label="Ticker" hidden><span class="tk-l">Ticker on</span> <kbd>F8</kbd></button>
    <button class="st-btn" aria-label="Ticker style" hidden><svg viewBox="0 0 24 24" width="28" height="28" fill="none"
      stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d=""/></svg><span class="st-l">Float</span></button>`;
  document.documentElement.appendChild(host);
  const btn = root.querySelector('button');
  const swBtn = root.querySelector('.sw-btn');
  const tkBtn = root.querySelector('.tk-btn');
  const stBtn = root.querySelector('.st-btn');
  let t;
  // The pill is showing (mouse moved): the site's own controls are too, so the ticker steps aside
  // until 3 s after the pill hides.
  let pillBusy = false, pillT;
  const show = () => {
    btn.style.opacity = '1';
    btn.style.pointerEvents = 'auto';
    for (const b of [swBtn, tkBtn, stBtn]) {
      if (!b.hidden) {
        b.style.opacity = '1';
        b.style.pointerEvents = 'auto';
      }
    }
    clearTimeout(t);
    t = setTimeout(() => {
      for (const b of [btn, swBtn, tkBtn, stBtn]) {
        b.style.opacity = '0';
        b.style.pointerEvents = 'none';
      }
    }, 3000);
    pillBusy = true;
    clearTimeout(pillT);
    pillT = setTimeout(() => { pillBusy = false; }, 6000);
  };
  addEventListener('mousemove', show, { passive: true });
  btn.addEventListener('click', () => chrome.runtime.sendMessage('home'));
  show();

  const card = document.createElement('div');
  card.className = 'sleep';
  card.hidden = true;
  card.innerHTML = `
    <div class="k">SLEEP TIMER · <span class="t">1:00</span></div>
    <div class="h">Still watching?</div>
    <div class="b">tvdash will save your place and close.</div>
    <div class="row">
      <button data-a="extend" class="pri">Keep watching · +30 min</button>
      <button data-a="now">Sleep now</button>
      <button data-a="off">Turn off timer</button>
    </div>`;
  root.appendChild(card);
  root.querySelector('style').textContent += `
    .sleep[hidden] { display: none; }
    .sleep { position: fixed; right: 96px; bottom: 54px; z-index: 2147483647; width: 470px; padding: 20px;
      border-radius: 24px; background: #14171C; color: #E8EAED; font: 700 18px system-ui, sans-serif;
      box-shadow: 0 30px 80px rgba(0,0,0,.5); }
    .sleep .k { color: #F5A524; font-weight: 900; font-size: 16px; letter-spacing: 1.5px; font-variant-numeric: tabular-nums; }
    .sleep .h { font-size: 22px; font-weight: 900; margin: 6px 0 4px; }
    .sleep .b { color: #A3ABB6; margin-bottom: 14px; }
    .sleep .row { display: flex; gap: 10px; flex-wrap: wrap; }
    .sleep button { position: static; height: 52px; padding: 0 18px; border-radius: 26px; border: 0;
      background: #252A31; color: #E8EAED; font: 800 18px system-ui, sans-serif; opacity: 1; pointer-events: auto; }
    .sleep button.pri { background: #F5A524; color: #1A1200; }
    .sleep button:hover { filter: brightness(1.1); }
    .sleep button:focus { outline: 4px solid #F5A524; outline-offset: 4px; }`;

  let left = 0, tick = null;
  const timeEl = card.querySelector('.t');
  const draw = () => { timeEl.textContent = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`; };
  const poll = () => chrome.runtime.sendMessage({ t: 'sleep?' }, (s) => {
    const warn = s && s.phase === 'warn';
    if (!warn) { card.hidden = true; clearInterval(tick); tick = null; return; }
    if (card.hidden) { card.hidden = false; card.querySelector('.pri').focus(); }
    left = s.left; draw();
    if (!tick) tick = setInterval(() => { if (left > 0) { left--; draw(); } }, 1000);
  });
  card.addEventListener('click', (e) => {
    const a = e.target.closest('button')?.dataset.a;
    if (!a) return;
    chrome.runtime.sendMessage({ t: 'sleep', action: a });
    card.hidden = true;
    clearInterval(tick);
    tick = null;
  });
  setInterval(poll, 5000);
  poll();

  // Shared action-card styles (the weather card below uses them)
  root.querySelector('style').textContent += `
    .salert[hidden] { display: none; }
    .salert { position: fixed; right: 96px; bottom: 120px; z-index: 2147483647; width: 560px; box-sizing: border-box;
      padding: 22px 24px; border-radius: 26px; background: #1C2026; border: 1px solid #2A303A;
      color: #E8EAED; font: 700 18px system-ui, sans-serif; box-shadow: 0 20px 50px rgba(0,0,0,.5); }
    .salert .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 14px; }
    .salert .k { color: #F5A524; font-size: 16px; font-weight: 900; letter-spacing: 2px; text-transform: uppercase; }
    .salert .why { padding: 4px 10px; border-radius: 9px; background: rgba(245,165,36,.16); color: #F5A524; font-size: 15px; font-weight: 900; }
    .salert .div { height: 1px; background: #2A303A; margin-bottom: 14px; }
    .salert .row { display: flex; align-items: center; gap: 12px; }
    .salert button { position: static; height: 56px; padding: 0 22px; border-radius: 28px; border: 0;
      background: #252A31; color: #E8EAED; font: 800 20px system-ui, sans-serif; opacity: 1; pointer-events: auto; cursor: pointer; }
    .salert button.pri { background: #F5A524; color: #1A1200; font-weight: 900; }
    .salert button[hidden] { display: none; }
    .salert button:focus { outline: 4px solid #F5A524; outline-offset: 4px; }
    .salert .rem { margin-left: auto; color: #A3ABB6; font-size: 16px; font-weight: 800; font-variant-numeric: tabular-nums; }`;

  // Quick switch overlay
  const qs = document.createElement('div');
  qs.className = 'qs';
  qs.hidden = true;
  qs.innerHTML = `
    <div class="qs-box">
      <div class="qs-k">QUICK SWITCH</div>
      <div class="qs-sub" hidden></div>
      <div class="qs-row"></div>
      <button class="qs-home" type="button">← tvdash Home</button>
      <div class="qs-msg" hidden></div>
    </div>`;
  root.appendChild(qs);
  root.querySelector('style').textContent += `
    button.sw-btn { right: 420px; }
    button.sw-btn[hidden] { display: none; }
    .qs[hidden] { display: none; }
    .qs { position: fixed; inset: 0; z-index: 2147483647; background: rgba(0,0,0,.72);
      display: flex; align-items: center; justify-content: center; font-family: Inter, system-ui, sans-serif; }
    .qs-box { display: flex; flex-direction: column; align-items: center; gap: 22px; padding: 36px; }
    .qs-k { color: #F5A524; font-size: 18px; font-weight: 900; letter-spacing: 2.5px; }
    .qs-sub { color: #C9CDD3; font-size: 22px; font-weight: 600; margin-top: -12px; }
    .qs-sub[hidden] { display: none; }
    .qs-row { display: flex; gap: 28px; justify-content: center; flex-wrap: wrap; }
    .qs-tile { position: static; width: 360px; height: 202px; padding: 20px; border-radius: 24px; border: 0;
      display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px;
      opacity: 1; pointer-events: auto; cursor: pointer; box-sizing: border-box;
      box-shadow: 0 20px 50px rgba(0,0,0,.5); transition: transform .12s; }
    .qs-tile:hover { transform: scale(1.02); }
    .qs-tile:focus, .qs-home:focus { outline: 6px solid #F5A524; outline-offset: 6px; }
    .qs-logo { display: flex; align-items: center; justify-content: center; width: 100%; height: 101px; }
    .qs-logo svg { max-width: 60%; max-height: 100%; width: auto; height: auto; display: block; }
    .qs-name { font-size: 24px; font-weight: 800; }
    .qs-name.big { font-size: 36px; }
    .qs-home { position: static; height: 60px; padding: 0 28px; border-radius: 30px; border: 2px solid rgba(232,234,237,.35);
      background: rgba(11,13,16,.86); color: #E8EAED; font: 700 22px Inter, system-ui, sans-serif;
      opacity: 1; pointer-events: auto; cursor: pointer; margin-top: 8px; }
    .qs-home:hover { background: #E8EAED; color: #0B0D10; }
    .qs-msg { color: #E8EAED; font-size: 28px; font-weight: 700; }
    .qs-msg[hidden] { display: none; }
    .qs.busy .qs-row, .qs.busy .qs-home { opacity: .35; pointer-events: none; }`;

  const qsSub = qs.querySelector('.qs-sub');
  const qsRow = qs.querySelector('.qs-row');
  const qsHome = qs.querySelector('.qs-home');
  const qsMsg = qs.querySelector('.qs-msg');
  let qState = null;
  let qTiles = [];
  let qFocus = 0;

  const qsItems = () => [...qsRow.querySelectorAll('.qs-tile'), qsHome];
  const focusQs = (idx) => {
    const items = qsItems();
    if (!items.length) return;
    qFocus = Math.max(0, Math.min(idx, items.length - 1));
    items[qFocus].focus();
  };

  const renderQuick = (st) => {
    qState = st;
    const all = st?.tiles || [];
    qTiles = all.filter((tile) => tile.id !== st?.current);
    swBtn.hidden = qTiles.length === 0;
    if (!swBtn.hidden && btn.style.opacity !== '0') {
      swBtn.style.opacity = '1';
      swBtn.style.pointerEvents = 'auto';
    }
    const kbd = swBtn.querySelector('kbd');
    if (kbd && st?.key) kbd.textContent = st.key;

    const curTile = all.find((tile) => tile.id === st?.current);
    if (curTile) {
      qsSub.textContent = `Now watching · ${curTile.name}`;
      qsSub.hidden = false;
    } else {
      qsSub.hidden = true;
    }

    qsRow.innerHTML = '';
    for (const tile of qTiles) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'qs-tile';
      b.style.background = tile.fill || '#1B1F26';
      b.style.color = tile.ink || '#E8EAED';
      let svgOk = false;
      if (tile.logo_svg) {
        try {
          const doc = new DOMParser().parseFromString(tile.logo_svg, 'image/svg+xml');
          if (!doc.querySelector('parsererror') && doc.documentElement?.tagName.toLowerCase() === 'svg') {
            const wrap = document.createElement('div');
            wrap.className = 'qs-logo';
            wrap.appendChild(document.importNode(doc.documentElement, true));
            b.appendChild(wrap);
            svgOk = true;
          }
        } catch {}
      }
      const nm = document.createElement('div');
      nm.className = svgOk ? 'qs-name' : 'qs-name big';
      nm.textContent = tile.name;
      nm.style.color = tile.ink || '#E8EAED';
      b.appendChild(nm);
      b.addEventListener('click', () => chooseQuick(tile));
      qsRow.appendChild(b);
    }
  };

  const chooseQuick = (tile) => {
    document.querySelectorAll('video').forEach((v) => v.pause());
    qs.classList.add('busy');
    qsMsg.textContent = `Opening ${tile.name}…`;
    qsMsg.hidden = false;
    chrome.runtime.sendMessage({ t: 'quick', id: tile.id });
  };

  const closeQuick = () => {
    qs.hidden = true;
    qs.classList.remove('busy');
    qsMsg.hidden = true;
  };

  const openQuick = () => {
    if (!card.hidden) return;
    chrome.runtime.sendMessage({ t: 'quick?' }, (st) => {
      if (st) renderQuick(st);
      if (!qTiles.length) return;
      qs.classList.remove('busy');
      qsMsg.hidden = true;
      qs.hidden = false;
      focusQs(0);
    });
  };

  swBtn.addEventListener('click', openQuick);
  qsHome.addEventListener('click', () => {
    document.querySelectorAll('video').forEach((v) => v.pause());
    chrome.runtime.sendMessage('home');
  });
  qs.addEventListener('click', (e) => {
    if (e.target === qs) closeQuick();
  });

  window.addEventListener('keydown', (e) => {
    const keyName = qState?.key || 'F9';
    if (qs.hidden) {
      if (e.key === keyName && card.hidden && qTiles.length > 0) {
        e.preventDefault();
        e.stopImmediatePropagation();
        openQuick();
      }
      return;
    }
    e.preventDefault();
    e.stopImmediatePropagation();
    const items = qsItems();
    const nTiles = qTiles.length;
    if (e.key === 'ArrowLeft') {
      focusQs((qFocus - 1 + items.length) % items.length);
    } else if (e.key === 'ArrowRight') {
      focusQs((qFocus + 1) % items.length);
    } else if (e.key === 'ArrowDown') {
      if (qFocus < nTiles) focusQs(nTiles);
    } else if (e.key === 'ArrowUp') {
      if (qFocus >= nTiles && nTiles > 0) focusQs(0);
    } else if (e.key === 'Enter') {
      items[qFocus]?.click();
    } else if (e.key === 'Escape' || e.key === 'Backspace' || e.key === 'BrowserBack') {
      closeQuick();
    }
  }, true);

  chrome.runtime.sendMessage({ t: 'quick?' }, (st) => {
    if (st) renderQuick(st);
  });

  // Weather alert takeover & card over streaming apps
  const wtake = document.createElement('div');
  wtake.className = 'wtake';
  wtake.hidden = true;
  wtake.innerHTML = `
    <div class="wt-bar"></div>
    <div class="wt-wrap">
      <div class="wt-main">
        <div class="wt-top"><span class="wt-k">NATIONAL WEATHER SERVICE · WARNING</span><span class="wt-chip">Playback paused</span></div>
        <div class="wt-ev"></div>
        <div class="wt-area"></div>
        <div class="wt-inst"></div>
        <div class="wt-iss"></div>
      </div>
      <div class="wt-exp"><div class="wt-ek">EXPIRES IN</div><div class="wt-en"></div><div class="wt-eu">min</div></div>
    </div>
    <div class="wt-row">
      <button data-wa="got-it" class="pri">Got it</button>
      <button data-wa="resume" class="sec">Resume playback</button>
    </div>`;
  root.appendChild(wtake);

  const wcard = document.createElement('div');
  wcard.className = 'salert wcard';
  wcard.hidden = true;
  wcard.innerHTML = `
    <div class="top"><span class="k wk">WEATHER · WATCH</span><span class="why wchip">Your location</span></div>
    <div class="wc-t"></div>
    <div class="wc-s"></div>
    <div class="div"></div>
    <div class="row">
      <button data-wa="dismiss" class="pri wpri">Dismiss</button>
      <button data-wa="details" class="sec">Details</button>
      <span class="rem wrem"></span>
    </div>`;
  root.appendChild(wcard);

  root.querySelector('style').textContent += `
    .wtake[hidden], .wcard[hidden] { display: none; }
    .wtake { position: fixed; inset: 0; z-index: 2147483647; background: #140A0A; color: #FFF;
      font-family: Inter, system-ui, sans-serif; display: flex; flex-direction: column; justify-content: space-between; padding: 96px 110px; box-sizing: border-box; }
    .wt-bar { position: fixed; top: 0; left: 0; right: 0; height: 14px; background: #F0605D; }
    .wt-wrap { display: flex; justify-content: space-between; gap: 48px; align-items: flex-start; }
    .wt-main { flex: 1; display: flex; flex-direction: column; gap: 18px; }
    .wt-top { display: flex; align-items: center; gap: 16px; }
    .wt-k { color: #F0605D; font-size: 22px; font-weight: 800; letter-spacing: 2px; }
    .wt-chip { padding: 6px 16px; border-radius: 18px; background: rgba(255,255,255,.1); font-size: 16px; font-weight: 600; color: #E8EAED; }
    .wt-ev { font-size: 96px; font-weight: 800; line-height: 1.02; }
    .wt-area { font-size: 30px; font-weight: 600; color: #F8B4B2; }
    .wt-inst { font-size: 32px; color: #E8EAED; line-height: 1.3; max-height: 128px; overflow: hidden; }
    .wt-iss { font-size: 19px; color: #9CA3AE; }
    .wt-exp { width: 220px; padding: 24px 16px; border-radius: 20px; background: #231214; border: 1px solid rgba(240,96,93,.35); text-align: center; }
    .wt-ek { font-size: 15px; font-weight: 800; color: #F8B4B2; letter-spacing: 1.5px; }
    .wt-en { font-size: 60px; font-weight: 800; margin: 6px 0; }
    .wt-eu { font-size: 18px; color: #9CA3AE; font-weight: 600; }
    .wt-row { display: flex; gap: 18px; align-items: center; }
    .wt-row button { position: static; height: 64px; padding: 0 32px; border-radius: 32px; border: 0; font: 800 22px Inter, system-ui, sans-serif; opacity: 1; pointer-events: auto; cursor: pointer; }
    .wt-row button.pri { background: #FFF; color: #140A0A; }
    .wt-row button.sec { background: #2A1618; color: #FFF; border: 1px solid rgba(240,96,93,.4); }
    .wt-row button:focus { outline: 4px solid #F0605D; outline-offset: 4px; }
    .wcard .wk { color: #E5A84B; }
    .wcard .wchip { background: rgba(229,168,75,.16); color: #E5A84B; }
    .wcard .wc-t { font-size: 28px; font-weight: 800; margin-bottom: 6px; }
    .wcard .wc-s { font-size: 17px; color: #A3ABB6; margin-bottom: 12px; }
    .wcard .wpri { background: #E5A84B; color: #1A1200; }`;

  let wId = null, wLevel = 'none', wRem = 0, wTick = null, pausedVideos = [];
  const wRemEl = wcard.querySelector('.wrem');
  const drawWRem = () => { wRemEl.textContent = `Closes in ${Math.max(0, wRem)} s`; };
  const pauseVideos = () => {
    pausedVideos = [];
    document.querySelectorAll('video').forEach((v) => {
      if (!v.paused) { v.pause(); pausedVideos.push(v); }
    });
  };
  const resumeVideos = () => {
    pausedVideos.forEach((v) => v.play().catch(() => {}));
    pausedVideos = [];
  };
  const hideWeather = () => {
    wtake.hidden = true;
    wcard.hidden = true;
    wId = null;
    wLevel = 'none';
    clearInterval(wTick);
    wTick = null;
  };
  const pollWeather = () => chrome.runtime.sendMessage({ t: 'weather?' }, (w) => {
    if (!w || w.level === 'none') { hideWeather(); return; }
    if (w.level === 'takeover') {
      wcard.hidden = true;
      const isNew = wLevel !== 'takeover' || wId !== w.id;
      wId = w.id;
      wLevel = 'takeover';
      wtake.querySelector('.wt-ev').textContent = w.event || '';
      wtake.querySelector('.wt-area').textContent = w.area_until || '';
      wtake.querySelector('.wt-inst').textContent = w.instruction || '';
      wtake.querySelector('.wt-iss').textContent = w.issued_line || '';
      wtake.querySelector('.wt-en').textContent = w.expires_in || '—';
      if (isNew) {
        pauseVideos();
        wtake.hidden = false;
        wtake.querySelector('.pri').focus();
      }
      return;
    }
    if (w.level === 'card') {
      wtake.hidden = true;
      const isNew = wLevel !== 'card' || wId !== w.id;
      wId = w.id;
      wLevel = 'card';
      wRem = w.closes_in ?? 12;
      wcard.querySelector('.wc-t').textContent = w.event || '';
      wcard.querySelector('.wc-s').textContent = w.area_until || '';
      drawWRem();
      if (isNew) {
        wcard.hidden = false;
        wcard.querySelector('.wpri').focus();
      }
      if (!wTick) {
        wTick = setInterval(() => {
          if (wRem > 0) { wRem--; drawWRem(); }
          else { hideWeather(); }
        }, 1000);
      }
    }
  });
  wtake.addEventListener('click', (e) => {
    const a = e.target.closest('button')?.dataset.wa;
    if (!a || !wId) return;
    chrome.runtime.sendMessage({ t: 'weather', id: wId, action: a });
    if (a === 'resume') resumeVideos();
    hideWeather();
  });
  wcard.addEventListener('click', (e) => {
    const a = e.target.closest('button')?.dataset.wa;
    if (!a || !wId) return;
    chrome.runtime.sendMessage({ t: 'weather', id: wId, action: a });
    hideWeather();
  });
  window.addEventListener('keydown', (e) => {
    if (wtake.hidden) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const btns = [...wtake.querySelectorAll('button')];
    const cur = btns.indexOf(root.activeElement);
    if (e.key === 'ArrowLeft') btns[0]?.focus();
    else if (e.key === 'ArrowRight') btns[1]?.focus();
    else if (e.key === 'Enter') btns[Math.max(0, cur)]?.click();
    else if (e.key === 'Escape' || e.key === 'Backspace' || e.key === 'BrowserBack') btns[0]?.click();
  }, true);
  setInterval(pollWeather, 3000);
  pollWeather();

  // News and sports ticker over streaming apps, same look as over Plex: Float (concept D) or Strip
  // (concept B, a band under the page, which is shrunk to make room).
  const tk = document.createElement('div');
  tk.className = 'tk';
  tk.hidden = true;
  tk.innerHTML = `
    <div class="tk-badge"><svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="#1A1200"
      stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 4h15a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2z M8 21h8 M12 17v4"/></svg></div>
    <div class="tk-crawl"><div class="tk-track"></div></div>
    <div class="tk-clock"></div>`;
  root.appendChild(tk);
  root.querySelector('style').textContent += `
    button.tk-btn { right: 640px; }
    button.tk-btn[hidden] { display: none; }
    button.tk-btn.off { color: #A3ABB6; }
    button.st-btn { padding: 0 24px 0 18px; gap: 12px; }
    button.st-btn[hidden] { display: none; }
    button.st-btn.off { color: #A3ABB6; }
    .tk[hidden] { display: none; }
    .tk { position: fixed; left: 64px; right: 64px; bottom: 12px; height: 68px; z-index: 2147483646; box-sizing: border-box;
      display: flex; align-items: center; gap: 20px; padding: 0 10px; border-radius: 34px; overflow: hidden;
      background: rgba(11,13,16,.86); border: 1px solid rgba(255,255,255,.12); pointer-events: none;
      font-family: Inter, system-ui, sans-serif; opacity: 0; transition: opacity .2s; }
    .tk.on { opacity: 1; }
    .tk.paused .tk-track { animation-play-state: paused; }
    .tk-badge { flex: 0 0 48px; height: 48px; border-radius: 24px; background: #F5A524;
      display: flex; align-items: center; justify-content: center; }
    .tk-crawl { flex: 1; min-width: 0; height: 100%; overflow: hidden; position: relative; }
    .tk-track { position: absolute; top: 0; left: 0; height: 100%; display: flex; width: max-content; will-change: transform; }
    .tk-row { display: flex; align-items: center; gap: 52px; padding-right: 52px; height: 100%; box-sizing: border-box; flex: 0 0 auto; }
    .tk-item { display: flex; align-items: center; gap: 14px; white-space: nowrap; }
    .tk-chip { font-size: 15px; font-weight: 900; letter-spacing: 2px; padding: 5px 12px; border-radius: 14px;
      background: #252A31; color: #A3ABB6; }
    .tk-chip.score { background: rgba(245,165,36,.16); color: #F5A524; }
    .tk-text { font-size: 26px; font-weight: 600; color: #F2F4F7; }
    .tk-game { display: flex; align-items: center; gap: 22px; }
    .tk-team { display: flex; align-items: center; gap: 10px; font-size: 26px; color: #F2F4F7; }
    .tk-team img { width: 44px; height: 44px; padding: 6px; box-sizing: border-box; border-radius: 22px;
      background: #D9DDE3; object-fit: contain; display: block; }
    .tk-team .c { font-weight: 600; }
    .tk-team .s { font-weight: 700; }
    .tk-meta { font-size: 16px; font-weight: 800; letter-spacing: 1px; color: #A3ABB6; }
    .tk-meta.live { color: #FF4D5E; }
    .tk-meta.warn { color: #F5A524; }
    .tk-clock { flex: 0 0 auto; height: 48px; padding: 0 18px; border-radius: 24px; background: #1C2026; color: #F2F4F7;
      display: flex; align-items: center; font: 700 22px 'JetBrains Mono', ui-monospace, monospace; font-variant-numeric: tabular-nums; }
    @keyframes tk-crawl { from { transform: translateX(0); } to { transform: translateX(var(--tk-shift)); } }
    .tk.strip { left: 0; right: 0; bottom: 0; height: 72px; padding: 0; border: 0; border-radius: 0; background: #0B0D10; }
    .tk.strip::before { content: ''; position: absolute; left: 0; right: 0; top: 0; height: 2px; background: rgba(255,255,255,.10); }
    .tk.strip .tk-badge { flex: 0 0 72px; height: 72px; border-radius: 0; position: relative; z-index: 1; }
    .tk.strip .tk-badge svg { width: 32px; height: 32px; }
    .tk.strip .tk-clock { flex: 0 0 160px; height: 72px; padding: 0; border-radius: 0; background: transparent;
      justify-content: center; box-sizing: border-box; border-left: 2px solid rgba(255,255,255,.08); }`;

  const tkTrack = tk.querySelector('.tk-track');
  const tkCrawl = tk.querySelector('.tk-crawl');
  const tkClock = tk.querySelector('.tk-clock');
  let tkState = null, tkRev = null, tkPending = null, tkEmpty = false;

  // Strip: the page gets the top of the screen, the band the bottom 72 px. The band is in this
  // shadow root on <html>, outside <body>, so the shrink doesn't move it. The transform makes
  // fixed players size to the shrunk body; the pinned body scrolls itself (the document no
  // longer can), so the wheel still browses the site.
  const STRIP_H = 72;
  const stripCss = document.createElement('style');
  stripCss.id = 'tvdash-strip';
  stripCss.textContent = `
    html { overflow: hidden !important; }
    body { position: fixed !important; inset: 0 0 ${STRIP_H}px 0 !important; height: auto !important;
      overflow-x: hidden !important; overflow-y: auto !important; overscroll-behavior: contain;
      transform: translateZ(0) !important; }`;
  // stripGaveUp: this site's player ignored the shrink, so it gets Float until the page reloads
  // (tvdash also answers strip_ok: false for it until it restarts).
  let stripOn = false, stripMisses = 0, stripGaveUp = false, stripT = null;

  // The biggest video must end above the band (2 px slack). Players that size to the screen
  // (100vh, screen.height) or appear late fail this.
  const stripFits = () => {
    const v = [...document.querySelectorAll('video')].sort((a, b) =>
      (b.clientWidth * b.clientHeight) - (a.clientWidth * a.clientHeight))[0];
    return !v || v.getBoundingClientRect().bottom <= innerHeight - STRIP_H + 2;
  };

  const stripCheck = () => {
    if (!stripOn) return;
    if (stripFits()) { stripMisses = 0; return; }
    if (++stripMisses < 2) return;
    stripGaveUp = true;
    stripSet(false);
    chrome.runtime.sendMessage({ t: 'ticker', action: 'strip_unsupported', site: tkState?.site || location.hostname });
    setTimeout(pollTicker, 400);
  };

  const stripSet = (on) => {
    if (on === stripOn) return;
    stripOn = on;
    clearTimeout(stripT);
    // Keep the reader's place when the scroller moves between the document and <body>.
    const body = document.body;
    if (on) {
      const y = scrollY;
      document.documentElement.appendChild(stripCss);
      if (body) body.scrollTop = y;
      stripMisses = 0;
      // Once the page has laid out again, and once more when slow players have caught up.
      requestAnimationFrame(() => requestAnimationFrame(stripCheck));
      stripT = setTimeout(stripCheck, 2000);
    } else {
      const y = body ? body.scrollTop : 0;
      stripCss.remove();
      if (y) scrollTo(0, y);
    }
  };
  addEventListener('resize', stripCheck, { passive: true });
  // Capture phase: 'playing' doesn't bubble, and late players are caught too.
  document.addEventListener('playing', stripCheck, true);

  const tkItem = (it) => {
    const d = document.createElement('div');
    d.className = 'tk-item';
    const chip = document.createElement('span');
    chip.className = it.score ? 'tk-chip score' : 'tk-chip';
    chip.textContent = it.chip || '';
    d.appendChild(chip);
    if (Array.isArray(it.teams) && it.teams.length === 2) {
      // A game: each side's logo (its code when there's none or it won't load), then the score.
      const game = document.createElement('span');
      game.className = 'tk-game';
      for (const t of it.teams) {
        const side = document.createElement('span');
        side.className = 'tk-team';
        const code = document.createElement('span');
        code.className = 'c';
        code.textContent = t.code || '';
        if (t.logo) {
          const img = document.createElement('img');
          img.alt = t.code || '';
          img.referrerPolicy = 'no-referrer';
          img.src = t.logo;
          img.addEventListener('error', () => img.replaceWith(code), { once: true });
          side.appendChild(img);
        } else {
          side.appendChild(code);
        }
        if (t.score) {
          const s = document.createElement('span');
          s.className = 's';
          s.textContent = t.score;
          side.appendChild(s);
        }
        game.appendChild(side);
      }
      d.appendChild(game);
    } else {
      const text = document.createElement('span');
      text.className = 'tk-text';
      text.textContent = it.text || '';
      d.appendChild(text);
    }
    if (it.meta) {
      const meta = document.createElement('span');
      meta.className = 'tk-meta' + (it.live ? ' live' : it.warn ? ' warn' : '');
      meta.textContent = it.meta;
      d.appendChild(meta);
    }
    return d;
  };

  // Two copies of the row; the animation moves one row's width, then starts over (a seamless loop).
  const tkStart = (items) => {
    tkEmpty = !items.length;
    tkTrack.style.animation = 'none';
    tkTrack.replaceChildren();
    const row = document.createElement('div');
    row.className = 'tk-row';
    items.forEach((it) => row.appendChild(tkItem(it)));
    tkTrack.appendChild(row);
    const w = Math.max(row.scrollWidth, tkCrawl.clientWidth);
    row.style.width = `${w}px`;
    tkTrack.appendChild(row.cloneNode(true));
    tkTrack.style.setProperty('--tk-shift', `-${w}px`);
    void tkTrack.offsetWidth; // restart the animation from 0
    const speed = Math.max(20, tkState?.speed || 120);
    tkTrack.style.animation = `tk-crawl ${(w / speed).toFixed(2)}s linear infinite`;
  };

  // A loop scrolled out: tell tvdash (score rotation), and start the newest loop if there is one.
  tkTrack.addEventListener('animationiteration', () => {
    chrome.runtime.sendMessage({ t: 'ticker', action: 'loop' });
    if (tkPending) {
      const items = tkPending;
      tkPending = null;
      tkStart(items);
    }
  });

  const tkStop = () => {
    tk.hidden = true;
    tk.classList.remove('on');
    tkTrack.style.animation = 'none';
    tkTrack.replaceChildren();
    tkRev = null;
    tkPending = null;
  };

  // Steps aside while the pill, Quick switch, sleep card or weather takeover is up.
  const tkVis = () => {
    if (tk.hidden) return;
    const blocked = pillBusy || !qs.hidden || !card.hidden || !wtake.hidden;
    tk.classList.toggle('on', !blocked);
    tk.classList.toggle('paused', blocked);
  };

  // Same icons as the HUD's Style tile (icons.slint ticker-float / ticker-strip).
  const ST_ICON = {
    float: 'M4 4h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z M7.5 14.5h9',
    strip: 'M4 3h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z M3 19.5h18',
  };

  const tkDrawButton = () => {
    const st = tkState;
    tkBtn.hidden = stBtn.hidden = !st?.available;
    if (tkBtn.hidden) return;
    tkBtn.style.right = swBtn.hidden ? '420px' : '640px';
    tkBtn.querySelector('.tk-l').textContent = st.hidden ? 'Ticker off' : 'Ticker on';
    tkBtn.classList.toggle('off', !!st.hidden);
    tkBtn.querySelector('kbd').textContent = st.key || 'F8';
    // Style: left of the Ticker button. Strip on a site whose player won't shrink says so.
    const strip = st.style === 'strip';
    const notHere = strip && (st.strip_ok === false || stripGaveUp);
    stBtn.querySelector('path').setAttribute('d', strip ? ST_ICON.strip : ST_ICON.float);
    stBtn.querySelector('.st-l').textContent = strip ? (notHere ? 'Strip · not here' : 'Strip') : 'Float';
    stBtn.classList.toggle('off', !!st.hidden || notHere);
    stBtn.style.right = `${parseInt(tkBtn.style.right, 10) + tkBtn.offsetWidth + 16}px`;
    for (const b of [tkBtn, stBtn]) {
      const on = btn.style.opacity !== '0';
      b.style.opacity = on ? '1' : '0';
      b.style.pointerEvents = on ? 'auto' : 'none';
    }
  };

  const tkApply = (st) => {
    tkState = st || null;
    tkDrawButton();
    // Strip keeps the page shrunk (and the band up, badge and clock only) before the first loop
    // arrives and while the band steps aside, so the picture doesn't jump.
    const strip = !!st?.available && !st.hidden && st.style === 'strip' && st.strip_ok !== false && !stripGaveUp;
    stripSet(strip);
    const restyled = strip !== tk.classList.contains('strip');
    tk.classList.toggle('strip', strip);
    const items = st?.items || [];
    if (!strip && (!st?.show || !items.length)) { tkStop(); return; }
    if (tk.hidden) {
      tk.hidden = false;
      tkRev = st.rev;
      tkPending = null;
      tkStart(items);
    } else if (st.rev !== tkRev && tkEmpty && items.length) {
      tkRev = st.rev;
      tkPending = null;
      tkStart(items);
    } else if (st.rev !== tkRev) {
      // Never swap mid-loop: the new items start when this loop has scrolled out.
      tkRev = st.rev;
      tkPending = items;
    } else if (restyled) {
      // The crawl's width changed: lay the row out again.
      tkStart(tkPending || items);
      tkPending = null;
    }
    tkVis();
  };

  const pollTicker = () => chrome.runtime.sendMessage({ t: 'ticker?' }, tkApply);

  const toggleTicker = () => {
    chrome.runtime.sendMessage({ t: 'ticker', action: 'toggle' });
    if (tkState) {
      tkState.hidden = !tkState.hidden;
      tkDrawButton();
      if (tkState.hidden) tkStop();
    }
    setTimeout(pollTicker, 400);
  };
  tkBtn.addEventListener('click', toggleTicker);

  // Flip Float ↔ Strip (saved by tvdash); redraw at once, then take tvdash's answer.
  stBtn.addEventListener('click', () => {
    chrome.runtime.sendMessage({ t: 'ticker', action: 'style' });
    if (tkState) tkApply({ ...tkState, style: tkState.style === 'strip' ? 'float' : 'strip' });
    setTimeout(pollTicker, 400);
  });

  window.addEventListener('keydown', (e) => {
    if (!tkState?.available || e.key !== (tkState.key || 'F8')) return;
    if (!qs.hidden || !wtake.hidden) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    toggleTicker();
  }, true);

  // Central Time, without AM/PM ("9:14"), whatever Brave's own time zone is.
  const tkDrawClock = () => {
    tkClock.textContent = new Date()
      .toLocaleTimeString('en-US', { timeZone: 'America/Chicago', hour: 'numeric', minute: '2-digit' })
      .replace(/\s*[AP]M$/i, '');
  };

  setInterval(pollTicker, 3000);
  setInterval(tkVis, 500);
  setInterval(tkDrawClock, 15000);
  tkDrawClock();
  pollTicker();

  // Brave can keep running an old copy of worker.js after the extension is updated: then the new
  // features here get no answers. Ask the worker its version; a mismatch (or no answer, from a
  // worker older than 1.3) gets a card saying how to reload the extension.
  const stale = document.createElement('div');
  stale.className = 'stale';
  stale.hidden = true;
  stale.innerHTML = `
    <div class="k">TVDASH EXTENSION</div>
    <div class="h">Reload needed</div>
    <div class="b">The browser is still running an older part of this extension, so the ticker and other new
      features won't work. Open <b>${/\bEdg\//.test(navigator.userAgent) ? 'edge' : 'brave'}://extensions</b>, turn on Developer mode, reload
      <b>tvdash — Back to tvdash</b>, then press F5 here.</div>
    <div class="v"></div>
    <div class="row"><button class="pri">Got it</button></div>`;
  root.appendChild(stale);
  root.querySelector('style').textContent += `
    .stale[hidden] { display: none; }
    .stale { position: fixed; left: 96px; top: 54px; z-index: 2147483647; width: 560px; box-sizing: border-box;
      padding: 22px 24px; border-radius: 24px; background: rgba(11,13,16,.94); border: 2px solid #F5A524;
      color: #E8EAED; font-family: Inter, system-ui, sans-serif; }
    .stale .k { color: #F5A524; font-size: 16px; font-weight: 900; letter-spacing: 2px; margin-bottom: 8px; }
    .stale .h { font-size: 30px; font-weight: 700; margin-bottom: 10px; }
    .stale .b { font-size: 19px; line-height: 1.45; color: #C9CDD3; }
    .stale .b b { color: #E8EAED; }
    .stale .v { font-size: 15px; color: #8A9099; margin-top: 10px; }
    .stale .row { margin-top: 16px; display: flex; }
    .stale button { position: static; height: 56px; padding: 0 24px; border-radius: 28px; border: 0;
      background: #F5A524; color: #1A1200; font: 900 20px Inter, system-ui, sans-serif; cursor: pointer; }`;
  stale.querySelector('button').addEventListener('click', () => { stale.hidden = true; });

  const pillVersion = chrome.runtime.getManifest().version;
  const showStale = (worker) => {
    stale.querySelector('.v').textContent =
      `Page script ${pillVersion} · background worker ${worker || 'older than 1.3'}`;
    stale.hidden = false;
  };
  // Twice, 5 s apart, so one slow wake-up of the worker isn't taken for an old one.
  const checkWorker = (tries) => {
    try {
      chrome.runtime.sendMessage({ t: 'ver?' }, (v) => {
        void chrome.runtime.lastError;
        if (v === pillVersion) return;
        if (tries > 1) setTimeout(() => checkWorker(tries - 1), 5000);
        else showStale(v);
      });
    } catch (_) {
      // The extension was reloaded under this page: this pill.js is the old one, F5 fixes it.
    }
  };
  checkWorker(2);
})();
