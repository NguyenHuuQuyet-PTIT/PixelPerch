//! Synthetic browser events, including revocation and user handoff races.
import assert from 'node:assert/strict';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { readUsage, usagePage } from './read.mjs';
import { automaticAt, backgroundTab, collect, due, host, ids, openPanel, originFor, record, retireServices, showUsage, sites } from './sync.mjs';

test('background schedule respects reset, clock changes, and persisted retry limits', () => {
  const now = 1900000000;
  assert.equal(automaticAt(undefined, now), now);
  assert.equal(automaticAt({ at: now + 60, state: 'ok' }, now), now);
  assert.equal(automaticAt({ at: now, state: 'ok', reset: now + 12 }, now), now + 12);
  assert.equal(automaticAt({ at: now, state: 'ok', reset: now - 1 }, now), now + 600);
  for (const state of ['login', 'plan']) assert.equal(automaticAt({ at: now, state }, now), Infinity);
  let last, at = now;
  for (const [state, seconds] of [['error', 60], ['offline', 300], ['unreadable', 900]]) {
    last = record(last, { state }, at);
    assert.equal(automaticAt(last, at), at + seconds);
    assert.equal(due(last, false, at + seconds - 1), false);
    assert.equal(due(last, false, at + seconds), true);
    at += seconds;
  }
  last = record(last, { state: 'error' }, at);
  assert.equal(automaticAt(last, at), Infinity);
  assert.equal(due(last, false, at + 3600), false);
  assert.equal(due(last, true, at + 30), true);
  assert.deepEqual(record(last, { state: 'ok' }, at), { state: 'ok', at });
});

