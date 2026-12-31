//! Background reads use only fresh, inactive tabs created for that request.
//! No session export, account endpoints, model requests or arbitrary URLs.
import { readUsage, usagePage } from './read.mjs';

export const host = 'com.pixelperch.quota';
export const sites = Object.freeze({
  codex: { name: 'GPT · Codex', urls: ['https://chatgpt.com/#settings/Usage', 'https://chatgpt.com/codex/cloud/settings/usage'] },
  claude: { name: 'Claude', urls: ['https://claude.ai/settings/usage'] },
  antigravity: { name: 'Antigravity', urls: ['https://antigravity.google.com/'] },
  gemini: { name: 'Gemini', urls: ['https://gemini.google.com/usage'] },
  grok: { name: 'Grok', urls: ['https://grok.com/dashboard/usage', 'https://grok.com/?_s=usage'] },
});
export const ids = Object.keys(sites);
export const originFor = id => new URL(sites[id].urls[0]).origin + '/*';
export const allowed = (api, id) => ids.includes(id) && api.permissions.contains({ origins: [originFor(id)] });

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

// Throttle the full page loads, even across worker restarts. Never advance a
// reading's time on a cache hit. The desktop hides expired readings separately.
export function due(previous, force, now) {
  if (!previous || previous.at > now) return true;
  const elapsed = now - previous.at;
  if (elapsed < 30) return false;
  if (force) return true;
  if (previous.state === 'ok') return elapsed >= 300 || previous.reset <= now;
  if (previous.state === 'login') return elapsed >= 900;
  return elapsed >= 300;
}

