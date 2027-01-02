//! One browser alarm for due services. Independent, bounded recovery when
//! the native port closes or a handshake fails. No polling between alarms.
import { host, ids, allowed, automaticAt, backgroundTab, collect, deliver, due, landing, record, showUsage, retireServices } from './sync.mjs';
import { usagePage } from './read.mjs';

const retry = 'pixelperch-reconnect';
const refresh = 'pixelperch-due';
let retryAt = 0, misses = 0;
const now = () => Math.floor(Date.now() / 1000);
let port, connected = false, active = [], generation = 0, conflict = false, target = 'web';
const jobs = new Map();
const running = new Map();
const guided = new Map();
const recent = new Map();
const returning = new Map();
const deferred = new Set();
let batch, popupUntil = 0, interruptedUntil = 0;
// Serialize upgrade cleanup with popup changes and initial connection.
// It never creates a tab or requests access to a site.
let changes = retireServices(chrome).catch(() => {}).then(async () => {
  // A suspended worker can also wake for unrelated extension events. Keep
  // a missing host's retry budget in browser memory until this session ends.
  const saved = (await chrome.storage.session?.get(retry))?.[retry];
  if (!Number.isInteger(saved?.misses) || saved.misses < 1 || saved.misses > 6) return;
  misses = saved.misses;
  if (Number.isSafeInteger(saved.retryAt) && saved.retryAt > Date.now() && saved.retryAt <= Date.now() + 900000) {
    retryAt = saved.retryAt;
    await chrome.alarms.create(retry, { when: retryAt });
  }
});

async function updateBadge() {
  const label = !active.length ? '' : connected ? String(active.length) : '!';
  await chrome.action.setBadgeBackgroundColor({ color: connected ? '#207664' : '#b54a24' });
  await chrome.action.setBadgeText({ text: label });
}

// Browser alarms survive a suspended worker. At most one can be armed for
// readings. An alarm is only a wake-up signal: always re-check the current
// service states in case another source has already requested the same job.
function arm() {
  const next = Math.min(...active.filter(id => !guided.has(id) && !jobs.has(id) && !running.has(id))
    .map(id => automaticAt(recent.get(id), now())));
  if (!connected || !Number.isFinite(next)) {
    void chrome.alarms.clear(refresh);
    return;
  }
  void chrome.alarms.create(refresh, { when: Math.max(Date.now() + 1000, Math.max(interruptedUntil, next) * 1000) });
}

async function automatic() {
  if (!connected || interruptedUntil > now()) return arm();
  const gen = generation;
  // Chrome may restore the worker before the first normal window, or keep
  // it running with no windows open. Wait for onCreated in this case.
  const win = await chrome.windows.getLastFocused({ windowTypes: ['normal'] }).catch(() => null);
  if (gen !== generation || !connected) return;
  if (!win || win.incognito || !Number.isInteger(win.id)) return;
  const at = now();
  // Batch successes fetched serially on the previous pass instead of making
  // four tabs a few seconds apart. Never preempt an imminent reset or retry.
  const refreshBatch = active.some(id => {
    const last = recent.get(id);
    return last?.state === 'ok' && last.at + 600 <= at;
  });
  for (const id of active) {
    const last = recent.get(id);
    const adjacent = refreshBatch && last?.state === 'ok' && last.at + 600 <= at + 120 &&
      (!last.reset || last.reset > at + 120);
    if (automaticAt(last, at) <= at || adjacent) queue(id);
  }
  arm();
}

function queue(id, force = false) {
  if (!force && interruptedUntil > now()) return;
  if (connected && active.includes(id) && !guided.has(id) && running.get(id) !== generation && due(recent.get(id), force, now())) {
    jobs.set(id, Boolean(force || jobs.get(id)));
    pump();
  }
}

