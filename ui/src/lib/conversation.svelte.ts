// The conversation about one book. The margin card and the chat panel both show it.
import { assist, newJob, type Message, type Page, type Quote } from './assist';

interface Pending {
  /** Who shows it: the chat panel, or a margin card by its key. */
  owner: string;
  question: string | null; quote: Quote | null;
  /** Answers so far. A second one follows when the reader looks ahead. */
  answers: string[];
  job: string;
}

export interface Question {
  text: string; quote?: Quote | null; about?: string;
  /** The line beside a comment that is about no passage. */
  beside?: Omit<Quote, 'text'>;
  /** The text is the reader's comment on the quote or on the page, and cho says what it thinks of it. */
  comment?: boolean;
  /** The text answers cho's question, which is in `about`. This is the chapter it belongs to. */
  thought?: number;
}

/** Only the chat panel has room for a long answer. A card always gets a short one. */
const small = (owner: string) => owner !== 'chat';

export class Conversation {
  messages = $state.raw<Message[]>([]);
  knows = $state('');
  gaps = $state(false);
  /** Answers may use unread text, for as long as this book is open. */
  ahead = $state(false);
  pending = $state<Pending | null>(null);

  /** True from a question until its answer starts, for one owner or for any. */
  thinking(owner?: string): boolean {
    return !!this.pending && (!owner || this.pending.owner === owner) && !this.pending.answers.at(-1);
  }

  constructor(readonly book: string) {}

  async load(page: Page) {
    const { messages, knows, gaps } = await assist.chat(this.book, page);
    if (!this.pending) this.messages = messages;
    this.knows = knows;
    this.gaps = gaps;
  }

  /** Returns the new messages. Throws when there is no answer, and then nothing was added. */
  ask(owner: string, page: Page, { text, quote = null, beside, about, comment, thought }: Question): Promise<Message[]> {
    return this.run(owner, text, quote, (job, on) => {
      const at = quote ? { section: quote.section, start: quote.start, end: quote.end } : undefined;
      return assist.ask({ book: this.book, page, text, quote: at, beside, about, comment, thought, small: small(owner), ahead: this.ahead, job }, on);
    });
  }

  /** Answers a question from further ahead after all. */
  async tell(owner: string, page: Page, message: Message): Promise<Message[]> {
    const added = await this.run(owner, null, null, async (job, on) => [
      await assist.tell({ book: this.book, page, message: message.id, small: small(owner), job }, on),
    ]);
    this.messages = this.messages.map((m) => (m.id === message.id ? { ...m, later: null } : m));
    return added;
  }

  private async run(owner: string, question: string | null, quote: Quote | null, start: (job: string, on: Parameters<typeof assist.ask>[1]) => Promise<Message[]>) {
    if (this.pending) throw { kind: 'other', message: 'cho is still answering the last question.' };
    const job = newJob();
    this.pending = { owner, question, quote, answers: [''], job };
    try {
      const added = await start(job, (e) => {
        const answers = this.pending!.answers;
        if (e.reset) answers.splice(0, answers.length, '');
        else if (e.next) answers.push('');
        else answers[answers.length - 1] += e.text ?? '';
      });
      this.messages = [...this.messages, ...added];
      return added;
    } finally {
      this.pending = null;
    }
  }

  stop() {
    if (this.pending) void assist.stop(this.pending.job);
  }

  async clear(page: Page) {
    this.stop();
    await assist.clearChat(this.book);
    this.messages = [];
    await this.load(page);
  }
}
