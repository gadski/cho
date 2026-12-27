// The hint under the menu of a sentence, that a double click selects a single word. It is for
// readers who have not found that out, and it gives up after a few sentences.
import type { Selected } from './view';
import { api } from './api';
import { assist } from './assist';

const TIMES = 8;
const KEY = 'hint:word';
const isWord = (text: string) => !/\s/.test(text.trim());

export class WordHint {
  shown = $state(false);
  /** How often it was on screen. Until that is known, there is no hint. */
  private times = TIMES;
  private last = '';

  async load() {
    const times = (await api.setting<number>(KEY)) ?? 0;
    if (times < TIMES && (await assist.words()).length) return this.done();
    this.times = times;
  }

  selected(s: Selected | null) {
    const at = s && !isWord(s.text) ? `${s.section} ${s.start} ${s.end}` : '';
    if (at && at === this.last) return; // The page was only laid out again.
    this.last = at;
    this.shown = !!at && this.times < TIMES;
    if (this.shown) this.save(this.times + 1);
  }

  /** The reader had this explained or translated. */
  asked(text: string) {
    if (isWord(text) && this.times < TIMES) this.done();
  }

  private done() {
    this.shown = false;
    this.save(TIMES);
  }

  private save(times: number) {
    this.times = times;
    void api.setSetting(KEY, times).catch(console.error);
  }
}
