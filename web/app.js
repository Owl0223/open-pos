/* RunicDevs Open POS — single-file web client. Vanilla JS, no build step. */
'use strict';

/* =====================================================================
   Helpers
   ===================================================================== */

const $ = (sel, root = document) => root.querySelector(sel);

/** Tiny element builder: h('div', {class: 'x', onclick}, child, ...) */
function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k === 'class') el.className = v;
    else if (k === 'style') el.style.cssText = v;
    else if (k.startsWith('on') && typeof v === 'function') el.addEventListener(k.slice(2).toLowerCase(), v);
    else if (k === 'value' || k === 'checked' || k === 'disabled' || k === 'selected') el[k] = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const c of kids.flat(Infinity)) {
    if (c == null || c === false) continue;
    el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return el;
}

const SVG = 'http://www.w3.org/2000/svg';
function sv(tag, attrs = {}, ...kids) {
  const el = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  for (const c of kids.flat()) if (c != null) el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  return el;
}

const ICONS = {
  register: 'M3 4h2l2.4 11.2a1 1 0 0 0 1 .8h9.3a1 1 0 0 0 1-.76L20.5 8H6.2|M9 20.5h.01|M17 20.5h.01',
  sales: 'M6 3h12v18l-3-2-3 2-3-2-3 2z|M9 8h6|M9 12h6|M9 16h3',
  shift: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z|M12 7v5l3 2',
  products: 'M3 12V4a1 1 0 0 1 1-1h8l9 9-9 9z|M7.5 7.5h.01',
  inventory: 'M3 7.5 12 3l9 4.5v9L12 21l-9-4.5z|M3 7.5l9 4.5 9-4.5|M12 12v9',
  reports: 'M4 20V11|M10 20V5|M16 20v-6|M21 20H3',
  settings: 'M4 6h9|M17 6h3|M15 4v4|M4 12h3|M11 12h9|M9 10v4|M4 18h11|M19 18h1|M17 16v4',
  logout: 'M15 4h3a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-3|M10 17l-5-5 5-5|M5 12h11',
  moon: 'M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z',
  search: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14z|M20 20l-4-4',
  plus: 'M12 5v14|M5 12h14',
  minus: 'M5 12h14',
  x: 'M6 6l12 12|M18 6 6 18',
  trash: 'M4 7h16|M10 11v6|M14 11v6|M6 7l1 13h10l1-13|M9 7V4h6v3',
  pause: 'M9 5v14|M15 5v14',
  clock: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z|M12 7v5l3 2',
  printer: 'M6 9V3h12v6|M6 18H4v-7h16v7h-2|M7 14h10v7H7z',
  cash: 'M3 6h18v12H3z|M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z|M6 9v.01|M18 15v.01',
  card: 'M3 5h18v14H3z|M3 10h18|M7 15h3',
  mobile: 'M7 2h10v20H7z|M11 18h2',
  split: 'M3 5h12v9H3z|M9 10h12v9H9z',
  tag: 'M3 12V4a1 1 0 0 1 1-1h8l9 9-9 9z|M7.5 7.5h.01',
  undo: 'M9 14 4 9l5-5|M4 9h11a5 5 0 0 1 0 10h-3',
  drawer: 'M3 10h18v9H3z|M5 10l2-5h10l2 5|M10 14h4',
  terminal: 'M6 2h12v20H6z|M9 6h6v4H9z|M9 14h.01|M12 14h.01|M15 14h.01|M9 17h.01|M12 17h.01|M15 17h.01',
  download: 'M12 4v11|M7 10l5 5 5-5|M5 20h14',
  cart: 'M3 4h2l2.4 11.2a1 1 0 0 0 1 .8h9.3a1 1 0 0 0 1-.76L20.5 8H6.2|M9 20.5h.01|M17 20.5h.01',
  edit: 'M4 20h4L19 9l-4-4L4 16z|M13 7l4 4',
  box: 'M3 7.5 12 3l9 4.5v9L12 21l-9-4.5z|M3 7.5l9 4.5 9-4.5|M12 12v9',
};

function icon(name, size = 20) {
  const el = sv('svg', {
    viewBox: '0 0 24 24', width: size, height: size, fill: 'none', stroke: 'currentColor',
    'stroke-width': '1.8', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true',
  });
  for (const d of (ICONS[name] || '').split('|')) el.append(sv('path', { d }));
  return el;
}

/* ---------- money, numbers, dates ---------- */

/* All amounts are integers in the currency's minor unit. `digits` comes from
   the server (2 for USD/INR/EUR, 0 for JPY/KRW, 3 for KWD/BHD…). */
let digits = 2;
let moneyFmt = makeMoneyFmt('USD', 2, '');
function makeMoneyFmt(currency, d, locale) {
  const opts = { style: 'currency', currency, currencyDisplay: 'narrowSymbol', minimumFractionDigits: d, maximumFractionDigits: d };
  try { return new Intl.NumberFormat(locale || undefined, opts); }
  catch { return new Intl.NumberFormat(undefined, { ...opts, currency: 'USD' }); }
}
function setCurrency(code, d, locale) {
  digits = Number.isFinite(+d) ? +d : 2;
  moneyFmt = makeMoneyFmt(code || 'USD', digits, locale);
}
const scale = () => 10 ** digits;
const fmt = (minor) => moneyFmt.format((minor || 0) / scale());
const toCents = (v) => {
  const n = parseFloat(String(v ?? '').replace(/[^0-9.\-]/g, ''));
  return Number.isFinite(n) ? Math.round(n * scale()) : 0;
};
const centsInput = (c) => ((c || 0) / scale()).toFixed(digits);
const qtyFmt = (q) => Number.isInteger(q) ? String(q) : (+q).toFixed(3).replace(/\.?0+$/, '');
const pct = (bp) => `${(bp / 100).toFixed(2).replace(/\.?0+$/, '')}%`;
const cap = (s) => s ? s[0].toUpperCase() + s.slice(1) : '';
const initials = (name) => name.split(/\s+/).map((w) => w[0]).join('').slice(0, 2).toUpperCase();

