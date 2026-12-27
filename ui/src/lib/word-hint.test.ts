import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from './api';
import { assist, type Word } from './assist';
import { WordHint } from './word-hint.svelte';

const at = (text: string, start = 0) => ({ section: 0, start, end: start + text.length, text, box: { left: 0, top: 0, right: 0, bottom: 0 } });
const SENTENCE = 'A whole sentence.';

describe('the hint about single words', () => {
  let saved: number | null;
  let words: Word[];
  beforeEach(() => {
    saved = null;
    words = [];
    vi.spyOn(api, 'setting').mockImplementation(async () => saved as never);
    vi.spyOn(api, 'setSetting').mockImplementation(async (_, value) => { saved = value as number; return null; });
    vi.spyOn(assist, 'words').mockImplementation(async () => words);
  });

  it('shows for sentences only, and gives up after a while', async () => {
    const hint = new WordHint();
    hint.selected(at(SENTENCE));
    expect(hint.shown).toBe(false);
    await hint.load();
    hint.selected(at('word'));
    expect(hint.shown).toBe(false);
    for (let i = 0; i < 8; i++) {
      hint.selected(at(SENTENCE, i));
      hint.selected(at(SENTENCE, i)); // Laid out again.
      expect(hint.shown).toBe(true);
      hint.selected(null);
    }
    hint.selected(at(SENTENCE));
    expect(hint.shown).toBe(false);
    expect(saved).toBe(8);
  });

  it('stops once the reader has asked about a word', async () => {
    const hint = new WordHint();
    await hint.load();
    hint.asked(SENTENCE);
    hint.selected(at(SENTENCE));
    expect(hint.shown).toBe(true);
    hint.asked('word');
    expect(hint.shown).toBe(false);
    hint.selected(at(SENTENCE, 5));
    expect(hint.shown).toBe(false);
  });

  it('never shows to someone with a vocabulary', async () => {
    words = [{} as Word];
    const hint = new WordHint();
    await hint.load();
    hint.selected(at(SENTENCE));
    expect(hint.shown).toBe(false);
  });
});
