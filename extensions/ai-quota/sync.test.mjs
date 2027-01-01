//! Synthetic browser events, including revocation and user handoff races.
import assert from 'node:assert/strict';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { readUsage, usagePage } from './read.mjs';
import { collect, due, host, ids, openPanel, originFor, retireServices, showUsage, sites } from './sync.mjs';

const tick = async () => {};
function listener() {
  const listeners = new Set();
  return {
    addListener: fn => listeners.add(fn), removeListener: fn => listeners.delete(fn),
    count: () => listeners.size, emit: (...args) => listeners.forEach(fn => fn(...args)),
  };
}
function fixture(provider, opts = {}) {
  const sent = [], removed = [], created = [], calls = [];
  const data = { provider, limits: [{ minutes: 10080, left: 71, reset: 1900000000, label: '' }] };
  const tab = { id: 81, windowId: 7, active: false, incognito: false, status: 'complete' };
  let access = true;
  const api = {
    permissions: { contains: async ({ origins }) => access && origins.length === 1 && origins[0] === originFor(provider) },
    windows: { getLastFocused: async () => ({ id: 7, incognito: Boolean(opts.private) }) },
    tabs: {
      onActivated: listener(), onDetached: listener(), onUpdated: listener(),
      create: async request => {
        assert.equal(request.active, false);
        assert.equal(request.windowId, 7);
        created.push(request.url);
        tab.url = opts.url || request.url;
        return tab;
      },
      get: async n => { assert.equal(n, tab.id); return tab; },
      remove: async n => removed.push(n),
    },
    scripting: {
      executeScript: async ({ target, args, world, func }) => {
        assert.deepEqual(target, { tabId: tab.id });
        assert.equal(world, 'ISOLATED');
        assert.equal(args[0].provider, provider);
        calls.push(func);
        if (opts.throw) throw Error('navigating');
        if (func === openPanel) return [{ result: 'usage' }];
        assert.equal(func, readUsage);
        if (opts.revoke) access = false;
        if (opts.claim) api.tabs.onActivated.emit({ tabId: tab.id });
        if (opts.change) tab.url = opts.change;
        if (opts.empty || opts.first && created.length === 1) return [{ result: null }];
        return [{ result: opts.mismatch ? { ...data, provider: 'unknown' } : data }];
      },
    },
    runtime: { sendNativeMessage: async (name, payload) => {
      assert.equal(name, host);
      sent.push(payload);
      return { ok: !opts.fail };
    } },
  };
  return { api, tab, data, sent, removed, created, calls, revoke: () => { access = false; } };
}

test('desktop Sync opens a fixed page in the correct profile, never clicks or closes it', async () => {
  for (const id of Object.keys(sites)) {
    const f = fixture(id);
    f.api.tabs.create = async request => {
      assert.deepEqual(request, { windowId: 7, active: true, url: sites[id].urls[0] });
      Object.assign(f.tab, request);
      return f.tab;
    };
    const outcome = await showUsage(f.api, id, () => true, 'profile', tick);
    assert.equal(outcome.state, 'ok');
    assert.equal(outcome.reset, 1900000000);
    assert.deepEqual(f.sent, [{ ...f.data, target: 'profile' }]);
    assert.deepEqual(f.calls, [readUsage]);
    assert.deepEqual(f.removed, []);
  }
});

test('guided sync stops on logout, wrong tab, disabled permissions and navigation races', async () => {
  for (const opts of [{ revoke:true }, { change:'https://example.com/' }, { mismatch:true }, { private:true },
    { active:false }, { url:'https://claude.ai/login' }, { url:'https://claude.ai/chat/123' },
    { url:sites.gemini.urls[0] }, { cancel:true }]) {
    const f = fixture('claude',opts);
    f.api.tabs.create = async request => Object.assign(f.tab, request, { active:opts.active ?? true, url:opts.url || request.url });
    assert.equal(await showUsage(f.api,'claude',() => !opts.cancel,'web',tick),undefined);
    assert.deepEqual(f.sent,[]);
    if (opts.url || opts.active === false || opts.private || opts.cancel) assert.deepEqual(f.calls,[]);
    assert.deepEqual(f.removed,[]);
  }
});

test('all four fixed origins accept only a new reading from their own background tab', async () => {
  assert.deepEqual(ids, ['codex', 'claude', 'antigravity', 'gemini']);
  for (const id of ids) {
    const f = fixture(id);
    for (const url of sites[id].urls) assert.equal(usagePage(url).provider, id);
    assert.deepEqual(await collect(f.api, id, () => true, tick), { state: 'ok', reset: 1900000000 });
    assert.deepEqual(f.sent, [f.data]);
    assert.deepEqual(f.created, [sites[id].urls[0]]);
    assert.deepEqual(f.removed, [81]);
    for (const listener of [f.api.tabs.onActivated, f.api.tabs.onDetached, f.api.tabs.onUpdated]) assert.equal(listener.count(), 0);
  }
});

