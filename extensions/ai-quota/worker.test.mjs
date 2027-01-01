//! Exercise the actual MV3 worker with synthetic Chrome APIs. No real
//! browser, network, file I/O, timers for site navigation or profile needed.
import assert from 'node:assert/strict';
import test from 'node:test';
import { host, ids, sites, landing } from './sync.mjs';

test('only provider home and usage routes can signal a retry', () => {
  for (const id of ids) for (const url of sites[id].urls) assert.equal(landing(url), id);
  assert.equal(landing('https://claude.ai/new'), 'claude');
  assert.equal(landing('https://chatgpt.com/'), 'codex');
  assert.equal(landing('https://gemini.google.com/u/1/app'), 'gemini');
  for (const url of [undefined, 'https://claude.ai/login', 'https://claude.ai/chat/123',
    'https://gemini.google.com/app/thread', 'https://chatgpt.com/c/thread', 'https://chatgpt.com.evil.test/',
    'https://test@chatgpt.com/', 'http://claude.ai/new', 'https://chatgpt.com/auth/callback']) {
    assert.equal(landing(url), undefined);
  }
});

function signal() {
  const callbacks = new Set();
  return {
    addListener: fn => callbacks.add(fn), removeListener: fn => callbacks.delete(fn),
    emit: (...args) => [...callbacks].forEach(fn => fn(...args)),
  };
}

