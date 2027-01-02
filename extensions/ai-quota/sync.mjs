//! Background reads share a single disposable tab for each batch. Only the
//! extension's own untouched, inactive tab may be navigated or closed.
//! No session export, account endpoints, model requests or arbitrary URLs.
import { readUsage, usagePage } from './read.mjs';

export const host = 'com.pixelperch.quota';
export const sites = Object.freeze({
  codex: { name: 'GPT · Codex', urls: ['https://chatgpt.com/#settings/Usage', 'https://chatgpt.com/codex/cloud/settings/usage'] },
  claude: { name: 'Claude', urls: ['https://claude.ai/settings/usage'] },
  antigravity: { name: 'Antigravity', urls: ['https://antigravity.google.com/remote?settingsOpen=true&settingsScreen=Usage'] },
  gemini: { name: 'Gemini', urls: ['https://gemini.google.com/usage'] },
});
export const ids = Object.keys(sites);
export const originFor = id => new URL(sites[id].urls[0]).origin + '/*';
export const allowed = (api, id) => ids.includes(id) && api.permissions.contains({ origins: [originFor(id)] });

// An unpacked upgrade keeps the prior extension's own local storage. Remove
// retired service entries, never unrelated preferences, supported grants or
// broad host patterns. Chromium may already have dropped a retired origin.
export async function retireServices(api) {
  const storage = api.storage.local;
  const config = await storage.get(null);
  const enabled = Array.isArray(config.enabled) ? config.enabled : [];
  const current = ids.filter(id => enabled.includes(id));
  const retired = new Set(enabled.filter(id => typeof id === 'string' && /^[a-z][a-z0-9-]*$/.test(id) && !ids.includes(id)));
  const obsolete = [];
  for (const [key, value] of Object.entries(config)) {
    const id = /^status-([a-z][a-z0-9-]*)$/.exec(key)?.[1];
    if (!id || ids.includes(id) || !Number.isSafeInteger(value?.at) ||
        !['ok', 'login', 'unreadable', 'error', 'paused', 'offline'].includes(value.state) ||
        !Object.keys(value).every(field => ['at', 'state', 'reset', 'route'].includes(field))) continue;
    retired.add(id);
    obsolete.push(key);
  }
  // The old workspace may have exhausted its retries while waiting for
  // Settings. Give the direct Usage route one chance on upgrade, even if
  // the worker wakes repeatedly. Never bypass a login or change opt-in.
  const last = config['status-antigravity'];
  if (current.includes('antigravity') && config.agUsageRoute !== 4) {
    const retry = ['unreadable', 'error', 'paused', 'offline'].includes(last?.state);
    await storage.set({ agUsageRoute: 4, ...(retry && { 'status-antigravity': { ...last, at: 0, failures: 1 } }) });
  }
  if (current.length !== enabled.length) await storage.set({ enabled: current });
  if (obsolete.length) await storage.remove(obsolete);
  if (!retired.size) return;
  const allowedOrigins = new Set(ids.map(originFor));
  const { origins = [] } = await api.permissions.getAll();
  for (const origin of origins) {
    const name = /^https:\/\/([a-z][a-z0-9-]*)\.com\/\*$/.exec(origin)?.[1];
    if (retired.has(name) && !allowedOrigins.has(origin)) {
      // A retired host is no longer requestable under the current manifest.
      await api.permissions.remove({ origins: [origin] }).catch(() => {});
    }
  }
}

// A landing page is a reason to retry a missing reading, never evidence of
// login or account identity. Return only a provider ID. Do not inject here.
export function landing(address) {
  if (!URL.canParse(address)) return;
  const { protocol, origin, pathname, username, password, hash } = new URL(address);
  if (protocol !== 'https:' || username || password) return;
  const route = usagePage(address);
  if (route) return route.provider;
  if (hash) return;
  if (origin === 'https://claude.ai' && /^\/(?:new\/?)?$/.test(pathname)) return 'claude';
  if (origin === 'https://chatgpt.com' && /^\/(?:codex\/?)?$/.test(pathname)) return 'codex';
  if (origin === 'https://gemini.google.com' && /^\/(?:u\/\d+\/)?$/.test(pathname)) return 'gemini';
}

const backoff = [60, 300, 900];
const temporary = status => ['error', 'offline', 'paused', 'unreadable'].includes(status?.state);