/** Server timestamps are UTC "YYYY-MM-DD HH:MM:SS". */
const parseDT = (s) => new Date(s.replace(' ', 'T') + 'Z');
const fmtDT = (s) => parseDT(s).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
const fmtTime = (s) => parseDT(s).toLocaleTimeString(undefined, { timeStyle: 'short' });
function ymd(d) {
  const z = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${z(d.getMonth() + 1)}-${z(d.getDate())}`;
}
const daysAgo = (n) => { const d = new Date(); d.setDate(d.getDate() - n); return ymd(d); };

/* ---------- API ---------- */

async function api(path, opts = {}) {
  const res = await fetch(path, {
    method: opts.method || (opts.body !== undefined ? 'POST' : 'GET'),
    headers: {
      'Content-Type': 'application/json',
      ...(S.token ? { Authorization: 'Bearer ' + S.token } : {}),
    },
    body: opts.body !== undefined ? JSON.stringify(opts.body) : undefined,
  });
  if (res.status === 401 && S.token) {
    signOutLocal();
    throw new Error('Your session has ended. Please sign in again.');
  }
  if (opts.raw) {
    if (!res.ok) throw new Error((await res.json().catch(() => ({}))).error || res.statusText);
    return res;
  }
  const data = (res.headers.get('content-type') || '').includes('json') ? await res.json() : await res.text();
  if (!res.ok) throw new Error((data && data.error) || res.statusText);
  return data;
}

/* ---------- toast, modal, confirm ---------- */

function toast(msg, type = '') {
  const el = h('div', { class: `toast ${type}` }, msg);
  $('#toasts').append(el);
  setTimeout(() => el.remove(), type === 'error' ? 4500 : 2600);
}

let modals = [];
function modal({ title, body, footer, wide, onClose }) {
  const back = h('div', { class: 'modal-back' });
  const box = h('div', { class: 'modal' + (wide ? ' wide' : ''), role: 'dialog', 'aria-modal': 'true' },
    h('div', { class: 'modal-head' },
      h('h3', {}, title),
      h('button', { class: 'icon-btn', title: 'Close (Esc)', onclick: () => close() }, icon('x'))),
    h('div', { class: 'modal-body' }, body),
    footer ? h('div', { class: 'modal-foot' }, footer) : null);
  back.append(box);
  back.addEventListener('mousedown', (e) => { if (e.target === back) close(); });
  document.body.append(back);
  const entry = { close, box };
  modals.push(entry);
  function close() {
    if (!back.isConnected) return;
    back.remove();
    modals = modals.filter((m) => m !== entry);
    if (onClose) onClose();
  }
  requestAnimationFrame(() => {
    const f = box.querySelector('[autofocus]') || box.querySelector('.modal-body input:not([type=checkbox]), .modal-body select');
    if (f) { f.focus(); if (f.select) f.select(); }
  });
  return entry;
}

function confirmBox(message, { ok = 'Confirm', danger = false } = {}) {
  return new Promise((resolve) => {
    let done = false;
    const m = modal({
      title: 'Are you sure?',
      body: h('p', { style: 'margin:0' }, message),
      footer: [
        h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'),
        h('button', { class: `btn ${danger ? 'danger solid' : 'primary'}`, autofocus: true, onclick: () => { done = true; m.close(); resolve(true); } }, ok),
      ],
      onClose: () => { if (!done) resolve(false); },
    });
  });
}

/** Wrap an async button handler: disables the button while it runs and toasts errors. */
function busy(fn) {
  return async (e) => {
    const btn = e && e.currentTarget;
    if (btn) btn.disabled = true;
    try { await fn(e); } catch (err) { toast(err.message, 'error'); }
    finally { if (btn && btn.isConnected) btn.disabled = false; }
  };
}

const field = (label, input, hint) => h('label', { class: 'field' }, h('span', {}, label), input, hint ? h('small', {}, hint) : null);
const input = (props = {}) => h('input', { class: 'input', ...props });
const moneyInput = (cents, props = {}) => input({ inputmode: 'decimal', value: cents == null ? '' : centsInput(cents), ...props });

function checkbox(label, checked) {
  const box = h('input', { type: 'checkbox', checked: !!checked });
  const el = h('label', { class: 'check' }, box, label);
  el.input = box;
  return el;
}

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && modals.length) { e.preventDefault(); modals[modals.length - 1].close(); }
});

/* =====================================================================
   State
   ===================================================================== */

const S = {
  token: localStorage.getItem('pos.token'),
  user: null,
  settings: {},
  categories: [],
  products: [],
  pmap: new Map(),
  cmap: new Map(),
  cart: { lines: [], order_discount: null },
  quote: null,
  quoteStale: false,
  view: 'register',
  device: null, // this till's hardware profile (printer, drawer, card terminal)
};

const isAdmin = () => S.user && S.user.role === 'admin';

function applyTheme(t) {
  document.documentElement.dataset.theme = t;
  localStorage.setItem('pos.theme', t);
}
applyTheme(localStorage.getItem('pos.theme') ||
  (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'));

async function loadCatalog() {
  const c = await api('/api/catalog');
  S.settings = c.settings;
  S.categories = c.categories;
  S.products = c.products;
  S.pmap = new Map(c.products.map((p) => [p.id, p]));
  S.cmap = new Map(c.categories.map((x) => [x.id, x]));
  setCurrency(S.settings.currency, S.settings.currency_decimals, S.settings.locale);
  document.title = `${S.settings.store_name} · RunicDevs Open POS`;
}

const cartKey = () => `pos.cart.${S.user ? S.user.id : 0}`;
function saveCart() { localStorage.setItem(cartKey(), JSON.stringify(S.cart)); }
function restoreCart() {
  try {
    const c = JSON.parse(localStorage.getItem(cartKey()) || 'null');
    if (c && Array.isArray(c.lines)) {
      c.lines = c.lines.filter((l) => S.pmap.has(l.product_id));
      S.cart = c;
    }
  } catch { /* ignore a corrupt saved cart */ }
}

/* =====================================================================
   Sign in
   ===================================================================== */

async function renderLogin() {
  const app = $('#app');
  app.replaceChildren();
  let users = [];
  try { users = await api('/api/users/public'); } catch (e) { toast(e.message, 'error'); }

  const card = h('div', { class: 'card login-card' });
  app.append(h('div', { class: 'login' }, card));

  const brand = h('div', { class: 'login-brand' },
    h('div', { class: 'brand-lockup' },
      h('span', { class: 'wordmark', role: 'img', 'aria-label': 'RunicDevs' }),
      h('span', { class: 'product-tag' }, 'Open POS')),
    h('div', { class: 'muted' }, 'Who is signing in?'));

  function pickUser() {
    card.replaceChildren(brand,
      users.length
        ? h('div', { class: 'user-tiles' }, users.map((u) =>
            h('button', { class: 'user-tile', onclick: () => pinPad(u) },
              h('div', { class: 'avatar' }, initials(u.name)),
              h('b', {}, u.name),
              h('span', { class: 'badge' + (u.role === 'admin' ? ' accent' : '') }, cap(u.role)))))
        : h('p', { class: 'muted' }, 'No active staff accounts.'));
  }

  function pinPad(user) {
    let pin = '';
    const dots = h('div', { class: 'pin-dots' });
    const drawDots = () => dots.replaceChildren(...Array.from({ length: Math.max(4, pin.length) }, (_, i) => h('i', { class: i < pin.length ? 'on' : '' })));
    drawDots();
    let sending = false;
    const submit = async () => {
      if (pin.length < 4 || sending) return;
      sending = true;
      try {
        const r = await api('/api/login', { body: { user_id: user.id, pin } });
        S.token = r.token;
        S.user = r.user;
        localStorage.setItem('pos.token', r.token);
        document.removeEventListener('keydown', onKey);
        await startApp();
      } catch (e) {
        pin = '';
        drawDots();
        dots.classList.remove('shake'); void dots.offsetWidth; dots.classList.add('shake');
        toast(e.message, 'error');
      } finally { sending = false; }
    };
    const press = (k) => {
      if (k === 'back') pin = pin.slice(0, -1);
      else if (k === 'ok') return submit();
      else if (pin.length < 8) pin += k;
      drawDots();
    };
    const onKey = (e) => {
      if (/^\d$/.test(e.key)) press(e.key);
      else if (e.key === 'Backspace') press('back');
      else if (e.key === 'Enter') press('ok');
      else if (e.key === 'Escape') { document.removeEventListener('keydown', onKey); pickUser(); }
    };
    document.addEventListener('keydown', onKey);
    const keys = ['1', '2', '3', '4', '5', '6', '7', '8', '9', 'back', '0', 'ok'];
    card.replaceChildren(
      h('div', { class: 'row', style: 'margin-bottom:4px' },
        h('button', { class: 'btn ghost sm', onclick: () => { document.removeEventListener('keydown', onKey); pickUser(); } }, '← Back'),
        h('div', { class: 'grow' })),
      h('div', { style: 'text-align:center' },
        h('div', { class: 'avatar', style: 'margin:6px auto 8px;width:52px;height:52px;font-size:18px;background:var(--accent-soft);color:var(--accent)' }, initials(user.name)),
        h('h2', { style: 'font-size:18px' }, user.name),
        h('div', { class: 'muted' }, 'Enter your PIN')),
      dots,
      h('div', { class: 'keypad' }, keys.map((k) =>
        h('button', { class: k.length > 1 ? 'fn' : '', onclick: () => press(k) },
          k === 'back' ? '⌫' : k === 'ok' ? 'Enter' : k))));
  }

  pickUser();
}

function signOutLocal() {
  S.token = null;
  S.user = null;
  localStorage.removeItem('pos.token');
  modals.slice().forEach((m) => m.close());
  renderLogin();
}

async function signOut() {
  try { await api('/api/logout', { body: {} }); } catch { /* already signed out */ }
  signOutLocal();
}

/* =====================================================================
   Shell & navigation
   ===================================================================== */

const VIEWS = {
  register: { label: 'Register', icon: 'register', render: viewRegister },
  sales: { label: 'Sales', icon: 'sales', render: viewSales },
  shift: { label: 'Shift', icon: 'shift', render: viewShift },
  products: { label: 'Products', icon: 'products', render: viewProducts, admin: true },
  inventory: { label: 'Stock', icon: 'inventory', render: viewInventory, admin: true },
  reports: { label: 'Reports', icon: 'reports', render: viewReports, admin: true },
  settings: { label: 'Settings', icon: 'settings', render: viewSettings, admin: true },
};

/** Each browser remembers which hardware profile it is (set in Settings → Hardware). */
async function loadDevice() {
  const id = +localStorage.getItem('pos.device') || 0;
  S.device = null;
  if (!id) return;
  try { S.device = (await api('/api/devices')).find((d) => d.id === id) || null; } catch { /* offline */ }
}
const hasPrinter = () => !!(S.device && S.device.printer_uri);
const hasTerminal = () => !!(S.device && S.device.terminal_provider !== 'none');

/** Surface what the printer/drawer did after a sale or refund. */
function reportHardware(hw) {
  if (!hw) return;
  if (hw.error) toast(`Printer: ${hw.error}`, 'error');
  else if (hw.printed) toast('Receipt printed');
}

/* ---------- install as an app (PWA) ---------- */
let installPrompt = null;
window.addEventListener('beforeinstallprompt', (e) => {
  e.preventDefault();
  installPrompt = e;
  if (S.user && $('.rail')) renderShell();
});
window.addEventListener('appinstalled', () => { installPrompt = null; if (S.user && $('.rail')) renderShell(); });
async function installApp() {
  if (!installPrompt) return;
  installPrompt.prompt();
  await installPrompt.userChoice.catch(() => null);
  installPrompt = null;
  renderShell();
}

async function startApp() {
  await Promise.all([loadCatalog(), loadDevice()]);
  restoreCart();
  renderShell();
}

function renderShell() {
  const rail = h('nav', { class: 'rail' },
    h('div', { class: 'rail-brand', title: `RunicDevs Open POS · ${S.settings.store_name}` }, h('span', { class: 'brand-mark' })),
    Object.entries(VIEWS)
      .filter(([, v]) => !v.admin || isAdmin())
      .map(([key, v]) => h('button', { class: 'nav-btn', 'data-view': key, onclick: () => navigate(key) }, icon(v.icon, 21), v.label)),
    h('div', { class: 'spacer' }),
    installPrompt ? h('button', { class: 'nav-btn', title: 'Install as an app on this device', onclick: installApp }, icon('download', 19), 'Install') : null,
    h('button', {
      class: 'nav-btn', title: 'Toggle dark mode',
      onclick: () => applyTheme(document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark'),
    }, icon('moon', 19), 'Theme'),
    h('div', { class: 'avatar', title: `${S.user.name} (${S.user.role})` }, initials(S.user.name)),
    h('button', { class: 'nav-btn', title: 'Sign out', onclick: signOut }, icon('logout', 19), 'Sign out'));
  const main = h('main', { class: 'view', id: 'view' });
  $('#app').replaceChildren(h('div', { class: 'shell' }, rail, main));
  const fromHash = location.hash.slice(1);
  navigate(VIEWS[fromHash] && (!VIEWS[fromHash].admin || isAdmin()) ? fromHash : 'register');
}

async function navigate(key) {
  S.view = key;
  reg = null;
  if (location.hash.slice(1) !== key) history.replaceState(null, '', '#' + key);
  document.querySelectorAll('.nav-btn[data-view]').forEach((b) => b.classList.toggle('on', b.dataset.view === key));
  const main = $('#view');
  main.replaceChildren();
  main.scrollTop = 0;
  try { await VIEWS[key].render(main); } catch (e) { toast(e.message, 'error'); }
}

/* =====================================================================
   Register
   ===================================================================== */

let reg = null; // DOM refs for the register while it's on screen

function stockBadge(p) {
  if (!p.track_stock) return null;
  if (p.stock <= 0) return h('span', { class: 'badge danger' }, 'Out');
  if (p.stock <= p.low_stock) return h('span', { class: 'badge warn' }, `${qtyFmt(p.stock)} left`);
  return null;
}

async function viewRegister(root) {
  const cur = await api('/api/shifts/current');
  if (!cur) return root.append(openShiftGate());

  const search = h('input', { class: 'search-input', placeholder: 'Search products or scan a barcode', autocomplete: 'off', spellcheck: 'false' });
  const chips = h('div', { class: 'chips' });
  const grid = h('div', { class: 'product-grid' });
  const lines = h('div', { class: 'cart-lines' });
  const foot = h('div', { class: 'cart-foot' });
  const heldBtn = h('button', { class: 'btn sm ghost', onclick: openHeld, title: 'Parked orders' }, icon('clock', 16), 'Held');

  reg = { search, chips, grid, lines, foot, heldBtn, cat: null };

  search.addEventListener('input', renderGrid);
  search.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.preventDefault(); scanOrPick(search.value.trim()); }
    if (e.key === 'Escape') { search.value = ''; renderGrid(); }
  });

  root.append(h('div', { class: 'register' },
    h('section', { class: 'catalog' },
      h('div', { class: 'search-wrap' }, icon('search', 18), search, h('span', { class: 'kbd' }, 'F2')),
      chips,
      grid),
    h('aside', { class: 'cart' },
      h('div', { class: 'cart-head' },
        h('h2', {}, 'Current sale'),
        heldBtn,
        h('button', { class: 'btn sm ghost', onclick: parkOrder, title: 'Park this order' }, icon('pause', 16), 'Park'),
        hasPrinter() ? h('button', { class: 'icon-btn', onclick: openDrawerNoSale, title: 'Open cash drawer (no sale)' }, icon('drawer', 18)) : null,
        h('button', { class: 'icon-btn', onclick: clearCart, title: 'Clear sale' }, icon('trash', 18))),
      lines,
      foot)));

  renderChips();
  renderGrid();
  renderCart();
  refreshHeldCount();
  requote();
  setTimeout(() => search.focus(), 0);
}

function openShiftGate(after = 'register') {
  const float = moneyInput(0, { autofocus: true });
  const go = busy(async () => {
    await api('/api/shifts/open', { body: { opening_float: toCents(float.value) } });
    toast('Shift opened', 'ok');
    navigate(after);
  });
  float.addEventListener('keydown', (e) => { if (e.key === 'Enter') go(e); });
  setTimeout(() => float.focus(), 0);
  return h('div', { class: 'shift-gate' },
    h('div', { class: 'card stack' },
      h('div', { class: 'row' }, h('div', { class: 'logo', style: 'margin:0' }, icon('clock', 22)),
        h('div', {}, h('h2', { style: 'font-size:18px' }, 'Start your shift'), h('div', { class: 'muted' }, `Hi ${S.user.name}. Count the cash drawer to begin.`))),
      field('Opening cash in drawer', float, 'The float you start with, so the drawer can be reconciled at close.'),
      h('button', { class: 'btn primary lg block', onclick: go }, 'Open shift')));
}

function renderChips() {
  const make = (id, name, color) => h('button', {
    class: 'chip' + (reg.cat === id ? ' on' : ''),
    onclick: () => { reg.cat = id; renderChips(); renderGrid(); },
  }, color ? h('span', { class: 'dot', style: `background:${color}` }) : null, name);
  reg.chips.replaceChildren(make(null, 'All'), ...S.categories.map((c) => make(c.id, c.name, c.color)));
}

function filteredProducts() {
  const q = reg.search.value.trim().toLowerCase();
  return S.products.filter((p) =>
    (reg.cat == null || p.category_id === reg.cat) &&
    (!q || p.name.toLowerCase().includes(q) || (p.sku || '').toLowerCase().includes(q) || (p.barcode || '').includes(q)));
}

function renderGrid() {
  if (!reg) return;
  const list = filteredProducts();
  if (!list.length) {
    reg.grid.replaceChildren(h('div', { class: 'empty', style: 'grid-column:1/-1' }, S.products.length ? 'No products match.' : 'No products yet. Add some under Products.'));
    return;
  }
  reg.grid.replaceChildren(...list.slice(0, 300).map((p) => {
    const tile = h('button', {
      class: 'tile' + (p.track_stock && p.stock <= 0 ? ' out' : ''),
      title: [p.sku, p.barcode].filter(Boolean).join(' · '),
      onclick: () => { addProduct(p); tile.classList.remove('flash'); void tile.offsetWidth; tile.classList.add('flash'); },
    },
      h('span', { class: 'tile-name' }, p.name),
      h('span', { class: 'tile-foot' },
        h('span', { class: 'tile-price' }, fmt(p.price), p.by_weight ? h('span', { class: 'muted', style: 'font-weight:500' }, ' /kg') : null),
        stockBadge(p)));
    return tile;
  }));
}

/** Enter in the search box: exact barcode/SKU match wins (that's what scanners send). */
function scanOrPick(code) {
  if (!code) return;
  const lc = code.toLowerCase();
  const exact = S.products.find((p) => p.barcode === code || (p.sku && p.sku.toLowerCase() === lc));
  const list = exact ? [exact] : filteredProducts();
  if (list.length === 1) {
    addProduct(list[0]);
    reg.search.value = '';
    renderGrid();
  } else if (!list.length) {
    toast(`No product found for “${code}”`, 'error');
    reg.search.select();
  }
}

function addProduct(p, qty) {
  if (p.by_weight && qty == null) return weighItem(p);
  const existing = S.cart.lines.find((l) => l.product_id === p.id && !l.discount && !p.by_weight);
  if (existing) existing.qty += qty || 1;
  else S.cart.lines.push({ product_id: p.id, qty: qty || 1, discount: null });
  if (p.track_stock && p.stock <= 0 && S.settings.allow_negative_stock !== '1') toast(`${p.name} is out of stock`, 'error');
  cartChanged();
}

function weighItem(p, line) {
  const w = input({ inputmode: 'decimal', value: line ? qtyFmt(line.qty) : '', placeholder: '0.000', autofocus: true, class: 'input xl' });
  const total = h('div', { class: 'change-box' }, h('span', {}, 'Price'), h('b', {}, fmt(0)));
  const upd = () => { total.lastChild.textContent = fmt(Math.round(p.price * (parseFloat(w.value) || 0))); };
  w.addEventListener('input', upd);
  upd();
  const ok = () => {
    const q = Math.round((parseFloat(w.value) || 0) * 1000) / 1000;
    if (q <= 0) return toast('Enter a weight', 'error');
    if (line) { line.qty = q; cartChanged(); } else addProduct(p, q);
    m.close();
  };
  w.addEventListener('keydown', (e) => { if (e.key === 'Enter') ok(); });
  const m = modal({
    title: `${p.name} · ${fmt(p.price)}/kg`,
    body: h('div', {}, field('Weight (kg)', w), total),
    footer: [h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'), h('button', { class: 'btn primary', onclick: ok }, line ? 'Update' : 'Add to sale')],
  });
}

function cartChanged() {
  saveCart();
  S.quoteStale = true;
  renderCart();
  requote();
}

let quoteTimer = null;
let quoteSeq = 0;
function cartPayload() {
  return {
    lines: S.cart.lines.map((l) => ({ product_id: l.product_id, qty: l.qty, discount: l.discount || null })),
    order_discount: S.cart.order_discount || null,
  };
}
function requote() {
  clearTimeout(quoteTimer);
  if (!S.cart.lines.length) { S.quote = null; S.quoteStale = false; renderCart(); return; }
  const seq = ++quoteSeq;
  quoteTimer = setTimeout(async () => {
    try {
      const q = await api('/api/quote', { body: cartPayload() });
      if (seq !== quoteSeq) return;
      S.quote = q;
      S.quoteStale = false;
      renderCart();
    } catch (e) {
      if (seq !== quoteSeq) return;
      toast(e.message, 'error');
      // A product may have been archived on another till: refresh and drop it.
      await loadCatalog();
      const before = S.cart.lines.length;
      S.cart.lines = S.cart.lines.filter((l) => S.pmap.has(l.product_id));
      if (S.cart.lines.length !== before) cartChanged();
    }
  }, 60);
}

function discountLabel(d) {
  if (!d) return '';
  return d.kind === 'percent' ? `−${d.value}%` : `−${fmt(d.value)}`;
}

function renderCart() {
  if (!reg) return;
  const q = S.quote && S.quote.lines.length === S.cart.lines.length ? S.quote : null;
  if (!S.cart.lines.length) {
    reg.lines.replaceChildren(h('div', { class: 'cart-empty' },
      h('div', {}, icon('cart', 34), h('div', { style: 'font-weight:600;color:var(--muted)' }, 'No items yet'),
        h('div', { style: 'font-size:13px' }, 'Tap a product or scan a barcode'))));
  } else {
    reg.lines.replaceChildren(...S.cart.lines.map((l, i) => {
      const p = S.pmap.get(l.product_id);
      const ql = q && q.lines[i];
      const step = (d) => (e) => {
        e.stopPropagation();
        l.qty += d;
        if (l.qty <= 0) S.cart.lines.splice(i, 1);
        cartChanged();
      };
      return h('div', { class: 'line', onclick: () => editLine(i) },
        h('div', {},
          h('div', { class: 'line-name' }, p.name),
          h('div', { class: 'line-meta' }, `${qtyFmt(l.qty)}${p.by_weight ? ' kg' : ''} × ${fmt(p.price)} `,
            l.discount ? h('span', { class: 'disc' }, discountLabel(l.discount)) : null)),
        h('div', { class: 'line-total' }, ql ? fmt(ql.gross - (l.discount ? ql.discount : 0)) : fmt(Math.round(p.price * l.qty))),
        h('div'),
        p.by_weight
          ? h('button', { class: 'btn sm', style: 'justify-self:end', onclick: (e) => { e.stopPropagation(); weighItem(p, l); } }, 'Weigh')
          : h('div', { class: 'qty' },
              h('button', { onclick: step(-1), title: 'Less' }, icon('minus', 15)),
              h('span', {}, qtyFmt(l.qty)),
              h('button', { onclick: step(1), title: 'More' }, icon('plus', 15))));
    }));
  }

  const lineDisc = q ? S.cart.lines.reduce((a, l, i) => a + (l.discount ? q.lines[i].discount : 0), 0) : 0;
  const total = q ? q.total : 0;
  const n = S.cart.lines.reduce((a, l) => a + (S.pmap.get(l.product_id).by_weight ? 1 : l.qty), 0);
  reg.foot.className = 'cart-foot' + (S.quoteStale ? ' stale' : '');
  reg.foot.replaceChildren(
    h('div', { class: 'tot-row' }, h('span', {}, `Subtotal · ${n} item${n === 1 ? '' : 's'}`), h('span', { class: 'val' }, fmt(q ? q.subtotal - lineDisc : 0))),
    h('div', { class: 'tot-row link disc', onclick: editOrderDiscount, title: 'Add an order discount' },
      h('span', {}, S.cart.order_discount ? `Order discount (${discountLabel(S.cart.order_discount)})` : '+ Add order discount'),
      h('span', { class: 'val' }, q && q.discount - lineDisc ? '−' + fmt(q.discount - lineDisc) : '')),
    h('div', { class: 'tot-row' }, h('span', {}, S.settings.tax_inclusive === '1' ? 'Tax (included)' : 'Tax'), h('span', { class: 'val' }, fmt(q ? q.tax : 0))),
    h('div', { class: 'tot-big' }, h('span', {}, 'Total'), h('span', {}, fmt(total))),
    h('button', {
      class: 'btn primary xl charge', disabled: !S.cart.lines.length, onclick: openPayment,
    }, h('span', {}, 'Charge'), h('span', { class: 'num' }, fmt(total))));
}

function discountEditor(current, base) {
  let kind = current ? current.kind : 'percent';
  const val = input({ inputmode: 'decimal', autofocus: true, value: current ? (current.kind === 'amount' ? centsInput(current.value) : current.value) : '' });
  const seg = h('div', { class: 'seg' });
  const presets = h('div', { class: 'quick-cash' });
  const draw = () => {
    seg.replaceChildren(
      h('button', { class: kind === 'percent' ? 'on' : '', onclick: () => { kind = 'percent'; draw(); } }, 'Percent %'),
      h('button', { class: kind === 'amount' ? 'on' : '', onclick: () => { kind = 'amount'; draw(); } }, 'Amount'));
    presets.replaceChildren(...(kind === 'percent' ? [5, 10, 15, 20, 25, 50] : []).map((v) =>
      h('button', { class: 'btn', onclick: () => { val.value = v; } }, `${v}%`)));
    val.placeholder = kind === 'percent' ? 'e.g. 10' : 'e.g. 2.00';
  };
  draw();
  return {
    el: h('div', { class: 'stack' }, seg, field(base ? `Discount on ${base}` : 'Discount', val), presets),
    value() {
      const raw = parseFloat(val.value);
      if (!val.value.trim() || !raw) return null;
      return kind === 'percent' ? { kind, value: Math.min(100, Math.max(0, raw)) } : { kind, value: toCents(val.value) };
    },
    input: val,
  };
}

function editLine(i) {
  const l = S.cart.lines[i];
  const p = S.pmap.get(l.product_id);
  const qty = input({ inputmode: 'decimal', value: qtyFmt(l.qty) });
  const disc = discountEditor(l.discount, fmt(Math.round(p.price * l.qty)));
  const save = () => {
    const q = p.by_weight ? Math.round((parseFloat(qty.value) || 0) * 1000) / 1000 : Math.round(parseFloat(qty.value) || 0);
    if (q <= 0) S.cart.lines.splice(i, 1);
    else { l.qty = q; l.discount = disc.value(); }
    cartChanged();
    m.close();
  };
  [qty, disc.input].forEach((el) => el.addEventListener('keydown', (e) => { if (e.key === 'Enter') save(); }));
  const m = modal({
    title: p.name,
    body: h('div', { class: 'stack' },
      h('div', { class: 'muted' }, `${fmt(p.price)}${p.by_weight ? ' per kg' : ' each'}${p.sku ? ' · ' + p.sku : ''}`),
      field(p.by_weight ? 'Weight (kg)' : 'Quantity', qty),
      disc.el),
    footer: [
      h('button', { class: 'btn danger', style: 'margin-right:auto', onclick: () => { S.cart.lines.splice(i, 1); cartChanged(); m.close(); } }, icon('trash', 16), 'Remove'),
      h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'),
      h('button', { class: 'btn primary', onclick: save }, 'Save'),
    ],
  });
  setTimeout(() => { qty.focus(); qty.select(); }, 20);
}

function editOrderDiscount() {
  if (!S.cart.lines.length) return;
  const disc = discountEditor(S.cart.order_discount, 'the whole order');
  const save = () => { S.cart.order_discount = disc.value(); cartChanged(); m.close(); };
  disc.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') save(); });
  const m = modal({
    title: 'Order discount',
    body: disc.el,
    footer: [
      S.cart.order_discount ? h('button', { class: 'btn danger', style: 'margin-right:auto', onclick: () => { S.cart.order_discount = null; cartChanged(); m.close(); } }, 'Remove') : null,
      h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'),
      h('button', { class: 'btn primary', onclick: save }, 'Apply'),
    ],
  });
}

async function openDrawerNoSale() {
  if (!(await confirmBox('Open the cash drawer without a sale? This is logged against your shift.', { ok: 'Open drawer' }))) return;
  try {
    await api(`/api/devices/${S.device.id}/open-drawer`, { body: {} });
    toast('Drawer opened');
  } catch (e) { toast(e.message, 'error'); }
}

async function clearCart() {
  if (!S.cart.lines.length) return;
  if (!(await confirmBox('Remove all items from this sale?', { ok: 'Clear sale', danger: true }))) return;
  S.cart = { lines: [], order_discount: null };
  cartChanged();
}

/* ---------- parked orders ---------- */

async function refreshHeldCount() {
  if (!reg) return;
  try {
    const held = await api('/api/held');
    reg.heldBtn.replaceChildren(icon('clock', 16), held.length ? `Held (${held.length})` : 'Held');
  } catch { /* non-critical */ }
}

function parkOrder() {
  if (!S.cart.lines.length) return toast('Nothing to park');
  const label = input({ placeholder: 'e.g. Table 4, or the customer’s name', autofocus: true });
  const go = busy(async () => {
    await api('/api/held', { body: { label: label.value, data: S.cart } });
    S.cart = { lines: [], order_discount: null };
    cartChanged();
    m.close();
    refreshHeldCount();
    toast('Order parked', 'ok');
  });
  label.addEventListener('keydown', (e) => { if (e.key === 'Enter') go(e); });
  const m = modal({
    title: 'Park order',
    body: field('Label', label, 'Parked orders can be resumed from any till.'),
    footer: [h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'), h('button', { class: 'btn primary', onclick: go }, 'Park')],
  });
}

async function openHeld() {
  const held = await api('/api/held');
  const body = h('div', {});
  const m = modal({ title: 'Parked orders', body, wide: true });
  const draw = (list) => {
    if (!list.length) return body.replaceChildren(h('div', { class: 'empty' }, 'No parked orders.'));
    body.replaceChildren(h('table', { class: 'tbl' },
      h('thead', {}, h('tr', {}, h('th', {}, 'Label'), h('th', {}, 'Items'), h('th', {}, 'Parked'), h('th', {}))),
      h('tbody', {}, list.map((o) => {
        const lines = (o.data && o.data.lines) || [];
        const names = lines.map((l) => S.pmap.get(l.product_id)?.name).filter(Boolean);
        return h('tr', {},
          h('td', {}, h('b', {}, o.label)),
          h('td', { class: 'muted' }, names.slice(0, 3).join(', ') + (names.length > 3 ? ` +${names.length - 3}` : '')),
          h('td', { class: 'muted' }, `${fmtTime(o.created_at)} · ${o.user_name || ''}`),
          h('td', { class: 'right', style: 'white-space:nowrap' },
            h('button', { class: 'btn sm', onclick: busy(async () => {
              if (!(await confirmBox(`Delete parked order “${o.label}”?`, { ok: 'Delete', danger: true }))) return;
              await api(`/api/held/${o.id}`, { method: 'DELETE' });
              draw(await api('/api/held'));
              refreshHeldCount();
            }) }, 'Delete'), ' ',
            h('button', { class: 'btn sm primary', onclick: busy(async () => {
              if (S.cart.lines.length && !(await confirmBox('Replace the current sale with this parked order?', { ok: 'Replace' }))) return;
              await api(`/api/held/${o.id}`, { method: 'DELETE' });
              S.cart = { lines: lines.filter((l) => S.pmap.has(l.product_id)), order_discount: o.data.order_discount || null };
              cartChanged();
              refreshHeldCount();
              m.close();
            }) }, 'Resume')));
      }))));
  };
  draw(held);
}

/* ---------- payment ---------- */

/** Likely cash amounts: exact, then the next round note values above the total. */
function quickCash(total) {
  const out = new Set([total]);
  for (const major of [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 50000]) {
    const step = major * scale();
    const v = Math.ceil(total / step) * step;
    if (v > total) out.add(v);
    if (out.size >= 6) break;
  }
  return [...out].sort((a, b) => a - b);
}

const METHOD_INFO = { cash: ['Cash', 'cash'], card: ['Card', 'card'], mobile: ['Mobile', 'mobile'], split: ['Split', 'split'] };

async function openPayment() {
  if (!S.cart.lines.length) return;
  let q;
  try { q = await api('/api/quote', { body: cartPayload() }); } catch (e) { return toast(e.message, 'error'); }
  const total = q.total;
  let mode = 'cash';
  let splits = [{ method: 'card', amount: '' }, { method: 'cash', amount: '' }];

  const methods = h('div', { class: 'methods' });
  const panel = h('div', {});
  const note = input({ placeholder: 'Note (optional)' });
  const completeBtn = h('button', { class: 'btn primary lg', style: 'min-width:180px' }, 'Complete sale');

  let payments = () => [];
  let valid = () => false;

  function drawMethods() {
    methods.replaceChildren(...Object.entries(METHOD_INFO).map(([key, [label, ic]]) =>
      h('button', { class: 'method' + (mode === key ? ' on' : ''), onclick: () => { mode = key; drawMethods(); drawPanel(); } }, icon(ic, 22), label)));
  }

  function drawPanel() {
    if (mode === 'cash') {
      const tendered = input({ class: 'input xl', inputmode: 'decimal', value: centsInput(total) });
      const box = h('div', { class: 'change-box' });
      const upd = () => {
        const t = toCents(tendered.value);
        box.className = 'change-box ' + (t >= total ? 'ok' : 'short');
        box.replaceChildren(h('span', {}, t >= total ? 'Change due' : 'Still owed'), h('b', {}, fmt(Math.abs(t - total))));
        completeBtn.disabled = t < total;
      };
      tendered.addEventListener('input', upd);
      tendered.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !completeBtn.disabled) completeBtn.click(); });
      panel.replaceChildren(
        field('Cash received', tendered),
        h('div', { class: 'quick-cash' }, quickCash(total).map((a) =>
          h('button', { class: 'btn', onclick: () => { tendered.value = centsInput(a); upd(); tendered.focus(); } }, a === total ? 'Exact' : fmt(a)))),
        box);
      payments = () => [{ method: 'cash', amount: toCents(tendered.value) }];
      valid = () => toCents(tendered.value) >= total;
      upd();
      setTimeout(() => { tendered.focus(); tendered.select(); }, 20);
    } else if (mode === 'split') {
      const rows = h('div', {});
      const box = h('div', { class: 'change-box' });
      const upd = () => {
        const nonCash = splits.filter((s) => s.method !== 'cash').reduce((a, s) => a + toCents(s.amount), 0);
        const cash = splits.filter((s) => s.method === 'cash').reduce((a, s) => a + toCents(s.amount), 0);
        const paid = nonCash + cash;
        const ok = nonCash <= total && paid >= total;
        box.className = 'change-box ' + (ok ? 'ok' : 'short');
        if (nonCash > total) box.replaceChildren(h('span', {}, 'Card/mobile exceed total by'), h('b', {}, fmt(nonCash - total)));
        else if (paid < total) box.replaceChildren(h('span', {}, 'Remaining'), h('b', {}, fmt(total - paid)));
        else box.replaceChildren(h('span', {}, 'Change due'), h('b', {}, fmt(paid - total)));
        completeBtn.disabled = !ok;
      };
      const drawRows = () => {
        rows.replaceChildren(...splits.map((s, i) => {
          const sel = h('select', { class: 'input', onchange: (e) => { s.method = e.target.value; upd(); } },
            ['cash', 'card', 'mobile', 'other'].map((m) => h('option', { value: m, selected: s.method === m }, cap(m))));
          const amt = input({ inputmode: 'decimal', value: s.amount, placeholder: '0.00' });
          amt.addEventListener('input', () => { s.amount = amt.value; upd(); });
          amt.addEventListener('focus', () => {
            if (!amt.value) {
              const others = splits.reduce((a, x, j) => a + (j === i ? 0 : toCents(x.amount)), 0);
              if (total - others > 0) { amt.value = s.amount = centsInput(total - others); upd(); amt.select(); }
            }
          });
          return h('div', { class: 'split-row' }, sel, amt,
            h('button', { class: 'icon-btn', title: 'Remove', onclick: () => { splits.splice(i, 1); drawRows(); upd(); } }, icon('x', 16)));
        }));
      };
      drawRows();
      panel.replaceChildren(rows,
        h('button', { class: 'btn sm', onclick: () => { splits.push({ method: 'card', amount: '' }); drawRows(); upd(); } }, icon('plus', 15), 'Add payment'),
        box);
      payments = () => splits.map((s) => ({ method: s.method, amount: toCents(s.amount) })).filter((p) => p.amount > 0);
      valid = () => !completeBtn.disabled;
      upd();
    } else if (mode === 'card' && hasTerminal()) {
      panel.replaceChildren(h('div', { class: 'change-box' },
        h('span', { class: 'row' }, icon('terminal', 18), `Send to ${S.device.name}'s card terminal`),
        h('b', {}, fmt(total))));
      payments = () => [{ method: 'card', amount: total }];
      valid = () => true;
      completeBtn.disabled = false;
      setTimeout(() => completeBtn.focus(), 20);
    } else {
      panel.replaceChildren(h('div', { class: 'change-box' },
        h('span', {}, mode === 'card' ? 'Take payment on the card machine, then confirm' : 'Confirm the mobile payment was received'),
        h('b', {}, fmt(total))));
      payments = () => [{ method: mode, amount: total }];
      valid = () => true;
      completeBtn.disabled = false;
      setTimeout(() => completeBtn.focus(), 20);
    }
  }

  // ---- card terminal: start the payment, poll until the customer has paid ----
  let terminalPayment = null;
  let polling = null;
  const stopPolling = () => { clearTimeout(polling); polling = null; };

  async function runTerminal() {
    const status = h('div', { class: 'terminal-status' });
    const actions = h('div', { class: 'row', style: 'justify-content:center;margin-top:14px' });
    panel.replaceChildren(status, actions);
    methods.classList.add('hidden');
    completeBtn.classList.add('hidden');
    const show = (title, sub, cls = '') => {
      status.className = 'terminal-status ' + cls;
      status.replaceChildren(icon('terminal', 30), h('b', {}, title), sub ? h('span', {}, sub) : null);
    };
    const back = () => { methods.classList.remove('hidden'); completeBtn.classList.remove('hidden'); terminalPayment = null; drawMethods(); drawPanel(); };

    show('Starting…', `${fmt(total)} on ${S.device.name}`);
    try {
      terminalPayment = await api('/api/terminal/payments', { body: { device_id: S.device.id, amount: total } });
    } catch (e) {
      show('Could not reach the terminal', e.message, 'bad');
      actions.replaceChildren(h('button', { class: 'btn', onclick: back }, 'Back'));
      return;
    }
    show('Present card on the terminal', `${fmt(total)} · waiting for the customer`, 'wait');
    actions.replaceChildren(h('button', { class: 'btn', onclick: busy(async () => {
      stopPolling();
      await api(`/api/terminal/payments/${terminalPayment.id}/cancel`, { body: {} }).catch(() => {});
      back();
    }) }, 'Cancel payment'));

    const poll = async () => {
      let p;
      try { p = await api(`/api/terminal/payments/${terminalPayment.id}`); } catch { polling = setTimeout(poll, 1500); return; }
      terminalPayment = p;
      if (p.status === 'pending') { polling = setTimeout(poll, 1000); return; }
      stopPolling();
      if (p.status !== 'approved') {
        show(p.status === 'declined' ? 'Card declined' : p.status === 'cancelled' ? 'Payment cancelled' : 'Payment failed', p.message || '', 'bad');
        actions.replaceChildren(h('button', { class: 'btn', onclick: back }, 'Back'), h('button', { class: 'btn primary', onclick: runTerminal }, 'Try again'));
        return;
      }
      show('Approved', 'Recording the sale…', 'ok');
      try {
        await finishSale([{ method: 'card', amount: total, terminal_payment_id: p.id }]);
      } catch (e) {
        // The card is charged but the sale couldn't be saved (e.g. stock changed).
        show('Card charged, but the sale was not saved', e.message, 'bad');
        actions.replaceChildren(
          h('button', { class: 'btn danger', onclick: busy(async () => {
            await api(`/api/terminal/payments/${p.id}/cancel`, { body: {} });
            toast('Card payment voided', 'ok');
            back();
          }) }, 'Void card payment'),
          h('button', { class: 'btn primary', onclick: busy(() => finishSale([{ method: 'card', amount: total, terminal_payment_id: p.id }])) }, 'Retry saving sale'));
      }
    };
    polling = setTimeout(poll, 1000);
  }

  async function finishSale(pays) {
    const sale = await api('/api/sales', { body: { ...cartPayload(), payments: pays, note: note.value || null, device_id: S.device ? S.device.id : null } });
    terminalPayment = null;
    S.cart = { lines: [], order_discount: null };
    cartChanged();
    m.close();
    showReceipt(sale, true);
    reportHardware(sale.hardware);
    loadCatalog().then(() => renderGrid()).catch(() => {});
  }

  completeBtn.addEventListener('click', busy(async () => {
    if (!valid() || terminalPayment) return;
    if (mode === 'card' && hasTerminal()) return runTerminal();
    await finishSale(payments());
  }));

  const m = modal({
    title: 'Payment',
    body: h('div', {},
      h('div', { class: 'pay-total' }, h('div', { class: 'label' }, 'Amount due'), h('div', { class: 'amt' }, fmt(total))),
      methods, panel, h('div', { style: 'margin-top:14px' }, note)),
    footer: [h('button', { class: 'btn lg', onclick: () => m.close() }, 'Cancel'), completeBtn],
    onClose: () => {
      // Closing mid-payment cancels it so the terminal doesn't keep waiting.
      stopPolling();
      if (terminalPayment && terminalPayment.status === 'pending') {
        api(`/api/terminal/payments/${terminalPayment.id}/cancel`, { body: {} }).catch(() => {});
      }
    },
  });
  drawMethods();
  drawPanel();
}

