// Typed access to the assistant (`crates/ai`). Text arrives while it is written.
import { Channel, invoke } from '@tauri-apps/api/core';
import { inApp, type Pos } from './api';

/** The page on screen. The assistant may use it even before it counts as read. */
export interface Page { section: number; start: number; end: number }
export type Range = [section: number, start: number, end: number];

export interface Quote { section: number; start: number; end: number; text: string }
export interface Message {
  id: number; who: 'reader' | 'cho'; text: string; quote: Quote | null;
  /** Set when the answer comes later in the book. */
  later: string | null;
  /** Where an answer from unread text comes from. */
  spoiler: string | null;
}
/** How cho reaches Claude: through Claude Code, or with an API key. */
export type Provider = 'claude_code' | 'api';
/** A translated word or short phrase. Its sentence is `before`, the word, `after`, or unknown. */
export interface Word extends Omit<Quote, 'text'> {
  id: string; book: string; bookTitle: string; chapter: string | null;
  word: string; translation: string; note: string; before: string; after: string;
}
/** What the dictionaries of the Mac say about a word. Without a source, none has it. */
export interface Meaning { word: string; source: string | null; entries: Entry[] }
export interface Entry { headword: string; pronunciation: string | null; groups: { part: string; senses: string[] }[] }
export interface Settings { provider: Provider; model: string; translateTo: string; explainIn: string; charm: boolean; prepare: boolean; /** Off until the reader switches it on. */ memory: boolean }
/** One sentence that cho remembers. `own` ones were written by the reader, and cho leaves them alone. */
export interface Memory { id: number; text: string; own: boolean }
export interface Memories { on: boolean; reader: Memory[]; books: { book: string; title: string; memories: Memory[] }[] }
interface Window5h { utilization: number; resetsAt: number }
export interface Status {
  error: Problem | null; settings: Settings;
  limits?: { five_hour?: Window5h; seven_day?: Window5h } | null;
  /** The last characters of the API key. The key itself never comes back. */
  keyEnd?: string | null;
}
/** A comment of the charm, and the sentence it is about. With `ask` it is a question about what the reader thinks. */
export interface Moment extends Quote { index: number; comment: string; ask: boolean }
export type Preparation = 'none' | 'preparing' | 'ready';
export interface Follow { part: number | null; status: Preparation; moments: Moment[] }
export interface Part { title: string; titles: string[]; kind: 'body' | 'front' | 'back' | 'notes'; start: Pos; end: Pos; words: number }
export interface Point { id: string; text: string; basis: 'text' | 'reader_view' | 'edited'; at: Range | null; original: string | null }
export interface Edit { op: 'replace' | 'add' | 'remove'; id: string; claim: string; basis: 'text' | 'reader_view' }
export interface Question { question: string; quote: string; at: Range; options: { text: string; correct: boolean; why: string }[] }
/** A question about what the reader thinks, with their answer and what cho said to it. */
export interface Thought { question: string; at: Range | null; answer: string | null; reply: string | null }
export type Verdict = 'got_it' | 'partly' | 'not_yet';
export interface Chapter {
  part: number; title: string; status: Preparation; error?: Problem | null;
  points?: Point[]; canUndo?: boolean; quiz?: Question[]; open?: { question: string; at: Range | null };
  /** Null if an older cho prepared the chapter. */
  thoughts?: Thought[] | null;
}

export type Problem =
  | { kind: 'not_installed' | 'signed_out' | 'no_key' | 'bad_key' | 'billing' | 'busy' | 'offline' }
  | { kind: 'old_version'; found: string }
  | { kind: 'limit'; resetsAt: number | null }
  | { kind: 'ended' | 'other'; message: string };

export interface Progress { text?: string; reset?: true; next?: true }

async function call<T>(method: string, params: object = {}, on?: (event: Progress) => void): Promise<T> {
  if (inApp) {
    let over = false;
    const channel = new Channel<Progress>();
    channel.onmessage = (event) => over || on?.(event);
    try {
      return await invoke<T>('assist', { method, params, on: channel });
    } finally {
      over = true;
    }
  }
  const response = await fetch(`/api/assist/${method}`, {
    method: 'POST', headers: { 'X-Cho': '1' }, body: JSON.stringify(params),
  });
  const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
  let rest = '';
  for (;;) {
    const { done, value } = await reader.read();
    if (done) throw { kind: 'ended', message: '' } satisfies Problem;
    const lines = (rest + value).split('\n');
    rest = lines.pop()!;
    for (const line of lines) {
      const v = JSON.parse(line);
      if (v.event) on?.(v.event);
      else if ('result' in v) return v.result as T;
      else throw v.error;
    }
  }
}

let jobs = 0;
/** An id for a request that `assist.stop` can end. */
export const newJob = () => `job-${Date.now()}-${++jobs}`;

type On = (event: Progress) => void;
type At = { book: string; part: number };

