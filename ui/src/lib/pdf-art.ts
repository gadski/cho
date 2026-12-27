// What is drawn on a PDF page besides its text: pictures, drawings and coloured boxes, and the
// names of the fonts. pdf.js gives them as a list of drawing steps.
import type { PDFPageProxy } from 'pdfjs-dist';
import type { Rect } from './pdf-layout';

export interface Art { fonts: Record<string, string>; pictures: Rect[]; drawings: Rect[]; colours: Rect[] }
type Matrix = number[];
type Ops = Record<string, number>;

const times = (m: Matrix, n: Matrix): Matrix => [
  m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3],
  m[1] * n[2] + m[3] * n[3], m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5],
];
function box(m: Matrix, [x0, y0, x1, y1]: ArrayLike<number> & Iterable<number>): Rect {
  const xs = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(([x, y]) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]);
  const [a, b] = [xs.map((p) => p[0]), xs.map((p) => p[1])];
  return [Math.min(...a), Math.min(...b), Math.max(...a), Math.max(...b)];
}

/** A colour somebody marked text with, not black, white or grey. */
function bright(colour: unknown): boolean {
  if (typeof colour !== 'string' || !/^#[0-9a-f]{6}$/i.test(colour)) return false;
  const rgb = [1, 3, 5].map((i) => parseInt(colour.slice(i, i + 2), 16));
  return Math.max(...rgb) > 200 && Math.max(...rgb) - Math.min(...rgb) > 80;
}

export async function readArt(page: PDFPageProxy, names: string[], ops: Ops): Promise<Art> {
  const list = await page.getOperatorList();
  const out: Art = { fonts: {}, pictures: [], drawings: [], colours: [] };
  for (const name of names) {
    if (page.commonObjs.has(name)) out.fonts[name] = (page.commonObjs.get(name) as { name?: string }).name ?? '';
  }
  let m: Matrix = [1, 0, 0, 1, 0, 0];
  let fill: unknown = '#000000';
  const saved: [Matrix, unknown][] = [];
  const images = [ops.paintImageXObject, ops.paintInlineImageXObject, ops.paintImageMaskXObject];
  const fills = [ops.fill, ops.eoFill, ops.fillStroke, ops.eoFillStroke, ops.closeFillStroke, ops.closeEOFillStroke];
  list.fnArray.forEach((fn, i) => {
    const args = list.argsArray[i];
    if (fn === ops.save) saved.push([m, fill]);
    else if (fn === ops.restore) [m, fill] = saved.pop() ?? [m, fill];
    else if (fn === ops.transform) m = times(m, args);
    else if (fn === ops.paintFormXObjectBegin) {
      saved.push([m, fill]);
      if (args[0]) m = times(m, args[0]);
    } else if (fn === ops.paintFormXObjectEnd) [m, fill] = saved.pop() ?? [m, fill];
    else if (fn === ops.setFillRGBColor) fill = args[0];
    else if (images.includes(fn)) out.pictures.push(box(m, [0, 0, 1, 1]));
    else if (fn === ops.constructPath) {
      const [how, , bounds] = args as [number, unknown, ArrayLike<number> & Iterable<number> | null];
      if (!bounds || how === ops.endPath) return;
      const rect = box(m, bounds);
      const [w, h] = [rect[2] - rect[0], rect[3] - rect[1]];
      if (fills.includes(how) && bright(fill) && h > 5 && h < 40 && w > 5) out.colours.push(rect);
      else if (Number.isFinite(w) && Number.isFinite(h) && fill !== '#ffffff') out.drawings.push(rect);
    }
  });
  return out;
}