/* ---------- receipts ---------- */

function receiptEl(d) {
  const st = S.settings;
  const s = d.sale;
  const row = (a, b, cls = '') => h('div', { class: 'r-row ' + cls }, h('span', {}, a), h('span', {}, b));
  const sep = () => h('div', { class: 'r-sep' });
  return h('div', { class: 'receipt' },
    h('div', { class: 'r-center r-store' }, st.store_name),
    st.store_address ? h('div', { class: 'r-center' }, st.store_address) : null,
    st.store_phone ? h('div', { class: 'r-center' }, st.store_phone) : null,
    st.tax_id ? h('div', { class: 'r-center' }, `Tax ID ${st.tax_id}`) : null,
    sep(),
    row('Receipt', s.receipt_no),
    row('Date', fmtDT(s.created_at)),
    row('Cashier', s.cashier || ''),
    sep(),
    d.items.map((it) => [
      h('div', { class: 'r-item' }, it.name),
      row(`  ${qtyFmt(it.qty)} × ${fmt(it.unit_price)}`, fmt(Math.round(it.unit_price * it.qty))),
      it.refunded_qty > 0 ? row(`  refunded ${qtyFmt(it.refunded_qty)}`, '') : null,
    ]),
    sep(),
    row('Subtotal', fmt(s.subtotal)),
    s.discount ? row('Discount', '−' + fmt(s.discount)) : null,
    row(st.tax_inclusive === '1' ? 'Tax (incl.)' : 'Tax', fmt(s.tax)),
    row('TOTAL', fmt(s.total), 'r-total'),
    sep(),
    d.payments.map((p) => row(cap(p.method), fmt(p.amount))),
    s.change_due ? [row('Tendered', fmt(s.tendered)), row('Change', fmt(s.change_due))] : null,
    s.refunded ? [sep(), row('Refunded', '−' + fmt(s.refunded), 'r-total')] : null,
    s.note ? [sep(), h('div', {}, s.note)] : null,
    sep(),
    h('div', { class: 'r-center' }, st.receipt_footer || ''));
}