// Retry when an enabled site finishes navigating after sign-in. Chrome only
// provides URLs for permitted sites. Never persist a URL or inspect this tab.
function afterLanding(id) {
  if (!connected || !active.includes(id) || returning.has(id) || jobs.has(id)) return;
  if (running.has(id) || guided.has(id)) {
    deferred.add(id);
    return;
  }
  const previous = recent.get(id);
  if (previous?.state === 'ok' && !due(previous, false, now())) return;
  const gen = generation;
  const delay = due(previous, true, now()) ? 0 : Math.max(0, (previous.at + 30) * 1000 - Date.now());
  returning.set(id, setTimeout(async () => {
    returning.delete(id);
    if (gen === generation && await allowed(chrome, id) && gen === generation && recent.get(id) === previous) queue(id, true);
  }, delay));
}

function resumeLanding(id) {
  if (!running.has(id) && !guided.has(id) && deferred.delete(id)) afterLanding(id);
}

chrome.tabs.onUpdated.addListener((tabId, change, tab) => {
  if (!connected || !tab?.active || tab.incognito || batch?.owns(tabId)) return;
  // A same-document route change can complete sign-in without a new
  // load event. Only consider the tab's final, already loaded address.
  if (change.status !== 'complete' && !(change.url && change.url === tab.url && tab.status === 'complete')) return;
  const id = landing(tab.url);
  // The temporary Remote window has a selected tab of its own. A navigation
  // there must never be treated as a fresh sign-in and requeue itself.
  if (id === 'antigravity' && chrome.windows.get) {
    const gen = generation;
    void chrome.windows.get(tab.windowId).then(w => {
      if (gen === generation && w?.type === 'normal' && !w.incognito) afterLanding(id);
    }).catch(() => {});
  } else if (id && (recent.get(id)?.state !== 'plan' || usagePage(tab.url)?.provider === id)) afterLanding(id);
});

async function pump() {
  if (batch || !jobs.size || !connected) return;
  const gen = generation;
  batch = backgroundTab(chrome);
  try {
    while (jobs.size && connected && gen === generation) {
      const [id, force] = jobs.entries().next().value;
      jobs.delete(id);
      running.set(id, gen);
      try {
        await doJob(id, force, gen);
      } catch {
        if (connected && gen === generation) recent.set(id, record(recent.get(id), { state: 'error' }, now()));
      }
      finally { running.delete(id); }
      if (batch.stopped && gen === generation) {
        // Do not respond to one tab takeover by creating three more tabs.
        // Let the next dashboard request retry after a short quiet period.
        jobs.clear();
        deferred.clear();
        interruptedUntil = now() + 60;
        break;
      }
      resumeLanding(id);
    }
  } finally {
    await batch.close();
    batch = undefined;
    if (jobs.size && connected) void pump();
    arm();
  }
}

// Only a fixed error code crosses the native channel. Older hosts decline
// 'plan', so let those versions show their existing check-usage action.
async function sendIssue(id, issue, current) {
  const payload = { provider: id, target, issue };
  if (!current() || !await allowed(chrome, id) || !current()) return;
  let reply = await deliver(chrome, payload);
  if (issue === 'plan' && reply?.ok === false && current() && await allowed(chrome, id) && current()) {
    reply = await deliver(chrome, { ...payload, issue: 'unreadable' });
  }
  return reply?.ok;
}

async function doJob(id, force, gen) {
  const current = () => generation === gen && connected && active.includes(id) && !guided.has(id);
  const key = 'status-' + id;
  const previous = recent.get(id);
  if (!current() || !due(previous, force, now())) return;
  const started = now();
  let outcome = await collect(chrome, id, current, undefined, target, previous?.route, batch,
    previous?.viaWindow === true || previous?.state === 'unreadable');
  // A quota can expire while the snapshot is on its way to the native
  // host. The desktop request at the boundary is coalesced with this job.
  // Give it one fresh read, even if the first reply arrived after reset.
  if (current() && outcome.state === 'ok' && started < outcome.reset && outcome.reset <= now()) {
    outcome = await collect(chrome, id, current, undefined, target, outcome.route, batch, outcome.viaWindow);
  }
  if (['login', 'unreadable', 'error', 'plan'].includes(outcome.state)) {
    // Only suppress future plan checks once the app has received the status.
    if (!await sendIssue(id, outcome.state, current)) outcome.state = 'offline';
  }
  if (current()) {
    const status = record(previous, outcome, now());
    recent.set(id, status);
    await chrome.storage.local.set({ [key]: status });
  }
}

