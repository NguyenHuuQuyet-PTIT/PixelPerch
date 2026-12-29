//! Match dedicated settings routes before requesting access to the active tab.
export function usagePage(address) {
  if (!URL.canParse(address)) return null;
  const { origin, pathname, username, password, protocol } = new URL(address);
  if (protocol !== 'https:' || username || password) return null;
  let provider;
  if (origin === 'https://claude.ai' && /^\/settings\/usage\/?$/.test(pathname)) provider = 'claude';
  if (origin === 'https://chatgpt.com' && /^\/codex\/settings\/usage\/?$/.test(pathname)) provider = 'codex';
  // Web settings may be a dialog at the workspace root. Never read the workspace.
  if (origin === 'https://antigravity.google.com' && /^\/(?:u\/\d+\/)?(?:settings(?:\/usage)?\/?)?$/.test(pathname)) {
    provider = 'antigravity';
  }
  return provider ? { provider, origin, pathname } : null;
}

// Chrome serializes this function into the main frame's isolated world. Keep
// helpers local. Only the small typed result may leave the page.
export function readUsage({ provider, origin, pathname }, now = Math.floor(Date.now() / 1000)) {
  if (location.origin !== origin || location.pathname !== pathname) return null;
  const visible = el => el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
  const clean = s => s.normalize('NFC').toLowerCase().replace(/[‐‑‒–—]/g, '-').replace(/\s+/g, ' ').trim();
  const google = provider === 'antigravity';
  const selector = google
    ? 'dialog[open], [role="dialog"], [role="tabpanel"]'
    : 'main, [role="main"], [role="tabpanel"], [role="dialog"], [data-testid="usage-dashboard"]';
  const scopes = [...document.querySelectorAll(selector)].filter(el => {
    if (!visible(el) || el.querySelector('[role="log"], [data-message-id], [contenteditable="true"]')) return false;
    if (!google) return true;
    const names = el.querySelectorAll('h1,h2,h3,h4,[role="heading"],[role="tab"][aria-selected="true"]');
    return [...names].some(node => visible(node) &&
      /^(?:usage|models & usage|model quotas?|usage limits?|mức sử dụng|hạn mức sử dụng|hạn mức mô hình)$/.test(clean(node.innerText)));
  });
  // Keep the narrowest panel when the same area is wrapped more than once.
  const panels = scopes.filter(el => !scopes.some(other => el !== other && el.contains(other)));
  if (panels.length !== 1) return null;
  const text = panels[0].innerText;
  if (!text || text.length > 32768) return null;
  const lines = text.split(/\r?\n/).map(clean).filter(Boolean);
  const groups = new Map([
    ['gemini', 'Gemini'], ['gemini models', 'Gemini'], ['gemini pro', 'Gemini Pro'], ['gemini flash', 'Gemini Flash'],
    ['claude', 'Claude'], ['gpt', 'GPT'], ['claude and gpt models', 'Claude/GPT'],
    ['claude + gpt', 'Claude/GPT'], ['claude & gpt', 'Claude/GPT'], ['claude và gpt', 'Claude/GPT'],
  ]);
  function windowMinutes(title) {
    if (provider === 'claude' && /^(?:current session|phiên hiện tại)$/.test(title)) return 300;
    if (/^(?:5[ -]?(?:h|hours?)(?: usage)?(?: limits?| quotas?)?|(?:hạn mức |giới hạn )?(?:sử dụng )?(?:trong )?5 giờ)$/.test(title)) return 300;
    if (/^(?:(?:weekly|7[ -]?days?)(?: usage)?(?: limits?| quotas?)?|(?:hạn mức |giới hạn )?(?:sử dụng )?(?:hàng tuần|hằng tuần|tuần|7 ngày))$/.test(title)) return 10080;
    return null;
  }
  function heading(line) {
    return line.split(/ *[:·] *| (?=(?:\d+(?:[.,]\d+)?\s*%|còn lại |đã dùng |đã sử dụng |left |remaining |used ))/u, 1)[0];
  }
  function remaining(value) {
    const match = value.match(/^(?:(đã dùng|đã sử dụng|còn lại|còn|used|remaining|left)\s*:?\s*)?(\d{1,3}(?:[.,]\d{1,2})?)\s*%\s*(used|left|remaining|đã dùng|đã sử dụng|còn lại)?$/);
    if (!match || Boolean(match[1]) === Boolean(match[3])) return null;
    const amount = Number(match[2].replace(',', '.'));
    if (amount > 100) return null;
    return /^(?:used|đã dùng|đã sử dụng)$/.test(match[1] || match[3])
      ? Math.round((100 - amount) * 100) / 100 : amount;
  }
  function resetTime(line, minutes) {
    // No calendar or timezone guesses. Accept only an explicit countdown.
    const match = line.match(/^(?:resets? in|đặt lại sau|làm mới sau) (?:(\d+) ?(?:days?|d|ngày) *)?(?:(\d+) ?(?:hours?|hrs?|h|giờ) *)?(?:(\d+) ?(?:minutes?|mins?|m|phút))?$/);
    if (!match || !match[3]) return undefined;
    if (match[1] && Number(match[2]) > 23 || match[2] && Number(match[3]) > 59) return undefined;
    const delta = Number(match[1] || 0) * 1440 + Number(match[2] || 0) * 60 + Number(match[3]);
    return delta > 0 && delta <= minutes ? now + delta * 60 : undefined;
  }
  const limits = new Map();
  let label = '';
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const title = heading(line);
    const minutes = windowMinutes(title);
    if (!minutes) {
      label = google ? groups.get(line) || '' : '';
      continue;
    }
    let left = null, reset;
    const inline = line.slice(title.length).replace(/^[ :·]+/, '');
    if (inline) {
      left = remaining(inline);
      if (left === null) return null;
    }
    const end = Math.min(lines.length, i + 7);
    for (let k = i + 1; k < end; k++) {
      const next = lines[k];
      if (provider === 'claude' && /^(?:all models|tất cả (?:các )?mô hình)$/.test(next)) {
        i = k;
        continue;
      }
      if (/^(?:resets?\b|đặt lại |làm mới )/.test(next)) {
        const found = resetTime(next, minutes);
        if (reset && found && found !== reset) return null;
        reset = found || reset;
        i = k;
        continue;
      }
      if (windowMinutes(heading(next)) || !next.includes('%') && !/^(?:used|remaining|left|còn lại|đã dùng|đã sử dụng)$/.test(next)) break;
      let value = remaining(next);
      if (value === null && k + 1 < lines.length) {
        value = remaining(next + ' ' + lines[k + 1]);
        if (value !== null) k++;
      }
      if (value === null || left !== null && value !== left) return null;
      left = value;
      i = k;
    }
    if (left === null) continue;
    const key = label + ':' + minutes;
    const previous = limits.get(key);
    if (previous && (previous.left !== left || previous.reset && reset && previous.reset !== reset)) return null;
    const limit = { minutes, left, label };
    if (reset || previous?.reset) limit.reset = reset || previous.reset;
    limits.set(key, limit);
  }
  const rows = [...limits.values()];
  if (!rows.length || rows.length > 8) return null;
  if (google && rows.some(r => r.label) && rows.some(r => !r.label)) return null;
  return { provider, limits: rows };
}
