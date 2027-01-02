//! Site grants are requested directly from the corresponding user gesture.
import { usagePage, readUsage } from './read.mjs';
import { sites, ids, originFor, due, automaticAt } from './sync.mjs';

const vi = chrome.i18n.getUILanguage().startsWith('vi');
const say = (en, vn) => vi ? vn : en;
const locale = vi ? 'vi' : 'en';
document.documentElement.lang = locale;
const source = document.querySelector('#source');
const message = document.querySelector('#message');
const list = document.querySelector('#limits');
const send = document.querySelector('#send');
const copy = document.querySelector('#copy');
const names = { codex: 'ChatGPT · Codex', claude: 'Claude', antigravity: 'Antigravity', gemini: 'Gemini Apps' };
const empty = say('No clear percentages. Open the usage panel in English or Vietnamese and try again.',
  'Chưa rõ phần trăm còn lại. Mở bảng hạn mức bằng tiếng Việt hoặc tiếng Anh rồi thử lại.');

function showLimit(limit) {
  const row = document.createElement('li');
  const label = document.createElement('div');
  const left = document.createElement('b');
  const meter = document.createElement('progress');
  const period = limit.minutes === 300 ? say('5 hours', '5 giờ') : say('7 days', '7 ngày');
  const title = [limit.label, period].filter(Boolean).join(' · ');
  const value = limit.left.toLocaleString(locale) + say('% left', '% còn lại');
  label.className = 'label';
  label.textContent = title;
  left.textContent = value;
  label.append(left);
  row.style.setProperty('--fill', limit.left <= 20 ? '#b34522' : '#04755b');
  meter.max = 100;
  meter.value = limit.left;
  meter.setAttribute('aria-label', title + ' · ' + value);
  row.append(label, meter);
  if (limit.reset) {
    const detail = document.createElement('small');
    const when = new Date(limit.reset * 1000).toLocaleString(locale, { dateStyle: 'short', timeStyle: 'short' });
    detail.textContent = say('Resets around ', 'Đặt lại khoảng ') + when;
    row.append(detail);
  }
  list.append(row);
}

async function preview() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const page = usagePage(tab?.url);
  if (!page) {
    message.textContent = say('Open a usage page, then click this extension again.',
      'Mở trang hạn mức rồi bấm lại vào tiện ích này.');
    document.querySelector('nav').hidden = false;
    return;
  }
  source.textContent = names[page.provider];
  const [frame] = await chrome.scripting.executeScript({
    target: { tabId: tab.id }, func: readUsage, args: [page], world: 'ISOLATED',
  });
  const snapshot = frame?.result;
  const at = Math.floor(Date.now() / 1000);
  if (!snapshot || snapshot.provider !== page.provider || !snapshot.limits?.length) {
    message.textContent = page.provider === 'gemini'
      ? say('In Gemini, open Settings → Usage limits. Check for percentages marked used or remaining, then try again.',
        'Trong Gemini, mở Cài đặt → Hạn mức sử dụng. Kiểm tra phần trăm đã dùng hoặc còn lại rồi thử lại.')
      : empty;
    return;
  }
  snapshot.limits.forEach(showLimit);
  message.textContent = say('Check the figures against the page. Send only these limits to PixelPerch on this PC.',
    'Đối chiếu với trang đang mở. Chỉ các hạn mức trên được gửi đến PixelPerch trên máy này.');
  send.textContent = say('Send to PixelPerch', 'Gửi đến PixelPerch');
  copy.textContent = say('Copy', 'Sao chép');
  send.hidden = false;
  copy.hidden = false;
  function expire() {
    send.hidden = true;
    copy.hidden = true;
    message.textContent = say('Reopen this extension for a fresh reading.', 'Mở lại tiện ích để đọc số liệu mới.');
  }
  const expires = setTimeout(expire, 60000);
  copy.addEventListener('click', async () => {
    if (Date.now() >= (at + 60) * 1000) return expire();
    try {
      // The user can paste into AI quota without registering a native host.
      await navigator.clipboard.writeText('PixelPerch/Web/1 ' + JSON.stringify({ ...snapshot, at }));
      message.textContent = say('Copied. Within one minute, open Web → ' + source.textContent + ' → Paste.',
        'Đã sao chép. Trong một phút, mở Web → ' + source.textContent + ' → Dán.');
    } catch {
      message.textContent = say('Cannot copy. Try copying the usage panel directly.', 'Không sao chép được. Thử sao chép trực tiếp bảng hạn mức.');
    }
  });
  send.addEventListener('click', async () => {
    if (Date.now() >= (at + 60) * 1000) return expire();
    send.disabled = true;
    try {
      const reply = await chrome.runtime.sendNativeMessage('com.pixelperch.quota', snapshot);
      if (reply?.ok === true) {
        clearTimeout(expires);
        copy.hidden = true;
      }
      message.textContent = reply?.ok === true
        ? say('Saved. Open AI quota in PixelPerch.', 'Đã lưu. Mở Hạn mức AI trong PixelPerch.')
        : say('PixelPerch declined these limits.', 'PixelPerch không nhận các hạn mức này.');
    } catch {
      message.textContent = say('Copy, then choose Web → Sync options → Import usage → Paste.',
        'Bấm Sao chép, rồi chọn Web → Tùy chọn → Nhập số liệu → Dán.');
    } finally {
      send.hidden = true;
    }
  }, { once: true });
}