async function guide(id, gen) {
  if (guided.has(id)) return;
  guided.set(id, gen);
  jobs.delete(id);
  const current = () => generation === gen && connected && active.includes(id);
  try {
    const outcome = await showUsage(chrome, id, current, target);
    if (!outcome || !current()) return;
    if (outcome.state === 'landed') { deferred.add(id); return; }
    if (outcome.state === 'plan') {
      if (!await sendIssue(id, outcome.state, current)) outcome.state = 'offline';
      if (!current()) return;
    }
    deferred.delete(id);
    const previous = recent.get(id);
    if (id === 'antigravity' && outcome.state === 'ok' && previous?.viaWindow) outcome.viaWindow = true;
    const status = record(previous, outcome, now());
    recent.set(id, status);
    await chrome.storage.local.set({ ['status-' + id]: status });
  } finally {
    if (guided.get(id) === gen) guided.delete(id);
    resumeLanding(id);
    arm();
  }
}

function disconnect() {
  generation++;
  for (const timer of returning.values()) clearTimeout(timer);
  returning.clear();
  deferred.clear();
  guided.clear();
  jobs.clear();
  connected = false;
  void chrome.alarms.clear(refresh);
  const old = port;
  port = undefined;
  try { old?.disconnect(); } catch { /* Host already closed the pipe. */ }
}

function rearm(seconds) {
  retryAt = Date.now() + seconds * 1000;
  void chrome.alarms.create(retry, { when: retryAt });
}

function clearRetry() {
  retryAt = 0;
  misses = 0;
  void chrome.storage.session?.remove(retry).catch(() => {});
  return chrome.alarms.clear(retry);
}

function lost(local) {
  if (port !== local) return;
  disconnect();
  void updateBadge();
  // No website is opened until a successful handshake. Back off even if
  // the native host is missing or another profile owns this destination.
  misses = Math.min(misses + 1, 6);
  rearm(Math.min(900, 30 * 2 ** (misses - 1)));
  void chrome.storage.session?.set({ [retry]: { retryAt, misses } }).catch(() => {});
}

async function reconnect(initial = []) {
  disconnect();
  const config = await chrome.storage.local.get(['enabled', 'destination', ...ids.map(id => 'status-' + id)]);
  const { enabled = [], destination } = config;
  recent.clear();
  for (const id of ids) if (enabled.includes(id)) recent.set(id, config['status-' + id]);
  target = destination === 'profile' ? 'profile' : 'web';
  conflict = false;
  active = [];
  for (const id of ids) if (enabled.includes(id) && await allowed(chrome, id)) active.push(id);
  if (!active.length) {
    await clearRetry();
    await updateBadge();
    return;
  }
  let local;
  try { local = chrome.runtime.connectNative(host); }
  catch { lost(undefined); return; }
  port = local;
  // Some misconfigured native hosts open a port without ever replying.
  rearm(30);
  local.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    lost(local);
  });
  local.onMessage.addListener(message => {
    if (port !== local) return;
    if (message?.ready === false) {
      conflict = true;
      return lost(local);
    }
    if (message?.ready === true && !connected) {
      connected = true;
      void clearRetry();
      void updateBadge();
      for (const id of initial) queue(id, true);
      if (popupUntil > now()) for (const id of active) queue(id);
      popupUntil = 0;
      void automatic();
    } else if (connected && active.includes(message?.provider)) {
      if (message.show === true) void guide(message.provider, generation).catch(() => {});
      else if (message.force === true || recent.get(message.provider)?.state !== 'login') {
        queue(message.provider, message.force === true);
      }
    }
  });
  try { local.postMessage({ watch: active, target, interactive: true }); }
  catch { lost(local); }
}

