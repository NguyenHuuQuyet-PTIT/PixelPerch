//! The toolbar click previews a reading. Only the second click sends it.
import { usagePage, readUsage } from './read.mjs';

const vi = chrome.i18n.getUILanguage().startsWith('vi');
const say = (en, vn) => vi ? vn : en;
const locale = vi ? 'vi' : 'en';
document.documentElement.lang = locale;
const source = document.querySelector('#source');
const message = document.querySelector('#message');
const list = document.querySelector('#limits');
const send = document.querySelector('#send');
const copy = document.querySelector('#copy');
const names = { codex: 'ChatGPT · Codex', claude: 'Claude', antigravity: 'Antigravity', gemini: 'Gemini Apps', grok: 'Grok' };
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
      : page.provider === 'grok'
        ? say('In Grok, open Settings → Usage and check the weekly plan total.',
          'Trong Grok, mở Cài đặt → Mức sử dụng và kiểm tra tổng hạn mức tuần.')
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
      message.textContent = say('No connection. Use Copy, then Paste in the Web tab.',
        'Chưa kết nối. Bấm Sao chép, sau đó chọn Dán trong tab Web.');
    } finally {
      send.hidden = true;
    }
  }, { once: true });
}

preview().catch(() => {
  message.textContent = empty;
  send.hidden = true;
  copy.hidden = true;
});