test('worker respects opt-in, port lifetime, profile destination, cooldown and scoped failures', async t => {
  const old = globalThis.chrome;
  t.after(() => { if (old === undefined) delete globalThis.chrome; else globalThis.chrome = old; });
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 1900000000000 });
  const data = { enabled: ['retired'], 'status-retired': { at: 123, state: 'login' }, unrelated: true };
  const visits = [], reports = [], ports = [], created = [];
  const tabs = new Map(), alarms = new Map();
  let peak = 0, fail = false;
  const access = new Set(ids.map(id => new URL(sites[id].urls[0]).origin + '/*'));
  const api = globalThis.chrome = {
    action: { setBadgeText: async () => {}, setBadgeBackgroundColor: async () => {} },
    alarms: {
      onAlarm: signal(), clear: async name => alarms.delete(name),
      create: async (name, { when }) => alarms.set(name, when),
    },
    permissions: {
      onRemoved: signal(),
      getAll: async () => ({ origins: [...access] }),
      contains: async ({ origins }) => origins.length === 1 && access.has(origins[0]),
    },
    storage: { local: {
      get: async keys => keys === null ? structuredClone(data) : Object.fromEntries([].concat(keys).filter(k => k in data).map(k => [k, data[k]])),
      set: async patch => Object.assign(data, patch),
      remove: async keys => keys.forEach(key => delete data[key]),
    } },
    runtime: {
      id: 'test', getURL: path => 'chrome-extension://test/' + path,
      onMessage: signal(), onInstalled: signal(), onStartup: signal(),
      connectNative(name) {
        assert.equal(name, host);
        const port = {
          onMessage: signal(), onDisconnect: signal(),
          postMessage(msg) { this.setup = msg; queueMicrotask(() => this.onMessage.emit({ ready: true })); },
          disconnect() { this.ended = true; this.onDisconnect.emit(); },
        };
        ports.push(port);
        return port;
      },
      sendNativeMessage: async (name, message) => {
        assert.equal(name, host);
        reports.push(message);
        return { ok: true };
      },
    },
    windows: { onCreated: signal(), getLastFocused: async () => ({ id: 7 }) },
    tabs: {
      onActivated: signal(), onUpdated: signal(), onDetached: signal(), onMoved: signal(), onRemoved: signal(),
      create: async request => {
        visits.push(request.url);
        created.push(request.url);
        if (fail) throw Error('page content must never escape');
        const tab = { ...request, id: visits.length, status: 'complete' };
        tabs.set(tab.id, tab);
        peak = Math.max(peak, tabs.size);
        return tab;
      },
      update: async (id, request) => {
        const tab = tabs.get(id);
        assert.equal(tab.active, false);
        assert.deepEqual(Object.keys(request), ['url']);
        visits.push(request.url);
        Object.assign(tab, request);
        return tab;
      },
      get: async id => tabs.get(id), remove: async id => tabs.delete(id),
    },
    scripting: { executeScript: async ({ args }) => [{
      result: { provider: args[0].provider, limits: [{ minutes: 10080, label: '', left: 71 }] },
    }] },
  };
  const rpc = (action, extra = {}) => new Promise(resolve => api.runtime.onMessage.emit(
    { action, ...extra }, { id: 'test', url: api.runtime.getURL('popup.html') }, resolve));
  const advance = async (ms = 800) => {
    t.mock.timers.tick(ms);
    await new Promise(resolve => setImmediate(resolve));
  };
  await import('./worker.mjs');
  await advance();
  assert.deepEqual(data, { enabled: [], unrelated: true });
  assert.equal(ports.length, 0);
  assert.equal(visits.length, 0);
  let untrusted = false;
  api.runtime.onMessage.emit({ action: 'enable', ids }, { id: 'test', url: 'https://example.org/' }, () => { untrusted = true; });
  await advance();
  assert.equal(untrusted, false);
  assert.equal(await rpc('enable', { ids }), true);
  for (let i = 0; i < 8; i++) await advance();
  assert.deepEqual(ports[0].setup, { watch: ids, target: 'web', interactive: true });
  assert.equal(peak, 1);
  assert.equal(created.length, 1, 'the four provider checks share one disposable tab');
  assert.equal(tabs.size, 0);
  assert.deepEqual(reports.map(v => v.provider).sort(), [...ids].sort());
  assert.ok(reports.every(v => v.target === undefined && v.limits.length === 1));
  assert.equal(await rpc('destination', { target: 'profile' }), false);
  ports[0].onMessage.emit({ provider: 'claude', force: true });
  await advance();
  assert.equal(visits.length, ids.length, 'duplicate refresh was throttled');
  await advance(31000);
  ports[0].onMessage.emit({ provider: 'claude', force: false });
  await advance();
  assert.equal(visits.length, ids.length, 'ordinary requests respect the longer cooldown');
  ports[0].onMessage.emit({ provider: 'claude', force: true });
  await advance();
  await advance();
  assert.equal(visits.length, ids.length + 1);
  assert.equal(reports.at(-1).provider, 'claude');
  await rpc('disable', { ids });
  assert.equal(ports[0].ended, true);
  assert.equal(await rpc('destination', { target: 'profile' }), true);
  fail = true;
  await rpc('enable', { ids: ['gemini'] });
  await advance();
  assert.deepEqual(reports.at(-1), { provider: 'gemini', target: 'profile', issue: 'error' });
  assert.ok(!JSON.stringify(data).includes('page content'));
  await advance(305000);
  ports[0].onMessage.emit({ provider: 'gemini', force: true });
  ports[1].onMessage.emit({ provider: 'claude', force: true });
  await advance();
  assert.equal(visits.length, ids.length + 2, 'old port and disabled sites must stay inactive');
  fail = false;
  ports[1].onMessage.emit({ provider: 'gemini', force: false });
  await advance();
  await advance();
  assert.equal(reports.at(-1).target, 'profile');
  assert.equal(reports.at(-1).limits[0].left, 71);
  const count = visits.length;
  ports[1].onMessage.emit({ provider: 'gemini', show: true, url: 'https://example.org/' });
  ports[1].onMessage.emit({ provider: 'gemini', show: true });
  await advance();
  await advance();
  assert.equal(visits.length, count + 1);
  assert.equal(visits.at(-1), sites.gemini.urls[0]);
  assert.equal(tabs.get(visits.length).active, true);
  assert.equal(reports.at(-1).target, 'profile');
  const home = (url, overrides = {}) => api.tabs.onUpdated.emit(900, { status: 'complete' }, { url, active: true, ...overrides });
  const url = 'https://gemini.google.com/app';
  home(url);
  await advance();
  assert.equal(visits.length, count + 1, 'current reading needs no retry');
  await advance(31000);
  fail = true;
  await rpc('refresh', { ids: ['gemini'] });
  await advance();
  fail = false;
  const failedAt = visits.length;
  home(url, { active: false });
  home(url, { incognito: true });
  home('https://claude.ai/new');
  home('https://gemini.google.com/app/private');
  api.tabs.onUpdated.emit(900, { url }, { url, active: true, status: 'loading' });
  api.tabs.onUpdated.emit(900, { url }, { url: 'https://gemini.google.com/app/thread', active: true, status: 'complete' });
  await advance(31000);
  assert.equal(visits.length, failedAt);
  // Single-page navigation can finish without a new load event.
  for (let i = 0; i < 2; i++) api.tabs.onUpdated.emit(900, { url }, { url, active: true, status: 'complete' });
  await advance();
  await advance();
  assert.equal(visits.length, failedAt + 1);
  assert.equal(reports.at(-1).target, 'profile');
  assert.equal(reports.at(-1).limits[0].left, 71);
  assert.equal(tabs.size, 1, 'only the earlier guided tab remains');
  // The user can finish signing in while the original inactive tab is
  // redirecting to Login. Retry once, even if two Home events arrived.
  await advance(31000);
  await rpc('refresh', { ids: ['gemini'] });
  await advance(1);
  const background = tabs.get(visits.length);
  assert.equal(background.active, false);
  background.url = 'https://gemini.google.com/login';
  home(url);
  home(url);
  for (let i = 0; i < 5; i++) await advance(1000);
  assert.equal(data['status-gemini'].state, 'login');
  const beforeRetry = visits.length;
  await advance(28000);
  assert.equal(visits.length, beforeRetry);
  await advance(3000);
  await advance(1000);
  assert.equal(data['status-gemini'].state, 'ok');
  assert.equal(visits.length, beforeRetry + 1);
  // Reading just before reset. A desktop request may arrive before
  // Chrome dispatches the corresponding alarm.
  await advance(31000);
  const deadline = Math.floor(Date.now() / 1000) + 5;
  api.scripting.executeScript = async () => [{
    result: { provider: 'gemini', limits: [{ minutes: 300, left: 17, label: '', reset: deadline }] },
  }];
  await rpc('refresh', { ids: ['gemini'] });
  await advance();
  await advance();
  const beforeExpiry = visits.length;
  assert.equal(data['status-gemini'].reset, deadline);
  await advance(7000);
  assert.equal(visits.length, beforeExpiry);
  const poll = () => ports[1].onMessage.emit({ provider: 'gemini', force: false });
  poll(); poll();
  await advance();
  await advance();
  poll();
  await advance(31000);
  poll();
  await advance();
  assert.equal(visits.length, beforeExpiry + 1, 'same elapsed deadline cannot trigger a refresh loop');
  // The native acknowledgement crosses reset. Multiple requests received
  // during this one read should produce exactly one post-reset visit.
  await advance(31000);
  const crossing = Math.floor(Date.now() / 1000) + 3;
  const begin = visits.length;
  api.scripting.executeScript = async () => [{
    result: { provider: 'gemini', limits: [{ minutes: 300, left: 1, label: '', reset: crossing }] },
  }];
  const send = api.runtime.sendNativeMessage;
  api.runtime.sendNativeMessage = async (...args) => {
    api.runtime.sendNativeMessage = send;
    await new Promise(resolve => setTimeout(resolve, 4000));
    return send(...args);
  };
  await rpc('refresh', { ids: ['gemini'] });
  await advance();
  await advance();
  await advance(2000);
  poll(); poll();
  assert.equal(visits.length, begin + 1, 'no overlapping requests');
  for (let i = 0; i < 7; i++) await advance();
  poll();
  await advance();
  assert.equal(visits.length, begin + 2, 'one retry after a late response, with no loop');
  assert.equal(data['status-gemini'].state, 'ok');
  const beforeRevoke = visits.length;
  await advance(31000);
  fail = true;
  await rpc('refresh', { ids: ['gemini'] });
  await advance();
  fail = false;
  home(url);
  await advance(5000);
  assert.equal(visits.length, beforeRevoke + 1, '30 second floor');
  access.clear();
  api.permissions.onRemoved.emit();
  await advance();
  await advance(40000);
  assert.equal(visits.length, beforeRevoke + 1, 'revocation cancels the delayed retry');
  assert.equal((await rpc('status')).connected, false);
  assert.equal(ports[1].ended, true);
  assert.deepEqual(data.enabled, []);
  assert.equal(data['status-gemini'], undefined);

  // Reopening the popup reads only enabled, due sites. Rendering its status
  // never starts a new check, even when the last reading is very old.
  for (const id of ids) access.add(new URL(sites[id].urls[0]).origin + '/*');
  api.scripting.executeScript = async ({ args }) => [{ result: {
    provider: args[0].provider, limits: [{ minutes: 300, label: '', left: 60 }],
  } }];
  await rpc('enable', { ids });
  for (let i = 0; i < 8; i++) await advance();
  const opened = created.length;
  await rpc('open');
  await advance();
  assert.equal(created.length, opened);
  await advance(301000);
  await rpc('status');
  await advance();
  assert.equal(created.length, opened, 'rendering the popup must not cause visits');
  const beforePopup = visits.length;
  await rpc('open');
  await rpc('open');
  for (let i = 0; i < 8; i++) await advance();
  assert.equal(created.length, opened + 1);
  assert.equal(visits.length, beforePopup + 4);
  assert.equal(tabs.size, 1, 'only the user-owned Sync tab remains');
  // A forced handoff during one refresh must not litter the tab strip with
  // three follow-up tabs. The takeover must not navigate the user tab either.
  await advance(301000);
  await rpc('refresh', { ids });
  await advance(1);
  const claimed = tabs.get(visits.length);
  api.tabs.onActivated.emit({ tabId: claimed.id });
  const countOnTakeover = visits.length;
  for (let i = 0; i < 8; i++) await advance();
  assert.equal(visits.length, countOnTakeover);
  assert.equal(tabs.get(claimed.id).url, sites.codex.urls[0]);
  assert.deepEqual((await rpc('status')).pending, []);
  ports.at(-1).onMessage.emit({ provider: 'gemini', force: false });
  await advance();
  assert.equal(visits.length, countOnTakeover, 'a rapid desktop tick cannot recreate a tab');
  await advance(61000);
  ports.at(-1).onMessage.emit({ provider: 'gemini', force: false });
  await advance();
  await advance();
  assert.equal(visits.length, countOnTakeover + 1, 'a later request resumes automatically');
  assert.equal(tabs.size, 2, 'only the guided and taken over tabs remain');
  await rpc('disable', { ids });
  // A plan redirect isn't an ordinary transient failure. Send only a fixed
  // code, retry a legacy host once, then wait for a meaningful user event.
  const create = api.tabs.create;
  api.tabs.create = async request => {
    const tab = await create(request);
    tab.url = 'https://claude.ai/upgrade?unrelated=never-shared';
    return tab;
  };
  api.runtime.sendNativeMessage = async (name, message) => {
    await send(name, message);
    return { ok: message.issue !== 'plan' };
  };
  await rpc('enable', { ids: ['claude'] });
  await advance();
  await advance();
  assert.equal(data['status-claude'].state, 'plan');
  assert.deepEqual(reports.slice(-2), [
    { provider: 'claude', target: 'profile', issue: 'plan' },
    { provider: 'claude', target: 'profile', issue: 'unreadable' },
  ]);
  assert.ok(!JSON.stringify(data).includes('never-shared'));
  const afterUpgrade = visits.length;
  await advance(1800000);
  ports.at(-1).onMessage.emit({ provider: 'claude', force: false });
  await rpc('open');
  home('https://claude.ai/new');
  await advance();
  assert.equal(visits.length, afterUpgrade);
  api.tabs.create = create;
  api.runtime.sendNativeMessage = send;
  home(sites.claude.urls[0]);
  await advance();
  await advance();
  assert.equal(data['status-claude'].state, 'ok');
  assert.equal(visits.length, afterUpgrade + 1);
  // A lost native acknowledgement must not block automatic retries forever.
  // Exercise a silent check and the explicit, user-owned sign-in flow.
  for (const guided of [false, true]) {
    await advance(301000);
    api.tabs.create = async request => Object.assign(await create(request), { url: 'https://claude.ai/upgrade' });
    api.runtime.sendNativeMessage = async () => { throw Error('Host unavailable'); };
    ports.at(-1).onMessage.emit({ provider: 'claude', show: guided });
    await advance();
    await advance();
    assert.equal(data['status-claude'].state, 'offline');
    const count = visits.length;
    api.tabs.create = create;
    api.runtime.sendNativeMessage = send;
    await advance(61000);
    ports.at(-1).onMessage.emit({ provider: 'claude', force: false });
    await advance();
    await advance();
    assert.equal(data['status-claude'].state, 'ok');
    assert.equal(visits.length, count + 1);
  }
  await rpc('disable', { ids });
  assert.equal(alarms.size, 0);

  // Browser starts before any normal window exists and the first native
  // handshake is lost. Recover without a popup, dashboard or pinned card.
  const before = reports.length, beforeTabs = created.length, start = ports.length;
  const userTabs = [...tabs.keys()];
  const reconnect = 'pixelperch-reconnect', refresh = 'pixelperch-due';
  const fire = async name => {
    const when = alarms.get(name);
    assert.ok(Number.isSafeInteger(when), 'alarm should be armed: ' + name);
    await advance(Math.max(0, when - Date.now()));
    alarms.delete(name);
    api.alarms.onAlarm.emit({ name });
    await advance(1);
  };
  const connect = api.runtime.connectNative;
  api.runtime.connectNative = name => {
    const local = connect(name);
    if (ports.length === start + 1) local.postMessage = () => {};
    return local;
  };
  const normal = api.windows.getLastFocused;
  api.windows.getLastFocused = async () => null;
  data.enabled = ids;
  api.runtime.onStartup.emit();
  await advance();
  await fire(reconnect);
  assert.equal(ports.at(-1).ended, true, 'unresponsive host disconnected');
  await fire(reconnect);
  assert.equal(ports.length, start + 2);
  assert.equal(alarms.size, 0);
  api.windows.getLastFocused = normal;
  api.windows.onCreated.emit({ type: 'normal', incognito: true });
  await advance();
  assert.equal(created.length, beforeTabs);
  const deadline2 = Math.floor(Date.now() / 1000) + 21;
  api.scripting.executeScript = async ({ args: [{ provider }] }) => [{ result: {
    provider, limits: [{ minutes: 300, label: '', left: 77, ...(provider === 'gemini' && { reset: deadline2 }) }],
  } }];
  api.windows.onCreated.emit({ type: 'normal' });
  for (let i = 0; i < 8; i++) await advance();
  assert.deepEqual(reports.slice(before).map(v => v.provider), ids);
  assert.equal(created.length, beforeTabs + 1);
  assert.equal(alarms.get(refresh), deadline2 * 1000);
  await fire(refresh);
  api.alarms.onAlarm.emit({ name: refresh });
  await advance();
  assert.deepEqual(reports.slice(before + 4).map(v => v.provider), ['gemini']);
  assert.ok(alarms.get(refresh) > Date.now() + 500000, 'expired reset did not cause a loop');
  ports.at(-1).disconnect();
  assert.equal(alarms.has(refresh), false);
  await fire(reconnect);
  assert.equal(ports.length, start + 3);
  assert.equal(created.length, beforeTabs + 2, 'reconnect reuses current readings');
  await advance(610000); // Alarm delayed by sleep.
  await fire(refresh);
  for (let i = 0; i < 8; i++) await advance();
  assert.deepEqual(reports.slice(before + 5).map(v => v.provider), ids);
  assert.equal(created.length, beforeTabs + 3, 'one disposable tab per batch');
  assert.deepEqual([...tabs.keys()], userTabs, 'all temporary tabs closed');
  await rpc('disable', { ids });
  assert.equal(alarms.size, 0);
});