const tick = async () => {};
function listener() {
  const listeners = new Set();
  return {
    addListener: fn => listeners.add(fn), removeListener: fn => listeners.delete(fn),
    count: () => listeners.size, emit: (...args) => listeners.forEach(fn => fn(...args)),
  };
}
function fixture(provider, opts = {}) {
  const sent = [], removed = [], created = [], calls = [], navigated = [];
  const data = { provider, limits: [{ minutes: 10080, left: 71, reset: 1900000000, label: '' }] };
  const tab = { id: 81, windowId: 7, active: false, incognito: false, status: 'complete' };
  let access = true;
  const api = {
    permissions: { contains: async ({ origins }) => access && origins.length === 1 && origins[0] === originFor(provider) },
    windows: { getLastFocused: async () => ({ id: 7, incognito: Boolean(opts.private) }) },
    tabs: {
      onActivated: listener(), onDetached: listener(), onUpdated: listener(), onRemoved: listener(),
      onMoved: listener(), onHighlighted: listener(),
      create: async request => {
        assert.equal(request.active, false);
        assert.equal(request.windowId, 7);
        created.push(request.url);
        tab.url = opts.url || request.url;
        return tab;
      },
      update: async (id, { url }) => {
        assert.equal(id, tab.id);
        navigated.push(url);
        tab.url = opts.url || url;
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
        if (opts.empty || opts.first && !navigated.length) return [{ result: null }];
        return [{ result: opts.mismatch ? { ...data, provider: 'unknown' } : data }];
      },
    },
    runtime: { sendNativeMessage: async (name, payload) => {
      assert.equal(name, host);
      sent.push(payload);
      return { ok: !opts.fail };
    } },
  };
  return { api, tab, data, sent, removed, created, navigated, calls, revoke: () => { access = false; } };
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
  for (const action of ['activate', 'switchBack', 'pin', 'move', 'claim', 'group', 'split', 'reorder', 'highlight', 'close', 'audio']) {
    const f = fixture('claude', { claim: action === 'claim' });
    const r = await collect(f.api, 'claude', () => true, async () => {
      if (action === 'activate') f.tab.active = true;
      if (action === 'switchBack') f.api.tabs.onActivated.emit({ tabId: 81 });
      if (action === 'move') f.api.tabs.onDetached.emit(81);
      if (action === 'group') f.tab.groupId = 3;
      if (action === 'split') f.tab.splitViewId = 0;
      if (action === 'pin') f.api.tabs.onUpdated.emit(81, { pinned: true });
      if (action === 'reorder') f.api.tabs.onMoved.emit(81, { fromIndex: 5, toIndex: 2 });
      if (action === 'highlight') f.tab.highlighted = true;
      if (action === 'close') f.api.tabs.onRemoved.emit(81);
      if (action === 'audio') f.tab.audible = true;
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
    assert.deepEqual(f.removed, [81]);
    assert.deepEqual(f.navigated, [sites.codex.urls[1]]);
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
  assert.deepEqual(f.created, [sites.codex.urls[0]]);
  assert.deepEqual(f.navigated, [sites.codex.urls[1]]);
  assert.equal(f.sent.length, 1);
  assert.deepEqual(f.removed, [81]);
  assert.ok(f.calls.every(v => v === readUsage));
  assert.equal(usagePage('https://chatgpt.com/codex/cloud/settings/analytics'), null);
  assert.equal(usagePage('https://chatgpt.com/codex/cloud/settings/analytics#usage').provider, 'codex');
});

test('retry a transient tab strip removal failure, checking user ownership before each attempt', async () => {
  for (const claim of [false, true]) {
    const f = fixture('gemini');
    let attempts = 0;
    f.api.tabs.remove = async id => {
      if (++attempts === 1) {
        if (claim) f.api.tabs.onActivated.emit({ tabId: id });
        throw Error('Tabs cannot be edited right now');
      }
      f.removed.push(id);
    };
    assert.equal((await collect(f.api, 'gemini', () => true, tick)).state, 'ok');
    assert.deepEqual(f.removed, claim ? [] : [81]);
    for (const event of ['onActivated', 'onDetached', 'onUpdated', 'onMoved', 'onRemoved', 'onHighlighted']) {
      assert.equal(f.api.tabs[event].count(), 0);
    }
  }
});

test('a long tab drag postpones cleanup without losing a later user takeover', async () => {
  for (const claim of [false, true]) {
    const f = fixture('gemini');
    let elapsed = 0;
    const batch = backgroundTab(f.api, async ms => {
      elapsed += ms;
      if (claim && elapsed > 5000) f.api.tabs.onActivated.emit({ tabId: f.tab.id });
    });
    f.api.tabs.remove = async id => {
      if (elapsed < 10000) throw Error('Tab strip busy');
      f.removed.push(id);
    };
    await batch.navigate(sites.gemini.urls[0], () => true);
    await batch.close();
    assert.ok(elapsed > 5000 && elapsed < 30000);
    assert.deepEqual(f.removed, claim ? [] : [81]);
    assert.equal(f.api.tabs.onActivated.count(), 0);
  }
});

test('a plan redirect and an unavailable window do not become a five minute generic failure', async () => {
  const f = fixture('claude', { url: 'https://claude.ai/upgrade' });
  assert.deepEqual(await collect(f.api, 'claude', () => true, tick), { state: 'plan' });
  assert.deepEqual(f.calls, []);
  assert.deepEqual(f.removed, [81]);
  assert.equal(due({ state: 'plan', at: 0 }, false, 60000), false);
  assert.equal(due({ state: 'plan', at: 0 }, true, 31), true);
  const g = fixture('claude');
  g.api.windows.getLastFocused = async () => { throw Error('No current window'); };
  assert.equal((await collect(g.api, 'claude', () => true, tick)).state, 'paused');
  assert.deepEqual(g.created, []);
  for (const state of ['paused', 'error', 'offline']) {
    assert.equal(due({ state, at: 0 }, false, 59), false);
    assert.equal(due({ state, at: 0 }, false, 60), true);
  }
});

test('a guided Claude upgrade redirect returns immediately without scripting or closing the visible tab', async () => {
  const f = fixture('claude');
  f.api.tabs.create = async request => Object.assign(f.tab, request, { url: 'https://claude.ai/upgrade?via=usage' });
  assert.deepEqual(await showUsage(f.api, 'claude', () => true, 'web', tick), { state: 'plan' });
  assert.deepEqual(f.calls, []);
  assert.deepEqual(f.removed, []);
});

test('null split or group IDs are not evidence that the user claimed a tab', async () => {
  const f = fixture('gemini');
  Object.assign(f.tab, { splitViewId: null, groupId: null });
  assert.equal((await collect(f.api, 'gemini', () => true, tick)).state, 'ok');
  assert.deepEqual(f.removed, [81]);
});

test('a stalled native host cannot keep the temporary tab open indefinitely', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const f = fixture('codex');
  f.api.runtime.sendNativeMessage = () => new Promise(() => {});
  const read = collect(f.api, 'codex', () => true, tick);
  await new Promise(resolve => setImmediate(resolve));
  t.mock.timers.tick(8100);
  assert.equal((await read).state, 'offline');
  assert.deepEqual(f.removed, [81]);
});

test('never reuse after a user takeover, including during the native acknowledgement', async () => {
  for (const event of ['onActivated', 'onRemoved', 'onDetached', 'onMoved']) {
    const f = fixture('claude');
    const tab = backgroundTab(f.api, tick);
    const run = () => collect(f.api, 'claude', () => true, tick, 'web', 0, tab);
    f.api.runtime.sendNativeMessage = async () => {
      f.api.tabs[event].emit(event === 'onActivated' ? { tabId: 81 } : 81);
      return { ok: true };
    };
    await run();
    assert.equal((await run()).state, 'paused');
    await tab.close();
    assert.equal(f.created.length, 1);
    assert.deepEqual(f.navigated, []);
    assert.deepEqual(f.removed, []);
  }
});

test('activation during tab creation and quick select then deselect both cancel reuse and cleanup', async () => {
  for (const duringOpen of [true, false]) {
    const f = fixture('claude');
    const create = f.api.tabs.create;
    f.api.tabs.create = async opts => {
      const tab = await create(opts);
      if (duringOpen) f.api.tabs.onActivated.emit({ tabId: tab.id });
      return tab;
    };
    const pause = async () => {
      if (!duringOpen) {
        f.api.tabs.onHighlighted.emit({ tabIds: [80, f.tab.id] });
        f.api.tabs.onHighlighted.emit({ tabIds: [80] });
      }
    };
    assert.equal((await collect(f.api, 'claude', () => true, pause)).state, 'paused');
    assert.deepEqual(f.calls, []);
    assert.deepEqual(f.sent, []);
    assert.deepEqual(f.removed, []);
  }
});

test('the disposable tab cannot navigate to addresses outside the fixed usage list', async () => {
  const f = fixture('claude');
  const tab = backgroundTab(f.api, tick);
  for (const url of ['https://claude.ai/chat/123', 'https://claude.ai/settings/usage?x=private',
    'https://claude.ai.evil.example/settings/usage', 'http://claude.ai/settings/usage']) {
    assert.equal(await tab.navigate(url, () => true), false);
  }
  await tab.close();
  assert.deepEqual(f.created, []);
  assert.deepEqual(f.removed, []);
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
  assert.equal(due({ state: 'paused' }, false, 490), true);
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

test('upgrade retries a failed Antigravity home once, keeps login pauses and never clicks inside direct Usage', async () => {
  const now = 1900000000;
  for (const state of ['unreadable','paused','ok','login']) {
    const last = { at: now, state, failures: 4 };
    const data = { enabled:['antigravity'], 'status-antigravity':last };
    const api = {storage:{local:{get:async()=>structuredClone(data),set:async patch=>Object.assign(data,patch)}}};
    await retireServices(api);
    if (state === 'ok' || state === 'login') assert.deepEqual(data['status-antigravity'],last);
    else assert.ok(automaticAt(data['status-antigravity'],now) <= now);
    data['status-antigravity'] = last;
    await retireServices(api);
    assert.deepEqual(data['status-antigravity'],last);
  }
  const f = fixture('antigravity', {empty:true});
  const result = await collect(f.api, 'antigravity', () => true, tick);
  assert.equal(result.state, 'unreadable');
  assert.equal(f.tab.url,'https://antigravity.google.com/remote?settingsOpen=true&settingsScreen=Usage');
  assert.ok(f.calls.length && f.calls.every(fn => fn === readUsage));
  assert.deepEqual(f.removed,[f.tab.id]);
});

function renderCase(opts = {}) {
  const f = fixture('antigravity', { empty: true });
  const api = f.api;
  const url = sites.antigravity.urls[0];
  const loading = 'chrome-extension://test/usage.html';
  const win = { id: 62, focused: false, type: 'popup', incognito: false };
  const tab = { id: 91, windowId: 62, active: true, status: 'complete', url: loading };
  win.tabs = [tab];
  const calls = [];
  api.windows.onFocusChanged = listener();
  let snapshots = 0;
  api.windows.get = async id => {
    assert.equal(id, win.id);
    if (opts.late && !snapshots++) return { ...win, tabs: [] };
    if (opts.replaced) return { ...win, tabs: [{ ...tab, url: 'https://example.com/' }] };
    return win;
  };
  api.windows.create = async request => {
    calls.push('create');
    assert.deepEqual(request, { url: loading, type:'popup', focused:false, width:540, height:440 });
    if (opts.earlyFocus) api.windows.onFocusChanged.emit(win.id);
    return { ...win, tabs: opts.late ? [] : undefined };
  };
  api.runtime.getURL = path => 'chrome-extension://test/' + path;
  api.runtime.sendMessage = async message => {
    assert.deepEqual(message, { action: 'placeUsage', tab: tab.id });
    calls.push('place');
    if (opts.focus) { api.windows.onFocusChanged.emit(win.id); api.windows.onFocusChanged.emit(7); }
    if (opts.adopt) api.tabs.onDetached.emit(tab.id);
    if (opts.revoke) f.revoke();
    if (opts.pin) tab.pinned = true;
    if (opts.redirect) tab.url = 'https://example.org/';
    return !opts.busy;
  };
  api.tabs.update = async (id, change) => {
    assert.equal(id, tab.id);
    assert.deepEqual(change, { url });
    calls.push('usage');
    tab.url = opts.login ? 'https://antigravity.google.com/login' : url;
    return tab;
  };
  const send = api.runtime.sendNativeMessage;
  api.runtime.sendNativeMessage = async (name, data) => {
    if (data.antigravityWindow) {
      assert.deepEqual(data, { antigravityWindow: 'available' });
      calls.push('available');
      return { ok: !opts.game };
    }
    return send(name, data);
  };
  const inject = api.scripting.executeScript;
  api.scripting.executeScript = async request => {
    if (request.target.tabId !== tab.id) return inject(request);
    assert.equal(request.func, readUsage);
    assert.equal(request.world, 'ISOLATED');
    calls.push('read');
    if (opts.claim) api.windows.onFocusChanged.emit(win.id);
    if (opts.navigate) tab.url = 'https://antigravity.google.com/remote?chat=x';
    return [{ result:opts.empty ? null : f.data }];
  };
  return { ...f, calls, run: (preferred = true) =>
    collect(api, 'antigravity', () => true, tick, 'web', 0, undefined, preferred) };
}

test('Antigravity fallback needs no gesture, never focuses Chrome and closes only owned tabs', async () => {
  for (const preferWindow of [false,true]) {
    const f = renderCase();
    assert.deepEqual(await f.run(preferWindow), { state:'ok', reset:1900000000, viaWindow:true });
    assert.deepEqual(f.calls, ['available','create','place','usage','read']);
    assert.deepEqual(f.sent,[f.data]);
    assert.deepEqual(f.removed,preferWindow ? [91] : [91,81]);
    assert.equal(f.api.windows.onFocusChanged.count(),0);
  }
});

test('no automatic popup in a game and no reading when the fullscreen check changes', async () => {
  const a=renderCase({game:true});
  const outcome = await a.run();
  assert.equal(outcome.state,'paused');
  const paused = record({state:'paused',failures:4},outcome,1900000000);
  assert.equal(automaticAt(paused,1900000001),1900000300);
  assert.equal(due(paused,false,1900000299),false);
  assert.equal(due(paused,false,1900000300),true);
  assert.equal(paused.viaWindow,true);
  assert.deepEqual(a.calls,['available']);
  assert.deepEqual(a.removed,[]);
  for (const k of ['busy','revoke']) {
    const b=renderCase({[k]:true});
    assert.equal((await b.run()).state,'paused');
    assert.deepEqual(b.calls,['available','create','place']);
    assert.deepEqual(b.removed,[91]);
    assert.deepEqual(b.sent,[]);
  }
});

test('Antigravity window ownership cannot be reclaimed after user activity',async () => {
  for (const k of ['earlyFocus','focus','adopt','claim','pin']) {
    const f=renderCase({[k]:true});
    assert.equal((await f.run()).state,'paused');
    assert.deepEqual(f.sent,[]);
    assert.deepEqual(f.removed,[]);
    assert.equal(f.api.windows.onFocusChanged.count(),0);
    assert.equal(f.api.tabs.onDetached.count(),0);
  }
});

test('Antigravity never fills missing quota or clicks through a login page',async () => {
  for (const k of ['empty','login','redirect','navigate']) {
    const f=renderCase({[k]:true});
    const result=await f.run();
    assert.notEqual(result.state,'ok');
    assert.deepEqual(f.sent,[]);
    assert.deepEqual(f.removed,[91]);
    if (k==='login') {
      assert.equal(result.state,'login');
      assert.ok(!f.calls.includes('read'));
    }
  }
});

test('waiting through several fullscreen checks keeps the transient retry budget', () => {
  let previous;
  for (let i=0; i<10; i++) {
    previous=record(previous, {state:'paused',waitForDesktop:true,viaWindow:true}, 300*i);
    assert.equal(automaticAt(previous,300*i),300*(i+1));
  }
  const error=record(previous,{state:'error'},3000);
  assert.equal(automaticAt(error,3000),3060);
  const waiting=record(error,{state:'paused',waitForDesktop:true},3060);
  assert.equal(record(waiting,{state:'offline'},3360).failures,2);
});

test('late popup tab lists recover and never adopt another page', async () => {
  const f=renderCase({late:true});
  assert.equal((await f.run()).state,'ok');
  assert.deepEqual(f.removed,[91]);
  const r=renderCase({replaced:true});
  assert.equal((await r.run()).state,'paused');
  assert.deepEqual(r.removed,[]);
  assert.deepEqual(r.sent,[]);
});

test('the staging page accepts only its worker, and acknowledges repeat messages with one placement', async () => {
  const { readFile } = await import('node:fs/promises');
  const text=await readFile(new URL('usage.mjs',import.meta.url),'utf8');
  let listener, calls=0, focused=false;
  const chrome={ i18n:{getUILanguage:()=> 'en'}, tabs:{getCurrent:async()=>({id:8})},
    runtime:{id:'own',onMessage:{addListener:fn=>{listener=fn;}}} };
  const deliver=async (api, msg)=>{ calls++; return {ok:api===chrome && msg.antigravityWindow==='place'}; };
  await runInNewContext('(async()=>{'+text.replace(/^import .*;$/m,'')+'})()',{
    chrome, deliver, document:{hasFocus:()=>focused}
  });
  const msg={action:'placeUsage',tab:8};
  const sender={id:'own'};
  for (const fake of [{id:'other'},{...sender,tab:{id:8}}]) assert.equal(listener(msg,fake,()=>{}),undefined);
  assert.equal(listener({...msg,tab:9},sender,()=>{}),undefined);
  focused=true;
  assert.equal(listener(msg,sender,()=>{}),undefined);
  assert.equal(calls,0);
  focused=false;
  const send=()=>new Promise(resolve=>assert.equal(listener(msg,sender,resolve),true));
  assert.deepEqual(await Promise.all([send(),send()]),[true,true]);
  assert.equal(calls,1);
});