async function printReceipt(d) {
  if (hasPrinter()) {
    try {
      await api(`/api/sales/${d.sale.id}/print`, { body: { device_id: S.device.id } });
      toast('Sent to printer');
    } catch (e) { toast(e.message, 'error'); }
    return;
  }
  $('#print-root').replaceChildren(receiptEl(d));
  window.print();
}

function showReceipt(d, fresh) {
  const m = modal({
    title: fresh ? 'Sale complete' : `Receipt ${d.sale.receipt_no}`,
    body: h('div', {},
      fresh ? h('div', { class: 'sale-done' },
        d.sale.change_due ? [h('div', { class: 'big' }, 'Change due'), h('div', { class: 'change' }, fmt(d.sale.change_due))]
          : h('div', { class: 'change', style: 'font-size:22px' }, `Paid ${fmt(d.sale.total)}`)) : null,
      receiptEl(d)),
    footer: [
      h('button', { class: 'btn', onclick: () => printReceipt(d) }, icon('printer', 16), 'Print'),
      h('button', { class: 'btn primary', autofocus: true, onclick: () => m.close() }, fresh ? 'New sale' : 'Done'),
    ],
    onClose: () => { if (reg) reg.search.focus(); },
  });
}

/* ---------- keyboard: F2 search, F9 charge, scanner anywhere ---------- */