const el = id => document.getElementById(id);
el('manualTitle').textContent = say('Review a page manually', 'Xem và gửi thủ công');
el('heading').textContent = say('Auto sync', 'Đồng bộ tự động');
el('privacy').textContent = say(
  'Checks enabled sites about every 10 minutes and at reset, even with the dashboard closed. Antigravity may briefly show Usage in a corner. Leave it untouched to close automatically.',
  'Tự kiểm tra các trang đã bật khoảng 10 phút một lần và khi đặt lại, cả khi đóng bảng. Antigravity có thể hiện ở góc vài giây. Cửa sổ tự đóng nếu bạn không chọn nó.');
el('for').textContent = say('Sync this profile to', 'Đồng bộ hồ sơ này vào');
el('appProfile').textContent = say('App profile', 'Hồ sơ app');
const toggles = new Map();
const status = {
  login: say('Sign in', 'Cần đăng nhập'), paused: say('Paused', 'Tạm dừng'),
  plan: say('Check plan', 'Kiểm tra gói'), unreadable: say('Check Usage', 'Chưa đọc được'),
  offline: say('App offline', 'App mất kết nối'), error: say('Page unavailable', 'Lỗi tải trang'),
};
let enabled = [], busy = false, repaint, revision = 0;
const rpc = (action, selected) => chrome.runtime.sendMessage({ action, ids: selected });

async function paint() {
  const turn = ++revision;
  clearTimeout(repaint);
  const [config, live] = await Promise.all([
    chrome.storage.local.get(['enabled', 'destination', ...ids.map(id => 'status-' + id)]), rpc('status'),
  ]);
  if (!live || turn !== revision) return;
  enabled = ids.filter(id => Array.isArray(config.enabled) && config.enabled.includes(id));
  const profile = config.destination === 'profile';
  // A manual copy has always meant Web. Never attach it to the other profile.
  el('manual').hidden = profile;
  el('target').value = profile ? 'profile' : 'web';
  el('target').disabled = enabled.length > 0 || busy;
  el('targetHint').hidden = !profile && !enabled.length;
  el('targetHint').textContent = profile
    ? say('Select App profile in the app for this separate account. Disable all services here before changing destination.',
      'Chọn Hồ sơ app trong PixelPerch cho tài khoản riêng này. Tắt hết dịch vụ trước khi đổi đích.')
    : say('To change destination, turn off all services first.', 'Tắt hết dịch vụ trước khi đổi đích đồng bộ.');
  const missing = enabled.some(id => !live.active.includes(id));
  el('setup').textContent = live.conflict
    ? say('Another browser profile is already connected to this destination.',
      'Một hồ sơ trình duyệt khác đang dùng đích đồng bộ này.')
    : !enabled.length ? say('Enable the services you use and allow site access.', 'Bật dịch vụ bạn dùng và cấp quyền truy cập trang.')
    : missing ? say('To restore site access, turn the affected switch off and back on.',
      'Tắt rồi bật lại dịch vụ bị thiếu quyền để cấp lại quyền truy cập.')
    : say('In PixelPerch open AI quota → Web → a service → Connect and open guide.',
      'Mở Hạn mức AI → Web → một dịch vụ → Kết nối và mở hướng dẫn trong PixelPerch.');
  const full = enabled.length === ids.length;
  el('all').textContent = full ? say('Disable all', 'Tắt tất cả') : say('Enable all four', 'Bật cả 4');
  el('all').dataset.off = String(full);
  el('connection').dataset.ready = String(live.connected);
  el('connection').textContent = !enabled.length ? say('Off', 'Đã tắt')
    : live.connected ? say('● Connected', '● Đã kết nối') : say('Not connected', 'Chưa kết nối');
  el('setup').hidden = live.connected && !missing;
  const now = Math.floor(Date.now() / 1000);
  const cooling = live.connected && live.active.length && live.active.every(id => !due(config['status-' + id], true, now));
  const checking = live.pending.length > 0;
  el('sync').disabled = !enabled.length || busy || checking || cooling;
  el('sync').textContent = checking ? say('Checking…', 'Đang đồng bộ…')
    : cooling ? say('Just checked', 'Vừa kiểm tra') : say('Refresh now', 'Làm mới');
  el('all').disabled = busy;
  for (const [id, { toggle, state }] of toggles) {
    const on = enabled.includes(id), last = config['status-' + id];
    toggle.setAttribute('aria-checked', String(on));
    toggle.disabled = busy;
    const pending = live.pending.includes(id);
    state.dataset.state = on && live.connected && !pending ? last?.state || '' : '';
    state.textContent = !on ? say('Off', 'Tắt') : !live.active.includes(id) ? say('Site access', 'Cấp quyền')
      : !live.connected ? say('Waiting', 'Chờ kết nối')
      : pending ? say('Checking…', 'Đang đọc…') : !last ? say('Ready', 'Sẵn sàng')
      : last.state === 'ok' ? when(last)
      : status[last.state] || say('Ready', 'Sẵn sàng');
    const next = automaticAt(last, now);
    const showRetry = on && !pending && live.connected && live.active.includes(id) && last && next > now &&
      Number.isFinite(next) && last.state !== 'ok';
    const time = value => new Date(value * 1000).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit', hourCycle:'h23' });
    state.title = '';
    if (showRetry) {
      state.title = state.textContent;
      state.textContent = say('Retry ', 'Thử lại ') + time(next);
    } else if (on && live.connected && live.active.includes(id) && !pending && last) {
      state.title = last.state === 'plan'
        ? say('Usage redirected to the upgrade page. Check your account before retrying.',
          'Trang hạn mức chuyển đến trang nâng cấp. Kiểm tra tài khoản trước khi thử lại.')
        : last.state === 'ok' && next > now && Number.isFinite(next)
        ? say('Next background check ', 'Lần kiểm tra nền tiếp theo ') + time(next)
        : say('Open the service and check Usage, then try Refresh.', 'Mở dịch vụ và kiểm tra hạn mức, rồi thử Làm mới.');
    }
  }
  el('automatic').hidden = false;
  // Read local status only while the popup is visible. Never request another
  // website visit to update the progress text or the refresh cooldown.
  if (!document.hidden) repaint = setTimeout(paint, checking ? 1000 : cooling || !live.connected ? 3000 : 15000);
}