// A few sites open Usage as a settings dialog. Only click exact navigation
// labels, at most once each, in an extension-created tab checked as inactive
// by tabs.get immediately before injection. Page visibility is not a reliable
// indication of the active tab (for example, with focus emulation).
// Do not inspect chat messages, cross an origin, touch an editor, submit a form
// or click any account, sign-in, payment or permission control.
export function openPanel({ origin, pathname, provider }, completed, until) {
  if (location.origin !== origin || location.pathname !== pathname || location.username || location.password ||
      Date.now() > until || !['antigravity', 'gemini', 'grok'].includes(provider)) return null;
  const labels = {
    usage: /^(?:view usage|usage|usage limits|models & usage|model quotas|hạn mức sử dụng|mức sử dụng|giới hạn sử dụng|xem mức sử dụng|mức dùng)$/i,
    settings: /^(?:settings|open settings|settings & help|settings and help|cài đặt|mở cài đặt|cài đặt và trợ giúp)$/i,
  };
  const nodes = document.querySelectorAll('button,[role="menuitem"],[role="tab"],[role="button"],a[href]');
  if (nodes.length > 400) return null;
  const controls = [...nodes].filter(el =>
    !el.disabled && !el.matches('[aria-disabled=true],[aria-selected=true],[aria-checked],[aria-pressed],[download],[target="_blank"]') &&
    !el.closest('form,article,[role="log"],[contenteditable=true],[data-message-id],[data-conversation-id],user-query,model-response,chat-history') &&
    el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }));
  for (const key of ['usage', 'settings']) {
    if (completed.includes(key) || completed.includes('usage')) continue;
    const matching = controls.filter(el => {
      if (el.closest('a') && !el.matches('a')) return false;
      if (el.matches('a')) {
        const link = new URL(el.href, origin);
        if (link.origin !== origin || link.search || link.hash || !/^\/(?:u\/\d+\/)?(?:app\/)?(?:settings(?:\/usage)?|usage)\/?$/.test(link.pathname)) return false;
      }
      const title = (el.getAttribute('aria-label') || el.title || el.innerText || '').trim();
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
const untouched = (tab, win) => tab && !tab.active && !tab.pinned && !tab.incognito && tab.windowId === win &&
  !(tab.splitViewId >= 0) && !(tab.groupId >= 0);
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

async function visit(api, provider, url, current, pause) {
  const win = await api.windows.getLastFocused({ windowTypes: ['normal'] });
  if (!win || win.incognito || !Number.isInteger(win.id) || !await current()) return { state: 'paused' };
  // Subscribe before creation so even a very quick user handoff is respected.
  let id, claimed = false;
  const seen = new Set();
  const mark = tabId => { if (id == null) seen.add(tabId); else if (tabId === id) claimed = true; };
  const activate = change => mark(change.tabId);
  const update = (tabId, change) => { if (change.pinned || change.splitViewId >= 0 || change.groupId >= 0) mark(tabId); };
  api.tabs.onActivated.addListener(activate);
  api.tabs.onDetached.addListener(mark);
  api.tabs.onUpdated.addListener(update);
  try {
    const tab = await api.tabs.create({ windowId: win.id, url, active: false });
    id = tab.id;
    claimed = seen.has(id) || !untouched(tab, win.id);
    const completed = [];
    const until = Date.now() + 19000;
    let state = 'unreadable';
    for (let attempt = 0; attempt < 24 && Date.now() < until; attempt++) {
      await pause(attempt < 4 ? 400 : 850);
      if (claimed || !await current()) return { state: 'paused' };
      const view = await api.tabs.get(id);
      if (!untouched(view, win.id) || claimed) {
        claimed = true;
        return { state: 'paused' };
      }
      if (view.discarded || view.status !== 'complete') continue;
      const before = view.url;
      const route = usagePage(before);
      if (route?.provider !== provider) {
        // Chrome withholds URLs of other origins. No access to the sign-in page.
        if (!view.url || /^\/(?:auth|login|signin|accounts)(?:\/|$)/.test(new URL(view.url).pathname)) state = 'login';
        if (attempt >= 4) return { state };
        continue;
      }
      if (claimed) return { state: 'paused' };
      try {
        const data = await execute(api, id, readUsage, [route], 1800);
        if (claimed || !await current()) return { state: 'paused' };
        if (data?.provider === provider && data.limits?.length) {
          const after = await api.tabs.get(id);
          if (!untouched(after, win.id) || claimed) { claimed = true; return { state: 'paused' }; }
          if (after.url === before && after.status === 'complete' && usagePage(after.url)?.provider === provider) {
            return { state: 'ok', data };
          }
          continue;
        }
        if (attempt >= 2 && !claimed && !completed.includes('usage') && ['gemini', 'grok', 'antigravity'].includes(provider)
            && !/\/(?:dashboard|settings)\/usage\/?$/.test(route.pathname)) {
          const currentTab = await api.tabs.get(id);
          if (!untouched(currentTab, win.id) || claimed) { claimed = true; return { state: 'paused' }; }
          if (currentTab.url !== before || currentTab.status !== 'complete') continue;
          const step = await execute(api, id, openPanel, [route, completed, Math.min(until, Date.now() + 750)], 900);
          if (step) completed.push(step);
        }
      } catch { /* The page may be changing routes while the settings view loads. */ }
    }
    return { state };
  } finally {
    try {
      if (id != null && !claimed) {
        const last = await api.tabs.get(id);
        if (untouched(last, win.id) && !claimed && !last.audible) await api.tabs.remove(id);
      }
    } catch { /* The user may already have closed the temporary tab. */ }
    api.tabs.onActivated.removeListener(activate);
    api.tabs.onDetached.removeListener(mark);
    api.tabs.onUpdated.removeListener(update);
  }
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
  for (let i = 0; i < 46 && Date.now() < until; i++) {
    await pause(i < 2 ? 650 : 2000);
    if (Date.now() >= until || !await valid()) return;
    const before = await api.tabs.get(tab.id);
    if (!before || before.incognito || before.windowId !== win.id) return;
    if (!before.active || before.status !== 'complete') continue;
    const address = before.url;
    const route = usagePage(address);
    // The sign-in flow can finish at Home instead of returning to Usage.
    // Leave this tab to the user, and retry in a separate inactive tab.
    if (!route && landing(address) === provider) return { state: 'landed' };
    if (route?.provider !== provider) continue;
    try {
      const data = await execute(api, tab.id, readUsage, [route], 1300);
      if (data?.provider !== provider || !data.limits?.length) continue;
      const after = await api.tabs.get(tab.id);
      if (!after?.active || after.incognito || after.windowId !== win.id ||
          after.status !== 'complete' || after.url !== address || Date.now() >= until || !await valid()) continue;
      const message = target === 'profile' ? { ...data, target } : data;
      const reply = await api.runtime.sendNativeMessage(host, message);
      if (!reply?.ok) return;
      const times = data.limits.map(l => l.reset).filter(Number.isSafeInteger);
      return { state: 'ok', ...(times.length && { reset: Math.min(...times) }) };
    } catch { /* Redirects and loading dialogs are not readings. */ }
  }
}

export async function collect(api, provider, current, pause = delay, target = 'web', preferred = 0) {
  if (!ids.includes(provider) || !['web', 'profile'].includes(target)) return { state: 'paused' };
  const valid = async () => current() && await allowed(api, provider) && current();
  try {
    // Remember only an index into the fixed list, never an observed URL.
    const urls = sites[provider].urls;
    const order = urls.map((_, index) => index);
    if (Number.isInteger(preferred) && preferred > 0 && preferred < urls.length) {
      order.unshift(...order.splice(preferred, 1));
    }
    for (const index of order) {
      if (!await valid()) return { state: 'paused' };
      const result = await visit(api, provider, urls[index], valid, pause);
      if (result.state === 'unreadable') continue;
      if (result.state !== 'ok' || !await valid()) return { state: result.state === 'ok' ? 'paused' : result.state };
      const reading = target === 'profile' ? { ...result.data, target } : result.data;
      const reply = await api.runtime.sendNativeMessage(host, reading);
      if (!reply?.ok) return { state: 'offline' };
      const deadlines = result.data.limits.map(l => l.reset).filter(Number.isSafeInteger);
      return { state: 'ok', ...(index && { route: index }), ...(deadlines.length && { reset: Math.min(...deadlines) }) };
    }
    return { state: 'unreadable' };
  } catch {
    return { state: 'error' };
  }
}
