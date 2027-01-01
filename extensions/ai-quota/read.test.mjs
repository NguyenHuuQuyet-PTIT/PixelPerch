//! Synthetic rendered text only. No live tabs, real account data or browser permissions.
import assert from 'node:assert/strict';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { readUsage, usagePage } from './read.mjs';
import { ids, originFor } from './sync.mjs';

const codex = 'https://chatgpt.com/codex/settings/usage';
const claude = 'https://claude.ai/settings/usage';
const agy = 'https://antigravity.google.com/';
const gemini = 'https://gemini.google.com/usage';
const geminiHome = 'https://gemini.google.com/app';
const now = 1798552800;
const visible = () => true;
function panel(text, heading = 'Usage') {
  return {
    checkVisibility: visible,
    querySelector: () => null,
    querySelectorAll: () => [{ innerText: heading, checkVisibility: visible }],
    contains: () => false,
    innerText: text,
  };
}

// executeScript cannot see outer variables. Exercise the serialized function
// against fixture elements in its own context, just as the popup will do.
function read(link, text, scopes = [panel(text)], url = link, at = now) {
  const context = { URL, page: usagePage(link), now: at, location: new URL(url),
    document: { querySelectorAll: typeof scopes === 'function' ? scopes : () => scopes } };
  const result = runInNewContext('(' + readUsage.toString() + ')(page, now)', context);
  return structuredClone(result);
}