// Persist only the state and a small failure count. After three unattended
// retries, wait for a user action or a return to the service in this profile.
export function record(previous, outcome, at) {
  if (!temporary(outcome)) return { at, ...outcome };
  const last = temporary(previous) && Number.isInteger(previous.failures) ? previous.failures : 0;
  // Waiting for a fullscreen session to end does not attempt a network read.
  if (outcome.state === 'paused' && outcome.waitForDesktop) {
    return { at, ...outcome, failures: Math.max(0, last) };
  }
  return { at, ...outcome, failures: Math.min(backoff.length + 1, Math.max(last, 0) + 1) };
}

// Absolute seconds. Keep success snapshots inside the desktop's 15 minute
// freshness window. Never turn an already elapsed reset into a tight loop.
export function automaticAt(previous, now) {
  if (!Number.isSafeInteger(previous?.at) || previous.at > now) return now;
  if (previous.state === 'ok') {
    const reset = Number.isSafeInteger(previous.reset) && previous.reset > previous.at ? previous.reset : Infinity;
    return Math.min(previous.at + 600, reset);
  }
  // A game can last longer than the transient error retry budget. Ask
  // only the local availability gate again, without repeatedly loading a site.
  if (previous?.state === 'paused' && previous.waitForDesktop) return previous.at + 300;
  if (!temporary(previous)) return Infinity;
  const wait = backoff[(previous.failures || 1) - 1];
  return wait ? previous.at + wait : Infinity;
}

// Throttle the full page loads, even across worker restarts. Never advance a
// reading's time on a cache hit. The desktop hides expired readings separately.
export function due(previous, force, now) {
  if (!Number.isSafeInteger(previous?.at) || previous.at > now) return true;
  const elapsed = now - previous.at;
  // Permit a request at the boundary even for a just-saved reading.
  // A reply that repeats the same elapsed deadline cannot reopen this gate.
  if (previous.state === 'ok' && Number.isSafeInteger(previous.reset) &&
      previous.at < previous.reset && previous.reset <= now) return true;
  if (elapsed < 30) return false;
  if (force) return true;
  // An upgrade wall will not produce a limit by refreshing it repeatedly.
  // Retry on a manual request or a return to the actual usage page instead.
  if (previous.state === 'plan') return false;
  if (temporary(previous)) return automaticAt(previous, now) <= now;
  if (previous.state === 'login') return elapsed >= 900;
  return elapsed >= 300;
}

function loginPage(address) {
  // Cross-origin redirects can hide the URL. Do not request access to them.
  return !address || URL.canParse(address) &&
    /^\/(?:auth|login|log-in|signin|sign-in|accounts)(?:\/|$)/.test(new URL(address).pathname);
}

function upgradePage(provider, address) {
  return provider === 'claude' && /^https:\/\/claude\.ai\/upgrade(?:[/?#]|$)/.test(address);
}

// A few sites open Usage as a settings dialog. Only click exact navigation
// labels, at most once each, in an extension-created tab checked as inactive
// by tabs.get immediately before injection. Page visibility is not a reliable
// indication of the active tab (for example, with focus emulation).
// Do not inspect chat messages, cross an origin, touch an editor, submit a form
// or click any account, sign-in, payment or permission control.
export function openPanel({ origin, pathname, provider }, completed, until) {
  if (document.hasFocus?.() || location.origin !== origin || location.pathname !== pathname || location.username || location.password ||
      Date.now() > until || !['antigravity', 'gemini'].includes(provider)) return null;
  const labels = {
    usage: /^(?:view usage|usage|usage limits|models & usage|model quotas|hạn mức sử dụng|mức sử dụng|giới hạn sử dụng|xem mức sử dụng|mức dùng)$/i,
    settings: /^(?:settings|open settings|settings & help|settings and help|cài đặt|mở cài đặt|cài đặt và trợ giúp)$/i,
  };
  const remote = provider === 'antigravity' && /\/remote\/?$/.test(pathname);
  let root = document;
  if (remote) {
    const dialogs = [...document.querySelectorAll('dialog[open],[role="dialog"]')].filter(el =>
      el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }));
    if (dialogs.length) {
      if (dialogs.length !== 1 || dialogs[0].getAttribute('aria-label') !== 'Settings') return null;
      root = dialogs[0];
    } else if (completed.includes('settings')) return null;
  }
  const nodes = root.querySelectorAll(remote ? 'button' : 'button,[role="menuitem"],[role="tab"],[role="button"],a[href]');
  if (nodes.length > 400) return null;
  const controls = [...nodes].filter(el =>
    !el.disabled && !el.matches('[aria-disabled=true],[aria-selected=true],[aria-checked],[aria-pressed],[download],[target="_blank"]') &&
    !el.closest('form,article,[role="log"],[contenteditable=true],[data-message-id],[data-conversation-id],user-query,model-response,chat-history') &&
    el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }));
  for (const key of ['usage', 'settings']) {
    if (remote && key !== (root === document ? 'settings' : 'usage')) continue;
    if (completed.includes(key) || completed.includes('usage')) continue;
    const matching = controls.filter(el => {
      if (el.closest('a') && !el.matches('a')) return false;
      if (el.matches('a')) {
        const link = new URL(el.href, origin);
        if (link.origin !== origin || link.search || link.hash || !/^\/(?:u\/\d+\/)?(?:app\/)?(?:settings(?:\/usage)?|usage)\/?$/.test(link.pathname)) return false;
      }
      const title = (el.getAttribute('aria-label') || el.title || el.innerText || '').trim();
      if (remote) return title === (key === 'settings' ? 'Settings' : 'Usage');
      return labels[key].test(title);
    });
    if (matching.length > 1) return null;
    if (matching.length === 1 && Date.now() <= until) {
      matching[0].click();
      return key;
    }
  }
  return null;
}

