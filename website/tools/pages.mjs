// A page per address of the site (ADR-website-0006), after `vite build`: the app's index.html with the head and the
// text of the address's plain copy (public/static/, from content.mjs). GitHub Pages answers /tools/mcp with
// tools/mcp.html, so the address answers 200, and the app takes the text's place when it starts.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export const pageOf = (shell, plain) => {
  const part = (from, to) => {
    const start = plain.indexOf(from), end = plain.indexOf(to, start)
    if (start < 0 || end < 0) throw new Error(`a plain page has no ${from}`)
    return plain.slice(start, end)
  }
  const head = part('<title>', '<style>')
  const text = part('<main>', '</main>').slice('<main>'.length)
    .replace(/href="\/static\/(?!diagram\/)([^"#]+)\.html/g, (_, to) => `href="/${to === 'index' ? '' : to}`)
  const own = shell.replace(/\s*<title>[\s\S]*?<\/title>/, '').replace(/\s*<meta name="description"[^>]*>/, '')
  if (!own.includes('<div id="root"></div>')) throw new Error('index.html has no empty #root')
  // functions: a `$` of the text is not a pattern
  return own.replace('</head>', () => `${head}<noscript><style>.plain{visibility:visible}</style></noscript></head>`)
    .replace('<div id="root"></div>', () => `<div id="root"><main class="plain">${text}</main></div>`)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dist = resolve(dirname(fileURLToPath(import.meta.url)), '../build/app/dist')
  const shell = readFileSync(join(dist, 'index.html'), 'utf8')
  // an address that is not a page: the app says so
  copyFileSync(join(dist, 'index.html'), join(dist, '404.html'))
  const plain = readdirSync(join(dist, 'static'), { recursive: true }).filter(f => f.endsWith('.html') && !f.startsWith('diagram'))
  for (const f of plain) {
    mkdirSync(dirname(join(dist, f)), { recursive: true })
    writeFileSync(join(dist, f), pageOf(shell, readFileSync(join(dist, 'static', f), 'utf8')))
  }
  console.log(`pages: ${plain.length} addresses with their own page`)
}
