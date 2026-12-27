// One short message at the bottom of the window, optionally with Undo.
class Toast {
  message = $state('');
  undo = $state<(() => void) | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  show(message: string, undo?: () => void) {
    clearTimeout(this.timer);
    this.message = message;
    this.undo = undo ?? null;
    this.timer = setTimeout(() => this.hide(), 6000);
  }

  hide() {
    this.message = '';
    this.undo = null;
  }

  runUndo() {
    this.undo?.();
    this.hide();
  }
}

export const toast = new Toast();