const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
// Never leave an owned tab waiting indefinitely for the local app to reply.
export async function deliver(api, payload) {
  let timer;
  try {
    return await Promise.race([
      api.runtime.sendNativeMessage(host, payload),
      new Promise(resolve => { timer = setTimeout(() => resolve(null), 8000); }),
    ]);
  } catch { return null; }
  finally { clearTimeout(timer); }
}
const assigned = id => Number.isInteger(id) && id >= 0;
const shared = tab => assigned(tab.splitViewId) || assigned(tab.groupId);
const untouched = (tab, win) => tab && tab.active === false && !tab.highlighted && !tab.pinned &&
  !tab.incognito && !tab.audible && tab.windowId === win && !shared(tab);

// Keep the exact tab ID only in this worker. Never rediscover it by URL:
// a matching pre-existing tab belongs to the user. Even if someone returns
// the tab to its original position or selection, ownership stays with them.
export function backgroundTab(api, pause = delay) {
  let id, win, stopped = false;
  const early = new Set();
  const mark = tabId => {
    if (id == null) early.add(tabId);
    else if (tabId === id) stopped = true;
  };
  const listeners = [
    [api.tabs.onActivated, change => mark(change.tabId)],
    [api.tabs.onDetached, mark], [api.tabs.onMoved, mark], [api.tabs.onRemoved, mark],
    [api.tabs.onHighlighted, change => change.tabIds.forEach(mark)],
    [api.tabs.onUpdated, (tabId, change) => {
      if (change.pinned || change.audible || shared(change)) mark(tabId);
    }],
  ];
  const inspect = async () => {
    if (stopped || !assigned(id)) return;
    const tab = await api.tabs.get(id);
    if (!untouched(tab, win)) stopped = true;
    if (!stopped) return tab;
  };
  async function navigate(url, current) {
    if (stopped || !ids.some(service => sites[service].urls.includes(url))) return false;
    if (assigned(id)) {
      if (!await inspect() || !await current() || stopped) return false;
      // Changing the URL of this inactive tab keeps the tab strip still.
      // No active/focus option: never deselect a tab on the user's behalf.
      const tab = await api.tabs.update(id, { url });
      if (tab && !untouched(tab, win)) stopped = true;
    } else {
      const window = await api.windows.getLastFocused({ windowTypes: ['normal'] }).catch(() => null);
      if (!window || window.incognito || !assigned(window.id) || !await current()) return false;
      win = window.id;
      for (const [event, fn] of listeners) event?.addListener(fn);
      const tab = await api.tabs.create({ windowId: win, url, active: false });
      id = tab.id;
      stopped = !assigned(id) || early.has(id) || !untouched(tab, win);
      early.clear();
    }
    return !stopped;
  }
  async function close() {
    try {
      // Chrome can reject a removal during a tab drag. Retry briefly, guarding
      // every attempt against activation, grouping, moving and pinning.
      for (const wait of [0, 150, 450, 1000, 2500, 4000, 8000]) {
        if (stopped || !assigned(id)) break;
        if (wait) await pause(wait);
        try {
          if (!await inspect() || stopped) break;
          await api.tabs.remove(id);
          break;
        } catch { /* A busy tab strip, a closed tab or a closing window. */ }
      }
    } finally {
      for (const [event, fn] of listeners) event?.removeListener(fn);
      stopped = true;
    }
  }
  return { navigate, inspect, close, owns: tabId => id === tabId, get stopped() { return stopped; } };
}
async function execute(api, id, func, args, timeout) {
  let timer;
  try {
    const frames = await Promise.race([
      api.scripting.executeScript({ target: { tabId: id }, world: 'ISOLATED', func, args }),
      new Promise(resolve => { timer = setTimeout(() => resolve([]), timeout); }),
    ]);
    return frames?.[0]?.result;
  } finally { clearTimeout(timer); }
}

