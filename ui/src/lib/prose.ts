// The little formatting that answers use: paragraphs, lists, bold, italics and code.
// The result is data, never HTML, so nothing in an answer can run.

export interface Run { text: string; style: '' | 'bold' | 'italic' | 'code' }
export type Block = { kind: 'text'; runs: Run[] } | { kind: 'list'; ordered: boolean; items: Run[][] } | { kind: 'code'; text: string };

function runs(text: string): Run[] {
  const out: Run[] = [];
  const pattern = /\*\*(\S(?:.*?\S)?)\*\*|(?<![\w*])[*_](\S(?:[^*_]*?\S)?)[*_](?![\w*])|`([^`]+)`/g;
  let at = 0;
  for (const m of text.matchAll(pattern)) {
    if (m.index > at) out.push({ text: text.slice(at, m.index), style: '' });
    out.push(m[1] ? { text: m[1], style: 'bold' } : m[2] ? { text: m[2], style: 'italic' } : { text: m[3], style: 'code' });
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push({ text: text.slice(at), style: '' });
  return out;
}

export function parseProse(source: string): Block[] {
  const out: Block[] = [];
  let paragraph: string[] = [];
  const close = () => {
    if (paragraph.length) out.push({ kind: 'text', runs: runs(paragraph.join('\n')) });
    paragraph = [];
  };
  const lines = source.trim().split('\n');
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.trimStart().startsWith('```')) {
      close();
      const code: string[] = [];
      while (++i < lines.length && !lines[i].trimStart().startsWith('```')) code.push(lines[i]);
      out.push({ kind: 'code', text: code.join('\n') });
      continue;
    }
    const item = line.match(/^\s*(?:([-*•])|\d+[.)])\s+(.*)$/);
    if (item) {
      close();
      const ordered = !item[1];
      const last = out.at(-1);
      if (last?.kind === 'list' && last.ordered === ordered) last.items.push(runs(item[2]));
      else out.push({ kind: 'list', ordered, items: [runs(item[2])] });
    } else if (!line.trim()) close();
    else paragraph.push(line.replace(/^#{1,6}\s+/, ''));
  }
  close();
  return out;
}
