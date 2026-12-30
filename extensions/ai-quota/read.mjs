//! Match dedicated settings routes before requesting access to the active tab.
export function usagePage(address) {
  if (!URL.canParse(address)) return null;
  const { origin, pathname, username, password, protocol, hash } = new URL(address);
  if (protocol !== 'https:' || username || password) return null;
  let provider;
  if (origin === 'https://claude.ai' && /^\/settings\/usage\/?$/.test(pathname)) provider = 'claude';
  if (origin === 'https://chatgpt.com'
    && (/^\/(?:codex\/(?:cloud\/)?)?settings\/usage\/?$/.test(pathname)
      || /^\/codex\/cloud\/settings\/analytics\/?$/.test(pathname) && /^#usage$/i.test(hash)
      || pathname === '/' && /^#settings\/usage\/?$/i.test(hash))) provider = 'codex';
  if (origin === 'https://grok.com' && /^\/(?:(?:settings|dashboard)\/usage\/?)?$/.test(pathname)) provider = 'grok';
  // Web settings may be a dialog at the workspace root. Never read the workspace.
  if (origin === 'https://antigravity.google.com' && /^\/(?:u\/\d+\/)?(?:settings(?:\/usage)?\/?)?$/.test(pathname)) {
    provider = 'antigravity';
  }
  // Gemini Apps is its own allowance. Exclude /app/<conversation> and shares.
  if (origin === 'https://gemini.google.com'
      && /^\/(?:u\/\d+\/)?(?:app|usage|(?:app\/)?settings(?:\/usage(?:-limits)?)?)\/?$/.test(pathname)) {
    provider = 'gemini';
  }
  return provider ? { provider, origin, pathname } : null;
}

// Chrome serializes this function into the main frame's isolated world. Keep
// helpers local. Only the small typed result may leave the page.
export function readUsage({ provider, origin, pathname }, now = Math.floor(Date.now() / 1000)) {
  if (location.origin !== origin || location.pathname !== pathname || location.username || location.password) return null;
  if (/\/analytics\/?$/.test(pathname) && !/^#usage$/i.test(location.hash)) return null;
  const visible = el => el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
  const clean = s => s.normalize('NFC').toLowerCase().replace(/[‐‑‒–—]/g, '-').replace(/\s+/g, ' ').trim();
  const agy = provider === 'antigravity';
  const gemini = provider === 'gemini';
  const grok = provider === 'grok';
  const grokDashboard = grok && /^\/dashboard\/usage\/?$/.test(pathname);
  const gptDialog = provider === 'codex' && pathname === '/';
  if (gptDialog && !/^#settings\/usage\/?$/i.test(location.hash)) return null;
  const dedicated = (gemini || grok || agy) && /\/usage(?:-limits)?\/?$/.test(pathname);
  const selector = agy || gemini || grok || gptDialog
    ? 'dialog[open], [role="dialog"], [role="tabpanel"]' + (dedicated ? ', main, [role="main"], usage-limits' : '')
    : 'main, [role="main"], [role="tabpanel"], [role="dialog"], [data-testid="usage-dashboard"]';
  const scopes = [...document.querySelectorAll(selector)].filter(el => {
    if (!visible(el) || el.querySelector('[role="log"], [data-message-id], [contenteditable="true"], input[type="password"], textarea, [data-testid="conversation-turn"], user-query, model-response, [data-conversation-id]')) return false;
    if (!agy && !gemini && !grok && !gptDialog) return true;
    if (gemini && el.querySelector('user-query, model-response, chat-history, [data-conversation-id], nav, [role="navigation"], input[type="password"]')) return false;
    const title = grok || gptDialog
      ? /^(?:usage|usage limits?|plan usage(?: limits?)?|weekly (?:super)?grok(?: [\w-]+)? limit|mức sử dụng|hạn mức sử dụng|mức dùng|giới hạn sử dụng)$/
      : gemini
      ? /^(?:usage limits?|hạn mức sử dụng|giới hạn sử dụng)$/
      : /^(?:usage|models & usage|model quotas?|usage limits?|mức sử dụng|hạn mức sử dụng|hạn mức mô hình)$/;
    const hasTitle = s => title.test(s) || grokDashboard && /^(?:usage and limits|weekly usage|weekly pool|included weekly usage)$/.test(s);
    if (hasTitle(clean(el.getAttribute?.('aria-label') || ''))) return true;
    const names = el.querySelectorAll('h1,h2,h3,h4,[role="heading"],[role="tab"][aria-selected="true"]');
    return [...names].some(node => visible(node) && hasTitle(clean(node.innerText)));
  });
  // Keep the narrowest panel when the same area is wrapped more than once.
  const panels = scopes.filter(el => !scopes.some(other => el !== other && el.contains(other)));
  if (panels.length !== 1) return null;
  const text = panels[0].innerText;
  if (!text || text.length > 32768) return null;
  const lines = text.split(/\r?\n/).map(clean).filter(Boolean);
  // Accessible text is useful when the rendered meter is only a coloured
  // bar. Require its exact period heading in this panel and an explicit
  // direction. aria-valuenow and a CSS width alone are ambiguous.
  const bars = panels[0].querySelectorAll('[role="progressbar"][aria-valuetext],progress[aria-valuetext],meter[aria-valuetext]');
  if (bars.length > 32) return null;
  const labelled = new Map();
  for (const bar of bars) {
    if (!visible(bar)) continue;
    const key = clean(bar.getAttribute?.('aria-label') || '');
    const value = clean(bar.getAttribute?.('aria-valuetext') || '');
    if (!key || key.length > 80 || value.length > 80 || remaining(value) === null) continue;
    if (labelled.has(key) && labelled.get(key) !== remaining(value)) return null;
    labelled.set(key, remaining(value));
  }
  // Only the total next to the weekly plan heading is meaningful here.
  // Never sum Chat, Build, Voice, API or Imagine, or include credit balances.
  if (grok) {
    const plan = /^(?:weekly (?:super)?grok(?: (?:heavy|lite|pro))? limit|(?:hạn mức|giới hạn) (?:super)?grok (?:hàng|hằng) tuần)$/;
    const weekly = title => plan.test(title) || grokDashboard &&
      /^(?:weekly usage(?: limit)?|weekly pool|included weekly usage|hạn mức (?:hàng|hằng) tuần|mức sử dụng (?:hàng|hằng) tuần)$/.test(title);
    const titles = lines.map((line, i) => weekly(heading(line)) ? i : -1).filter(i => i !== -1);
    if (titles.length !== 1) return null;
    const i = titles[0];
    const inline = lines[i].slice(heading(lines[i]).length).replace(/^[ :·]+/, '');
    let j = i + 1;
    const accessible = labelled.get(heading(lines[i]));
    let reading = inline || lines[j++] || '';
    if (/^\d+(?:[.,]\d+)?\s*%$/.test(reading) && lines[j]) reading += ' ' + lines[j++];
    const [value, when] = reading.split(/\s+(?=resets?\b|đặt lại |làm mới )/, 2);
    let left = remaining(value.replace(/\s+(?:of total|tổng hạn mức|trên tổng số)$/, ' used'));
    if (accessible !== undefined) {
      if (left !== null && left !== accessible) return null;
      if (left === null && !inline && (!reading || /^resets?\b|^đặt lại |^làm mới /.test(reading))) {
        left = accessible;
        j--;
      }
    }
    if (left === null || /^\d+(?:[.,]\d+)?\s*%/.test(lines[j] || '')) return null;
    const limit = { minutes: 10080, left, label: '' };
    const reset = resetTime(when || lines[j] || '', 10080);
    if (reset) limit.reset = reset;
    return { provider, limits: [limit] };
  }
  if (!grok) {
    // A separate credit balance can appear below the subscription limits.
    const credits = lines.findIndex(line => /^(?:extra usage\b|code review\b|(?:mobile |ai |usage )?credits?\b|(?:điểm )?tín dụng(?: ai)?(?:\s|$)|điểm ai(?:\s|$))/.test(line));
    if (credits >= 0) lines.length = credits;
  }
  // Gemini sometimes calls the 5-hour bucket "Current usage". Only accept
  // that shorthand in its Usage Limits panel alongside the weekly limit
  // or a visible description of the five-hour window.
  const currentUsage = gemini && lines.some(line =>
    /^(?:weekly (?:usage )?limits?|(?:hạn mức|giới hạn) (?:sử dụng )?(?:hàng|hằng) tuần)$/.test(heading(line))
    || /(?:^|\s)5[ -]?(?:hours?\b|giờ(?:\s|$))/.test(line));
  const groups = new Map([
    ['gemini', 'Gemini'], ['gemini models', 'Gemini'], ['gemini pro', 'Gemini Pro'], ['gemini flash', 'Gemini Flash'],
    ['claude', 'Claude'], ['gpt', 'GPT'], ['claude and gpt models', 'Claude/GPT'],
    ['claude + gpt', 'Claude/GPT'], ['claude/gpt', 'Claude/GPT'], ['claude & gpt', 'Claude/GPT'], ['claude và gpt', 'Claude/GPT'],
  ]);
  function windowMinutes(title) {
    if (provider === 'claude' && /^(?:current session|phiên hiện tại)$/.test(title)) return 300;
    if (currentUsage && /^(?:current usage|mức sử dụng hiện tại|lượng sử dụng hiện tại|mức dùng hiện tại)$/.test(title)) return 300;
    if (/^(?:5[ -]?(?:h|hours?)(?: usage)?(?: limits?| quotas?| window)?|(?:hạn mức |giới hạn )?(?:sử dụng )?(?:trong )?5 giờ)$/.test(title)) return 300;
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
      label = agy ? groups.get(line) || '' : '';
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
    // A label alone cannot identify the model group for Antigravity.
    const accessible = agy ? undefined : labelled.get(title);
    if (accessible !== undefined) {
      if (left !== null && accessible !== left) return null;
      left = accessible;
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
  if (agy && rows.some(r => !r.label)) return null;
  return { provider, limits: rows };
}
