import { api, BARE, onPage, type Highlight } from './api';
import { toast } from './toast.svelte';

export async function deleteWithUndo(h: Highlight, changed: () => unknown) {
  await api.deleteHighlight(h.id);
  await changed();
  toast.show(onPage(h) ? 'Note deleted' : h.color === BARE ? 'Comment deleted' : 'Highlight deleted', async () => {
    const { book, section, start, end, color, note } = h;
    await api.addHighlight({ book, section, start, end, color, note });
    await changed();
  });
}

const WORDS_PER_MINUTE = 230;
const CHARS_PER_WORD = 5.8;

export function minutesLeft(chars: number): string {
  const minutes = Math.ceil(Math.max(0, chars) / CHARS_PER_WORD / WORDS_PER_MINUTE);
  if (minutes < 1) return 'End of this chapter';
  return `About ${minutes} minute${minutes === 1 ? '' : 's'} left in this chapter`;
}
