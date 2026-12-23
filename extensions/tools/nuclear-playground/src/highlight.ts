// The colours of the code on the Nuclear Playground page: comments, texts, numbers, the language's keywords and
// constants, types (a capital first letter) and calls. One self-contained function (the page inlines it by its
// source); what it gives is the code escaped, with a `<span class="h-…">` around each coloured piece.

export function highlight(code: string): string {
  const esc = (s: string) => s.replace(/[&<>]/g, (c) => (c === '&' ? '&amp;' : c === '<' ? '&lt;' : '&gt;'));
  // the keywords of the language's lexer (nuclear-syntax, `Keyword`)
  const KEY = /^(?:use|from|as|if|else|for|in|while|match|return|break|continue|yield|try|catch|finally|throw|and|or|not|is)$/;
  const CONST = /^(?:true|false|null|this|super)$/;
  const piece = /(\/\/[^\n]*)|("(?:[^"\\\n]|\\.)*"?)|(\b\d+(?:\.\d+)?\b)|([A-Za-z_][A-Za-z0-9_]*)/g;
  let out = '';
  let last = 0;
  for (let m = piece.exec(code); m; m = piece.exec(code)) {
    const text = m[0];
    const kind = m[1] ? 'c' : m[2] ? 's' : m[3] ? 'n' : KEY.test(text) ? 'k' : CONST.test(text) ? 'v' : /^[A-Z]/.test(text) ? 't' : code[m.index + text.length] === '(' ? 'f' : '';
    out += esc(code.slice(last, m.index)) + (kind ? `<span class="h-${kind}">${esc(text)}</span>` : esc(text));
    last = m.index + text.length;
  }
  return out + esc(code.slice(last));
}
