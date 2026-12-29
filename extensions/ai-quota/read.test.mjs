//! Synthetic rendered text only. No live tabs, real account data or browser permissions.
import assert from 'node:assert/strict';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { readFileSync } from 'node:fs';
import { readUsage, usagePage } from './read.mjs';

const codex = 'https://chatgpt.com/codex/settings/usage';
const claude = 'https://claude.ai/settings/usage';
const agy = 'https://antigravity.google.com/';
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
function read(link, text, scopes = [panel(text)], url = link) {
  const context = { page: usagePage(link), now, location: new URL(url), document: { querySelectorAll: () => scopes } };
  const result = runInNewContext('(' + readUsage.toString() + ')(page, now)', context);
  return structuredClone(result);
}

test('only a toolbar popup can start a reading', () => {
  const manifest = JSON.parse(readFileSync(new URL('manifest.json', import.meta.url)));
  assert.deepEqual(manifest.permissions, ['activeTab', 'scripting', 'nativeMessaging']);
  assert.equal(manifest.manifest_version, 3);
  assert.equal(manifest.action.default_popup, 'popup.html');
  for (const key of ['host_permissions', 'content_scripts', 'background', 'externally_connectable', 'key']) {
    assert.equal(key in manifest, false);
  }
});

test('admit only official HTTPS settings routes and drop queries and hashes', () => {
  assert.deepEqual(usagePage(codex + '?q=1#x'), { provider: 'codex', origin: 'https://chatgpt.com', pathname: '/codex/settings/usage' });
  assert.equal(usagePage(claude + '/').provider, 'claude');
  assert.equal(usagePage(agy + 'u/0/').provider, 'antigravity');
  for (const address of [
    undefined, 'javascript:void(0)', 'http://claude.ai/settings/usage', 'https://claude.ai.evil.test/settings/usage',
    'https://x@claude.ai/settings/usage', 'https://claude.ai:9999/settings/usage', claude + '/chat',
    'https://chatgpt.com/c/123#settings/usage', 'https://example.test/?next=' + codex, agy + 'chats/123',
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

test('Codex preserves split left labels, absolute resets are left unknown', () => {
  const text = 'Balance\n5‑hour usage limit\n72%\nleft\nResets 1:30 PM\nWeekly usage limit\n99.95% remaining\nCode review\n22% used';
  assert.deepEqual(read(codex, text), { provider: 'codex', limits: [
    { minutes: 300, left: 72, label: '' }, { minutes: 10080, left: 99.95, label: '' },
  ] });
  assert.deepEqual(read(codex, '5h: 0% left\nWeekly: 100% left').limits.map(l => l.left), [0, 100]);
});

test('Vietnamese labels, decimal comma, non-breaking spaces and explicit countdowns', () => {
  const text = 'Phiên hiện tại\nĐã sử dụng 32,2 %\nĐặt lại sau 2 giờ 05 phút\nGiới hạn hàng tuần\nTất cả các mô hình\nCòn lại 60%';
  assert.deepEqual(read(claude, text).limits, [
    { minutes: 300, left: 67.8, reset: now + 125 * 60, label: '' }, { minutes: 10080, left: 60, label: '' },
  ]);
  assert.equal(read(codex, 'Giới hạn sử dụng trong 5 giờ\n42% còn lại').limits[0].left, 42);
});

test('Antigravity keeps each named group separate, with no raw text copied', () => {
  const text = 'Settings\nUsage\nGemini Models\n5-hour limit\n42% remaining\nWeekly limit\n15% used\nClaude and GPT models\nWeekly limit\n60% left';
  assert.deepEqual(read(agy, text), { provider: 'antigravity', limits: [
    { minutes: 300, label: 'Gemini', left: 42 }, { minutes: 10080, label: 'Gemini', left: 85 },
    { minutes: 10080, label: 'Claude/GPT', left: 60 },
  ] });
  assert.equal(read(agy, text + '\nOther group\n5h\n20% left'), null);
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
