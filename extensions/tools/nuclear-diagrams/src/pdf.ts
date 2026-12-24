// A PDF of pictures, written by hand: a library for it is bigger than the whole viewer.

/** A PDF of one picture per page (PDF 32000-1: a page object, its content and its image, and the table of where each is). */
export function pdf(sheets: { width: number; height: number; jpeg: Uint8Array }[]): Uint8Array {
  const text = new TextEncoder(), parts: Uint8Array[] = [], at: number[] = [];
  let size = 0;
  const put = (x: string | Uint8Array) => { const b = typeof x === 'string' ? text.encode(x) : x; parts.push(b); size += b.length; };
  const object = (n: number, body: () => void) => { at[n] = size; put(`${n} 0 obj\n`); body(); put('\nendobj\n'); };
  put('%PDF-1.4\n%\u00e2\u00e3\n');
  object(1, () => put('<< /Type /Catalog /Pages 2 0 R >>'));
  object(2, () => put(`<< /Type /Pages /Count ${sheets.length} /Kids [${sheets.map((_, i) => `${3 + i * 3} 0 R`).join(' ')}] >>`));
  sheets.forEach((s, i) => {
    const n = 3 + i * 3, w = 960, h = Math.round((960 * s.height) / s.width), draw = `q ${w} 0 0 ${h} 0 0 cm /P Do Q`;
    object(n, () => put(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${w} ${h}] /Contents ${n + 1} 0 R /Resources << /XObject << /P ${n + 2} 0 R >> >> >>`));
    object(n + 1, () => put(`<< /Length ${draw.length} >>\nstream\n${draw}\nendstream`));
    object(n + 2, () => {
      put(`<< /Type /XObject /Subtype /Image /Width ${s.width} /Height ${s.height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${s.jpeg.length} >>\nstream\n`);
      put(s.jpeg);
      put('\nendstream');
    });
  });
  const start = size, count = 3 + sheets.length * 3;
  put(`xref\n0 ${count}\n0000000000 65535 f \n${at.slice(1).map((o) => String(o).padStart(10, '0') + ' 00000 n \n').join('')}trailer\n<< /Size ${count} /Root 1 0 R >>\nstartxref\n${start}\n%%EOF\n`);
  const all = new Uint8Array(size);
  let from = 0;
  for (const p of parts) all.set(p, from), (from += p.length);
  return all;
}