async function visit(api, provider, url, current, pause, batch, budget = 19000) {
  if (!await batch.navigate(url, current)) return { state: 'paused' };
  const completed = [];
  const until = Date.now() + budget;
  let state = 'unreadable';
  for (let attempt = 0; attempt < 24 && Date.now() < until; attempt++) {
    await pause(attempt < 4 ? 400 : 850);
    if (batch.stopped || !await current()) return { state: 'paused' };
    const view = await batch.inspect();
    if (!view || batch.stopped) return { state: 'paused' };
    if (view.discarded || view.pendingUrl || view.status !== 'complete') continue;
    const id = view.id;
    const before = view.url;
    const route = usagePage(before);
    if (batch.directOnly && route?.provider === provider && before !== url) return { state: 'unreadable' };
    if (route?.provider !== provider) {
      // Chrome withholds URLs of other origins. No access to the sign-in page.
      if (upgradePage(provider, before)) return { state: 'plan' };
      if (loginPage(before)) state = 'login';
      if (attempt >= 4) return { state };
      continue;
    }
    state = 'unreadable';
    try {
      const data = await execute(api, id, readUsage, [route], 1800);
      if (batch.stopped || !await current()) return { state: 'paused' };
      if (data?.provider === provider && data.limits?.length) {
        const after = await batch.inspect();
        if (!after || batch.stopped) return { state: 'paused' };
        if (after.url === before && !after.pendingUrl && after.status === 'complete' && usagePage(after.url)?.provider === provider) {
          return { state: 'ok', data };
        }
        continue;
      }
      if (!batch.directOnly && attempt >= 2 && !batch.stopped && !completed.includes('usage') && ['gemini', 'antigravity'].includes(provider)
          && !/\/settings\/usage\/?$/.test(route.pathname)
          && !(provider === 'antigravity' && new URL(before).searchParams.get('settingsScreen') === 'Usage')) {
        const currentTab = await batch.inspect();
        if (!currentTab || batch.stopped) return { state: 'paused' };
        if (currentTab.url !== before || currentTab.pendingUrl || currentTab.status !== 'complete') continue;
        const step = await execute(api, id, openPanel, [route, completed, Math.min(until, Date.now() + 750)], 900);
        if (step) completed.push(step);
      }
    } catch { /* The page may be changing routes while the settings view loads. */ }
  }
  return { state };
}