test('no tabs when not enabled, unknown, private or permission denied', async () => {
  for (const option of ['private', 'disabled', 'unknown', 'denied']) {
    const f = fixture('gemini', { private: option === 'private' });
    if (option === 'denied') f.revoke();
    await collect(f.api, option === 'unknown' ? 'other' : 'gemini', () => option !== 'disabled', tick);
    assert.deepEqual(f.created, []);
    assert.deepEqual(f.sent, []);
  }
});

test('an app-account browser is explicitly labelled and cannot name a file or a different provider', async () => {
  const f = fixture('gemini');
  const run = target => collect(f.api, 'gemini', () => true, tick, target);
  assert.equal((await run('app')).state, 'paused');
  assert.equal((await run('other')).state, 'paused');
  assert.equal(f.created.length, 0);
  assert.equal((await run('profile')).state, 'ok');
  assert.deepEqual(f.sent, [{ ...f.data, target: 'profile' }]);
});

test('revoking access before or after injection prevents sending the result', async () => {
  for (const before of [true, false]) {
    const f = fixture('gemini', { revoke: true });
    const r = await collect(f.api, 'gemini', () => true, before ? f.revoke : tick);
    assert.equal(r.state, 'paused');
    assert.equal(f.calls.length, before ? 0 : 1);
    assert.deepEqual(f.sent, []);
    assert.deepEqual(f.removed, [81]);
  }
});

test('an activated, pinned, moved or user-claimed tab stays open and no values escape', async () => {
  for (const action of ['activate', 'switchBack', 'pin', 'move', 'claim', 'group', 'split']) {
    const f = fixture('claude', { claim: action === 'claim' });
    const r = await collect(f.api, 'claude', () => true, async () => {
      if (action === 'activate') f.tab.active = true;
      if (action === 'switchBack') f.api.tabs.onActivated.emit({ tabId: 81 });
      if (action === 'move') f.api.tabs.onDetached.emit(81);
      if (action === 'group') f.tab.groupId = 3;
      if (action === 'split') f.tab.splitViewId = 0;
      if (action === 'pin') f.api.tabs.onUpdated.emit(81, { pinned: true });
    });
    assert.equal(r.state, 'paused');
    assert.deepEqual(f.sent, []);
    assert.deepEqual(f.removed, []);
  }
});

test('never inject after a redirect to sign in, a chat, another provider or a lookalike', async () => {
  for (const url of ['https://accounts.google.com/signin', 'https://gemini.google.com/app/conversation',
    'https://gemini.google.com.example.com/usage', 'https://claude.ai/settings/usage']) {
    const f = fixture('gemini', { url });
    await collect(f.api, 'gemini', () => true, tick);
    assert.deepEqual(f.calls, []);
    assert.deepEqual(f.sent, []);
    assert.deepEqual(f.removed, [81]);
  }
});

test('failed or changing views never become fresh zeroes or unbounded sends', async () => {
  for (const opts of [{ throw: true }, { empty: true }, { mismatch: true }, { change: 'https://chatgpt.com/c/chat' }]) {
    const f = fixture('codex', opts);
    assert.equal((await collect(f.api, 'codex', () => true, tick)).state, 'unreadable');
    assert.deepEqual(f.sent, []);
    assert.ok(f.calls.length <= 72);
    assert.deepEqual(f.removed, [81, 81]);
  }
  const f = fixture('codex', { fail: true });
  assert.equal((await collect(f.api, 'codex', () => true, tick)).state, 'offline');
});

test('remember the working route for that provider, never store or reuse an arbitrary address', async () => {
  for (const provider of ids.filter(id => sites[id].urls.length > 1)) {
    const f = fixture(provider, { first: true });
    const result = await collect(f.api, provider, () => true, tick);
    assert.equal(result.route, 1);
    assert.equal(f.sent.length, 1);
    const g = fixture(provider);
    await collect(g.api, provider, () => true, tick, 'web', result.route);
    assert.deepEqual(g.created, [sites[provider].urls[1]]);
    await collect(g.api, provider, () => true, tick, 'web', 'https://example.com/');
    assert.equal(g.created[1], sites[provider].urls[0]);
  }
});

test('try Codex cloud if Settings Usage is absent and never add both views', async () => {
  const f = fixture('codex', { first: true });
  assert.equal((await collect(f.api, 'codex', () => true, tick)).state, 'ok');
  assert.deepEqual(f.created, sites.codex.urls);
  assert.equal(f.sent.length, 1);
  assert.equal(f.removed.length, 2);
  assert.ok(f.calls.every(v => v === readUsage));
  assert.equal(usagePage('https://chatgpt.com/codex/cloud/settings/analytics'), null);
  assert.equal(usagePage('https://chatgpt.com/codex/cloud/settings/analytics#usage').provider, 'codex');
});