export const assist = {
  status: (fresh = false) => call<Status>('status', { fresh }),
  settings: (change: Partial<Settings>) => call<Settings>('settings', { change }),
  setKey: (key: string) => call<null>('key.set', { key }),
  deleteKey: () => call<null>('key.delete'),
  open: (book: string) => call<null>('open', { book }),
  forget: (book: string) => call<null>('forget', { book }),
  stop: (id: string) => call<null>('stop', { id }),

  passage: (p: { book: string; task: 'explain' | 'translate'; section: number; start: number; end: number; page: Page; job: string }, on: On) =>
    call<{ text: string; stopped: boolean; /** It is in the vocabulary now. */ word?: boolean }>('passage', p, on),

  /** Null if the passage is no word or short phrase. */
  define: (p: { book: string; section: number; start: number; end: number }) => call<Meaning | null>('words.define', p),
  words: (query = '') => call<Word[]>('words.list', { query }),
  removeWord: (id: string) => call<null>('words.remove', { id }),
  restoreWord: (id: string) => call<null>('words.restore', { id }),
  exportWords: (book: string | null, format: 'csv' | 'anki') => call<string>('words.export', { book, format }),

  memories: () => call<Memories>('memory.list'),
  /** An empty text deletes the memory. */
  editMemory: (id: number, text: string) => call<Memories>('memory.edit', { id, text }),
  clearMemories: () => call<Memories>('memory.clear'),

  chat: (book: string, page: Page) => call<{ messages: Message[]; knows: string; gaps: boolean }>('chat.list', { book, page }),
  ask: (p: { book: string; page: Page; text: string; quote?: Omit<Quote, 'text'>; beside?: Omit<Quote, 'text'>; about?: string; comment?: boolean; thought?: number; small: boolean; ahead: boolean; job: string }, on: On) =>
    call<Message[]>('chat.ask', p, on),
  tell: (p: { book: string; page: Page; message: number; small: boolean; job: string }, on: On) => call<Message>('chat.tell', p, on),
  clearChat: (book: string) => call<null>('chat.clear', { book }),

  follow: (book: string, page: Page) => call<Follow>('follow', { book, page }),
  /** The parts whose main points and quiz can be opened at once. */
  ready: (book: string) => call<number[]>('chapter.ready', { book }),
  chapter: (at: At) => call<Chapter>('chapter.get', at),
  prepare: (at: At) => call<Chapter>('chapter.prepare', at),
  /** Finds questions about the reader's thoughts for a chapter that has none yet. */
  askThoughts: (at: At) => call<Chapter>('thoughts.prepare', at),
  editPoint: (at: At, id: string, text: string) => call<Chapter>('points.edit', { ...at, id, text }),
  debate: (at: At, id: string, text: string, said: { who: string; text: string }[]) =>
    call<{ reply: string; edits: Edit[] }>('points.debate', { ...at, id, text, said }),
  accept: (at: At, edits: Edit[]) => call<Chapter>('points.accept', { ...at, edits }),
  undo: (at: At) => call<Chapter>('points.undo', at),
  recordAnswer: (at: At, question: string, answer: string, verdict: Verdict) =>
    call<null>('quiz.record', { ...at, question, answer, verdict }),
  grade: (at: At, answer: string) => call<{ verdict: Verdict; feedback: string }>('quiz.grade', { ...at, answer }),
  /** Looks at a page of a PDF. `sketches` show how the words stand on it and the pages beside it. */
  checkPage: (book: string, page: number, sketches: Record<number, string>, job: string) =>
    call<'repaired' | 'same'>('pdf.check', { book, page, sketches, job }),
  momentShown: (at: At, index: number, opened: boolean) => call<null>('moment.shown', { ...at, index, opened }),
};

/** What went wrong, in words that say what to do. */
export function explainProblem(e: unknown): string {
  const p = (e && typeof e === 'object' && 'kind' in e ? e : { kind: 'other', message: String(e) }) as Problem;
  switch (p.kind) {
    case 'not_installed': return 'cho is not connected to Claude yet. Install Claude Code on this Mac, or use an API key.';
    case 'old_version': return `Claude Code ${p.found} is too old for cho. Open Terminal and run “claude update”.`;
    case 'signed_out': return 'Claude Code is signed out. Open Terminal, run “claude” and sign in, or use an API key.';
    case 'no_key': return 'cho is not connected to Claude yet. Add an API key, or use Claude Code.';
    case 'bad_key': return 'Claude does not accept this API key. Check that all of it was copied and that it was not deleted.';
    case 'billing': return 'The account of your API key has no credit left, or has reached its spending limit. You can change both in the Claude Console.';
    case 'busy': return 'Claude is busy, or your API key has sent too much at once. Try again in a minute.';
    case 'offline': return 'cho cannot reach Claude. Check the internet connection.';
    case 'limit': {
      const at = p.resetsAt ? new Date(p.resetsAt * 1000).toLocaleString([], { weekday: 'short', hour: '2-digit', minute: '2-digit' }) : '';
      return `Your Claude plan has reached its limit.${at && ` It resets ${at}.`}`;
    }
    default: return p.message || 'The answer broke off.';
  }
}
export const SETUP_URL = 'https://code.claude.com/docs/en/setup';
export const KEYS_URL = 'https://platform.claude.com/keys/api-keys';
export const CONSOLE_URL = 'https://platform.claude.com';
const kind = (e: unknown) => (e as Problem | null)?.kind;
export const needsSetup = (e: unknown) => kind(e) === 'not_installed';
export const needsCredit = (e: unknown) => kind(e) === 'billing';
/** Whether another way to connect would help. */
export const needsConnection = (e: unknown) => ['not_installed', 'signed_out', 'no_key', 'bad_key'].includes(kind(e) ?? '');
/** What the memory does, beside its switch. */
export const MEMORY_ABOUT = 'After each chapter, cho notes what your highlights, comments, questions and quiz answers say about you and the book, including the ones you made before. It can then connect the next book with them. The memories are kept on this Mac and go to Claude with your questions.';
