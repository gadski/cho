// Every colour, text size and margin of the interface lives here. The app and the book page
// both read these values, so changing one changes it everywhere.
import literata from '@fontsource-variable/literata/opsz.css?inline';
import literataItalic from '@fontsource-variable/literata/opsz-italic.css?inline';
import caveat from '@fontsource-variable/caveat/wght.css?inline';
import golos from '@fontsource-variable/golos-text/wght.css?inline';

export const THEMES = {
  light: {
    page: '#F7F8F6', desk: '#ECEFED', card: '#FFFFFF', ink: '#1C2028', mute: '#596070',
    line: '#DADEDD', 'line-strong': '#BCC2C6', mark: '#FFE066', 'mark-ink': '#1C2028', pencil: '#3F434D',
    blue: '#2F43C8', 'on-blue': '#FFFFFF', tint: '#E6EAFB',
    'panda-dark': '#1C2028', 'panda-fur': '#474A5C', 'panda-face': '#FFFFFF', 'panda-shade': '#D8DAE8',
    'panda-tongue': '#F2637B', 'panda-leaf': '#5DB04F',
  },
  sepia: {
    page: '#F1E7D3', desk: '#E7DBC3', card: '#FAF3E4', ink: '#33291C', mute: '#6A5A43',
    line: '#DCCDB0', 'line-strong': '#BBA988', mark: '#F7CF52', 'mark-ink': '#2A2114', pencil: '#4A4136',
    blue: '#2C3FA8', 'on-blue': '#FFFFFF', tint: '#DFDDE3',
    'panda-dark': '#2C2218', 'panda-fur': '#5A4B3B', 'panda-face': '#FFFBF0', 'panda-shade': '#E3D6C0',
    'panda-tongue': '#EA6A6A', 'panda-leaf': '#71A748',
  },
  dark: {
    page: '#15171C', desk: '#101216', card: '#1D2027', ink: '#D3D6DC', mute: '#989FAD',
    line: '#2B2F38', 'line-strong': '#454B57', mark: '#5E5010', 'mark-ink': '#FFF1B8', pencil: '#C3C7D0',
    blue: '#A9B5FF', 'on-blue': '#12141A', tint: '#232946',
    'panda-dark': '#08090C', 'panda-fur': '#666F86', 'panda-face': '#F1F2F7', 'panda-shade': '#BFC4D6',
    'panda-tongue': '#F0708A', 'panda-leaf': '#74BD66',
  },
} as const;
export type Theme = keyof typeof THEMES;

/** Font size, line height and column width of book text, in pixels. */
export const SIZES = {
  small: { font: 17.5, line: 28, column: 570 },
  medium: { font: 19, line: 30, column: 610 },
  large: { font: 21, line: 32, column: 670 },
} as const;
export type Size = keyof typeof SIZES;

/** Space between the text and what stands in the margin. */
export const MARGIN_GAP = 28;
/** Room at each side of the window for the arrow that turns the page. */
export const EDGE = 72;
/** The text begins this far under the bar. cho walks there, between the buttons and the text. */
export const LANE = 32;
/** Free space to the right of the text: the gap, a card of 316px, and the arrow with its 14px from the window. */
export const MARGIN = MARGIN_GAP + 316 + 58;

export const BOOK_FONT = '"Literata Variable", Georgia, serif';
export const UI_FONT = '"Golos Text Variable", system-ui, sans-serif';
/** What the reader writes in the book. */
export const HAND_FONT = '"Caveat Variable", "Bradley Hand", cursive';
export const BOOK_FONT_FACES = literata + literataItalic;

export function themeCss(theme: Theme): string {
  const vars = Object.entries(THEMES[theme]).map(([name, value]) => `--${name}: ${value};`);
  return `:root { ${vars.join(' ')} --book-font: ${BOOK_FONT}; --ui-font: ${UI_FONT}; --hand-font: ${HAND_FONT}; color-scheme: ${theme === 'dark' ? 'dark' : 'light'}; }`;
}

/** Puts the fonts and the theme into the app's own page. */
export function applyTheme(theme: Theme) {
  let el = document.getElementById('cho-theme');
  if (!el) {
    const fonts = document.createElement('style');
    fonts.textContent = BOOK_FONT_FACES + golos + caveat;
    el = document.createElement('style');
    el.id = 'cho-theme';
    document.head.append(fonts, el);
  }
  el.textContent = themeCss(theme);
  document.documentElement.dataset.theme = theme;
}

/**
 * Left edge of a text column in a window of `width`. It is centred when there is room, moves left
 * to keep the margin free, and is centred again when the window is too narrow for a margin.
 */
export function placeColumn(width: number, column: number): { left: number; column: number; margin: boolean } {
  if (width >= EDGE + column + MARGIN) {
    return { left: Math.floor(Math.min((width - column) / 2, width - column - MARGIN)), column, margin: true };
  }
  const fitted = Math.min(column, width - 2 * EDGE);
  return { left: Math.floor((width - fitted) / 2), column: fitted, margin: false };
}