function change(operation) {
  changes = changes.catch(() => {}).then(operation);
  return changes;
}

async function configure(selected, on) {
  const { enabled = [] } = await chrome.storage.local.get('enabled');
  const next = ids.filter(id => selected.includes(id) ? on : enabled.includes(id));
  const added = next.filter(id => !enabled.includes(id));
  // When the user toggles several sites quickly, finish the other enabled
  // reads after the old port closes instead of silently dropping their jobs.
  const resume = [...new Set([...added, ...running.keys(), ...jobs.keys()])].filter(id => next.includes(id));
  disconnect();
  await chrome.storage.local.set({ enabled: next });
  await chrome.storage.local.remove(ids.filter(id => !next.includes(id)).map(id => 'status-' + id));
  await reconnect(resume);
}

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  if (sender.id !== chrome.runtime.id || sender.url !== chrome.runtime.getURL('popup.html')) return;
  if (msg?.action === 'status') {
    reply({ connected, active, pending: [...new Set([...guided.keys(), ...running.keys(), ...jobs.keys()])], conflict });
    return;
  }
  if (msg?.action === 'open') {
    // One due check per popup opening. Repainting the UI never checks sites.
    change(async () => {
      if (connected) {
        for (const id of active) queue(id);
      } else {
        popupUntil = now() + 10;
        if (!port) await reconnect();
      }
    }).then(() => reply(true), () => reply(false));
    return true;
  }
  if (msg?.action === 'destination' && ['web', 'profile'].includes(msg.target)) {
    change(async () => {
      const { enabled = [] } = await chrome.storage.local.get('enabled');
      if (enabled.length) return false;
      await chrome.storage.local.set({ destination: msg.target });
      await reconnect();
      return true;
    }).then(reply, () => reply(false));
    return true;
  }
  if (!Array.isArray(msg?.ids) || !msg.ids.length || msg.ids.some(id => !ids.includes(id))) return;
  if (msg.action === 'enable' || msg.action === 'disable') {
    change(() => configure(msg.ids, msg.action === 'enable')).then(() => reply(true), () => reply(false));
  } else if (msg.action === 'refresh') {
    change(async () => {
      if (!connected) await reconnect(msg.ids);
      else for (const id of msg.ids) queue(id, true);
    }).then(() => reply(true), () => reply(false));
  } else return;
  return true;
});
chrome.permissions.onRemoved.addListener(() => {
  void change(async () => {
    const { enabled = [] } = await chrome.storage.local.get('enabled');
    const denied = [];
    for (const id of ids) if (enabled.includes(id) && !await allowed(chrome, id)) denied.push(id);
    if (denied.length) await configure(denied, false);
  });
});
chrome.alarms.onAlarm.addListener(alarm => {
  if (alarm.name === refresh) void change(automatic);
  if (alarm.name === retry) void change(async () => {
    if (!retryAt || Date.now() < retryAt || connected) return;
    if (port) lost(port);
    else await reconnect();
  });
});
chrome.windows.onCreated?.addListener(win => {
  if (win.incognito || win.type !== 'normal') return;
  void change(() => connected ? automatic() : port || retryAt > Date.now() ? undefined : reconnect());
});
chrome.permissions.onAdded?.addListener(() => {
  // Granting access in browser settings is separate from choosing a service.
  void change(async () => {
    const { enabled = [] } = await chrome.storage.local.get('enabled');
    for (const id of ids) {
      if (enabled.includes(id) && !active.includes(id) && await allowed(chrome, id)) return reconnect();
    }
  });
});
const wake = () => { if (!port) void change(() => port || retryAt > Date.now() ? undefined : reconnect()); };
chrome.runtime.onStartup.addListener(wake);
chrome.runtime.onInstalled.addListener(wake);
wake();
