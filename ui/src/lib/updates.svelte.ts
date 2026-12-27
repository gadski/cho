// New versions of cho. It looks for one by itself, and the rest waits for the reader's click.
// Nothing here may appear over a book, so problems are kept as text for the library to show.
import { Channel, invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { inApp } from './api';

export const DAY = 24 * 60 * 60 * 1000;

export class Updates {
  /** The version that runs now. Empty in a plain browser, which has nothing to update. */
  current = $state('');
  /** The newer version, once one is found. */
  next = $state<string | null>(null);
  step = $state<'idle' | 'checking' | 'newest' | 'loading' | 'ready' | 'installing'>('idle');
  /** The share that is downloaded, from 0 to 1. */
  share = $state(0);
  problem = $state('');

  /** `daily` is off while cho is being worked on, so that it does not ask GitHub all the time. */
  async start(daily = !import.meta.env.DEV) {
    if (!inApp) return;
    this.current = await getVersion();
    if (!daily) return;
    void this.check(true);
    setInterval(() => void this.check(true), DAY);
  }

  /** `quiet` is for the checks nobody asked for: they say nothing unless there is a new version. */
  async check(quiet = false) {
    if (this.step !== 'idle' && this.step !== 'newest') return;
    this.step = 'checking';
    if (!quiet) this.problem = '';
    try {
      this.next = await invoke<string | null>('update_check');
      this.step = this.next || quiet ? 'idle' : 'newest';
    } catch (e) {
      console.error(e);
      this.step = 'idle';
      if (!quiet) this.problem = 'cho could not reach GitHub. Try again later.';
    }
  }

  async download() {
    if (this.step !== 'idle') return;
    this.step = 'loading';
    this.share = 0;
    this.problem = '';
    const on = new Channel<number>();
    on.onmessage = (share) => (this.share = share);
    try {
      await invoke('update_download', { on });
      this.step = 'ready';
    } catch (e) {
      this.step = 'idle';
      this.problem = `The download did not work. ${e}.`;
    }
  }

  /** Ends with a restart of cho, unless something goes wrong. */
  async install() {
    if (this.step !== 'ready') return;
    this.step = 'installing';
    this.problem = '';
    try {
      await invoke('update_install');
    } catch (e) {
      this.step = 'ready';
      this.problem = `cho could not be replaced. ${e}.`;
    }
  }
}

export const updates = new Updates();