test('suspension preserves native backoff and conflict cannot start a provider check', async t => {
  const old = globalThis.chrome;
  t.after(() => { if (old === undefined) delete globalThis.chrome; else globalThis.chrome = old; });
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 1900000000000 });
  const retry = 'pixelperch-reconnect', session = { [retry]: { misses: 2, retryAt: Date.now() + 60000 } };
  const alarms = new Map();
  let attempts = 0, visits = 0;
  const api = globalThis.chrome = {
    storage: {
      local: { get: async () => ({ enabled: ids }) },
      session: { get: async () => session, set: async patch => Object.assign(session, patch) },
    },
    alarms: {
      onAlarm: signal(), clear: async name => alarms.delete(name),
      create: async (name, { when }) => alarms.set(name, when),
    },
    permissions: { onRemoved: signal(), contains: async () => true },
    action: { setBadgeText: async () => {}, setBadgeBackgroundColor: async () => {} },
    windows: { onCreated: signal(), getLastFocused: async () => ({ id: 7 }) },
    tabs: { onUpdated: signal(), create: async () => { visits++; } },
    runtime: {
      onMessage: signal(), onInstalled: signal(), onStartup: signal(),
      connectNative() {
        attempts++;
        if (attempts === 1) throw Error('missing host');
        return {
          onMessage: signal(), onDisconnect: signal(), disconnect() {},
          postMessage() { queueMicrotask(() => this.onMessage.emit({ ready: false })); },
        };
      },
    },
  };
  await import('./worker.mjs?resume');
  api.windows.onCreated.emit({ type: 'normal' });
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(attempts, 0);
  for (const delay of [60000, 120000]) {
    assert.equal(alarms.get(retry), Date.now() + delay);
    t.mock.timers.tick(delay);
    api.alarms.onAlarm.emit({ name: retry });
    await new Promise(resolve => setImmediate(resolve));
  }
  assert.equal(attempts, 2);
  assert.equal(visits, 0);
  assert.deepEqual(session[retry], { misses: 4, retryAt: Date.now() + 240000 });
});