document.addEventListener('keydown', (e) => {
  if (!reg || modals.length) return;
  if (e.key === 'F2') { e.preventDefault(); reg.search.focus(); reg.search.select(); return; }
  if (e.key === 'F9' || (e.key === 'Enter' && (e.ctrlKey || e.metaKey))) { e.preventDefault(); openPayment(); return; }
  const t = e.target;
  const typing = t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT');
  // Barcode scanners type like keyboards: route stray keystrokes into search.
  if (!typing && e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) reg.search.focus();
});

/* =====================================================================
   Sales history & refunds
   ===================================================================== */

async function viewSales(root) {
  const from = input({ type: 'date', value: daysAgo(6) });
  const to = input({ type: 'date', value: ymd(new Date()) });
  const q = input({ class: 'input search', placeholder: 'Receipt, cashier or product' });
  const wrap = h('div', { class: 'card table-wrap' });

  root.append(h('div', { class: 'page' },
    h('div', { class: 'page-head' }, h('h1', {}, 'Sales')),
    h('div', { class: 'toolbar' }, q, from, h('span', { class: 'muted' }, 'to'), to),
    wrap));

  let t;
  const load = async () => {
    const params = new URLSearchParams({ from: from.value, to: to.value, q: q.value });
    const rows = await api('/api/sales?' + params);
    if (!rows.length) return wrap.replaceChildren(h('div', { class: 'empty' }, 'No sales in this period.'));
    wrap.replaceChildren(h('table', { class: 'tbl' },
      h('thead', {}, h('tr', {}, ['Receipt', 'Time', 'Cashier', 'Items', 'Payment', 'Status'].map((x) => h('th', {}, x)), h('th', { class: 'num' }, 'Total'))),
      h('tbody', {}, rows.map((r) => h('tr', { class: 'click', onclick: () => openSale(r.id, load) },
        h('td', {}, h('b', {}, r.receipt_no)),
        h('td', { class: 'muted' }, fmtDT(r.created_at)),
        h('td', {}, r.cashier || ''),
        h('td', { class: 'num', style: 'text-align:left' }, qtyFmt(r.items)),
        h('td', { class: 'muted' }, (r.methods || '').split(',').map(cap).join(' + ')),
        h('td', {}, statusBadge(r.status)),
        h('td', { class: 'num' }, h('b', {}, fmt(r.total)), r.refunded ? h('div', { class: 'muted', style: 'font-size:12px' }, `−${fmt(r.refunded)} refunded`) : null))))));
  };
  [from, to].forEach((el) => el.addEventListener('change', load));
  q.addEventListener('input', () => { clearTimeout(t); t = setTimeout(load, 200); });
  await load();
}

function statusBadge(s) {
  if (s === 'refunded') return h('span', { class: 'badge danger' }, 'Refunded');
  if (s === 'partial') return h('span', { class: 'badge warn' }, 'Part refund');
  return h('span', { class: 'badge ok' }, 'Paid');
}

async function openSale(id, onChange) {
  const d = await api(`/api/sales/${id}`);
  const canRefund = isAdmin() && d.sale.refunded < d.sale.total;
  const m = modal({
    title: `Sale ${d.sale.receipt_no}`,
    wide: true,
    body: h('div', { style: 'display:grid;grid-template-columns:minmax(0,1fr) auto;gap:22px;align-items:start' },
      h('div', { class: 'stack' },
        h('div', { class: 'row' }, statusBadge(d.sale.status), h('span', { class: 'muted' }, `${fmtDT(d.sale.created_at)} · ${d.sale.cashier}`)),
        h('table', { class: 'tbl' },
          h('thead', {}, h('tr', {}, h('th', {}, 'Item'), h('th', { class: 'num' }, 'Qty'), h('th', { class: 'num' }, 'Total'))),
          h('tbody', {}, d.items.map((it) => h('tr', {},
            h('td', {}, it.name, it.refunded_qty ? h('div', { class: 'muted', style: 'font-size:12px' }, `${qtyFmt(it.refunded_qty)} refunded`) : null),
            h('td', { class: 'num' }, qtyFmt(it.qty)),
            h('td', { class: 'num' }, fmt(it.total)))))),
        d.refunds.length ? h('div', {},
          h('h3', { style: 'font-size:14px;margin:6px 0 8px' }, 'Refunds'),
          d.refunds.map((r) => h('div', { class: 'row', style: 'padding:6px 0;border-bottom:1px solid var(--border)' },
            h('span', { class: 'grow' }, `${fmtDT(r.created_at)} · ${r.user_name || ''} · ${cap(r.method)}`, r.reason ? h('span', { class: 'muted' }, ` — ${r.reason}`) : null),
            h('b', { class: 'num' }, '−' + fmt(r.amount))))) : null),
      receiptEl(d)),
    footer: [
      canRefund ? h('button', { class: 'btn danger', style: 'margin-right:auto', onclick: () => { m.close(); openRefund(d, onChange); } }, icon('undo', 16), 'Refund') : null,
      h('button', { class: 'btn', onclick: () => printReceipt(d) }, icon('printer', 16), 'Print'),
      h('button', { class: 'btn primary', onclick: () => m.close() }, 'Done'),
    ],
  });
}

function openRefund(d, onChange) {
  const qtys = new Map();
  const amountEl = h('b', { class: 'num' }, fmt(0));
  const est = () => {
    let total = 0;
    for (const it of d.items) {
      const q = qtys.get(it.id) || 0;
      total += Math.round(it.total * q / it.qty);
    }
    amountEl.textContent = fmt(total);
  };
  const rows = d.items.map((it) => {
    const remaining = Math.round((it.qty - it.refunded_qty) * 1000) / 1000;
    const inp = input({ inputmode: 'decimal', value: '0', style: 'width:90px;text-align:right', disabled: remaining <= 0 });
    inp.addEventListener('input', () => { qtys.set(it.id, Math.min(remaining, Math.max(0, parseFloat(inp.value) || 0))); est(); });
    const all = h('button', { class: 'btn sm', disabled: remaining <= 0, onclick: () => { inp.value = qtyFmt(remaining); qtys.set(it.id, remaining); est(); } }, 'All');
    return h('tr', { class: remaining <= 0 ? 'dim' : '' },
      h('td', {}, it.name), h('td', { class: 'num' }, qtyFmt(remaining)), h('td', { class: 'num' }, fmt(it.total)),
      h('td', { class: 'right', style: 'white-space:nowrap' }, inp, ' ', all));
  });
  const firstMethod = (d.payments[0] && d.payments[0].method) || 'cash';
  const method = h('select', { class: 'input' }, ['cash', 'card', 'mobile', 'other'].map((x) => h('option', { value: x, selected: x === firstMethod }, cap(x))));
  const reason = input({ placeholder: 'e.g. damaged, wrong item' });
  const restock = checkbox('Return items to stock', true);
  const viaTerminal = d.payments.some((p) => p.terminal_payment_id);
  const methodHint = h('small', { class: 'faint' });
  const syncHint = () => { methodHint.textContent = method.value === 'card' && viaTerminal ? 'Goes back to the customer’s card through the terminal provider.' : ''; };
  method.addEventListener('change', syncHint);
  syncHint();
  const m = modal({
    title: `Refund ${d.sale.receipt_no}`,
    wide: true,
    body: h('div', { class: 'stack' },
      h('div', { class: 'row' },
        h('button', { class: 'btn sm', onclick: () => { rows.forEach((r) => r.querySelector('.btn')?.click()); } }, 'Refund everything')),
      h('table', { class: 'tbl' },
        h('thead', {}, h('tr', {}, h('th', {}, 'Item'), h('th', { class: 'num' }, 'Refundable'), h('th', { class: 'num' }, 'Paid'), h('th', { class: 'right' }, 'Refund qty'))),
        h('tbody', {}, rows)),
      h('div', { class: 'grid-2' }, h('div', { class: 'field' }, h('span', {}, 'Refund via'), method, methodHint), field('Reason', reason)),
      restock,
      h('div', { class: 'change-box' }, h('span', {}, 'Refund amount'), amountEl)),
    footer: [
      h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'),
      h('button', { class: 'btn danger solid', onclick: busy(async () => {
        const items = [...qtys].filter(([, q]) => q > 0).map(([sale_item_id, qty]) => ({ sale_item_id, qty }));
        if (!items.length) return toast('Choose what to refund', 'error');
        const res = await api(`/api/sales/${d.sale.id}/refund`, {
          body: { items, method: method.value, reason: reason.value || null, restock: restock.input.checked, device_id: S.device ? S.device.id : null },
        });
        m.close();
        const amt = res.refunds[res.refunds.length - 1].amount;
        toast(res.card_refunded ? `Refunded ${fmt(amt)} to the customer's card` : `Refunded ${fmt(amt)}`, 'ok');
        reportHardware(res.hardware);
        await loadCatalog();
        if (onChange) onChange();
        openSale(d.sale.id, onChange);
      }) }, 'Issue refund'),
    ],
  });
}

/* =====================================================================
   Shift
   ===================================================================== */

async function viewShift(root) {
  const [cur, history] = await Promise.all([api('/api/shifts/current'), api('/api/shifts')]);
  const page = h('div', { class: 'page' }, h('div', { class: 'page-head' }, h('h1', {}, 'Shift')));
  root.append(page);

  if (!cur) {
    page.append(h('div', { class: 'card card-pad', style: 'max-width:520px' }, [...openShiftGate('shift').querySelector('.card').childNodes]));
  } else {
    const { shift, stats } = cur;
    const counted = moneyInput(null, { placeholder: centsInput(stats.expected_cash) });
    const note = input({ placeholder: 'Optional' });
    const diff = h('div', { class: 'change-box' });
    const upd = () => {
      if (!counted.value) { diff.className = 'change-box'; diff.replaceChildren(h('span', {}, 'Count the drawer to see the difference'), h('b', {}, '')); return; }
      const d = toCents(counted.value) - stats.expected_cash;
      diff.className = 'change-box ' + (d === 0 ? 'ok' : 'short');
      diff.replaceChildren(h('span', {}, d === 0 ? 'Drawer balances' : d > 0 ? 'Over' : 'Short'), h('b', {}, fmt(Math.abs(d))));
    };
    counted.addEventListener('input', upd);
    upd();
    page.append(h('div', { class: 'settings-grid' },
      h('div', { class: 'card card-pad stack' },
        h('div', { class: 'row' }, h('h3', { style: 'margin:0' }, 'Current shift'), h('span', { class: 'badge ok' }, 'Open')),
        h('div', { class: 'muted' }, `Opened ${fmtDT(shift.opened_at)} by ${shift.user_name}`),
        h('div', { class: 'kpis', style: 'margin:4px 0 0' },
          kpi('Sales', fmt(stats.sales_total), `${stats.sales_count} transactions`),
          kpi('Expected cash', fmt(stats.expected_cash), `float ${fmt(shift.opening_float)}`)),
        h('table', { class: 'tbl' }, h('tbody', {},
          h('tr', {}, h('td', {}, 'Opening float'), h('td', { class: 'num' }, fmt(shift.opening_float))),
          stats.by_method.map((x) => h('tr', {}, h('td', {}, `${cap(x.method)} sales`), h('td', { class: 'num' }, fmt(x.amount)))),
          h('tr', {}, h('td', {}, 'Cash refunds'), h('td', { class: 'num' }, '−' + fmt(stats.cash_refunds))),
          h('tr', {}, h('td', {}, 'Drawer opened without a sale'), h('td', { class: 'num' }, stats.no_sale_opens ? h('span', { class: 'badge warn' }, `${stats.no_sale_opens}×`) : '0')),
          h('tr', {}, h('td', {}, h('b', {}, 'Expected in drawer')), h('td', { class: 'num' }, h('b', {}, fmt(stats.expected_cash))))))),
      h('div', { class: 'card card-pad stack' },
        h('h3', { style: 'margin:0' }, 'Close shift'),
        field('Counted cash in drawer', counted),
        diff,
        field('Note', note),
        h('button', { class: 'btn primary lg', onclick: busy(async () => {
          if (!counted.value) return toast('Enter the counted cash', 'error');
          if (!(await confirmBox('Close this shift? You will need to open a new one to keep selling.', { ok: 'Close shift' }))) return;
          const r = await api('/api/shifts/close', { body: { counted_cash: toCents(counted.value), note: note.value || null } });
          const d = r.shift.counted_cash - r.shift.expected_cash;
          toast(d === 0 ? 'Shift closed. Drawer balanced.' : `Shift closed. Drawer ${d > 0 ? 'over' : 'short'} by ${fmt(Math.abs(d))}.`, d === 0 ? 'ok' : '');
          navigate('shift');
        }) }, 'Close shift'))));
  }

  page.append(h('h3', { style: 'margin:26px 0 12px;font-size:15px' }, isAdmin() ? 'Recent shifts (all staff)' : 'Your recent shifts'),
    h('div', { class: 'card table-wrap' }, history.length ? h('table', { class: 'tbl' },
      h('thead', {}, h('tr', {}, h('th', {}, 'Staff'), h('th', {}, 'Opened'), h('th', {}, 'Closed'), h('th', { class: 'num' }, 'Float'), h('th', { class: 'num' }, 'Expected'), h('th', { class: 'num' }, 'Counted'), h('th', { class: 'num' }, 'Difference'))),
      h('tbody', {}, history.map((s) => {
        const d = s.counted_cash != null ? s.counted_cash - s.expected_cash : null;
        return h('tr', {},
          h('td', {}, s.user_name), h('td', { class: 'muted' }, fmtDT(s.opened_at)),
          h('td', {}, s.closed_at ? h('span', { class: 'muted' }, fmtDT(s.closed_at)) : h('span', { class: 'badge ok' }, 'Open')),
          h('td', { class: 'num' }, fmt(s.opening_float)),
          h('td', { class: 'num' }, s.expected_cash != null ? fmt(s.expected_cash) : '—'),
          h('td', { class: 'num' }, s.counted_cash != null ? fmt(s.counted_cash) : '—'),
          h('td', { class: 'num' }, d == null ? '—' : h('span', { class: 'badge ' + (d === 0 ? 'ok' : 'danger') }, (d > 0 ? '+' : d < 0 ? '−' : '') + fmt(Math.abs(d)))));
      }))) : h('div', { class: 'empty' }, 'No shifts yet.')));
}

