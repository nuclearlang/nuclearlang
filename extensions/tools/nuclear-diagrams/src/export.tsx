// A diagram as a file: a picture (PNG), pages (PDF) or slides (PowerPoint). Everything is made in the page, with no
// server: what is seen is copied to a canvas, and each page is a title, a few words and its picture.
import { toCanvas } from 'html-to-image';
import PptxGen from 'pptxgenjs';
import { pdf } from './pdf';

/** A page of the document; `side`: the picture is tall, so the words go at its left. */
export interface Page { title: string; at: string; text: string; list: string[]; picture: HTMLCanvasElement; side: boolean }
export interface Paper { back: string; ink: string; muted: string }

/** The biggest side of a canvas every browser draws. */
const MAX = 12000;
/** What is only for the reader of the page: never in the file. */
const TOOLS = ['nd-in-btn', 'nd-dot'];

/** `el` as it is seen, `w` by `h` of its own pixels, moved so that (x, y) is the corner. */
export function picture(el: HTMLElement, w: number, h: number, back: string, transform: string): Promise<HTMLCanvasElement> {
  const pixelRatio = Math.min(3, MAX / Math.max(w, h));
  return toCanvas(el, {
    width: w, height: h, pixelRatio, backgroundColor: back, skipFonts: true, skipAutoScale: true, style: { transform, width: w + 'px', height: h + 'px' },
    filter: (n) => !(n instanceof Element) || !TOOLS.some((c) => n.classList.contains(c)),
  });
}

/** The bytes of a data URL. */
export const bytesOf = (url: string) => Uint8Array.from(atob(url.slice(url.indexOf(',') + 1)), (c) => c.charCodeAt(0));

const W = 1920, H = 1080, EDGE = 90;
/** The biggest size of `p` that fits, in the middle of the space at (x, y). */
function fit(p: { width: number; height: number }, x: number, y: number, w: number, h: number) {
  const k = Math.min(w / p.width, h / p.height);
  return { x: x + (w - p.width * k) / 2, y: y + (h - p.height * k) / 2, w: p.width * k, h: p.height * k };
}
/** Where the words end and the picture starts, the same in the pages and in the slides. */
const places = (p: Page) => (p.side ? { words: 760, picture: fit(p.picture, 960, 60, W - 960 - EDGE, H - 120) } : { words: W - 2 * EDGE, picture: fit(p.picture, EDGE, 190, W - 2 * EDGE, H - 190 - 60) });

/** A page drawn whole, for the PDF. */
function sheet(p: Page, paper: Paper): HTMLCanvasElement {
  const c = document.createElement('canvas');
  [c.width, c.height] = [W, H];
  const g = c.getContext('2d')!, at = places(p), font = 'system-ui, sans-serif';
  g.fillStyle = paper.back;
  g.fillRect(0, 0, W, H);
  g.imageSmoothingQuality = 'high';
  g.drawImage(p.picture, at.picture.x, at.picture.y, at.picture.w, at.picture.h);
  let y = p.side ? 330 : 70;
  const write = (text: string, size: number, color: string, weight = 400) => {
    g.font = `${weight} ${size}px ${font}`;
    g.fillStyle = color;
    let line = '';
    const lines: string[] = [];
    for (const word of text.split(' ')) {
      if (line && g.measureText(line + ' ' + word).width > at.words) lines.push(line), (line = word);
      else line = line ? line + ' ' + word : word;
    }
    for (const l of [...lines, line].slice(0, 6)) g.fillText(l, EDGE, (y += size * 1.3));
    y += size * 0.5;
  };
  write(p.title, 50, paper.ink, 700);
  if (p.at) write(p.at, 28, paper.muted);
  if (p.text && p.side) write(p.text, 28, paper.ink);
  p.list.slice(0, 8).forEach((l) => write(l, 26, paper.muted));
  return c;
}

export const pdfOf = (pages: Page[], paper: Paper) =>
  pdf(pages.map((p) => { const c = sheet(p, paper); return { width: c.width, height: c.height, jpeg: bytesOf(c.toDataURL('image/jpeg', 0.92)) }; }));

/** The slides: the words are texts to edit, the diagram is a picture. */
export async function slidesOf(pages: Page[], paper: Paper, title: string): Promise<Uint8Array> {
  const deck = new PptxGen(), hex = (c: string) => c.replace('#', '').toUpperCase(), inch = (n: number) => (n / W) * 13.333;
  deck.layout = 'LAYOUT_WIDE';
  deck.title = title;
  for (const p of pages) {
    const s = deck.addSlide(), at = places(p), ink = hex(paper.ink), muted = hex(paper.muted);
    s.background = { color: hex(paper.back) };
    s.addImage({ data: p.picture.toDataURL('image/png'), x: inch(at.picture.x), y: inch(at.picture.y), w: inch(at.picture.w), h: inch(at.picture.h), altText: p.title });
    const line = (text: string, fontSize: number, color: string, bold = false) => ({ text, options: { fontSize, color, bold, breakLine: true, paraSpaceAfter: 8 } });
    const words = [line(p.title, 28, ink, true), ...(p.at ? [line(p.at, 15, muted)] : []), ...(p.text && p.side ? [line(p.text, 15, ink)] : []), ...p.list.slice(0, 8).map((l) => line(l, 14, muted))];
    s.addText(words, { x: inch(EDGE), y: inch(p.side ? 60 : 40), w: inch(at.words), h: inch(p.side ? H - 120 : 140), valign: p.side ? 'middle' : 'top', margin: 0, fontFace: 'Arial' });
    if (p.text) s.addNotes(p.text);
  }
  return new Uint8Array((await deck.write({ outputType: 'arraybuffer' })) as ArrayBuffer);
}

/** What it is made of: the editor's colours, the viewer and its styles, the diagram and its code. */
export interface Parts { colors: Record<string, string>; css: string; js: string; data: { text: string; code: Record<string, string>; texts: Record<string, string> } }
/** A page that draws the diagram by itself, with no network, in one file. */
export function pageOf(title: string, lang: string, o: Parts): string {
  const esc = (t: string) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;'), safe = (js: string) => js.replace(/<\/(script)/gi, '<\\/$1');
  const colors = Object.entries(o.colors).filter(([k, v]) => /^--vscode-[\w-]+$/.test(k) && !/[<>{};]/.test(v)).map(([k, v]) => `${k}:${v}`).join(';');
  return `<!doctype html><html lang="${lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${esc(title)}</title><style>${o.css.replace(/<\/(style)/gi, '<\\/$1')}</style><style>html,body{margin:0;height:100%}:root{${colors}}</style></head><body><div id="diagram"></div><script type="application/json" id="data">${JSON.stringify(o.data).replace(/</g, '\\u003c')}</script><script>${safe(o.js)}</script><script>NuclearDiagram.boot()</script></body></html>\n`;
}
