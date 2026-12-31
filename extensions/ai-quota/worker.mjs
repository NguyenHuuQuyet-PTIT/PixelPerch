//! The native port sleeps until PixelPerch asks for fresh limits. No ongoing
//! site polling. A retry alarm reconnects after an app upgrade or a late setup.
import { host, ids, allowed, collect, due, landing, showUsage, retireServices } from './sync.mjs';

const retry = 'pixelperch-reconnect';
const now = () => Math.floor(Date.now() / 1000);
let port, connected = false, active = [], generation = 0, conflict = false, target = 'web';
const jobs = new Map();
const running = new Map();
const guided = new Map();
const recent = new Map();
const returning = new Map();
const deferred = new Set();
// Serialize upgrade cleanup with popup changes and initial connection.
// It never creates a tab or requests access to a site.
let changes = retireServices(chrome).catch(() => {});

async function updateBadge() {
  const label = !active.length ? '' : connected ? String(active.length) : '!';
  await chrome.action.setBadgeBackgroundColor({ color: connected ? '#207664' : '#b54a24' });
  await chrome.action.setBadgeText({ text: label });
}

function queue(id, force = false) {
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

chrome.tabs.onUpdated.addListener((_tabId, change, tab) => {
  if (!connected || !tab?.active || tab.incognito) return;
  // A same-document route change can complete sign-in without a new
  // load event. Only consider the tab's final, already loaded address.
  if (change.status !== 'complete' && !(change.url && change.url === tab.url && tab.status === 'complete')) return;
  const id = landing(tab.url);
  if (id) afterLanding(id);
});

function pump() {
  // Bound the cost of loading heavyweight AI sites to one background tab per profile.
  for (const [id, force] of jobs) {
    if (running.size || !connected) return;
    if (running.has(id)) continue;
    jobs.delete(id);
    running.set(id, generation);
    doJob(id, force, generation).catch(() => {}).finally(() => { running.delete(id); resumeLanding(id); pump(); });
  }
}

async function doJob(id, force, gen) {
  const current = () => generation === gen && connected && active.includes(id) && !guided.has(id);
  const key = 'status-' + id;
  const previous = recent.get(id);
  if (!current() || !due(previous, force, now())) return;
  const started = now();
  let outcome = await collect(chrome, id, current, undefined, target, previous?.route);
  // A quota can expire while the snapshot is on its way to the native
  // host. The desktop request at the boundary is coalesced with this job.
  // Give it one fresh read, even if the first reply arrived after reset.
  if (current() && outcome.state === 'ok' && started < outcome.reset && outcome.reset <= now()) {
    outcome = await collect(chrome, id, current, undefined, target, outcome.route);
  }
  if (current() && ['login', 'unreadable', 'error'].includes(outcome.state) && await allowed(chrome, id) && current()) {
    // Only a small, fixed error code crosses the native channel. Never send
    // a redirect address, browser message, tab title or captured page text.
    const reply = await chrome.runtime.sendNativeMessage(host, { provider: id, target, issue: outcome.state }).catch(() => null);
    if (!reply?.ok) outcome.state = 'offline';
  }
  if (current()) {
    const status = { at: now(), ...outcome };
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
    deferred.delete(id);
    const status = { at: now(), ...outcome };
    recent.set(id, status);
    await chrome.storage.local.set({ ['status-' + id]: status });
  } finally {
    if (guided.get(id) === gen) guided.delete(id);
    resumeLanding(id);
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
  const old = port;
  port = undefined;
  old?.disconnect();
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
    await chrome.alarms.clear(retry);
    await updateBadge();
    return;
  }
  const local = chrome.runtime.connectNative(host);
  port = local;
  local.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    if (port !== local) return;
    disconnect();
    void updateBadge();
    // No site is visited during retries. The process sleeps between attempts.
    void chrome.alarms.create(retry, { delayInMinutes: 2 });
  });
  local.onMessage.addListener(message => {
    if (port !== local) return;
    if (message?.ready === false) conflict = true;
    if (message?.ready === true && !connected) {
      connected = true;
      void chrome.alarms.clear(retry);
      void updateBadge();
      for (const id of initial) queue(id, true);
    } else if (connected && active.includes(message?.provider)) {
      if (message.show === true) void guide(message.provider, generation).catch(() => {});
      else queue(message.provider, message.force === true);
    }
  });
  local.postMessage({ watch: active, target, interactive: true });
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
  if (alarm.name === retry && !port) void change(() => reconnect());
});
const wake = () => { if (!port) void change(() => port ? undefined : reconnect()); };
chrome.runtime.onStartup.addListener(wake);
chrome.runtime.onInstalled.addListener(wake);
wake();