/* =====================================================================
   Products
   ===================================================================== */

async function viewProducts(root) {
  let products = await api('/api/products');
  const q = input({ class: 'input search', placeholder: 'Search name, SKU or barcode' });
  const cat = h('select', { class: 'input' });
  const showArchived = checkbox('Show archived', false);
  const wrap = h('div', { class: 'card table-wrap' });

  const fillCats = () => cat.replaceChildren(h('option', { value: '' }, 'All categories'), ...S.categories.map((c) => h('option', { value: c.id }, c.name)));
  fillCats();

  root.append(h('div', { class: 'page' },
    h('div', { class: 'page-head' }, h('h1', {}, 'Products'),
      h('button', { class: 'btn', onclick: () => openCategories(async () => { await loadCatalog(); fillCats(); draw(); }) }, icon('tag', 16), 'Categories'),
      h('button', { class: 'btn primary', onclick: () => editProduct(null, reload) }, icon('plus', 16), 'New product')),
    h('div', { class: 'toolbar' }, q, cat, showArchived),
    wrap));

  async function reload() { products = await api('/api/products'); await loadCatalog(); draw(); }

  function draw() {
    const s = q.value.trim().toLowerCase();
    const list = products.filter((p) =>
      (showArchived.input.checked || p.active) &&
      (!cat.value || p.category_id === +cat.value) &&
      (!s || p.name.toLowerCase().includes(s) || (p.sku || '').toLowerCase().includes(s) || (p.barcode || '').includes(s)));
    if (!list.length) return wrap.replaceChildren(h('div', { class: 'empty' }, products.length ? 'No products match.' : 'No products yet.'));
    wrap.replaceChildren(h('table', { class: 'tbl' },
      h('thead', {}, h('tr', {}, h('th', {}, 'Product'), h('th', {}, 'Category'), h('th', {}, 'SKU / Barcode'),
        h('th', { class: 'num' }, 'Price'), h('th', { class: 'num' }, 'Cost'), h('th', { class: 'num' }, 'Margin'), h('th', { class: 'num' }, 'Tax'), h('th', { class: 'num' }, 'Stock'))),
      h('tbody', {}, list.map((p) => {
        const c = S.cmap.get(p.category_id);
        const margin = p.price ? Math.round((p.price - p.cost) / p.price * 100) : 0;
        return h('tr', { class: 'click' + (p.active ? '' : ' dim'), onclick: () => editProduct(p, reload) },
          h('td', {}, h('b', {}, p.name), p.by_weight ? h('span', { class: 'badge', style: 'margin-left:6px' }, 'by kg') : null, p.active ? null : h('span', { class: 'badge', style: 'margin-left:6px' }, 'Archived')),
          h('td', {}, c ? h('span', { class: 'row', style: 'gap:7px' }, h('span', { class: 'dot', style: `background:${c.color}` }), c.name) : h('span', { class: 'faint' }, '—')),
          h('td', { class: 'muted', style: 'font-family:var(--mono);font-size:12.5px' }, [p.sku, p.barcode].filter(Boolean).join(' · ') || '—'),
          h('td', { class: 'num' }, fmt(p.price)),
          h('td', { class: 'num muted' }, fmt(p.cost)),
          h('td', { class: 'num muted' }, p.cost ? margin + '%' : '—'),
          h('td', { class: 'num muted' }, pct(p.tax_rate)),
          h('td', { class: 'num' }, p.track_stock ? (stockBadge(p) || qtyFmt(p.stock)) : h('span', { class: 'faint' }, '∞')));
      }))));
  }

  q.addEventListener('input', draw);
  cat.addEventListener('change', draw);
  showArchived.input.addEventListener('change', draw);
  draw();
}