test('the five-minute budget, manual cooldown, sign-in backoff and reset are independent', () => {
  const ok = { state: 'ok', at: 500 };
  assert.equal(due(undefined, false, 4), true);
  assert.equal(due(ok, false, 799), false);
  assert.equal(due(ok, false, 800), true);
  assert.equal(due(ok, true, 529), false);
  assert.equal(due(ok, true, 530), true);
  assert.equal(due({ ...ok, reset: 560 }, false, 560), true);
  assert.equal(due({ ...ok, state: 'login' }, false, 1399), false);
  assert.equal(due({ ...ok, state: 'login' }, false, 1400), true);
  assert.equal(due(ok, false, 490), true);
});

test('a known reset bypasses the 30-second floor only for a newly elapsed deadline', () => {
  const previous = { state: 'ok', at: 500, reset: 503 };
  assert.equal(due(previous, false, 502), false);
  assert.equal(due(previous, false, 503), true);
  assert.equal(due(previous, true, 503), true);
  for (const reset of [undefined, null, '503', 501, 503, 504]) {
    const repeated = { state: 'ok', at: 504, reset };
    assert.equal(due(repeated, false, 505), false);
    assert.equal(due(repeated, false, 540), false);
  }
  assert.equal(due({ ...previous, state: 'login' }, false, 503), false);
});

test('an upgrade retires only known obsolete service records and exact granted hosts', async () => {
  const state = { state: 'ok', at: 500, reset: 550 };
  const keep = {
    destination: 'profile', enabled: ['claude', 'gemini'], 'status-claude': state,
    'status-format': 'expanded', 'status-backup': { ...state, comment: 'keep' }, other: { enabled: true },
  };
  const data = { ...keep, enabled: ['claude', 'retired', 'gemini', 'retired'], 'status-retired': state,
    'status-former': { state: 'login', at: 510 } };
  const grant = 'https://retired.com/*';
  const origins = [grant, 'https://retired.com/other/*', 'https://*.retired.com/*',
    'https://other.com/*', 'https://backup.com/*', ...ids.map(originFor)];
  const removed = [];
  const api = {
    storage: { local: {
      get: async () => structuredClone(data),
      set: async patch => Object.assign(data, patch),
      remove: async keys => keys.forEach(key => delete data[key]),
    } },
    permissions: {
      getAll: async () => ({ origins }),
      remove: async request => removed.push(request),
    },
  };
  await retireServices(api);
  await retireServices(api);
  assert.deepEqual(data, keep);
  assert.deepEqual(removed, [{ origins: [grant] }]);
});

test('guided sign-in returning to a dashboard root falls back once without clicking the user tab', async () => {
  for (const [id, url] of [['gemini', 'https://gemini.google.com/u/1/app'], ['antigravity', sites.antigravity.urls[0]],
    ['antigravity', 'https://antigravity.google.com/remote']]) {
    const f = fixture(id, { empty: true });
    f.api.tabs.create = async request => Object.assign(f.tab, request);
    let checks = 0;
    const step = async () => { f.tab.url = ++checks === 1 ? undefined : url; };
    const outcome = await showUsage(f.api, id, () => true, 'web', step);
    assert.deepEqual(outcome, { state: 'landed' });
    assert.equal(checks, 4);
    assert.ok(f.calls.every(call => call === readUsage));
    assert.deepEqual(f.sent, []);
    assert.deepEqual(f.removed, []);
  }
});

test('Antigravity remote opens Settings before Usage and ignores unrelated project controls', () => {
  const location = new URL('https://antigravity.google.com/remote');
  const route = { provider: 'antigravity', origin: location.origin, pathname: location.pathname };
  const clicks = [];
  const button = name => ({
    tagName: 'BUTTON', innerText: name, checkVisibility: () => true, closest: () => null, matches: () => false,
    getAttribute: key => key === 'aria-label' ? name : null, click: () => clicks.push(name),
  });
  const dialog = name => ({
    checkVisibility: () => true, getAttribute: key => key === 'aria-label' ? name : null,
    querySelectorAll: selector => selector.includes('button') ? [button('Usage'), button('Upgrade')] : [],
  });
  const open = (completed, dialogs) => {
    const document = { querySelectorAll: selector => selector.includes('dialog') ? dialogs : [button('Settings'), button('Usage')] };
    return runInNewContext('(' + openPanel.toString() + ')(route, completed, Date.now() + 1000)', { location, route, completed, document });
  };
  assert.equal(open([], []), 'settings');
  assert.equal(open(['settings'], []), null);
  assert.equal(open(['settings'], [dialog('Project')]), null);
  assert.equal(open(['settings'], [dialog('Settings'), dialog('Settings')]), null);
  assert.equal(open(['settings'], [dialog('Settings')]), 'usage');
  assert.deepEqual(clicks, ['Settings', 'Usage']);
});
