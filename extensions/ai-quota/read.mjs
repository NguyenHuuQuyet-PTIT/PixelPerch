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
  // Web settings may be a dialog at the workspace root. Never read the workspace.
  if (origin === 'https://antigravity.google.com' && /^\/(?:u\/\d+\/)?(?:(?:remote|settings(?:\/usage)?)\/?)?$/.test(pathname)) {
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
  const remote = agy && /\/remote\/?$/.test(pathname);
  const gemini = provider === 'gemini';
  const gptDialog = provider === 'codex' && pathname === '/';
  if (gptDialog && !/^#settings\/usage\/?$/i.test(location.hash)) return null;
  const dedicated = (gemini || agy) && /\/usage(?:-limits)?\/?$/.test(pathname);
  const selector = remote ? 'dialog[open], [role="dialog"]' : agy || gemini || gptDialog
    ? 'dialog[open], [role="dialog"], [role="tabpanel"]' + (dedicated ? ', main, [role="main"], usage-limits' : '')
        + (gemini && dedicated ? ', main section, [role="main"] section' : '')
    : 'main, [role="main"], [role="tabpanel"], [role="dialog"], [data-testid="usage-dashboard"]';
  const scopes = [...document.querySelectorAll(selector)].filter(el => {
    if (!visible(el) || el.querySelector('[role="log"], [data-message-id], [contenteditable="true"], input[type="password"], textarea, [data-testid="conversation-turn"], user-query, model-response, [data-conversation-id]')) return false;
    if (!agy && !gemini && !gptDialog) return true;
    if (remote) {
      // The Remote app can label its Settings dialog via aria-labelledby.
      // On that route require both the Usage heading and a model section.
      const params = new URL(location.href).searchParams;
      const direct = params.get('settingsOpen') === 'true' && params.get('settingsScreen') === 'Usage';
      if (params.has('settingsScreen') && !direct) return false;
      const name = clean(el.getAttribute('aria-label') || '');
      if (name !== 'settings' && (name || !direct)) return false;
      const headings = [...el.querySelectorAll('h1,h2,h3,h4,h5,h6,[role="heading"]')].filter(visible).map(h => clean(h.innerText));
      return headings.some(h => /^(?:usage|usage refresh quota and credits data)$/.test(h)) &&
        headings.some(h => /^(?:model quota|gemini models|claude and gpt models)$/.test(h));
    }
    if (gemini && el.querySelector('user-query, model-response, chat-history, [data-conversation-id], nav, [role="navigation"], input[type="password"]')) return false;
    const title = gptDialog
      ? /^(?:usage|usage limits?|plan usage(?: limits?)?|mức sử dụng|hạn mức sử dụng|mức dùng|giới hạn sử dụng)$/
      : gemini
      ? /^(?:usage limits?|hạn mức sử dụng|giới hạn sử dụng)$/
      : /^(?:usage|models & usage|model quotas?|usage limits?|mức sử dụng|hạn mức sử dụng|hạn mức mô hình)$/;
    if (title.test(clean(el.getAttribute?.('aria-label') || ''))) return true;
    const names = el.querySelectorAll('h1,h2,h3,h4,[role="heading"],[role="tab"][aria-selected="true"]');
    return [...names].some(node => visible(node) && title.test(clean(node.innerText)));
  });
  // Keep the narrowest panel when the same area is wrapped more than once.
  const panels = scopes.filter(el => !scopes.some(other => el !== other && el.contains(other)));
  if (panels.length !== 1) return null;
  const text = panels[0].innerText;
  if (!text || text.length > 32768) return null;
  const resetLabel = /^(?:next reset|resets?|(?:sẽ )?(?:đặt lại|làm mới)|lần đặt lại tiếp theo)(?=$|[: ])/;
  // Some dashboards put the countdown on the same line as the percentage.
  // Keep it with that row even when the percentage is also in the heading.
  const lines = [];
  for (const source of text.split(/\r?\n/)) {
    const line = clean(source);
    if (!line) continue;
    if (remote) {
      // Chromium may combine the label and value in one line (flex rows).
      const row = /^((?:weekly|5-hour) limit remaining)\s+(\d{1,3}(?:[.,]\d{1,2})?\s*%)$/.exec(line);
      if (row) {
        lines.push(row[1], row[2]);
        continue;
      }
    }
    const split = line.length <= 512 && !resetLabel.test(line) && line.match(/^(.+?)[ ,·•]+((?:next reset|resets?|(?:sẽ )?(?:đặt lại|làm mới)|lần đặt lại tiếp theo)[: ].*)$/);
    if (split) lines.push(split[1], split[2]);
    else lines.push(line);
  }
  if (lines.length > 512) return null;
  // Only use <time> when it corresponds to a uniquely matching, visible
  // reset label. A timestamp elsewhere in the panel is not a reset.
  const times = new Map();
  const tags = panels[0].querySelectorAll('time[datetime]');
  if (tags.length <= 32) {
    for (const tag of tags) {
      if (!visible(tag)) continue;
      const key = clean(tag.innerText || '');
      const date = clean(tag.getAttribute?.('datetime') || '');
      if (!key || !date || key.length > 120 || date.length > 48 || lines.filter(s => s.includes(key)).length !== 1) continue;
      times.set(key, times.has(key) ? null : date);
    }
  }
  // Both DOM and native accessibility labels sometimes put the duration
  // on the following line. Only consume a standalone, valid time.
  for (let i = 1; i < lines.length; i++) {
    const prefix = lines[i - 1], value = lines[i];
    if (!resetLabel.test(prefix) || !/^:? *(?:in|at|on|sau|vào lúc|lúc|vào)?$/.test(prefix.replace(resetLabel, '')) ||
        /%/.test(value) || resetLabel.test(value) || value.length > 120) continue;
    const combined = prefix + ' ' + value;
    if (resetTime(combined, 10080) !== undefined) lines.splice(i - 1, 2, combined);
  }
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
  // A separate credit balance can appear below the subscription limits.
  const credits = lines.findIndex(line => /^(?:extra usage\b|code review\b|(?:mobile |ai |usage )?credits?\b|(?:điểm )?tín dụng(?: ai)?(?:\s|$)|điểm ai(?:\s|$))/.test(line));
  if (credits >= 0) lines.length = credits;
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
    return line.split(/ *[:·•] *| (?=(?:\d+(?:[.,]\d+)?\s*%|còn lại |đã dùng |đã sử dụng |left |remaining |used ))/u, 1)[0];
  }
  function remaining(value) {
    const match = value.match(/^(?:(đã dùng|đã sử dụng|còn lại|còn|used|remaining|left)\s*:?\s*)?(\d{1,3}(?:[.,]\d{1,2})?)\s*%\s*(used|left|remaining|đã dùng|đã sử dụng|còn lại)?$/);
    if (!match || Boolean(match[1]) === Boolean(match[3])) return null;
    const amount = Number(match[2].replace(',', '.'));
    if (amount > 100) return null;
    return /^(?:used|đã dùng|đã sử dụng)$/.test(match[1] || match[3])
      ? Math.round((100 - amount) * 100) / 100 : amount;
  }
  function absolute(value, vietnamese) {
    // Avoid Date.parse's local-time fallback, locale-dependent date order,
    // and automatic rollover of impossible dates such as 31 February.
    value = value.replace(/ \(((?:utc|gmt)[^()]*)\)$/, ' $1');
    const zone = value.match(/(?:z|(?:utc|gmt)(?: *([+-])(\d{1,2})(?::?(\d\d))?)?|([+-])(\d\d):?(\d\d))$/);
    if (!zone) return;
    const hours = Number(zone[2] || zone[5] || 0), mins = Number(zone[3] || zone[6] || 0);
    if (mins >= 60 || hours > 14 || hours === 14 && mins) return;
    const offset = ((zone[1] || zone[4]) === '-' ? -1 : 1) * (hours * 60 + mins);
    const body = value.slice(0, zone.index).trim();
    let year, month, day, clock;
    const iso = body.match(/^(\d{4})-(\d\d)-(\d\d)[t ](.+)$/);
    const vi = vietnamese && body.match(/^(?:ngày )?(\d{1,2})\/(\d{1,2})\/(\d{4}),? (?:lúc )?(.+)$/);
    const reverse = vietnamese && body.match(/^(.+?) (?:ngày )?(\d{1,2})\/(\d{1,2})\/(\d{4})$/);
    const en = body.match(/^([a-z]{3,9}) (\d{1,2}),? (\d{4}),? (?:at )?(.+)$/);
    const dayFirst = body.match(/^(\d{1,2}) ([a-z]{3,9}) (\d{4}),? (?:at )?(.+)$/);
    const relative = body.match(/^(today|tomorrow|hôm nay|ngày mai) (?:at |lúc )?(.+)$/);
    if (iso) [, year, month, day, clock] = iso;
    else if (vi) [, day, month, year, clock] = vi;
    else if (reverse) [, clock, day, month, year] = reverse;
    else if (relative) {
      // Calculate the displayed date in the provider's explicit offset.
      // Never substitute the computer's local date for an unzoned clock.
      const nextDay = /^(?:tomorrow|ngày mai)$/.test(relative[1]);
      const local = new Date((now + offset * 60 + (nextDay ? 86400 : 0)) * 1000);
      year = local.getUTCFullYear();
      month = local.getUTCMonth() + 1;
      day = local.getUTCDate();
      clock = relative[2];
    } else if (en || dayFirst) {
      let monthName;
      if (en) [, monthName, day, year, clock] = en;
      else [, day, monthName, year, clock] = dayFirst;
      const names = 'january february march april may june july august september october november december'.split(' ');
      month = names.findIndex(name => name === monthName || name.slice(0, 3) === monthName) + 1;
    } else return;
    const time = clock.match(/^(\d{1,2}):(\d\d)(?::(\d\d)(?:\.\d{1,9})?)?(?: ?(am|pm))?$/);
    if (!time || Number(year) < 1970 || !Number(month) || Number(month) > 12 || Number(time[2]) > 59 || Number(time[3]) > 59) return;
    let hour = Number(time[1]);
    if (time[4]) {
      if (hour < 1 || hour > 12) return;
      hour = hour % 12 + (time[4] === 'pm' ? 12 : 0);
    } else if (hour > 23) return;
    const date = Date.UTC(Number(year), month - 1, Number(day), hour, Number(time[2]), Number(time[3] || 0));
    if (new Date(date).getUTCDate() !== Number(day)) return;
    return date / 1000 - offset * 60;
  }
  function resetTime(line, minutes) {
    if (!resetLabel.test(line) || line.length > 160 || line.includes('%')) return;
    const body = line.replace(resetLabel, '').replace(/^:? *(?:(?:at|on|vào lúc|lúc|vào) )?/, '');
    // A passed reset and an unknown date are distinct. Never refresh a
    // percentage from an expired period by stripping its deadline.
    // Tolerate a small server clock offset for an absolute timestamp.
    // Never shift the reported instant or extend an expired reading.
    const bounded = epoch => Number.isSafeInteger(epoch) && epoch <= now + minutes * 60 + 15 ? epoch : undefined;
    const durationText = body.replace(/^(?:in|sau) /, '');
    const key = [line, body, durationText].find(value => times.has(value));
    const precise = key && bounded(absolute(times.get(key) || '', false));
    if (precise <= now) return precise;
    // Gemini's dedicated Vietnamese panel renders local clock labels without
    // a year or offset. Only accept the occurrence within this very window.
    if (gemini && dedicated && /^đặt lại /.test(line) && !precise) {
      const local = minutes === 300 ? /^đặt lại lúc (\d{1,2}):([0-5]\d)$/.exec(line)
        : /^đặt lại vào (\d{1,2}) thg (\d{1,2}) lúc (\d{1,2}):([0-5]\d)$/.exec(line);
      if (local) {
        const hour = +local.at(-2), minute = +local.at(-1);
        const ref = new Date(now * 1000);
        for (let offset = 0; offset <= (minutes === 300 ? 1 : 7); offset++) {
          const date = new Date(ref.getFullYear(), ref.getMonth(), ref.getDate() + offset, hour, minute);
          if (date.getHours() !== hour || date.getMinutes() !== minute || date.getTime() / 1000 < now - 59) continue;
          if (minutes !== 300 && (date.getDate() !== +local[1] || date.getMonth() + 1 !== +local[2])) continue;
          return bounded(date.getTime() / 1000);
        }
        return;
      }
    }
    if (/^(?:in|sau) /.test(body)) {
      function countdown(seconds, resolution) {
        if (!seconds) return now;
        // A rounded countdown and a visible <time> must agree to within
        // the displayed unit. Only the timestamp carries exact seconds.
        if (precise && Math.abs(now + seconds - precise) >= resolution) return;
        return precise ?? (seconds <= minutes * 60 ? now + seconds : undefined);
      }
      const duration = durationText.replace(/, | (?:and|và) /g, ' ');
      const clock = duration.match(/^(\d{1,3}):([0-5]\d):([0-5]\d)$/);
      if (clock) return countdown(Number(clock[1]) * 3600 + Number(clock[2]) * 60 + Number(clock[3]), 1);
      const match = duration.match(/^(?:(\d+) ?(?:days?|d|ngày) *)?(?:(\d+) ?(?:hours?|hrs?|h|giờ) *)?(?:(\d+) ?(?:minutes?|mins?|m|phút) *)?(?:(\d+) ?(?:seconds?|secs?|s|giây))?$/);
      if (!match || !duration) return precise;
      const [days, h, m, s] = match.slice(1).map(n => Number(n || 0));
      if (match[1] && h > 23 || match[2] && m > 59 || match[3] && s > 59) return;
      const seconds = days * 86400 + h * 3600 + m * 60 + s;
      if (seconds && !match[3] && !match[4]) return precise;
      return countdown(seconds, match[4] ? 1 : 60);
    }
    const stamp = absolute(body, !/^(?:next reset|reset)/.test(line));
    // A minute-only human label can refer to an exact second within it.
    if (precise && stamp && Math.floor(stamp / 60) === Math.floor(precise / 60)
        && !/\d:\d\d:\d\d/.test(body)) return precise;
    if (stamp <= now) return stamp;
    if (stamp && precise && stamp !== precise) return;
    if (precise) return precise;
    return bounded(stamp);
  }
  const limits = new Map();
  const expired = new Set();
  let label = '';
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (remote && label && /^(?:weekly|5-hour) limit remaining$/.test(line)) {
      const value = /^(\d{1,3}(?:[.,]\d{1,2})?)\s*%$/.exec(lines[i+1] || '');
      if (!value || lines[i+2]?.includes('%')) return null;
      lines[i] = line.startsWith('weekly') ? 'weekly limit' : '5-hour limit';
      lines[i+1] += ' remaining';
    }
    const title = heading(lines[i]);
    const minutes = windowMinutes(title);
    if (!minutes) {
      label = agy ? groups.get(line) || '' : '';
      continue;
    }
    let left = null, reset;
    const inline = lines[i].slice(title.length).replace(/^[ :·•]+/, '');
    if (inline) {
      left = remaining(inline);
      if (left === null) return null;
    }
    const end = Math.min(lines.length, i + 7);
    for (let k = i + 1; k < end; k++) {
      const next = lines[k];
      if (gemini && dedicated && k === i + 1 && next === 'info') {
        i = k;
        continue;
      }
      if (provider === 'claude' && /^(?:all models|tất cả (?:các )?mô hình)$/.test(next)) {
        i = k;
        continue;
      }
      if (resetLabel.test(next)) {
        if (next.includes('%')) return null;
        const found = resetTime(next, minutes);
        if (found <= now) reset = found;
        else if (reset === undefined || reset > now) {
          if (reset && found && found !== reset) return null;
          reset = found ?? reset;
        }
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
    const key = label + ':' + minutes;
    if (reset <= now) {
      expired.add(key);
      limits.delete(key);
    }
    if (left === null || expired.has(key)) continue;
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