function when(last) {
  const now = Date.now();
  if (last.at * 1000 + 900000 <= now || last.reset * 1000 <= now) return say('Out of date','Dữ liệu cũ');
  const date = new Date((last.reset || last.at) * 1000);
  const today = date.toDateString() === new Date(now).toDateString();
  const stamp = date.toLocaleString(locale, {
    hour: '2-digit', minute: '2-digit', hourCycle:'h23', ...(!today && {day:'2-digit', month:'2-digit'})
  });
  return (last.reset ? say('Reset ', 'Đặt lại ') : say('Read ', 'Đã đọc ')) + stamp;
}

async function setEnabled(selected, on) {
  if (busy) return;
  busy = true;
  el('notice').hidden = true;
  const origins = selected.map(originFor);
  try {
    if (on && !await chrome.permissions.request({ origins })) return;
    if (!await rpc(on ? 'enable' : 'disable', selected)) throw Error();
    if (!on) await chrome.permissions.remove({ origins });
  } catch {
    el('notice').textContent = say('Check site permissions and retry.', 'Kiểm tra quyền truy cập trang rồi thử lại.');
    el('notice').hidden = false;
  } finally { busy = false; await paint(); }
}
for (const [i, id] of ids.entries()) {
  const row = document.createElement('div'), link = document.createElement('a');
  const state = document.createElement('small'), toggle = document.createElement('button');
  row.className = 'service';
  row.style.setProperty('--dot', ['#099376', '#cf5f38', '#6961dd', '#1975c5'][i]);
  link.textContent = sites[id].name;
  link.href = sites[id].urls[0];
  link.target = '_blank';
  link.rel = 'noopener noreferrer';
  link.title = say('Open usage in a new tab', 'Mở trang hạn mức trong tab mới');
  toggle.type = 'button';
  toggle.setAttribute('role', 'switch');
  toggle.setAttribute('aria-label', sites[id].name);
  toggle.addEventListener('click', () => setEnabled([id], !enabled.includes(id)));
  toggles.set(id, { toggle, state });
  row.append(link, state, toggle);
  el('providers').append(row);
}
el('all').addEventListener('click', () => setEnabled(ids, enabled.length !== ids.length));
el('target').addEventListener('change', async () => {
  busy = true;
  try {
    await chrome.runtime.sendMessage({ action: 'destination', target: el('target').value });
  } finally { busy = false; await paint(); }
});
el('sync').addEventListener('click', async () => {
  el('sync').disabled = true;
  await rpc('refresh', enabled);
  await paint();
});
// Automatic sync never needs to inspect the user's active tab. Delay the
// optional one-off preview until they explicitly open the manual section.
let reviewed = false;
el('manual').addEventListener('toggle', () => {
  if (reviewed || el('manual').hidden || !el('manual').open) return;
  reviewed = true;
  preview().catch(() => {
    message.textContent = empty;
    send.hidden = true;
    copy.hidden = true;
  });
});
if (chrome.storage?.local) {
  // Opening the extension is a single request for due readings. No need to
  // press Refresh. Repaints and the optional manual preview are independent.
  void rpc('open').then(paint, paint);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) clearTimeout(repaint);
    else void paint();
  });
} else el('manual').open = true;