test('popup opens request due readings once, repainting and timers only request local status', async t => {
  const originals = { chrome: globalThis.chrome, document: globalThis.document };
  t.after(() => {
    for (const [name, value] of Object.entries(originals)) {
      if (value === undefined) delete globalThis[name];
      else globalThis[name] = value;
    }
  });
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 1900000000000 });
  const elements = new Map(), listeners = {}, calls = [];
  const create = () => ({
    style: { setProperty() {} }, dataset: {}, setAttribute() {}, children: [],
    addEventListener() {}, append(...items) { this.children.push(...items); },
  });
  const element = id => {
    if (!elements.has(id)) elements.set(id, create());
    return elements.get(id);
  };
  globalThis.document = {
    documentElement: {}, hidden: false, getElementById: element, createElement: create, querySelector: element,
    addEventListener: (name, cb) => { listeners[name] = cb; },
  };
  globalThis.chrome = {
    i18n: { getUILanguage: () => 'vi' },
    storage: { local: { get: async () => ({
      enabled: ids,
      'status-codex': { state: 'login', at: 1900000000 },
      'status-claude': { state: 'plan', at: 1900000000 },
      'status-antigravity': { state: 'unreadable', at: 1900000000, failures: 4 },
      'status-gemini': { state: 'error', at: 1900000000, failures: 2 },
    }) } },
    runtime: { sendMessage: async ({ action }) => {
      calls.push(action);
      return action === 'status' ? { connected: true, active: ids, pending: [] } : true;
    } },
  };
  await import('./popup.mjs');
  const step = async () => {
    t.mock.timers.tick(16000);
    await new Promise(resolve => setImmediate(resolve));
  };
  await step();
  const states = element('providers').children.map(row => row.children[1]);
  assert.equal(states[0].textContent, 'Cần đăng nhập');
  assert.equal(states[1].textContent, 'Kiểm tra gói');
  assert.equal(states[2].textContent, 'Chưa đọc được');
  assert.match(states[3].textContent, /^Thử lại /);
  assert.equal(states[3].title, 'Lỗi tải trang');
  await step();
  await step();
  assert.equal(calls.filter(c => c === 'open').length, 1);
  assert.ok(calls.filter(c => c === 'status').length >= 2);
  assert.ok(calls.every(c => ['open', 'status'].includes(c)));
  document.hidden = true;
  listeners.visibilitychange();
  const prior = calls.length;
  await step();
  assert.equal(calls.length, prior);
});
