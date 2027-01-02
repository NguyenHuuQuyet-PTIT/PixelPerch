// An extension page gives Chromium's native host a real parent window.
// The worker checks ownership again before navigating to the fixed Usage URL.
import { deliver } from './sync.mjs';

if (chrome.i18n.getUILanguage().startsWith('vi')) {
  document.documentElement.lang = 'vi';
  document.querySelector('p').textContent = 'Đang đọc hạn mức. Cửa sổ sẽ tự đóng.';
}
const own = await chrome.tabs.getCurrent();
let placement;
chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  if (sender.id !== chrome.runtime.id || sender.tab || msg?.action !== 'placeUsage' ||
      !Number.isInteger(own?.id) || msg.tab !== own.id || document.hasFocus()) return;
  placement ??= deliver(chrome, { antigravityWindow: 'place' }).then(result => result?.ok === true);
  placement.then(reply);
  return true;
});