test('automatic access is opt-in for each of four exact sites, with a stable unpacked extension ID', () => {
  const manifest = JSON.parse(readFileSync(new URL('manifest.json', import.meta.url)));
  assert.deepEqual(manifest.permissions, ['activeTab', 'scripting', 'nativeMessaging', 'storage', 'alarms']);
  assert.deepEqual(manifest.optional_host_permissions, ids.map(originFor));
  assert.equal(manifest.optional_host_permissions.length, 4);
  const popup = readFileSync(new URL('popup.html', import.meta.url), 'utf8');
  assert.deepEqual([...popup.matchAll(/<a href="([^"]+)"/g)].map(([, url]) => usagePage(url)?.provider), ids);
  assert.equal(manifest.incognito, 'not_allowed');
  assert.deepEqual(manifest.background, { service_worker: 'worker.mjs', type: 'module' });
  const hash = createHash('sha256').update(Buffer.from(manifest.key, 'base64')).digest('hex').slice(0, 32);
  const id = [...hash].map(c => String.fromCharCode(97 + parseInt(c, 16))).join('');
  assert.equal(id, 'gjenobddmemaobobkeahbnbcnkiobhgd');
  assert.equal(manifest.manifest_version, 3);
  assert.equal(manifest.action.default_popup, 'popup.html');
  for (const key of ['host_permissions', 'content_scripts', 'externally_connectable']) {
    assert.equal(key in manifest, false);
  }
});

test('admit only official HTTPS settings routes and drop queries and hashes', () => {
  assert.deepEqual(usagePage(codex + '?q=1#x'), { provider: 'codex', origin: 'https://chatgpt.com', pathname: '/codex/settings/usage' });
  assert.equal(usagePage(claude + '/').provider, 'claude');
  assert.equal(usagePage(agy + 'u/0/').provider, 'antigravity');
  for (const route of ['/usage', '/u/0/usage/', '/app', '/u/1/app/', '/settings', '/settings/usage', '/app/settings/usage-limits']) {
    assert.deepEqual(usagePage('https://gemini.google.com' + route + '?account=hidden#x'),
      { provider: 'gemini', origin: 'https://gemini.google.com', pathname: route });
  }
  for (const address of [
    undefined, 'javascript:void(0)', 'http://claude.ai/settings/usage', 'https://claude.ai.evil.test/settings/usage',
    'https://x@claude.ai/settings/usage', 'https://claude.ai:9999/settings/usage', claude + '/chat',
    'https://chatgpt.com/c/123#settings/usage', 'https://example.test/?next=' + codex, agy + 'chats/123',
    geminiHome + '/xyz', geminiHome + '/conversation/usage', 'https://gemini.google.com/share/id',
    'https://gemini.google.com/u/1/app/abc', 'https://gemini.google.com.example.org/usage',
    'https://user@gemini.google.com/usage', 'https://gemini.google.com/settings/history', 'http://gemini.google.com/app',
  ]) assert.equal(usagePage(address), null);
});

test('never read chat containers, hidden panels, multiple panels or a page after navigation', () => {
  function trap(overrides = {}) {
    return { ...panel(''), ...overrides, get innerText() { throw new Error('read outside quota'); } };
  }
  for (const scopes of [
    [], [trap(), trap()], [trap({ checkVisibility: () => false })],
    [trap({ querySelector: () => ({}) })],
  ]) assert.equal(read(codex, null, scopes), null);
  assert.equal(read(codex, null, [trap()], 'https://chatgpt.com/'), null);
  assert.equal(read(agy, null, [panel('5h\n60% left', 'Chat')]), null);
});

test('Claude session and all-model weekly limits exclude other models and credits', () => {
  const text = 'Plan usage limits\nCurrent session\nResets in 2 hr 13 min\n86% used\nWeekly limits\nAll models\nResets Wed 10:00 PM\n53% used\nFable only\n3% used\nUsage credits\n88% used';
  assert.deepEqual(read(claude, text), { provider: 'claude', limits: [
    { minutes: 300, left: 14, reset: now + 133 * 60, label: '' },
    { minutes: 10080, left: 47, label: '' },
  ] });
  assert.equal(read(codex, 'Current session\n50% used'), null);
  assert.equal(read(claude, 'Weekly limits\nFable only\n50% used'), null);
});

test('Codex preserves split left labels and avoids guessing bare clock resets', () => {
  const text = 'Balance\n5‑hour usage limit\n72%\nleft\nResets 1:30 PM\nWeekly usage limit\n99.95% remaining\nCode review\n22% used';
  assert.deepEqual(read(codex, text), { provider: 'codex', limits: [
    { minutes: 300, left: 72, label: '' }, { minutes: 10080, left: 99.95, label: '' },
  ] });
  assert.deepEqual(read(codex, '5h: 0% left\nWeekly: 100% left').limits.map(l => l.left), [0, 100]);
});

test('ChatGPT Settings and the Codex route share a single source', () => {
  const text = 'Usage\n5-hour limit\n27% used\nWeekly limit\n71% remaining';
  const dialog = 'https://chatgpt.com/#settings/Usage';
  assert.deepEqual(read('https://chatgpt.com/settings/usage', text), read(codex, text));
  assert.deepEqual(read(dialog, text, selector => {
    assert.doesNotMatch(selector, /main|body|article/);
    return [panel(text)];
  }), read(codex, text));
  assert.equal(read(dialog, text, [panel(text)], 'https://chatgpt.com/#settings/Profile'), null);
  assert.equal(usagePage('https://chatgpt.com/'), null);
  assert.equal(usagePage('https://chatgpt.com/c/abc#settings/Usage'), null);
});

test('only visible, exactly labelled, directional accessible values can populate meters', () => {
  function aria(url, text, label, value, visible = true) {
    const scope = panel(text);
    const heading = scope.querySelectorAll;
    scope.querySelectorAll = selector => selector.includes('progressbar') ? [{
      getAttribute: key => key === 'aria-label' ? label : value, checkVisibility: () => visible,
    }] : heading();
    return read(url, text, [scope]);
  }
  assert.equal(aria(codex, 'Weekly usage limit', 'Weekly usage limit', '80% used').limits[0].left, 20);
  assert.equal(aria(claude, 'Current session', 'Current session', '0% remaining').limits[0].left, 0);
  assert.equal(aria(codex, '5h', 'Weekly', '20% used'), null);
  assert.equal(aria(codex, '5h', '5h', '20% used', false), null);
  assert.equal(aria(codex, '5h', '5h', '20%'), null);
  assert.equal(aria(codex, '5h\n52% left', '5h', '20% used'), null);
});

test('Vietnamese labels, decimal comma, non-breaking spaces and explicit countdowns', () => {
  const text = 'Phiên hiện tại\nĐã sử dụng 32,2 %\nĐặt lại sau 2 giờ 05 phút\nGiới hạn hàng tuần\nTất cả các mô hình\nCòn lại 60%';
  assert.deepEqual(read(claude, text).limits, [
    { minutes: 300, left: 67.8, reset: now + 125 * 60, label: '' }, { minutes: 10080, left: 60, label: '' },
  ]);
  assert.equal(read(codex, 'Giới hạn sử dụng trong 5 giờ\n42% còn lại').limits[0].left, 42);
});

test('explicit reset offsets and seconds are interpreted identically across all four sites', () => {
  // 2026-12-29 14:00 UTC. Use a matching on-screen period and percentage.
  const pairs = [
    [codex, '5h: 83% left • Resets at 2026-12-29T16:30:00.000Z', 9000],
    [claude, 'Current session • Resets today at 4:30 PM (GMT)\n17% used', 9000],
    [gemini, '5 giờ\nCòn lại 83%\nĐặt lại hôm nay lúc 23:30 (UTC+7)', 9000],
    [codex, '5h\n83% left\nResets on 29 Dec 2026 at 16:30 UTC', 9000],
    [codex, '5h\n83% left\nNext reset today at 02:30 UTC+11', 5400],
    [gemini, '5 giờ\nCòn lại 83%\nĐặt lại ngày mai lúc 00:30 UTC+7', 12600],
    [claude, 'Weekly limit: 17% used\nResets tomorrow at 2:30 AM GMT+11', 91800],
    [claude, 'Current session\nResets Dec 29, 2026 at 4:30 PM UTC\n17% used', 9000],
    [agy, 'Gemini Models\n5-hour limit\n83% remaining\nReset: 2026-12-29 22:15 +05:45', 9000],
    [gemini, '5 giờ\nCòn lại 83%\nĐặt lại lúc 23:30 ngày 29/12/2026 GMT+7', 9000],
    [gemini, '5 giờ\nCòn lại 83%\nĐặt lại vào ngày 29/12/2026 lúc 23:30 UTC+07:00', 9000],
    [codex, 'Weekly limit\n17% used Resets December 29, 2026 at 11:30 am UTC-5', 9000],
    [codex, '5h • 83% left · Next reset in 01:04:20', 3860],
    [claude, 'Current session\nResets in 33 seconds\n17% used', 33],
    [claude, 'Current session\nResets in\n2 hours and 30 minutes\n17% used', 9000],
    [gemini, '5 giờ\nCòn lại 83%\nĐặt lại sau\n2 giờ, 30 phút', 9000],
    [gemini, '5 giờ\nCòn lại 83% · Sẽ đặt lại sau 1 giờ 4 phút 20 giây', 3860],
    [claude, 'Weekly limit: 17% used, resets in 1d3h5m7s', 97507],
  ];
  for (const [url, text, delta] of pairs) {
    const row = read(url, text, [panel(text, 'Usage limits')])?.limits[0];
    assert.equal(row?.left, 83, text);
    assert.equal(row?.reset, now + delta, text);
  }
});

test('use a unique visible time element only when tied to the reset label', () => {
  const text = '5h\n83% left\nResets at 4:30 PM';
  const time = (clock, date, show = true) => ({
    innerText: clock, checkVisibility: () => show,
    getAttribute: k => k === 'datetime' ? date : null,
  });
  const withTimes = (...times) => {
    const scope = panel(text);
    scope.querySelectorAll = selector => selector === 'time[datetime]' ? times : [];
    return read(codex, text, [scope]).limits[0].reset;
  };
  const valid = time('4:30 PM', '2026-12-29T16:30:00Z');
  assert.equal(withTimes(valid), now + 9000);
  assert.equal(withTimes(time('Resets at 4:30 PM', '2026-12-29T16:30:00Z')), now + 9000);
  assert.equal(withTimes(time('4:30 PM', '2026-12-29T16:30:00Z', false)), undefined);
  assert.equal(withTimes(time('Updated', '2026-12-29T16:30:00Z')), undefined);
  assert.equal(withTimes(valid, time('4:30 PM', '2026-12-29T16:45:00Z')), undefined);
  assert.equal(withTimes(time('4:30 PM', '2026-12-29T16:30:00')), undefined);
});

test('visible precise timestamps resolve within-minute readings and expired rows', () => {
  function tagged(label, date) {
    const text = '5h\n83% left\nResets ' + label + '\nWeekly\n17% used';
    const scope = panel(text);
    scope.querySelectorAll = selector => selector === 'time[datetime]' ? [{
      innerText: label, checkVisibility: visible, getAttribute: name => name === 'datetime' ? date : null,
    }] : [];
    return read(codex, text, [scope]).limits;
  }
  const precise = '2026-12-29T14:00:37.850Z';
  assert.equal(tagged('2026-12-29 14:00 UTC', precise)[0].reset, now + 37);
  assert.equal(tagged('in 1 min', precise)[0].reset, now + 37);
  assert.equal(tagged('in 2 min', precise)[0].reset, undefined);
  assert.equal(tagged('in 00:00:37', precise)[0].reset, now + 37);
  assert.equal(tagged('in 00:00:40', precise)[0].reset, undefined);
  assert.equal(tagged('2026-12-29 14:00:48 UTC', precise)[0].reset, undefined);
  assert.equal(tagged('2026-12-29 15:00 UTC', precise)[0].reset, undefined);
  assert.deepEqual(tagged('1:59 PM', '2026-12-29T13:59:59Z'), [{ minutes: 10080, label: '', left: 83 }]);
});

test('expired dates and zero countdowns never turn into fresh percentages', () => {
  for (const value of ['at 2026-12-29T13:59:59Z', '2026-12-29T14:00:00Z', 'in 00:00:00', 'in 0s', 'in 0m', 'in 0h', 'in\n0m 0s']) {
    const text = '5h\n13% left\nResets ' + value;
    assert.equal(read(codex, text), null, value);
    assert.deepEqual(read(codex, text + '\nWeekly\n0% left\nResets in 5m').limits,
      [{ minutes: 10080, label: '', left: 0, reset: now + 300 }], value);
    assert.equal(read(claude, 'Weekly limit: 17% used\nResets ' + value), null, value);
  }
  assert.equal(read(codex, '5h\n13% left\nResets in 0s\n5h: 13% left'), null);
  assert.deepEqual(read(claude, 'Current session\nResets in 0m\n14% used\nWeekly limits\nAll models\n75% used').limits,
    [{ minutes: 10080, label: '', left: 25 }]);
  assert.deepEqual(read(agy, 'Gemini Models\n5h\n80% left · Resets in 0s\nClaude and GPT models\n5h\n23% used').limits,
    [{ minutes: 300, label: 'Claude/GPT', left: 77 }]);
  assert.deepEqual(read(gemini, null, [panel('5 giờ\nCòn lại 33%\nHạn mức tuần\nĐặt lại sau 0 giây\nCòn lại 2%', 'Usage limits')]).limits,
    [{ minutes: 300, label: '', left: 33 }]);
});

test('do not invent a date or zone, use an out-of-period time or normalize invalid clocks', () => {
  assert.equal(read(codex, '5h\n83% left\nResets 2026-12-29T19:00:01Z').limits[0].reset,
    Date.parse('2026-12-29T19:00:01Z') / 1000);
  for (const body of [
    'tomorrow at 9 AM', '14:30 UTC', '12/29/2026 14:30 UTC', 'Dec 29, 2026 4:30 PM',
    '2026-12-29T15:00', '2026-12-29T15:00:00+14:01', 'today at 13:59', 'today at 4:30 PM (PST)',
    '2026-12-29T19:00:16Z', '2026-12-29 14:60 UTC', '2026-12-29 14:30 UTC+0:60',
    'in 4 hours', 'in 4h 60m', 'in 00:05', 'in 00:65:00', 'in 1m 60s', 'tomorrow at 2:30 AM GMT+11',
  ]) {
    const value = read(codex, '5h\n83% left\nResets ' + body).limits[0];
    assert.deepEqual(value, { minutes: 300, label: '', left: 83 }, body);
  }
  const malformed = '5h\n83% left\nResets 2026-11-59T14:30Z';
  assert.equal(read(codex, malformed).limits[0].reset, undefined);
  assert.equal(read(codex, '5h\n83% left\nResets in 1h 0m\nResets at 2026-12-29T16:30:00Z'), null);
  assert.equal(read(codex, '5h\n83% left · Resets in 1h 0m 2% left'), null);
  assert.equal(read(claude, 'Weekly limit: 17% used\nResets in 10m\nResets in 20m'), null);
});

test('Antigravity keeps each named group separate, with no raw text copied', () => {
  const text = 'Settings\nUsage\nGemini Models\n5-hour limit\n42% remaining\nWeekly limit\n15% used\nClaude and GPT models\nWeekly limit\n60% left';
  assert.deepEqual(read(agy, text), { provider: 'antigravity', limits: [
    { minutes: 300, label: 'Gemini', left: 42 }, { minutes: 10080, label: 'Gemini', left: 85 },
    { minutes: 10080, label: 'Claude/GPT', left: 60 },
  ] });
  assert.equal(read(agy, text + '\nOther group\n5h\n20% left'), null);
});

test('Gemini Apps keeps explicitly marked windows separate from Antigravity and credits', () => {
  const text = 'Usage limits\nCurrent usage\n28% used\nResets in 2 hr 5 min\nWeekly limit\n90.5%\nremaining\nAI credits\nWeekly limit\n98% used';
  const result = read(gemini, text, selector => {
    assert.match(selector, /\bmain\b/);
    return [panel(text, 'Usage limits')];
  });
  assert.deepEqual(result, { provider: 'gemini', limits: [
    { minutes: 300, left: 72, reset: now + 125 * 60, label: '' },
    { minutes: 10080, left: 90.5, label: '' },
  ] });
  const short = 'Current usage\n0% left\nYour usage over a 5-hour window';
  assert.deepEqual(read(gemini, null, [panel(short, 'Usage limits')]).limits,
    [{ minutes: 300, left: 0, label: '' }]);
  assert.equal(read(agy, null, [panel(short, 'Usage limits')]), null);
});

test('Gemini home only reads a visible Usage limits dialog or tab in English or Vietnamese', () => {
  const text = 'Hạn mức sử dụng\nMức sử dụng hiện tại\nĐã dùng 32,5%\nHạn mức sử dụng hằng tuần\nCòn lại 87%\nTín dụng AI\n10% còn lại';
  const result = read(geminiHome, text, selector => {
    assert.doesNotMatch(selector, /main|body|article/);
    assert.match(selector, /dialog/);
    return [panel(text, 'Hạn mức sử dụng')];
  });
  assert.deepEqual(result, { provider: 'gemini', limits: [
    { minutes: 300, left: 67.5, label: '' },
    { minutes: 10080, left: 87, label: '' },
  ] });
  const scope = { ...panel('5 giờ\nCòn lại 4%', 'Gemini'), getAttribute: name => name === 'aria-label' ? 'Giới hạn sử dụng' : null };
  assert.deepEqual(read(geminiHome, null, [scope]).limits, [{ minutes: 300, left: 4, label: '' }]);
});

test('Gemini rejects chat, history, hidden and ambiguous panels before reading their text', () => {
  function trap(overrides = {}) {
    return { ...panel('', 'Usage limits'), ...overrides, get innerText() { throw new Error('read outside Gemini limits'); } };
  }
  for (const scopes of [
    [trap({ checkVisibility: () => false })], [trap(), trap()],
    [trap({ querySelectorAll: () => [{ innerText: 'Chats', checkVisibility: visible }] })],
    [trap({ querySelector: selector => selector.includes('chat-history') ? {} : null })],
    [trap({ querySelector: selector => selector.includes('user-query') ? {} : null })],
    [trap({ querySelector: selector => selector.includes('password') ? {} : null })],
  ]) assert.equal(read(geminiHome, null, scopes), null);
  assert.equal(read(gemini, null, [trap()], geminiHome + '/abc'), null);
});

test('Gemini rejects percentages without direction, unrelated credit balances and unknown periods', () => {
  for (const text of [
    'Current usage\n75% used', '5-hour limit\n20%', 'Weekly limit\n75', 'Weekly limit\n12% used left',
    'Usage limits\nAI credits\nWeekly limit\n35% used', 'Mobile credits\n5 hours\n20% remaining',
    'Hạn mức sử dụng\nTín dụng AI\nHạn mức 5 giờ\nCòn lại 40%', 'Monthly limit\n88% left',
    'Weekly limit\n75% remaining\nWeekly limit\n91% remaining', '5 hours\n10% left\n5 hours\n1% left',
  ]) assert.equal(read(gemini, null, [panel(text, 'Usage limits')]), null, text);
});

test('never infer direction, quota, reset date or overlapping windows from unrelated numbers', () => {
  for (const text of [
    '', '50% used', 'Credits\n5% used', '5h\n30%', '5h\n-20% used', '5h\n22% used left',
    'Weekly\n>1% left', 'Weekly\n101% left', 'Weekly\n75% remaining\n55% remaining',
    '5h\n10% used\n5h\n50% used', '5h\n12% used\nResets in 20m\nResets in 21m',
    'Usage\n5h\nQuota for code review\n10% used', '5h\n' + ' '.repeat(32768) + '90% left',
  ]) assert.equal(read(codex, text), null, text.slice(0, 60));
  const once = read(codex, '5h\n12% used\nResets in 6h 12m\n5h\n88% left');
  assert.deepEqual(once.limits, [{ minutes: 300, left: 88, label: '' }]);
});

test('Gemini Vietnamese usage section excludes the navigation and reads local dates across New Year', () => {
  const text = 'Hạn mức sử dụng\nMức sử dụng hiện tại\ninfo\nĐã sử dụng 12%\nĐặt lại lúc 00:04\nHạn mức hằng tuần\nĐặt lại vào 5 thg 1 lúc 22:04\nĐã sử dụng 0%';
  const nav = { ...panel(''), querySelector: s => s.includes('nav') ? {} : null,
    get innerText() { throw Error('read navigation'); } };
  const when = new Date(2026, 11, 31, 22, 0).getTime() / 1000;
  const scopes = selector => selector.includes('section') ? [nav, panel(text, 'Hạn mức sử dụng')] : [nav];
  assert.deepEqual(read(gemini, null, scopes, gemini, when)?.limits, [
    { minutes: 300, label: '', left: 88, reset: new Date(2027, 0, 1, 0, 4).getTime() / 1000 },
    { minutes: 10080, label: '', left: 100, reset: new Date(2027, 0, 5, 22, 4).getTime() / 1000 },
  ]);
  assert.equal(read(geminiHome, null, scopes), null);
  for (const invalid of ['31 thg 2 lúc 22:04','5 thg 1 lúc 28:00','22 thg 1 lúc 22:04']) {
    const body = 'Hạn mức hằng tuần\nĐặt lại vào ' + invalid + '\nĐã sử dụng 4%';
    assert.equal(read(gemini, null, [panel(body, 'Hạn mức sử dụng')], gemini, when).limits[0].reset, undefined);
  }
});

test('Antigravity remote only reads named quota rows in Settings → Usage, even without a reset', () => {
  const url = agy + 'remote';
  assert.equal(usagePage(url)?.provider, 'antigravity');
  assert.equal(usagePage(url + '/project'), null);
  const row = 'Gemini Models\nWeekly Limit Remaining\n100%';
  const dialog = (body, name = 'Settings', headings = ['Usage', 'Model Quota']) => ({
    ...panel(body), getAttribute: key => key === 'aria-label' ? name : null,
    querySelectorAll: selector => selector.includes('heading')
      ? headings.map(innerText => ({ innerText, checkVisibility: visible })) : [],
  });
  const readDialog = el => read(url, null, selector => {
    assert.doesNotMatch(selector, /main|tabpanel/);
    return [el];
  });
  for (const title of ['Model Quota\n', '']) {
    const body = 'Usage\nManage your plan, model quota, and credits.\nPlan\nUpgrade\n' + title + row;
    assert.deepEqual(readDialog(dialog(body,'Settings',['Usage','Plan','Gemini Models'])), {
      provider: 'antigravity', limits: [{ label: 'Gemini', minutes: 10080, left: 100 }],
    });
  }
  for (const el of [dialog(row, 'Project'), dialog(row, 'Settings', ['Usage']), dialog(row, 'Settings', ['Model Quota']),
    dialog('Gemini Models\nWeekly Limit\n100%'), dialog('Weekly Limit Remaining\n100%'), dialog(row + '\n25% used'),
    dialog('Credits\n' + row), dialog(row.replace('100%', '101%'))]) assert.equal(readDialog(el), null);
});

test('Antigravity Starter opens Usage directly and accepts only named models in its settings dialog', () => {
  const url = agy + 'remote?settingsOpen=true&settingsScreen=Usage';
  const text = 'Preferences\nUsage\nManage your plan, model quota, and credits.\nPlan\nGemini Models\nWeekly Limit Remaining 76%';
  const dialog = {
    ...panel(text), getAttribute: () => null,
    querySelectorAll: selector => selector.includes('heading')
      ? ['Usage Refresh quota and credits data', 'Plan', 'Gemini Models'].map(innerText => ({ innerText, checkVisibility: visible })) : [],
  };
  assert.deepEqual(read(url, null, [dialog]), {provider:'antigravity', limits:[{minutes:10080, left:76, label:'Gemini'}]});
  assert.equal(read(url, null, [dialog], url.replace('=Usage', '=General')), null);
  assert.equal(read(url, null, [{ ...dialog, getAttribute: () => 'Project' }]), null);
  assert.equal(read(url, null, [{ ...dialog, innerText: text.replace('Gemini Models', 'Unrelated') }]), null);
  assert.equal(read(url, null, [{ ...dialog, innerText: text.replace('76%', '120%') }]), null);
  assert.equal(read(url, null, [{ ...dialog, querySelector: () => ({}) }]), null);
});