function editProduct(p, onSaved) {
  const isNew = !p;
  p = p || { name: '', sku: '', barcode: '', category_id: null, price: 0, cost: 0, tax_rate: 0, track_stock: true, stock: 0, low_stock: 0, by_weight: false, active: true };
  const name = input({ value: p.name, autofocus: true });
  const sku = input({ value: p.sku || '' });
  const barcode = input({ value: p.barcode || '', placeholder: 'Scan or type' });
  const category = h('select', { class: 'input' }, h('option', { value: '' }, 'None'),
    S.categories.map((c) => h('option', { value: c.id, selected: c.id === p.category_id }, c.name)));
  const price = moneyInput(p.price);
  const cost = moneyInput(p.cost);
  const tax = input({ inputmode: 'decimal', value: (p.tax_rate / 100).toString() });
  const track = checkbox('Track stock for this product', p.track_stock);
  const stock = input({ inputmode: 'decimal', value: qtyFmt(p.stock), disabled: !isNew });
  const low = input({ inputmode: 'decimal', value: qtyFmt(p.low_stock) });
  const weight = checkbox('Sold by weight (price per kg)', p.by_weight);
  const active = checkbox('Available for sale', p.active);
  const stockFields = h('div', { class: 'grid-2' },
    field(isNew ? 'Opening stock' : 'In stock', stock, isNew ? null : 'Change stock from the Stock page'),
    field('Low-stock alert at', low));
  const syncTrack = () => stockFields.classList.toggle('hidden', !track.input.checked);
  track.input.addEventListener('change', syncTrack);
  syncTrack();

  const save = busy(async () => {
    const body = {
      name: name.value, sku: sku.value || null, barcode: barcode.value || null,
      category_id: category.value ? +category.value : null,
      price: toCents(price.value), cost: toCents(cost.value),
      tax_rate: Math.round((parseFloat(tax.value) || 0) * 100),
      track_stock: track.input.checked, stock: parseFloat(stock.value) || 0, low_stock: parseFloat(low.value) || 0,
      by_weight: weight.input.checked, active: active.input.checked,
    };
    if (isNew) await api('/api/products', { body });
    else await api(`/api/products/${p.id}`, { method: 'PUT', body });
    toast(isNew ? 'Product added' : 'Product saved', 'ok');
    m.close();
    onSaved && onSaved();
  });

  const m = modal({
    title: isNew ? 'New product' : 'Edit product',
    wide: true,
    body: h('div', { class: 'stack' },
      field('Name', name),
      h('div', { class: 'grid-3' }, field('Category', category), field('SKU', sku), field('Barcode', barcode)),
      h('div', { class: 'grid-3' }, field('Price', price), field('Cost', cost, 'Used for profit reports'), field('Tax rate %', tax)),
      track, stockFields, weight, active),
    footer: [h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'), h('button', { class: 'btn primary', onclick: save }, isNew ? 'Add product' : 'Save')],
  });
}

async function openCategories(onChange) {
  const body = h('div', { class: 'stack' });
  const m = modal({ title: 'Categories', body, onClose: onChange });
  const draw = async () => {
    const cats = await api('/api/categories');
    const newName = input({ placeholder: 'New category name' });
    const newColor = input({ type: 'color', value: '#0f766e' });
    const add = busy(async () => {
      await api('/api/categories', { body: { name: newName.value, color: newColor.value, sort: cats.length } });
      draw();
    });
    newName.addEventListener('keydown', (e) => { if (e.key === 'Enter') add(e); });
    body.replaceChildren(
      ...cats.map((c) => {
        const n = input({ value: c.name });
        const col = input({ type: 'color', value: c.color });
        const save = () => api(`/api/categories/${c.id}`, { method: 'PUT', body: { name: n.value, color: col.value, sort: c.sort } }).catch((e) => toast(e.message, 'error'));
        n.addEventListener('change', save);
        col.addEventListener('change', save);
        return h('div', { class: 'row' }, col, n,
          h('button', { class: 'icon-btn', title: 'Delete', onclick: busy(async () => {
            if (!(await confirmBox(`Delete “${c.name}”? Its products become uncategorised.`, { ok: 'Delete', danger: true }))) return;
            await api(`/api/categories/${c.id}`, { method: 'DELETE' });
            draw();
          }) }, icon('trash', 17)));
      }),
      h('div', { class: 'row', style: 'margin-top:6px;padding-top:12px;border-top:1px solid var(--border)' }, newColor, newName, h('button', { class: 'btn primary', onclick: add }, 'Add')));
  };
  await draw();
  return m;
}

/* =====================================================================
   Inventory
   ===================================================================== */

async function viewInventory(root) {
  let products = (await api('/api/products')).filter((p) => p.active && p.track_stock);
  const q = input({ class: 'input search', placeholder: 'Search products' });
  const lowOnly = checkbox('Low or out of stock only', false);
  const wrap = h('div', { class: 'card table-wrap' });
  const moves = h('div', { class: 'card table-wrap', style: 'max-height:420px' });

  const lowCount = products.filter((p) => p.stock <= p.low_stock).length;
  const value = products.reduce((a, p) => a + Math.max(0, p.stock) * p.cost, 0);

  root.append(h('div', { class: 'page' },
    h('div', { class: 'page-head' }, h('h1', {}, 'Stock')),
    h('div', { class: 'kpis' },
      kpi('Tracked products', String(products.length)),
      kpi('Low or out of stock', String(lowCount), lowCount ? 'needs reordering' : 'all good'),
      kpi('Stock value at cost', fmt(Math.round(value)))),
    h('div', { class: 'toolbar' }, q, lowOnly),
    wrap,
    h('h3', { style: 'margin:26px 0 12px;font-size:15px' }, 'Recent stock movements'),
    moves));

  const drawMoves = async () => {
    const rows = await api('/api/inventory/movements?limit=100');
    if (!rows.length) return moves.replaceChildren(h('div', { class: 'empty' }, 'No movements yet.'));
    const reasonBadge = { sale: '', refund: 'accent', receive: 'ok', waste: 'danger', adjust: 'warn', count: 'warn', initial: 'accent' };
    moves.replaceChildren(h('table', { class: 'tbl' },
      h('thead', {}, h('tr', {}, h('th', {}, 'When'), h('th', {}, 'Product'), h('th', {}, 'Type'), h('th', { class: 'num' }, 'Change'), h('th', {}, 'By'), h('th', {}, 'Note'))),
      h('tbody', {}, rows.map((r) => h('tr', {},
        h('td', { class: 'muted' }, fmtDT(r.created_at)),
        h('td', {}, r.product_name),
        h('td', {}, h('span', { class: 'badge ' + (reasonBadge[r.reason] || '') }, cap(r.reason))),
        h('td', { class: 'num', style: `color:${r.delta < 0 ? 'var(--danger)' : 'var(--ok)'};font-weight:600` }, (r.delta > 0 ? '+' : '') + qtyFmt(r.delta)),
        h('td', { class: 'muted' }, r.user_name || '—'),
        h('td', { class: 'muted' }, r.note || (r.reason === 'sale' || r.reason === 'refund' ? `Sale #${r.ref_id}` : '')))))));
  };

  const draw = () => {
    const s = q.value.trim().toLowerCase();
    const list = products
      .filter((p) => (!lowOnly.input.checked || p.stock <= p.low_stock) && (!s || p.name.toLowerCase().includes(s) || (p.sku || '').toLowerCase().includes(s)))
      .sort((a, b) => (a.stock - a.low_stock) - (b.stock - b.low_stock));
    if (!list.length) return wrap.replaceChildren(h('div', { class: 'empty' }, 'Nothing to show.'));
    wrap.replaceChildren(h('table', { class: 'tbl' },
      h('thead', {}, h('tr', {}, h('th', {}, 'Product'), h('th', {}, 'Status'), h('th', { class: 'num' }, 'In stock'), h('th', { class: 'num' }, 'Alert at'), h('th', { class: 'num' }, 'Value'), h('th', {}))),
      h('tbody', {}, list.map((p) => {
        const act = (reason) => h('button', { class: 'btn sm', onclick: () => adjustStock(p, reason, onAdjusted) }, { receive: 'Receive', waste: 'Waste', count: 'Count' }[reason]);
        return h('tr', {},
          h('td', {}, h('b', {}, p.name), h('div', { class: 'faint', style: 'font-size:12px' }, p.sku || '')),
          h('td', {}, stockBadge(p) || h('span', { class: 'badge ok' }, 'In stock')),
          h('td', { class: 'num' }, h('b', {}, qtyFmt(p.stock)), p.by_weight ? ' kg' : ''),
          h('td', { class: 'num muted' }, qtyFmt(p.low_stock)),
          h('td', { class: 'num muted' }, fmt(Math.round(Math.max(0, p.stock) * p.cost))),
          h('td', { class: 'right', style: 'white-space:nowrap' }, act('receive'), ' ', act('waste'), ' ', act('count')));
      }))));
  };

  async function onAdjusted(updated) {
    products = products.map((p) => (p.id === updated.id ? updated : p));
    draw();
    drawMoves();
    loadCatalog().catch(() => {});
  }

  q.addEventListener('input', draw);
  lowOnly.input.addEventListener('change', draw);
  draw();
  await drawMoves();
}

function adjustStock(p, reason, onDone) {
  const titles = { receive: 'Receive stock', waste: 'Record waste', count: 'Stock count' };
  const labels = { receive: 'Quantity received', waste: 'Quantity wasted', count: 'Counted quantity on hand' };
  const val = input({ inputmode: 'decimal', autofocus: true, value: reason === 'count' ? qtyFmt(p.stock) : '' });
  const note = input({ placeholder: reason === 'receive' ? 'Supplier / invoice no.' : 'Optional' });
  const preview = h('div', { class: 'change-box' });
  const upd = () => {
    const v = parseFloat(val.value) || 0;
    const next = reason === 'receive' ? p.stock + Math.abs(v) : reason === 'waste' ? p.stock - Math.abs(v) : v;
    preview.replaceChildren(h('span', {}, `${qtyFmt(p.stock)} → new stock`), h('b', {}, qtyFmt(Math.round(next * 1000) / 1000)));
  };
  val.addEventListener('input', upd);
  upd();
  const save = busy(async () => {
    const updated = await api(`/api/inventory/${p.id}/adjust`, { body: { reason, value: parseFloat(val.value) || 0, note: note.value || null } });
    toast('Stock updated', 'ok');
    m.close();
    onDone(updated);
  });
  val.addEventListener('keydown', (e) => { if (e.key === 'Enter') save(e); });
  const m = modal({
    title: `${titles[reason]} · ${p.name}`,
    body: h('div', { class: 'stack' }, field(labels[reason], val), field('Note', note), preview),
    footer: [h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'), h('button', { class: 'btn primary', onclick: save }, 'Save')],
  });
}

/* =====================================================================
   Reports
   ===================================================================== */

function kpi(label, value, sub) {
  return h('div', { class: 'card kpi' }, h('div', { class: 'label' }, label), h('div', { class: 'value' }, value), sub ? h('div', { class: 'sub' }, sub) : null);
}

/** Vertical bar chart. data: [{label, value, title}] */
function barChart(data, { height = 180, labelEvery = 1 } = {}) {
  const W = 640, H = height, pad = { l: 8, r: 8, t: 10, b: 22 };
  const max = Math.max(1, ...data.map((d) => d.value));
  const bw = (W - pad.l - pad.r) / Math.max(1, data.length);
  const svg = sv('svg', { viewBox: `0 0 ${W} ${H}`, role: 'img' });
  for (let i = 0; i <= 3; i++) {
    const y = pad.t + (H - pad.t - pad.b) * (i / 3);
    svg.append(sv('line', { x1: pad.l, x2: W - pad.r, y1: y, y2: y, class: 'grid', 'stroke-dasharray': i === 3 ? '' : '3 4' }));
  }
  data.forEach((d, i) => {
    const bh = (H - pad.t - pad.b) * (d.value / max);
    const x = pad.l + i * bw + bw * 0.16;
    const w = Math.max(2, bw * 0.68);
    if (d.value > 0) {
      svg.append(sv('rect', { class: 'bar', x, y: H - pad.b - bh, width: w, height: Math.max(1, bh), }, sv('title', {}, d.title || `${d.label}: ${d.value}`)));
    }
    if (i % labelEvery === 0) svg.append(sv('text', { class: 'axis', x: x + w / 2, y: H - 6, 'text-anchor': 'middle' }, d.label));
  });
  return h('div', { class: 'chart' }, svg);
}

function hbars(rows, valueFmt = fmt) {
  const max = Math.max(1, ...rows.map((r) => r.value));
  if (!rows.length) return h('div', { class: 'empty' }, 'No data');
  return h('div', {}, rows.map((r) => h('div', { class: 'hbar' },
    h('span', { class: 'lbl' }, r.label),
    h('div', { class: 'track' }, h('div', { class: 'fill', style: `width:${(r.value / max) * 100}%;${r.color ? `background:${r.color}` : ''}` })),
    h('span', { class: 'num', style: 'font-weight:600' }, valueFmt(r.value)))));
}

async function viewReports(root) {
  const presets = [
    ['Today', () => [ymd(new Date()), ymd(new Date())]],
    ['Yesterday', () => [daysAgo(1), daysAgo(1)]],
    ['7 days', () => [daysAgo(6), ymd(new Date())]],
    ['30 days', () => [daysAgo(29), ymd(new Date())]],
    ['This month', () => { const d = new Date(); return [ymd(new Date(d.getFullYear(), d.getMonth(), 1)), ymd(d)]; }],
  ];
  let active = 'Today';
  const from = input({ type: 'date', value: ymd(new Date()) });
  const to = input({ type: 'date', value: ymd(new Date()) });
  const seg = h('div', { class: 'seg' });
  const out = h('div', {});

  const drawSeg = () => seg.replaceChildren(...presets.map(([label, fn]) =>
    h('button', { class: active === label ? 'on' : '', onclick: () => { active = label; [from.value, to.value] = fn(); drawSeg(); load(); } }, label)));
  drawSeg();
  [from, to].forEach((el) => el.addEventListener('change', () => { active = null; drawSeg(); load(); }));

  const exportCsv = busy(async () => {
    const res = await api(`/api/reports/sales.csv?from=${from.value}&to=${to.value}`, { raw: true });
    const url = URL.createObjectURL(await res.blob());
    const a = h('a', { href: url, download: `sales_${from.value}_${to.value}.csv` });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  });

  root.append(h('div', { class: 'page' },
    h('div', { class: 'page-head' }, h('h1', {}, 'Reports'), h('button', { class: 'btn', onclick: exportCsv }, icon('download', 16), 'Export CSV')),
    h('div', { class: 'toolbar' }, seg, h('span', { class: 'grow' }), from, h('span', { class: 'muted' }, 'to'), to),
    out));

  async function load() {
    const r = await api(`/api/reports/summary?from=${from.value}&to=${to.value}`);
    const singleDay = r.from === r.to;

    let trend;
    if (singleDay) {
      const hours = Array.from({ length: 24 }, (_, hr) => {
        const x = r.by_hour.find((b) => b.hour === hr);
        return { label: String(hr), value: x ? x.total : 0, title: `${hr}:00 — ${fmt(x ? x.total : 0)} (${x ? x.count : 0} sales)` };
      });
      const active = r.by_hour.map((b) => b.hour);
      const first = Math.min(6, ...active), last = Math.max(22, ...active);
      trend = barChart(hours.slice(first, last + 1), { labelEvery: 2 });
    } else {
      const days = [];
      for (let d = new Date(r.from + 'T00:00'); ymd(d) <= r.to; d.setDate(d.getDate() + 1)) {
        const key = ymd(d);
        const x = r.by_day.find((b) => b.day === key);
        days.push({ label: d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' }), value: x ? x.total : 0, title: `${key} — ${fmt(x ? x.total : 0)} (${x ? x.count : 0} sales)` });
      }
      trend = barChart(days, { labelEvery: Math.ceil(days.length / 10) });
    }

    const margin = r.net - r.tax > 0 ? Math.round(r.gross_profit / (r.net - r.tax) * 100) : 0;
    out.replaceChildren(
      h('div', { class: 'kpis' },
        kpi('Net sales', fmt(r.net), r.refunds ? `${fmt(r.total)} gross − ${fmt(r.refunds)} refunds` : 'after refunds'),
        kpi('Transactions', String(r.sales_count), `avg ticket ${fmt(r.avg_ticket)}`),
        kpi('Gross profit', fmt(r.gross_profit), r.net ? `${margin}% margin (ex. tax)` : ''),
        kpi('Tax collected', fmt(r.tax)),
        kpi('Discounts given', fmt(r.discount)),
        kpi('Refunds', fmt(r.refunds), `${r.refund_count} refund${r.refund_count === 1 ? '' : 's'}`)),
      h('div', { class: 'report-grid' },
        h('div', { class: 'card card-pad span-2' }, h('h3', {}, singleDay ? 'Sales by hour' : 'Sales by day'), r.sales_count ? trend : h('div', { class: 'empty' }, 'No sales in this period.')),
        h('div', { class: 'card card-pad' }, h('h3', {}, 'Payment methods'), hbars(r.by_method.map((m) => ({ label: cap(m.method), value: m.amount })))),
        h('div', { class: 'card card-pad' }, h('h3', {}, 'Categories'), hbars(r.by_category.map((c) => ({ label: c.name, value: c.total, color: c.color })))),
        h('div', { class: 'card card-pad' }, h('h3', {}, 'Top products'),
          r.top_products.length ? h('table', { class: 'tbl' },
            h('thead', {}, h('tr', {}, h('th', {}, 'Product'), h('th', { class: 'num' }, 'Qty'), h('th', { class: 'num' }, 'Revenue'))),
            h('tbody', {}, r.top_products.map((p) => h('tr', {}, h('td', {}, p.name), h('td', { class: 'num' }, qtyFmt(Math.round(p.qty * 1000) / 1000)), h('td', { class: 'num' }, fmt(p.revenue))))))
            : h('div', { class: 'empty' }, 'No data')),
        h('div', { class: 'card card-pad' }, h('h3', {}, 'Staff'),
          r.by_cashier.length ? h('table', { class: 'tbl' },
            h('thead', {}, h('tr', {}, h('th', {}, 'Name'), h('th', { class: 'num' }, 'Sales'), h('th', { class: 'num' }, 'Total'))),
            h('tbody', {}, r.by_cashier.map((c) => h('tr', {}, h('td', {}, c.name), h('td', { class: 'num' }, c.count), h('td', { class: 'num' }, fmt(c.total))))))
            : h('div', { class: 'empty' }, 'No data')),
        h('div', { class: 'card card-pad span-2' },
          h('div', { class: 'row', style: 'margin-bottom:12px' }, h('h3', { style: 'margin:0' }, 'Low stock right now'), h('span', { class: 'grow' }),
            r.low_stock.length ? h('button', { class: 'btn sm', onclick: () => navigate('inventory') }, 'Manage stock') : null),
          r.low_stock.length ? h('div', { style: 'display:flex;flex-wrap:wrap;gap:8px' }, r.low_stock.map((p) =>
            h('span', { class: 'badge ' + (p.stock <= 0 ? 'danger' : 'warn'), style: 'height:28px;padding:0 12px;font-size:13px' }, `${p.name} · ${qtyFmt(p.stock)}`)))
            : h('div', { class: 'muted' }, 'Everything is above its alert level.'))));
  }
  await load();
}

/* =====================================================================
   Settings & staff
   ===================================================================== */

async function viewSettings(root) {
  const st = await api('/api/settings');
  const f = {
    store_name: input({ value: st.store_name }),
    store_address: input({ value: st.store_address }),
    store_phone: input({ value: st.store_phone }),
    tax_id: input({ value: st.tax_id }),
    receipt_footer: h('textarea', { class: 'input' }, st.receipt_footer),
  };
  const inclusive = checkbox('Prices include tax (VAT/GST style)', st.tax_inclusive === '1');
  const negative = checkbox('Allow selling when stock reaches zero', st.allow_negative_stock === '1');

  // Currency: any ISO 4217 code, with names from the browser's own data.
  const codes = (Intl.supportedValuesOf ? Intl.supportedValuesOf('currency') : ['USD', 'EUR', 'GBP', 'INR', 'JPY']);
  let names;
  try { names = new Intl.DisplayNames(undefined, { type: 'currency' }); } catch { names = null; }
  const list = h('datalist', { id: 'currency-list' }, codes.map((c) => h('option', { value: c }, names ? names.of(c) : c)));
  const currency = input({ value: st.currency, list: 'currency-list', maxlength: 3, style: 'text-transform:uppercase', autocomplete: 'off' });
  const locale = input({ value: st.locale, placeholder: 'Browser default (e.g. en-IN, de-DE)' });
  const preview = h('div', { class: 'change-box' });
  const previewIt = () => {
    const code = currency.value.trim().toUpperCase();
    const d = { BIF: 0, CLP: 0, DJF: 0, GNF: 0, ISK: 0, JPY: 0, KMF: 0, KRW: 0, PYG: 0, RWF: 0, UGX: 0, VND: 0, VUV: 0, XAF: 0, XOF: 0, XPF: 0, BHD: 3, IQD: 3, JOD: 3, KWD: 3, LYD: 3, OMR: 3, TND: 3 }[code] ?? 2;
    let text = '—';
    try { if (code.length === 3) text = makeMoneyFmt(code, d, locale.value.trim()).format(1234567.891); } catch { /* invalid */ }
    preview.replaceChildren(h('span', {}, names && code.length === 3 ? (safeName(names, code) || code) : 'Preview'), h('b', {}, text));
  };
  currency.addEventListener('input', previewIt);
  locale.addEventListener('input', previewIt);
  previewIt();

  const saveStore = busy(async () => {
    const body = Object.fromEntries(Object.entries(f).map(([k, el]) => [k, el.value]));
    body.currency = currency.value.trim().toUpperCase();
    body.locale = locale.value.trim();
    body.tax_inclusive = inclusive.input.checked ? '1' : '0';
    body.allow_negative_stock = negative.input.checked ? '1' : '0';
    if (body.currency !== st.currency &&
        !(await confirmBox(`Switch currency from ${st.currency} to ${body.currency}? Prices are not converted: a price of ${centsInput(450)} stays the same number in the new currency.`, { ok: 'Switch currency' }))) return;
    Object.assign(st, await api('/api/settings', { method: 'PUT', body }));
    await loadCatalog();
    toast('Settings saved', 'ok');
  });

  // Payments: Stripe key for card terminals. The server only ever sends back a masked hint.
  const stripeKey = input({ value: st.stripe_secret_key, placeholder: 'sk_test_… or sk_live_…', type: 'password', autocomplete: 'off' });
  const savePayments = busy(async () => {
    Object.assign(st, await api('/api/settings', { method: 'PUT', body: { stripe_secret_key: stripeKey.value.trim() } }));
    stripeKey.value = st.stripe_secret_key;
    toast('Payment settings saved', 'ok');
  });

  const staff = h('div', {});
  const hardware = h('div', { class: 'stack' });
  root.append(h('div', { class: 'page' },
    h('div', { class: 'page-head' }, h('h1', {}, 'Settings')),
    h('div', { class: 'settings-grid' },
      h('div', { class: 'stack' },
        h('div', { class: 'card card-pad stack' },
          h('h3', { style: 'margin:0' }, 'Store & receipts'),
          field('Store name', f.store_name),
          field('Address', f.store_address),
          h('div', { class: 'grid-2' }, field('Phone', f.store_phone), field('Tax / VAT / GST number', f.tax_id)),
          field('Receipt footer', f.receipt_footer),
          inclusive, negative,
          h('div', {}, h('button', { class: 'btn primary', onclick: saveStore }, 'Save'))),
        h('div', { class: 'card card-pad stack' },
          h('h3', { style: 'margin:0' }, 'Currency'),
          h('div', { class: 'grid-2' },
            field('Currency', h('div', {}, currency, list), 'Any ISO code: USD, EUR, GBP, INR, JPY, AED…'),
            field('Number format', locale, 'Optional. en-IN groups as 12,34,567.')),
          preview,
          h('div', {}, h('button', { class: 'btn primary', onclick: saveStore }, 'Save'))),
        h('div', { class: 'card card-pad stack' },
          h('h3', { style: 'margin:0' }, 'Payments'),
          field('Stripe secret key', stripeKey, 'Only needed for Stripe Terminal card readers. Use a test key (sk_test_) with a simulated reader to try it without hardware.'),
          h('div', {}, h('button', { class: 'btn primary', onclick: savePayments }, 'Save')))),
      h('div', { class: 'stack' },
        h('div', { class: 'card card-pad stack' },
          h('div', { class: 'row' }, h('h3', { style: 'margin:0' }, 'Hardware'), h('span', { class: 'grow' }),
            h('button', { class: 'btn sm primary', onclick: () => editDevice(null, drawHardware) }, icon('plus', 15), 'Add till')),
          hardware),
        h('div', { class: 'card card-pad stack' },
          h('div', { class: 'row' }, h('h3', { style: 'margin:0' }, 'Staff'), h('span', { class: 'grow' }),
            h('button', { class: 'btn sm primary', onclick: () => editUser(null, drawStaff) }, icon('plus', 15), 'Add staff')),
          staff)))));

  async function drawHardware() {
    const devices = await api('/api/devices');
    await loadDevice();
    const mine = h('select', { class: 'input', onchange: async (e) => {
      if (e.target.value) localStorage.setItem('pos.device', e.target.value);
      else localStorage.removeItem('pos.device');
      await loadDevice();
      toast(S.device ? `This browser is now “${S.device.name}”` : 'This browser has no hardware', 'ok');
    } }, h('option', { value: '' }, 'None (browser printing, manual card entry)'),
      devices.map((d) => h('option', { value: d.id, selected: S.device && S.device.id === d.id }, d.name)));
    const providerLabel = { none: 'No card terminal', simulator: 'Terminal: simulator', stripe: 'Terminal: Stripe' };
    hardware.replaceChildren(
      field('This browser is', mine, 'Each till remembers its own profile. Pick the one this screen is connected to.'),
      devices.length ? h('table', { class: 'tbl' }, h('tbody', {}, devices.map((d) => h('tr', {},
        h('td', { class: 'click', style: 'cursor:pointer', onclick: () => editDevice(d, drawHardware) },
          h('b', {}, d.name),
          h('div', { class: 'faint', style: 'font-size:12px;font-family:var(--mono)' }, d.printer_uri || 'no printer'),
          h('div', { class: 'muted', style: 'font-size:12px' }, providerLabel[d.terminal_provider] || d.terminal_provider)),
        h('td', { class: 'right', style: 'white-space:nowrap' },
          d.printer_uri ? [
            h('button', { class: 'btn sm', onclick: busy(async () => { await api(`/api/devices/${d.id}/test-print`, { body: {} }); toast('Test page sent'); }) }, 'Test print'), ' ',
            h('button', { class: 'btn sm', onclick: busy(async () => { await api(`/api/devices/${d.id}/open-drawer`, { body: {} }); toast('Drawer opened'); }) }, 'Open drawer'),
          ] : null)))))
        : h('div', { class: 'muted' }, 'No tills set up. Without one, receipts print through the browser and card payments are entered manually.'));
  }

  async function drawStaff() {
    const users = await api('/api/users');
    staff.replaceChildren(h('table', { class: 'tbl' },
      h('tbody', {}, users.map((u) => h('tr', { class: 'click' + (u.active ? '' : ' dim'), onclick: () => editUser(u, drawStaff) },
        h('td', {}, h('div', { class: 'row' }, h('div', { class: 'avatar', style: 'margin:0;width:32px;height:32px;font-size:12px;background:var(--panel-2);color:var(--text)' }, initials(u.name)), h('b', {}, u.name), u.id === S.user.id ? h('span', { class: 'faint' }, '(you)') : null)),
        h('td', {}, h('span', { class: 'badge' + (u.role === 'admin' ? ' accent' : '') }, cap(u.role))),
        h('td', { class: 'right' }, u.active ? '' : h('span', { class: 'badge' }, 'Disabled')))))));
  }
  await Promise.all([drawHardware(), drawStaff()]);
}

function safeName(names, code) {
  try { return names.of(code); } catch { return null; }
}

function editDevice(d, onSaved) {
  const isNew = !d;
  d = d || { name: '', printer_uri: '', paper_width: 48, auto_print: false, drawer_on_cash: true, terminal_provider: 'none', terminal_reader: '', terminal_simulated: false };
  const name = input({ value: d.name, autofocus: true, placeholder: 'e.g. Front counter' });
  const uri = input({ value: d.printer_uri || '', placeholder: 'tcp://192.168.1.50:9100', style: 'font-family:var(--mono)' });
  const width = h('select', { class: 'input' }, [[48, '80 mm paper (48 characters)'], [42, '80 mm, font B (42)'], [32, '58 mm paper (32 characters)']]
    .map(([v, l]) => h('option', { value: v, selected: d.paper_width === v }, l)));
  const autoPrint = checkbox('Print a receipt automatically after each sale', d.auto_print);
  const drawer = checkbox('Open the cash drawer for cash sales and cash refunds', d.drawer_on_cash);
  const provider = h('select', { class: 'input' }, [['none', 'None: card machine not connected'], ['simulator', 'Simulator (demo, no hardware)'], ['stripe', 'Stripe Terminal']]
    .map(([v, l]) => h('option', { value: v, selected: d.terminal_provider === v }, l)));
  const reader = input({ value: d.terminal_reader || '', placeholder: 'tmr_…', style: 'font-family:var(--mono)' });
  const simulated = checkbox('Test mode: present a test card automatically (simulated reader)', d.terminal_simulated);
  const stripeBox = h('div', { class: 'stack' }, field('Stripe reader ID', reader, 'From the Stripe dashboard → Terminal → Readers.'), simulated);
  const simNote = h('small', { class: 'faint' }, 'Approves after a few seconds. Amounts ending in .13 are declined, to show the failure path.');
  const sync = () => { stripeBox.classList.toggle('hidden', provider.value !== 'stripe'); simNote.classList.toggle('hidden', provider.value !== 'simulator'); };
  provider.addEventListener('change', sync);
  sync();

  const save = busy(async () => {
    const body = {
      name: name.value, printer_uri: uri.value || null, paper_width: +width.value,
      auto_print: autoPrint.input.checked, drawer_on_cash: drawer.input.checked,
      terminal_provider: provider.value, terminal_reader: reader.value || null, terminal_simulated: simulated.input.checked,
    };
    const saved = isNew ? await api('/api/devices', { body }) : await api(`/api/devices/${d.id}`, { method: 'PUT', body });
    if (isNew && !localStorage.getItem('pos.device')) localStorage.setItem('pos.device', saved.id);
    toast('Till saved', 'ok');
    m.close();
    onSaved();
  });

  const m = modal({
    title: isNew ? 'Add till' : `Edit ${d.name}`,
    wide: true,
    body: h('div', { class: 'stack' },
      field('Till name', name),
      h('h4', { class: 'section-label' }, 'Receipt printer & cash drawer'),
      field('Printer address', uri, 'tcp://IP:9100 for network printers, file:///dev/usb/lp0 for USB on Linux, cups://QueueName on macOS. The cash drawer plugs into the printer.'),
      width, autoPrint, drawer,
      h('h4', { class: 'section-label' }, 'Card terminal'),
      provider, simNote, stripeBox),
    footer: [
      isNew ? null : h('button', { class: 'btn danger', style: 'margin-right:auto', onclick: busy(async () => {
        if (!(await confirmBox(`Delete till “${d.name}”?`, { ok: 'Delete', danger: true }))) return;
        await api(`/api/devices/${d.id}`, { method: 'DELETE' });
        m.close();
        onSaved();
      }) }, 'Delete'),
      h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'),
      h('button', { class: 'btn primary', onclick: save }, isNew ? 'Add till' : 'Save'),
    ],
  });
}

function editUser(u, onSaved) {
  const isNew = !u;
  const name = input({ value: u ? u.name : '', autofocus: true });
  const pin = input({ inputmode: 'numeric', maxlength: 8, placeholder: isNew ? '4–8 digits' : 'Leave blank to keep current', type: 'password', autocomplete: 'new-password' });
  const role = h('select', { class: 'input' }, ['cashier', 'admin'].map((r) => h('option', { value: r, selected: u ? u.role === r : r === 'cashier' }, cap(r))));
  const active = checkbox('Account enabled', u ? u.active : true);
  const save = busy(async () => {
    if (isNew) await api('/api/users', { body: { name: name.value, pin: pin.value, role: role.value } });
    else await api(`/api/users/${u.id}`, { method: 'PUT', body: { name: name.value, pin: pin.value || null, role: role.value, active: active.input.checked } });
    toast(isNew ? 'Staff member added' : 'Saved', 'ok');
    m.close();
    onSaved();
  });
  const m = modal({
    title: isNew ? 'Add staff' : `Edit ${u.name}`,
    body: h('div', { class: 'stack' },
      field('Name', name),
      field(isNew ? 'PIN' : 'New PIN', pin),
      field('Role', role, 'Cashiers can sell and view sales. Admins can also refund and manage products, stock, reports and settings.'),
      isNew ? null : active),
    footer: [h('button', { class: 'btn', onclick: () => m.close() }, 'Cancel'), h('button', { class: 'btn primary', onclick: save }, isNew ? 'Add' : 'Save')],
  });
}

/* =====================================================================
   Boot
   ===================================================================== */

(async function boot() {
  if (S.token) {
    try {
      S.user = await api('/api/me');
      await startApp();
      return;
    } catch { /* fall through to sign-in */ }
  }
  S.token = null;
  localStorage.removeItem('pos.token');
  renderLogin();
})();
