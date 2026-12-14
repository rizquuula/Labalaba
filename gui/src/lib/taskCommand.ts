// This is an editor for an argv array, not a shell. Only double quotes group
// words. Backslashes are literal unless they immediately precede a quote.
export function parseArguments(text: string): string[] {
  const args: string[] = [];
  let word = '';
  let quoted = false;
  let started = false;

  let slashes = 0;
  for (const char of text) {
    if (char === '\\') {
      slashes++;
      started = true;
      continue;
    }
    if (char === '"') {
      word += '\\'.repeat(Math.floor(slashes / 2));
      if (slashes % 2) word += '"';
      else quoted = !quoted;
      started = true;
    } else {
      word += '\\'.repeat(slashes);
      if (!quoted && /\s/.test(char)) {
        if (started) args.push(word);
        word = '';
        started = false;
      } else {
        word += char;
        started = true;
      }
    }
    slashes = 0;
  }
  word += '\\'.repeat(slashes);
  if (quoted) throw new Error('Close the double quote in Arguments.');
  if (started) args.push(word);
  return args;
}

export function formatArguments(args: string[]): string {
  return args.map(arg => {
    if (arg && !/[\s"]/.test(arg)) return arg;
    // Double backslashes before a literal quote or the closing delimiter.
    const escaped = arg.replace(/(\\*)"/g, '$1$1\\"').replace(/\\+$/, '$&$&');
    return '"' + escaped + '"';
  }).join(' ');
}

export function cleanPath(value: string): string {
  // Windows Explorer's Copy as path includes the surrounding quotes.
  return value.trim().replace(/^"(.*)"$/, '$1');
}

export function dirname(path: string): string {
  const clean = cleanPath(path);
  const slash = Math.max(clean.lastIndexOf('/'), clean.lastIndexOf('\\'));
  if (slash < 0) return '';
  // C: is drive-relative. Keep the separator for C:\app.exe and /app.
  const root = slash === 0 || (slash === 2 && clean[1] === ':');
  return clean.slice(0, root ? slash + 1 : slash);
}