// Only the desktop Sync click requests a foreground tab. The URL always comes
// from our local allowlist. Never click, navigate or close this user-owned tab.
// Wait briefly for login or a Usage dialog without inspecting unrelated pages.
export async function showUsage(api, provider, current, target, pause = delay) {
  if (!ids.includes(provider) || !['web', 'profile'].includes(target)) return;
  const valid = async () => current() && await allowed(api, provider) && current();
  if (!await valid()) return;
  const win = await api.windows.getLastFocused({ windowTypes: ['normal'] });
  if (!win || win.incognito || !Number.isInteger(win.id) || !await valid()) return;
  const tab = await api.tabs.create({ windowId: win.id, url: sites[provider].urls[0], active: true });
  if (!Number.isInteger(tab?.id) || tab.incognito) return;
  const until = Date.now() + 90000;
  let sawLogin = false, homeChecks = 0;
  for (let i = 0; i < 46 && Date.now() < until; i++) {
    await pause(i < 2 ? 650 : 2000);
    if (Date.now() >= until || !await valid()) return;
    const before = await api.tabs.get(tab.id);
    if (!before || before.incognito || before.windowId !== win.id) return;
    if (!before.active || before.status !== 'complete') continue;
    const address = before.url;
    if (upgradePage(provider, address)) return { state: 'plan' };
    if (loginPage(address)) {
      sawLogin = true;
      continue;
    }
    const route = usagePage(address);
    // The sign-in flow can finish at Home instead of returning to Usage.
    // Leave this tab to the user, and retry in a separate inactive tab.
    if (!route && landing(address) === provider) return { state: 'landed' };
    if (route?.provider !== provider) continue;
    try {
      const data = await execute(api, tab.id, readUsage, [route], 1300);
      // Home may itself host a Usage dialog. After a sign-in redirect
      // allow the panel to render, then retry in our own inactive tab
      // instead of waiting 90 seconds for a panel that never opens.
      if (!data && sawLogin && ['gemini', 'antigravity'].includes(provider) &&
          /^\/(?:u\/\d+\/)?(?:(?:app|remote)\/?)?$/.test(route.pathname) && ++homeChecks >= 3) {
        const home = await api.tabs.get(tab.id);
        if (home?.active && home.windowId === win.id && home.status === 'complete' &&
            !home.incognito && home.url === address && await valid()) return { state: 'landed' };
      }
      if (data?.provider !== provider || !data.limits?.length) continue;
      const after = await api.tabs.get(tab.id);
      if (!after?.active || after.incognito || after.windowId !== win.id ||
          after.status !== 'complete' || after.url !== address || Date.now() >= until || !await valid()) continue;
      const message = target === 'profile' ? { ...data, target } : data;
      const reply = await deliver(api, message);
      if (!reply?.ok) return;
      const times = data.limits.map(l => l.reset).filter(Number.isSafeInteger);
      return { state: 'ok', ...(times.length && { reset: Math.min(...times) }) };
    } catch { /* Redirects and loading dialogs are not readings. */ }
  }
}

// Remote sometimes leaves only a loading shell in an inactive tab. In a
// separate unfocused window the single Usage tab can render without taking
// selection from the user's window. The tab is never looked up by URL.
// Stop owning it permanently on focus, detach, pin, grouping or user activity.
function usageWindow(api, pause) {
  let win, id, stopped = false;
  const focused = new Set();
  function focus(windowId) {
    if (win == null) focused.add(windowId);
    else if (windowId === win) stopped = true;
  }
  function claim(tabId) { if (tabId === id) stopped = true; }
  const listeners = [
    [api.windows.onFocusChanged, focus],
    [api.tabs.onDetached, claim], [api.tabs.onRemoved, claim], [api.tabs.onMoved, claim],
    [api.tabs.onUpdated, (tabId, change) => {
      if (change.pinned || change.audible || shared(change)) claim(tabId);
    }],
  ];
  async function inspect() {
    if (stopped || !assigned(win) || !assigned(id)) return;
    const w = await api.windows.get(win, { populate: true });
    const tab = w?.tabs?.[0];
    if (w?.id !== win || w.type !== 'popup' || w.incognito || w.focused !== false ||
        w.tabs?.length !== 1 || tab?.id !== id || tab.windowId !== win || !tab.active ||
        tab.pinned || tab.incognito || tab.audible || shared(tab)) stopped = true;
    if (!stopped) return tab;
  }
  async function navigate(url, current) {
    if (url !== sites.antigravity.urls[0] || win != null) return false;
    const parent = await api.windows.getLastFocused({ windowTypes: ['normal'] }).catch(() => null);
    if (!parent || !assigned(parent.id) || parent.incognito || !await current()) return false;
    for (const [event, fn] of listeners) event?.addListener(fn);
    const placeholder = api.runtime.getURL('usage.html');
    const created = await api.windows.create({ type: 'popup', focused: false, width: 540, height: 440, url: placeholder });
    win = created?.id;
    if (!assigned(win) || win === parent.id || created.incognito || created.focused || focused.has(win)) {
      stopped = true;
      return false;
    }
    // Chromium may return an empty tab list until the extension page starts.
    // Only adopt our own staging page, never a newly added user tab.
    let first = created.tabs;
    const pending = tabs => !tabs?.length || (tabs.length === 1 && !tabs[0].pendingUrl &&
      (!tabs[0].url || tabs[0].url === 'about:blank'));
    for (let i = 0; pending(first) && i < 6 && !stopped; i++) {
      if (i) await pause(100);
      const snapshot = await api.windows.get(win, { populate: true });
      if (snapshot?.id !== win || snapshot.focused !== false || snapshot.type !== 'popup' || snapshot.incognito) return false;
      first = snapshot.tabs;
    }
    if (stopped || first?.length !== 1 || !assigned(first[0].id) ||
        (first[0].pendingUrl || first[0].url) !== placeholder) return false;
    id = first[0].id;
    // Ask from the loading page. Service workers have no native parent.
    for (let i = 0; i < 14; i++) {
      await pause(i === 0 ? 350 : 125);
      const view = await inspect();
      if (!view || !await current() || stopped) return false;
      if (view.status !== 'complete' || view.pendingUrl || view.url !== placeholder) continue;
      let placed;
      try {
        placed = await api.runtime.sendMessage({ action: 'placeUsage', tab: id });
      } catch { continue; }
      if (placed === undefined) continue;
      if (placed !== true || !await current()) return false;
      const verified = await inspect();
      if (verified?.url !== placeholder || verified.pendingUrl || stopped) return false;
      await api.tabs.update(id, { url });
      return !stopped;
    }
    return false;
  }
  async function close() {
    try {
      for (const wait of [0, 150, 500, 1500]) {
        if (stopped || !assigned(id)) break;
        if (wait) await pause(wait);
        try {
          if (!await inspect() || stopped) break;
          // Removing only this tab cannot destroy other tabs in a race.
          await api.tabs.remove(id);
          break;
        } catch { /* A closing or temporarily busy window. */ }
      }
    } finally {
      for (const [event, fn] of listeners) event?.removeListener(fn);
      stopped = true;
    }
  }
  return { directOnly: true, navigate, inspect, close, get stopped() { return stopped; } };
}

