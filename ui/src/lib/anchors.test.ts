import { describe, expect, it } from 'vitest';
import { sentences, TextMap } from './anchors';

function map(html: string) {
  document.body.innerHTML = `<div id="r">${html}</div>`;
  return new TextMap(document.getElementById('r')!);
}

describe('TextMap', () => {
  it('round-trips offsets through DOM ranges', () => {
    const m = map('<p>One <b>two</b> three.</p>\n<p>😀 four</p>');
    expect(m.length).toBe('One two three.\n😀 four'.length);
    for (const span of [{ start: 0, end: 5 }, { start: 4, end: 7 }, { start: 13, end: 22 }]) {
      expect(m.span(m.range(span)!)).toEqual(span);
      expect(m.range(span)!.toString()).toBe(m.text(span));
    }
  });

  it('understands element boundaries, as a triple click produces', () => {
    const m = map('<p>One</p>\n<p>Two</p>');
    const [, second] = m.root.querySelectorAll('p');
    expect(m.offset(second, 0)).toBe(4);
    expect(m.offset(second, 1)).toBe(7);
    expect(m.range({ start: 9, end: 12 })).toBeNull();
  });
});

describe('sentences', () => {
  const grow = (html: string, part: string) => {
    const m = map(html);
    const start = m.root.textContent!.indexOf(part);
    return m.text(sentences(m, { start, end: start + part.length }, { start: 0, end: m.length }, 'en'));
  };
  it('grows a word to its sentence', () => {
    expect(grow('First one. The <i>second</i>\none is here! Third.', 'second')).toBe('The second\none is here!');
  });
  it('covers every sentence it touches', () => {
    expect(grow('A b c. D e f. G h i.', 'c. D')).toBe('A b c. D e f.');
  });
  it('goes on after a question in brackets', () => {
    expect(grow('One. Some ask (“Shall we?”) or judge (“Is it?”). Next.', 'ask')).toBe('Some ask (“Shall we?”) or judge (“Is it?”).');
  });
  it('does not stop at initials', () => {
    expect(grow('Раз. Так считал К. Левин (Lewin, 1951. С. 173) и Дж. Майерс. Два.', 'считал')).toBe('Так считал К. Левин (Lewin, 1951. С. 173) и Дж. Майерс.');
    expect(grow('One. Then Dr. Smith met J. K. Rowling. She said no.', 'met')).toBe('Then Dr. Smith met J. K. Rowling.');
  });
  it('works in Russian', () => {
    expect(grow('Раз два. Три четыре? Пять.', 'четыре')).toBe('Три четыре?');
  });
});
