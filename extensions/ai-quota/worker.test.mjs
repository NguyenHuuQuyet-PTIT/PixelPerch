//! Exercise the actual MV3 worker with synthetic Chrome APIs. No real
//! browser, network, file I/O, timers for site navigation or profile needed.
import assert from 'node:assert/strict';
import test from 'node:test';
import { host, ids, sites } from './sync.mjs';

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
  const data = {};
  const visits = [], reports = [], ports = [];
  const tabs = new Map();
  let peak = 0, fail = false;
  const access = new Set(ids.map(id => new URL(sites[id].urls[0]).origin + '/*'));
  const api = globalThis.chrome = {
    action: { setBadgeText: async () => {}, setBadgeBackgroundColor: async () => {} },
    alarms: { onAlarm: signal(), clear: async () => true, create: async () => {} },
    permissions: {
      onRemoved: signal(),
      contains: async ({ origins }) => origins.length === 1 && access.has(origins[0]),
    },
    storage: { local: {
      get: async keys => Object.fromEntries([].concat(keys).filter(k => k in data).map(k => [k, data[k]])),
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
    windows: { getLastFocused: async () => ({ id: 7 }) },
    tabs: {
      onActivated: signal(), onUpdated: signal(), onDetached: signal(),
      create: async request => {
        visits.push(request.url);
        if (fail) throw Error('page content must never escape');
        const tab = { ...request, id: visits.length, status: 'complete' };
        tabs.set(tab.id, tab);
        peak = Math.max(peak, tabs.size);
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
  assert.equal(tabs.size, 0);
  assert.deepEqual(reports.map(v => v.provider).sort(), [...ids].sort());
  assert.ok(reports.every(v => v.target === undefined && v.limits.length === 1));
  assert.equal(await rpc('destination', { target: 'profile' }), false);
  ports[0].onMessage.emit({ provider: 'claude', force: true });
  await advance();
  assert.equal(visits.length, 5, 'duplicate refresh was throttled');
  await advance(31000);
  ports[0].onMessage.emit({ provider: 'claude', force: false });
  await advance();
  assert.equal(visits.length, 5, 'ordinary requests respect the longer cooldown');
  ports[0].onMessage.emit({ provider: 'claude', force: true });
  await advance();
  await advance();
  assert.equal(visits.length, 6);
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
  ports[1].onMessage.emit({ provider: 'grok', force: true });
  await advance();
  assert.equal(visits.length, 7, 'old port and disabled sites must stay inactive');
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
  access.clear();
  api.permissions.onRemoved.emit();
  await advance();
  assert.equal((await rpc('status')).connected, false);
  assert.equal(ports[1].ended, true);
  assert.deepEqual(data.enabled, []);
  assert.equal(data['status-gemini'], undefined);
});
