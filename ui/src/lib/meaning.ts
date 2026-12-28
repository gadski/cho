// How much of a dictionary entry fits beside the page.
import type { Entry } from './assist';

/** The first senses of an entry, with at least one for each part of speech while there is room. */
export function shorten(entries: Entry[], most: number): { entries: Entry[]; more: boolean } {
  const groups = entries.flatMap((e) => e.groups);
  const total = groups.reduce((n, g) => n + g.senses.length, 0);
  const take = new Map(groups.map((g, i) => [g, i < most ? 1 : 0]));
  let room = most - Math.min(groups.length, most);
  for (const g of groups) {
    const extra = Math.min(room, g.senses.length - 1);
    if (extra <= 0 || !take.get(g)) continue;
    take.set(g, 1 + extra);
    room -= extra;
  }
  const short = entries
    .map((e) => ({ ...e, groups: e.groups.filter((g) => take.get(g)).map((g) => ({ ...g, senses: g.senses.slice(0, take.get(g)) })) }))
    .filter((e) => e.groups.length);
  return { entries: short, more: total > most };
}