export async function collect(api, provider, current, pause = delay, target = 'web', preferred = 0, batch, preferWindow = false) {
  if (!ids.includes(provider) || !['web', 'profile'].includes(target)) return { state: 'paused' };
  const tab = batch || backgroundTab(api, pause);
  const valid = async () => !tab.stopped && current() && await allowed(api, provider) && current() && !tab.stopped;
  try {
    // Remember only an index into the fixed list, never an observed URL.
    const urls = sites[provider].urls;
    const order = urls.map((_, index) => index);
    if (Number.isInteger(preferred) && preferred > 0 && preferred < urls.length) {
      order.unshift(...order.splice(preferred, 1));
    }
    for (const index of order) {
      if (!await valid()) return { state: 'paused' };
      const canRender = provider === 'antigravity' && api.windows.create &&
        api.windows.get && api.windows.onFocusChanged;
      let viaWindow = false;
      let result = canRender && preferWindow ? { state: 'unreadable' }
        : await visit(api, provider, urls[index], valid, pause, tab, canRender ? 9000 : 19000);
      if (canRender && result.state === 'unreadable' && await valid()) {
        // Check fullscreen before creating anything, then again in the host
        // immediately before placing the owned window. Fail closed on older hosts.
        const ready = await deliver(api, { antigravityWindow: 'available' });
        if (!await valid()) return { state: 'paused' };
        if (!ready?.ok) return { state: 'paused', waitForDesktop: true, viaWindow: true };
        const surface = usageWindow(api, pause);
        try {
          result = await visit(api, provider, urls[index], valid, pause, surface, 13500);
          viaWindow = true;
        } finally { await surface.close(); }
      }
      if (result.state === 'unreadable') continue;
      if (result.state !== 'ok' || !await valid()) return { state: result.state === 'ok' ? 'paused' : result.state };
      const reading = target === 'profile' ? { ...result.data, target } : result.data;
      const reply = await deliver(api, reading);
      if (!reply?.ok) return { state: 'offline' };
      const deadlines = result.data.limits.map(l => l.reset).filter(Number.isSafeInteger);
      return { state: 'ok', ...(viaWindow && { viaWindow: true }), ...(index && { route: index }), ...(deadlines.length && { reset: Math.min(...deadlines) }) };
    }
    return { state: 'unreadable' };
  } catch {
    return { state: tab.stopped ? 'paused' : 'error' };
  } finally {
    if (!batch) await tab.close();
  }
}
