// Builds the website's content from the documentation of the NuclearLang tree: the reference (`docs/07-reference/`) and
// the guides (`docs/08-guides/`) of every project. The app (written in Nuclear) only reads it.
//
//   public/content/<key>.json   one page: title, html (code already highlighted), headings, its source on GitHub
//   public/content/site.json    the site: title, top links, side menu, footer, repositories, interface texts (site.toml)
//   public/content/search.json  the search index: title, headings and words of every page
//   public/content/home.json    the home page: the samples and their outputs, the agent's fix (the real compiler)
//   public/content/studio.json  the extension's demonstration (studio.toml), its code checked by the compiler
//   public/content/tools.json   every tool: its page and its documents
//   public/content/platforms.json  every platform: its levels, its onboarding run again, its code built per dialect
//   public/content/{site,home,studio,tools,platforms}.es.json  the same, with the texts in Spanish (site.es.toml)
//   public/logos/<name>.svg     the logos of the integrations (simple-icons), coloured for each theme
//   public/icons/<name>.svg     the icons the site uses (lucide), in the theme's accent
//   public/brand/<mark>.svg     the marks of NuclearLang's own tools and the orbit of the workspaces (tools/marks.mjs)
//   public/static/<path>.html   every page and screen as plain HTML (meta, Open Graph, JSON-LD), for crawlers without JS
//   public/llms.txt, public/llms-full.txt, public/sitemap.xml, public/robots.txt
//
// The .md files of the repositories are the only source of the pages; site.toml holds the rest (texts, menus, links,
// addresses). NUCLEAR_TREE overrides its source tree, SITE_URL its address.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { buildSync } from 'esbuild'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, posix, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import MarkdownIt from 'markdown-it'
import { bundledLanguages, createHighlighter } from 'shiki'
import { parse } from 'smol-toml'
import * as simpleIcons from 'simple-icons'
import { languages as translations, localizer } from './localize.mjs'
import { marks } from './marks.mjs'

const project = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const config = parse(readFileSync(join(project, 'site.toml'), 'utf8'))
const tree = resolve(process.env.NUCLEAR_TREE || join(project, config.source.tree))
const site = (process.env.SITE_URL || config.site.url).replace(/\/$/, '')
const org = config.site.org.replace(/\/$/, '')
const branch = config.site.branch
const out = join(project, 'public')
const studioConfig = parse(readFileSync(join(project, 'studio.toml'), 'utf8'))
const fail = message => {
  console.error(message)
  process.exit(1)
}

const GRAMMAR = 'nuclearlang/docs/07-reference/grammar'
if (!existsSync(join(tree, 'nuclearlang/docs/07-reference/nuclear-base.md'))) {
  console.error(`no nuclearlang working tree at ${tree} (set NUCLEAR_TREE)`)
  process.exit(1)
}

// --- the pages: the reference and the guides of every project of the tree (a context document is not a page) ---
const PUBLIC = ['07-reference', '08-guides']
const SKIP = new Set(['node_modules', 'target', 'build', 'dist', 'out', '.git', '.venv', '.dart_tool', 'website', 'github-profile', 'aprende', 'work'])
const repoOf = () => 'lang'
const walk = (base, dir) => existsSync(join(base, dir))
  ? readdirSync(join(base, dir)).flatMap(name => {
      const path = posix.join(dir, name)
      if (SKIP.has(name)) return []
      return statSync(join(base, path)).isDirectory() ? walk(base, path) : [path]
    })
  : []
const roots = [tree]
const sourceOf = new Map()
for (const p of walk(tree, '')) {
  const parts = p.split('/')
  const layer = parts.indexOf('docs')
  if (p.endsWith('.md') && layer >= 0 && PUBLIC.includes(parts[layer + 1])) sourceOf.set(p, tree)
}
// A page's address: `/<project>/<reference|guide>/<name>` (`/nuclearlang/guide/README`, `/dart/reference/flutter`,
// `/mobile/reference/brief-mobile`): short, and of the depth the app's screens match. The project is the folder that
// holds the page's `docs/` (the framework is `synapsis`).
const LAYER = { '07-reference': 'reference', '08-guides': 'guide' }
const route = path => {
  const parts = path.replace(/\.md$/, '').split('/')
  const at = parts.indexOf('docs')
  if (at < 1 || !LAYER[parts[at + 1]]) return '/' + parts.join('/')
  const project = parts[at - 1] === 'nuclear-synapsis-framework' ? 'synapsis' : parts[at - 1]
  return `/${project}/${LAYER[parts[at + 1]]}/${parts.slice(at + 2).join('-')}`
}
// the file of a page's content: its address with `--` for `/` (the app reads it so)
const keyOf = path => route(path).slice(1).replaceAll('/', '--')
// an address of site.toml is a page's path in the tree (`/nuclearlang/docs/08-guides/README`): its page's address
const address = path => (path.startsWith('/') && sourceOf.has(`${path.slice(1)}.md`) ? route(`${path.slice(1)}.md`) : path)
const read = path => path === `${GRAMMAR}.md`
  ? `# Formal grammar\n\nThe grammar of the base language in EBNF. The parser implements it ` +
    `(\`nuclearlang/crates/nuclear-syntax/src/parser.rs\`).\n\n\`\`\`txt\n${readFileSync(join(tree, `${GRAMMAR}.ebnf`), 'utf8')}\`\`\`\n`
  // without the document's own header (status, owner, updated): it is for who writes it, not for who reads the page
  : readFileSync(join(sourceOf.get(path), path), 'utf8').replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n/, '')
sourceOf.set(`${GRAMMAR}.md`, tree)
const pages = [...sourceOf.keys()].sort()
const titleOf = path => (read(path).match(/^# (.+)$/m)?.[1] ?? path).replace(/`/g, '').replace(/^NuclearLang — /, '')

// --- highlighting: Nuclear with the editors' grammar, the dark Chernobyl theme of the editors and a light theme ---
const grammar = JSON.parse(readFileSync(join(tree, 'extensions/vscode/syntaxes/nuclear.tmLanguage.json'), 'utf8'))
for (const p of grammar.repository?.['doc-tag']?.patterns ?? []) if (p.contentName === 'comment.example.nuclear') delete p.patterns
const chernobyl = JSON.parse(readFileSync(join(tree, 'extensions/vscode/themes/chernobyl-color-theme.json'), 'utf8'))
// the languages of the pages' code blocks (and of the sample's targets) that shiki knows
const fences = new Set(pages.flatMap(p => [...read(p).matchAll(/^```(\w+)/gm)].map(m => m[1])))
for (const t of ['json', 'shellscript', 'powershell', 'typescript', 'dart', 'python']) fences.add(t)
const languages = [...fences].filter(l => l in bundledLanguages)
const highlighter = await createHighlighter({
  themes: [{ ...chernobyl, name: 'chernobyl' }, 'github-light'],
  langs: [{ ...grammar, name: 'nuclear', aliases: ['nuc'] }, ...languages],
})
const aliases = { sh: 'shellscript', bash: 'shellscript', zsh: 'shellscript', ts: 'typescript', js: 'javascript', py: 'python', yml: 'yaml' }
const known = new Set(highlighter.getLoadedLanguages())
// a block with its copy button (the view Copyable answers it): `<div class="copyable">`
const highlight = (code, lang, problems = []) => {
  const l = aliases[lang] || lang
  const html = highlighter.codeToHtml(code, {
    lang: known.has(l) ? l : 'text',
    themes: { light: 'github-light', dark: 'chernobyl' },
    defaultColor: false,
    // a problem of the compiler, underlined (its positions count from 1)
    decorations: problems.map(d => ({ start: { line: d.line - 1, character: d.col - 1 }, end: { line: d.end_line - 1, character: d.end_col - 1 }, properties: { class: 'wrong' } })),
  })
  return `<div class="copyable"><button type="button" class="copy"><span class="hidden">Copy</span></button>${html}</div>`
}

// --- markdown: ids on headings, links rewritten to the app's routes or to the repository on GitHub ---
const slug = text => text.toLowerCase().replace(/<[^>]+>/g, '').replace(/[`*_]/g, '').replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '')
const md = new MarkdownIt({ html: true })
// markdown-it wraps a highlighted block that does not start with <pre> in another one: the rule writes it as it is
md.renderer.rules.fence = (tokens, i) => highlight(tokens[i].content.trimEnd(), tokens[i].info.trim().split(/\s+/)[0])
let current = { path: '', base: tree, headings: [] }
md.renderer.rules.heading_open = (tokens, i, options, env, self) => {
  const text = tokens[i + 1].children.map(t => t.content).join('')
  const id = slug(text)
  tokens[i].attrSet('id', id)
  const level = Number(tokens[i].tag.slice(1))
  if (level === 2 || level === 3) current.headings.push({ level, id, text })
  return self.renderToken(tokens, i, options)
}
const linkOpen = md.renderer.rules.link_open ?? ((tokens, i, options, env, self) => self.renderToken(tokens, i, options))
md.renderer.rules.link_open = (tokens, i, options, env, self) => {
  const href = tokens[i].attrGet('href') ?? ''
  const [target, hash = ''] = href.split('#')
  // a link to another repository of the organization (written as its GitHub url) that is a page of this site
  const other = target.startsWith(`${org}/`) && target.slice(org.length + 1).match(/^[^/]+\/blob\/[^/]+\/(.+)$/)
  if (other && sourceOf.has(other[1])) {
    tokens[i].attrSet('href', route(other[1]) + (hash ? `#${hash}` : ''))
  } else if (target && !/^[a-z]+:|^\//i.test(target)) {
    const path = posix.normalize(posix.join(posix.dirname(current.path), target)).replace(/\/$/, '')
    const page = path === `${GRAMMAR}.ebnf` ? `${GRAMMAR}.md` : path
    if (sourceOf.has(page)) {
      tokens[i].attrSet('href', route(page) + (hash ? `#${hash}` : ''))
    } else if (!path.startsWith('..')) {
      const base = roots.find(r => existsSync(join(r, path))) ?? current.base
      const kind = existsSync(join(base, path)) && statSync(join(base, path)).isDirectory() ? 'tree' : 'blob'
      tokens[i].attrSet('href', `${org}/${repoOf(base)}/${kind}/${branch}/${path}${hash ? `#${hash}` : ''}`)
    }
  }
  return linkOpen(tokens, i, options, env, self)
}
// a file of the app's texts, once per language; `{{lang}}` in an address is its language's suffix
const localize = Object.fromEntries(translations.map(l => [l, localizer(join(project, `site.${l}.toml`))]))
const writeTexts = (name, make) => {
  writeFileSync(join(out, 'content', `${name}.json`), JSON.stringify(finish(make)).replaceAll('{{lang}}', ''))
  for (const l of translations) writeFileSync(join(out, 'content', `${name}.${l}.json`), JSON.stringify(finish(localize[l].texts(make))).replaceAll('{{lang}}', `.${l}`))
}
// the measured numbers inside a text, once it is translated: `{{nucLines}}` from the object's own `stats`
const finish = value => {
  if (Array.isArray(value)) return value.map(finish)
  if (!value || typeof value !== 'object') return value
  const filled = v => (typeof v === 'string' && value.stats ? v.replace(/\{\{(\w+)\}\}/g, (m, k) => value.stats[k] ?? m) : v)
  return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, finish(filled(v))]))
}
const words = html => html.replace(/<pre[\s\S]*?<\/pre>/g, ' ').replace(/<[^>]+>/g, ' ').replace(/&[a-z]+;/g, ' ')
  .toLowerCase().split(/[^\p{L}\p{N}_]+/u).filter(w => w.length > 2)

// --- the plain pages ---
// Every page and screen again as plain HTML under /static/, for search engines and AI crawlers that run no JavaScript:
// its title, a description, Open Graph, JSON-LD and its text, with its links to other plain pages. Their canonical is
// the app's address, whose page tools/pages.mjs makes from them (ADR-website-0006).
const plainDocs = []
const esc = v => String(v ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
const textOf = html => String(html ?? '').replace(/<button[\s\S]*?<\/button>/g, '').replace(/<[^>]+>/g, '').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, '&')
const plainUrl = path => `${site}/static${path === '/' ? '/index' : path}.html`
const summaryOf = html => { const t = textOf((html.match(/<p>([\s\S]*?)<\/p>/) ?? [, ''])[1]).replace(/\s+/g, ' ').trim(); return t.length > 160 ? `${t.slice(0, 157).replace(/\s\S*$/, '')}…` : t }
const plainStyle = 'body{max-width:860px;margin:0 auto;padding:24px;font:16px/1.6 system-ui,sans-serif;color:#1d1b20}pre{overflow:auto;padding:12px;background:#f4f4f2;border-radius:6px}nav a{margin-right:14px}'
const pageUrl = path => `${site}${path}`
// what a search engine shows of a description
const brief = t => (t.length > 160 ? `${t.slice(0, 157).replace(/\s\S*$/, '')}…` : t)
const plain = (path, title, about, body, data) => {
  const description = brief(about)
  const file = join(out, 'static', `${path === '/' ? 'index' : path.slice(1)}.html`)
  mkdirSync(dirname(file), { recursive: true })
  const ld = JSON.stringify({ '@context': 'https://schema.org', ...data, url: pageUrl(path), image: `${site}/card.png`, description }).replace(/</g, '\\u003c')
  const full = path === '/' ? title : `${title} · ${config.site.title}`
  writeFileSync(file, `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">` +
    `<title>${esc(full)}</title><meta name="description" content="${esc(description)}"><link rel="canonical" href="${pageUrl(path)}">` +
    `<meta property="og:type" content="${path === '/' ? 'website' : 'article'}"><meta property="og:site_name" content="${esc(config.site.title)}">` +
    `<meta property="og:title" content="${esc(full)}"><meta property="og:description" content="${esc(description)}"><meta property="og:url" content="${pageUrl(path)}">` +
    `<meta property="og:image" content="${site}/card.png"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="${esc(`${config.site.title}: ${config.site.lead}`)}"><meta name="twitter:card" content="summary_large_image"><link rel="alternate" type="text/plain" title="llms.txt" href="${site}/llms.txt">` +
    `<script type="application/ld+json">${ld}</script><style>${plainStyle}</style><script async src="https://gc.zgo.at/count.js" data-goatcounter="${config.site.visits}"></script></head><body>` +
    `<nav><a href="/static/index.html">${esc(config.site.title)}</a><a href="/static/tools.html">Tools</a><a href="/static/platforms.html">Platforms</a><a href="/llms.txt">llms.txt</a><a href="${path}">Open in the site</a></nav>` +
    `<main>${body.replace(/<button[\s\S]*?<\/button>/g, '').replace(/href="(\/[^"#]*)(#[^"]*)?"/g, (m, to, hash = '') => plainRoutes.has(to) ? `href="/static${to === '/' ? '/index' : to}.html${hash}"` : m)}</main></body></html>\n`)
}
const plainRoutes = new Set()
const section = (title, text, more = '') => `<section><h2>${esc(title)}</h2>${text ? `<p>${esc(text)}</p>` : ''}${more}</section>`
const code = html => `<pre><code>${esc(textOf(html))}</code></pre>`
const list = items => `<ul>${items.join('')}</ul>`
const article = { '@type': 'TechArticle', isPartOf: { '@type': 'WebSite', name: config.site.title, url: site } }

// --- write ---
for (const dir of ['content', 'static']) rmSync(join(out, dir), { recursive: true, force: true })
mkdirSync(join(out, 'content'), { recursive: true })
const index = []
for (const path of pages) {
  current = { path, base: sourceOf.get(path), headings: [] }
  const html = md.render(read(path))
  if (/^\s*<hr>/.test(html)) fail(`${path}: its page starts with the document's header`)
  const title = titleOf(path)
  const source = path === `${GRAMMAR}.md`
    ? `${org}/lang/blob/${branch}/${GRAMMAR}.ebnf`
    : `${org}/${repoOf(current.base)}/blob/${branch}/${path}`
  writeFileSync(join(out, 'content', `${keyOf(path)}.json`),
    JSON.stringify({ path: route(path), title, html, headings: current.headings, source }))
  index.push({ path: route(path), title, headings: current.headings.map(h => h.text), words: [...new Set(words(html))].join(' ') })
  plainDocs.push({ path: route(path), title, html })
}
writeFileSync(join(out, 'content', 'search.json'), JSON.stringify(index))

// the site: the side menu of site.toml (a page with `*` expands to the pages it matches, in order, once each), the
// top links, the footer and where the repositories are
const pattern = p => new RegExp('^' + p.split('*').map(x => x.replace(/[.+?^${}()|\\]/g, '\\$&')).join('[^/]*') + '$')
const expand = p => p.includes('*') ? pages.filter(x => !x.endsWith('/README.md') && pattern(p).test(x.replace(/\.md$/, ''))) : pages.filter(x => x === `${p}.md`)
const sections = config.sidebar.map(section => {
  const seen = new Set()
  const items = section.pages.flatMap(expand).filter(x => !seen.has(x) && seen.add(x))
  return { title: section.title, items: items.map(x => ({ title: titleOf(x), path: route(x) })) }
})
// every text a view asks for by its key is in [ui]
for (const f of walk(project, 'components').filter(f => f.endsWith('.nuc')))
  for (const [, expression] of readFileSync(join(project, f), 'utf8').matchAll(/Label\(of = ([^)]*)\)/g))
    for (const [, compared, key] of expression.matchAll(/(== )?"([^"]*)"/g))
      if (!compared && !key.includes('${') && !(key in config.ui)) fail(`${f}: no "${key}" in [ui] of site.toml`)
// --- what the installed compiler makes when the site is built: the samples, the agent's fix, the onboardings ---
const nuclear = process.env.NUCLEAR || 'nuclear'
const scratch = mkdtempSync(join(tmpdir(), 'nuclear-site-'))
const fillSite = t => t.replaceAll('{{site}}', site)
// a command line split as a shell would (double quotes group), run in `dir`; its output without colors
const argv = line => [...line.matchAll(/"([^"]*)"|(\S+)/g)].map(m => m[1] ?? m[2])
const runIn = (dir, line) => {
  const [cmd, ...args] = argv(line)
  const r = spawnSync(cmd === 'nuclear' ? nuclear : cmd, args, { cwd: dir, encoding: 'utf8', env: { ...process.env, NO_COLOR: '1' } })
  if (r.error) throw r.error
  const output = `${r.stderr ?? ''}${r.stdout ?? ''}`.replace(/\x1b\[[0-9;]*m/g, '').replaceAll(dir, '.').replaceAll(scratch, '').trim()
  return { output, status: r.status }
}
const must = (dir, line) => {
  const r = runIn(dir, line)
  if (r.status !== 0) {
    console.error(`\`${line}\` failed in ${dir}:\n${r.output}`)
    process.exit(1)
  }
  return r.output
}
// an answer without the lines that say what is run (`$ nuclear check . --json`)
const withoutEcho = text => text.split('\n').filter(l => !l.startsWith('$ ')).join('\n').trim()
// the language a generated file is highlighted as
const LANG = { '.ts': 'typescript', '.dart': 'dart', '.py': 'python' }
const extOf = f => f.slice(f.lastIndexOf('.'))

// the files of a folder (relative paths), without what a build or a package manager writes
const GENERATED_SKIP = new Set(['node_modules', '.venv', '.dart_tool', '.nuclear', '.git', '.claude', '.cursor', 'android', 'ios', 'macos', 'linux', 'windows', 'web'])
const files = (base, dir = '') => existsSync(join(base, dir))
  ? readdirSync(join(base, dir)).flatMap(name => {
      const path = posix.join(dir, name)
      if (GENERATED_SKIP.has(name)) return []
      return statSync(join(base, path)).isDirectory() ? files(base, path) : [path]
    })
  : []
const nucOf = base => files(base).filter(f => f.endsWith('.nuc') && !f.startsWith('build/')).sort()
const linesOf = (base, list) => list.reduce((n, f) => n + readFileSync(join(base, f), 'utf8').split('\n').filter(l => l.trim()).length, 0)
// the file a dialect writes from `nuc` (same name, any separator): `todos_controller.nuc` → `todos.controller.ts`
const norm = name => name.toLowerCase().replace(/[^a-z0-9]/g, '')
// the same path first (`data/entities/todo.nuc` → `…/data/entities/todo.py`, never `todo_repository.py`)
const outputOf = (build, nuc) => {
  const code = files(build).filter(f => LANG[extOf(f)])
  const same = nuc.replace(/\.nuc$/, '')
  const stem = norm(posix.basename(nuc, '.nuc'))
  return code.find(f => f.slice(0, -extOf(f).length).endsWith(same)) ?? code.find(f => norm(posix.basename(f, extOf(f))).startsWith(stem))
}
// the files of a platform's onboarding the site shows: the one of its page, the architecture's layers
const shownOf = o => [...new Set([o.show,
  ...(config.home.layers.platforms.find(l => l.platform === o.platform)?.nodes ?? []).map(n => n.file)])]

// the onboarding of each platform: its steps run again in a scratch folder; the .nuc they make must be the example
// of the tree (UPDATE_EXAMPLES=1 writes the example from them)
const update = !!process.env.UPDATE_EXAMPLES
const sampleOf = o => {
  for (const s of o.sample.shots) if (!existsSync(join(out, s.src))) fail(`[onboarding.sample] ${o.platform}: public${s.src} does not exist`)
  return o.sample
}
const onboardings = new Map(config.onboarding.map(o => {
  const work = mkdtempSync(join(scratch, `${o.platform}-`))
  let dir = work
  const steps = o.steps.map(step => {
    if (!step.run) return { title: step.title, text: step.text, command: step.command, output: '' }
    const output = must(dir, step.run)
    const words = argv(step.run)
    if (words[1] === 'new') dir = join(dir, words[2])
    return { title: step.title, text: step.text, command: step.run, output }
  })
  const example = join(tree, o.example)
  const made = nucOf(dir)
  if (update) {
    rmSync(example, { recursive: true, force: true })
    for (const f of made) {
      mkdirSync(dirname(join(example, f)), { recursive: true })
      copyFileSync(join(dir, f), join(example, f))
    }
  }
  const kept = nucOf(example)
  const differ = [...new Set([...made, ...kept])].filter(f => !existsSync(join(example, f)) || !existsSync(join(dir, f)) ||
    readFileSync(join(example, f), 'utf8') !== readFileSync(join(dir, f), 'utf8'))
  if (differ.length) {
    console.error(`${o.example} is not what its onboarding makes (${differ.join(', ')}): run the steps again, or UPDATE_EXAMPLES=1`)
    process.exit(1)
  }
  // level 4: the shown file and what each dialect of the platform writes from it, built by the compiler
  const platform = config.platforms.find(p => p.key === o.platform)
  const manifest = readFileSync(join(dir, 'config.nuc'), 'utf8')
  const own = manifest.match(/dialect = "([^"]+)"/)[1]
  let generated = { files: 0, lines: 0 }
  const builds = platform.dialects.map(dialect => {
    const copy = join(scratch, `${o.platform}-${dialect}`)
    rmSync(copy, { recursive: true, force: true })
    mkdirSync(copy)
    for (const f of made) {
      mkdirSync(dirname(join(copy, f)), { recursive: true })
      copyFileSync(join(dir, f), join(copy, f))
    }
    writeFileSync(join(copy, 'config.nuc'), manifest.replace(`dialect = "${own}"`, `dialect = "${dialect}"`))
    must(copy, 'nuclear build .')
    const build = join(copy, 'build')
    const code = files(build).filter(f => LANG[extOf(f)])
    if (dialect === own) generated = { files: code.length, lines: linesOf(build, code) }
    return { dialect, build }
  })
  // a file of the example, and what each dialect of the platform writes from it
  const codeOf = file => {
    if (!existsSync(join(dir, file))) fail(`${o.example} has no ${file}`)
    return { path: file, html: highlight(readFileSync(join(dir, file), 'utf8').trim(), 'nuclear'), outputs: builds.map(({ dialect, build }) => {
      const out = outputOf(build, file) ?? fail(`the ${dialect} build of ${o.example} writes no file for ${file}`)
      return { dialect, path: `build/${out}`, html: highlight(readFileSync(join(build, out), 'utf8').trim(), LANG[extOf(out)]) }
    }) }
  }
  const codes = new Map(shownOf(o).map(f => [f, codeOf(f)]))
  // the onboarding with an agent: shown, never run (it needs the reader's agent)
  const fill = text => fillSite(text.trim()).replaceAll('{{platform}}', o.platform)
    .replaceAll('{{app}}', posix.basename(o.example)).replaceAll('{{prompt}}', o.prompts[0])
  const agentSteps = config.agent_onboarding.map(st => ({ title: st.title, text: st.text, command: fill(st.command), output: '' }))
  return [o.platform, {
    dir,
    app: posix.basename(o.example),
    agentSteps,
    prompts: o.prompts,
    ...(o.sample && { sample: sampleOf(o) }),
    example: `${org}/lang/tree/${branch}/${o.example}`,
    steps,
    code: codes.get(o.show),
    codes,
    stats: { nucFiles: made.length, nucLines: linesOf(dir, made), outFiles: generated.files, outLines: generated.lines },
  }]
}))
// what a developer sees of an app of the demonstration: its files, and what the compiler says of a file with a mistake
const demoApps = studioConfig.apps.map(app => {
  const { dir, code } = onboardings.get(app.platform)
  return {
    name: app.name, platform: app.platform, dialect: code.outputs[0].dialect, serve: app.serve, logo: app.logo,
    files: app.files.map(f => {
      const file = join(dir, f.path)
      if (!existsSync(file)) fail(`studio.toml: ${app.name} has no file ${f.path}`)
      const right = readFileSync(file, 'utf8')
      const wrong = f.mistake ? right.replace(f.mistake.from, f.mistake.to) : right
      let problems = []
      if (f.mistake) {
        writeFileSync(file, wrong)
        problems = JSON.parse(withoutEcho(runIn(dir, 'nuclear check --json').output))
        must(dir, 'nuclear fix .')
        const fixed = readFileSync(file, 'utf8')
        writeFileSync(file, right)
        if (!problems.length || fixed !== right) fail(`studio.toml: the mistake of ${f.path} is not one nuclear fix corrects`)
      }
      return {
        path: f.path, name: posix.basename(f.path), folder: posix.dirname(f.path).split('/').slice(-1)[0].replace('.', app.name),
        html: highlight(wrong.trim(), 'nuclear', problems), fixed: f.mistake ? highlight(right.trim(), 'nuclear') : '',
        problems: problems.map(d => ({ code: d.code, line: d.line, col: d.col, message: d.message, fix: '' })), suggestions: f.suggestions ?? [],
      }
    }),
  }
})
rmSync(scratch, { recursive: true, force: true })

// the documents a tool or a platform lists, by their path in the tree: each must be a page
const pagesOf = (owner, paths) => paths.map(p => {
  if (!sourceOf.has(`${p}.md`)) {
    console.error(`${owner}: ${p} is not a page of the tree`)
    process.exit(1)
  }
  return { title: titleOf(`${p}.md`), path: route(`${p}.md`) }
})
const flowOf = f => {
  const m = f.match(/^(.+?) → (.+?)(?:: (.+))?$/)
  return { source: m[1], target: m[2], text: m[3] ?? '' }
}

// --- the logos and the icons: SVG files whose colour follows the reader's theme (an <img> reads prefers-color-scheme) ---
const THEME = { light: '#17200f', dark: '#dbe7d2', accentLight: '#3d7a00', accentDark: '#a7ff00' }
const luminance = hex => {
  const [r, g, b] = [0, 2, 4].map(i => parseInt(hex.slice(i, i + 2), 16) / 255).map(c => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const themed = (light, dark, prop) => `<style>*{${prop}:${light}}@media (prefers-color-scheme:dark){*{${prop}:${dark}}}</style>`
mkdirSync(join(out, 'logos'), { recursive: true })
// a logo is a simple-icons slug, or { devicon = "<folder>/<file>", name } for a brand simple-icons leaves out (VS Code,
// IntelliJ IDEA), or { lucide = "<icon>", name } for a product with no free logo (Codex); { simple, name } renames one
const lucideSvg = (owner, name, light, dark) => {
  const file = join(project, 'tools/node_modules/lucide-static/icons', `${name}.svg`)
  if (!existsSync(file)) {
    console.error(`${owner}: lucide has no icon "${name}"`)
    process.exit(1)
  }
  const svg = readFileSync(file, 'utf8').replace(/<!--.*?-->\s*/s, '').replace('stroke="currentColor"', '')
  return svg.replace(/(<svg[^>]*>)/, `$1${themed(light, dark, 'stroke')}`)
}
const logos = new Map(Object.entries(config.logos).map(([name, source]) => {
  const file = join(out, 'logos', `${name}.svg`)
  if (typeof source === 'object' && source.devicon) {
    const from = join(project, 'tools/node_modules/devicon/icons', `${source.devicon}.svg`)
    if (!existsSync(from)) {
      console.error(`[logos] ${name}: devicon has no "${source.devicon}"`)
      process.exit(1)
    }
    copyFileSync(from, file)
    return [name, { name: source.name, src: `/logos/${name}.svg` }]
  }
  if (typeof source === 'object' && source.lucide) {
    writeFileSync(file, lucideSvg(`[logos] ${name}`, source.lucide, THEME.light, THEME.dark))
    return [name, { name: source.name, src: `/logos/${name}.svg` }]
  }
  const slug = typeof source === 'object' ? source.simple : source
  const icon = Object.values(simpleIcons).find(i => i?.slug === slug)
  if (!icon) {
    console.error(`[logos] ${name}: simple-icons has no "${slug}"`)
    process.exit(1)
  }
  // a brand colour too dark for the dark theme (or too light for the light one) takes the theme's text colour
  const l = luminance(icon.hex)
  const light = l > 0.7 ? THEME.light : `#${icon.hex}`
  const dark = l < 0.08 ? THEME.dark : `#${icon.hex}`
  writeFileSync(file, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" role="img">${themed(light, dark, 'fill')}<path d="${icon.path}"/></svg>`)
  return [name, { name: source.name ?? icon.title, src: `/logos/${name}.svg` }]
}))
const logo = (owner, name) => {
  if (!logos.has(name)) {
    console.error(`${owner}: no logo "${name}" in [logos] of site.toml`)
    process.exit(1)
  }
  return logos.get(name)
}
mkdirSync(join(out, 'icons'), { recursive: true })
mkdirSync(join(out, 'brand'), { recursive: true })
const icon = (owner, name) => {
  if (name.startsWith('brand:')) {
    const mark = name.slice(6)
    if (!marks[mark]) {
      console.error(`${owner}: tools/marks.mjs has no mark "${mark}"`)
      process.exit(1)
    }
    writeFileSync(join(out, 'brand', `${mark}.svg`), marks[mark]())
    return `/brand/${mark}.svg`
  }
  writeFileSync(join(out, 'icons', `${name}.svg`), lucideSvg(owner, name, THEME.accentLight, THEME.accentDark))
  return `/icons/${name}.svg`
}
// an output of a dialect, with the logo of its language or framework for its tab
const withLogo = o => ({ ...o, logo: logos.get(o.dialect)?.src ?? '' })

// the examples of a tool: its code, and what its commands really print and write
const examplesOf = t => {
  let dir = join(scratch, `tool-${t.key}`)
  mkdirSync(dir, { recursive: true })
  const paneOf = p => {
    if (p.file) return highlight(readFileSync(join(tree, p.file), 'utf8').trim(), 'nuclear')
    if (p.made) return highlight(readFileSync(join(dir, p.made), 'utf8').trim(), 'nuclear')
    if (p.run) {
      const said = p.run.map(line => {
        const wrong = line.startsWith('! '), command = line.replace(/^! /, ''), { output, status } = runIn(dir, command)
        if ((status !== 0) !== wrong) fail(`[tools] ${t.key}: \`${command}\` answered ${status}:\n${output}`)
        // the generators align their lines to the right
        return p.lang ? output : `$ ${command}\n${command.includes(' gen ') ? output.replace(/^ +/gm, '') : output}`
      })
      return highlight(said.join('\n\n'), p.lang ?? 'text')
    }
    const text = p.code.trim()
    if (p.write) {
      mkdirSync(dirname(join(dir, p.name)), { recursive: true })
      writeFileSync(join(dir, p.name), `${text}\n`)
    }
    return highlight(text, p.lang, p.underline ? JSON.parse(runIn(dir, `nuclear check ${p.name} --dialect ${p.underline} --json`).output) : [])
  }
  return (t.examples ?? []).map(e => {
    if (e.new) {
      must(dir, `nuclear new ${e.new} -p backend`)
      dir = join(dir, e.new)
    }
    if (e.base) for (const f of nucOf(join(tree, e.base))) {
      mkdirSync(dirname(join(dir, f)), { recursive: true })
      copyFileSync(join(tree, e.base, f), join(dir, f))
    }
    let src = ''
    if (e.diagram) {
      const shown = config.home.diagrams.items.find(d => d.key === e.diagram), { file } = e.panes.find(p => p.file)
      if (!shown || !file.startsWith(`${shown.example}/`)) fail(`[tools] ${t.key}: ${file} is not in the diagram "${e.diagram}"`)
      src = `/static/diagram/${e.diagram}{{lang}}.html#${file.slice(shown.example.length + 1)}`
    }
    return { title: e.title, text: e.text, points: e.points, src, panes: e.panes.map(p => ({ name: p.name, html: paneOf(p) })) }
  })
}
const tools = config.tools.map(t => ({
  key: t.key, name: t.name, group: t.group, tagline: t.tagline, pitch: t.pitch, highlights: t.highlights,
  icon: icon(t.key, t.icon), logos: (t.logos ?? []).map(l => logo(t.key, l)), studio: t.studio ?? '', experimental: !!t.experimental, examples: examplesOf(t),
  demo: highlight(t.demo.trim(), 'shellscript'), project: `${org}/lang/tree/${branch}/${t.project}`, pages: pagesOf(t.key, t.pages),
}))
writeTexts('tools', tools)

const platforms = config.platforms.map(p => {
  const { dir: _, codes: __, ...onboarding } = onboardings.get(p.key)
  return {
  key: p.key, name: p.name, dialects: p.dialects.join(' · '), logos: p.dialects.map(d => logo(p.key, d)), tagline: p.tagline, pitch: p.pitch,
  levels: p.levels.map(l => ({ level: l.level, title: l.title, text: l.text, boxes: l.boxes, flows: l.flows.map(flowOf) })),
  guides: p.guides.map(g => ({ title: g.title, text: g.text, pages: pagesOf(p.key, g.pages) })),
  ...onboarding,
  summary: config.platform.summary,
  code: { ...onboarding.code, outputs: onboarding.code.outputs.map(withLogo) },
  }
})
writeTexts('platforms', platforms)

const h = config.home
// the canvas of the architecture: a column each, its nodes stacked in the middle of it, and a wire (a curve from the
// right side of a node to the left side of the next, with a dot running along it) for each `to`. Positions are
// percentages of a canvas that keeps its proportions, so the wires (SVG of the same size) stay on the nodes.
const CANVAS = { width: 1180, pad: 28, head: 34, node: { w: 166, h: 58 }, gap: 92 }
const canvasOf = a => {
  const { width: W, pad, head, gap } = CANVAS
  const { w, h: nh } = CANVAS.node
  const tallest = Math.max(...a.columns.map(c => c.nodes.length))
  const H = pad * 2 + head + (tallest - 1) * gap + nh
  const step = (W - w - 2 * pad) / (a.columns.length - 1)
  const at = new Map(a.columns.flatMap((c, i) => c.nodes.map((n, j) =>
    [n.id, { x: pad + i * step, y: pad + head + ((tallest - c.nodes.length) * gap) / 2 + j * gap, column: i, title: c.title }])))
  const pct = (v, of) => +((v / of) * 100).toFixed(3)
  const iconOf = n => (!n.icon ? '' : n.icon.startsWith('/') ? n.icon : icon(n.id, n.icon))
  const wires = a.columns.flatMap(c => c.nodes.flatMap(n => (n.to ?? []).map(t => {
    const from = at.get(n.id)
    const to = at.get(t) ?? fail(`[home.architecture] ${n.id} feeds "${t}", which is no node`)
    const [x1, y1, x2, y2] = [from.x + w, from.y + nh / 2, to.x, to.y + nh / 2]
    const d = `M${x1} ${y1} C${x1 + (x2 - x1) / 2} ${y1} ${x2 - (x2 - x1) / 2} ${y2} ${x2} ${y2}`
    return { fromId: n.id, toId: t, svg: `<svg viewBox="0 0 ${W} ${H}" aria-hidden="true"><path class="wire-line" d="${d}"/>` +
      `<circle class="wire-dot" r="4"><animateMotion dur="2.4s" begin="${(from.column * 0.6).toFixed(1)}s" repeatCount="indefinite" path="${d}"/></circle></svg>` }
  })))
  return {
    title: a.title, text: a.text, ratio: `${W} / ${H}`,
    columns: a.columns.map((c, i) => ({ title: c.title, left: pct(pad + i * step, W), width: pct(w, W) })),
    nodes: a.columns.flatMap(c => c.nodes.map(n => {
      const p = at.get(n.id)
      return { id: n.id, name: n.name, caption: c.title, text: n.text, icon: iconOf(n), logos: (n.logos ?? []).map(l => logo(n.id, l)),
        path: n.path ? address(n.path) : '', left: pct(p.x, W), top: pct(p.y, H), width: pct(w, W), height: pct(nh, H) }
    })),
    wires,
  }
}
// a declaration of a file of the tree: the line that starts with `from`, the comments over it and its indented body
const declaration = (file, from) => {
  const lines = readFileSync(join(tree, file), 'utf8').split('\n')
  const at = lines.findIndex(l => l.startsWith(from))
  if (at < 0) fail(`[home] ${file}: no line starts with "${from}"`)
  let start = at
  // its comments and its decorators come with it
  while (start > 0 && /^(\/\/|@)/.test(lines[start - 1])) start--
  let end = at + 1
  while (end < lines.length && (lines[end] === '' || /^\s/.test(lines[end]))) end++
  return lines.slice(start, end).join('\n').trim()
}
// a tool of the extension, opened beside its panel; an experimental one is never shown
const showcased = x => {
  const t = tools.find(t => t.key === x.tool) ?? fail(`[home.showcase] no tool "${x.tool}" in [[tools]]`)
  const panel = studioConfig.tools.find(s => s.key === (x.panel ?? t.studio)) ?? fail(`[home.showcase] ${x.tool}: no panel "${x.panel ?? t.studio}" in studio.toml`)
  if (t.experimental || panel.experimental) fail(`[home.showcase] ${x.tool} is experimental: the home page shows only what everyone has`)
  return { key: t.key, panel: panel.key, name: t.name, tagline: t.tagline, pitch: t.pitch, highlights: t.highlights, icon: t.icon, shortcut: panel.shortcut }
}
// the interpreter's badge: each system's line and files, from the latest release; a file package.sh does not write fails
const download = config.site.download
const packaged = readFileSync(join(tree, 'installer/release/package.sh'), 'utf8')
if (!packaged.includes('solo="nuc-$os-$arch"')) fail('[interpreter]: installer/release/package.sh no longer writes nuc-<os>-<arch>')
const soloFile = /^nuc-(linux|macos)-(x86_64|aarch64)\.tar\.gz$|^nuc-windows-(x86_64|aarch64)\.zip$/
const interpreter = {
  ...config.interpreter,
  systems: config.interpreter.systems.map(x => ({
    name: x.name, logos: x.logos.map(l => logo('interpreter', l)),
    html: highlight(x.command.replaceAll('{{download}}', download), x.name === 'Windows' ? 'powershell' : 'shellscript'),
    files: x.files.map(f => soloFile.test(f.file) ? { title: f.title, path: `${download}/${f.file}` } : fail(`[interpreter] ${f.file} is not a file of a release`)),
  })),
}
// Nuclear University: its tracks and lessons; a lesson's page must be a page of the tree, one with none is to come
const university = { ...config.university, tracks: config.university.tracks.map(t => ({ ...t, lessons: t.lessons.map(l => ({ title: l.title, text: l.text, path: l.page ? pagesOf('university', [l.page])[0].path : '' })) })) }
writeTexts('site', {
  title: config.site.title, url: site, org, footer: config.site.footer, visits: config.site.visits, top: config.top.map(t => ({ ...t, path: address(t.path) })), sections, ui: config.ui, interpreter, university,
})

const actions = list => list.map(a => ({ title: a.title, path: address(a.path), primary: !!a.primary }))
// the architecture of an app per platform: its layers top to bottom, each a file of the onboarding and its folder
const layersOf = l => ({ title: l.title, text: l.text, outside: l.outside, outsideText: l.outsideText,
  platforms: l.platforms.map(x => ({ platform: x.platform, name: x.name, enters: x.enters, reaches: x.reaches,
    logos: config.platforms.find(p => p.key === x.platform).dialects.map(d => logo(x.platform, d)),
    nodes: x.nodes.map(n => ({ ...n, folder: posix.dirname(n.file), code: onboardings.get(x.platform).codes.get(n.file).html })) })) })
// the code as a diagram: the extension's own viewer (extensions/tools/nuclear-diagrams), a page per example and language
// with what the compiler writes of it (`nuclear check`) and its files, so nothing is asked to a server
const diagramFolder = join(out, 'static/diagram')
mkdirSync(diagramFolder, { recursive: true })
const viewer = join(tree, 'extensions/tools/nuclear-diagrams/src')
const bundled = { bundle: true, target: 'es2022', jsx: 'automatic', minify: true, define: { 'process.env.NODE_ENV': '"production"' }, nodePaths: [join(project, 'tools/node_modules')], logLevel: 'error' }
// the page: what makes its files (slides, PDF) is a part of its own, read when it is asked
buildSync({
  stdin: { resolveDir: viewer, contents: `import { render } from './viewer'
import { TEXTS } from './texts'
const read = name => fetch(name).then(r => r.ok ? r.text() : Promise.reject(new Error(name)))
const colors = Object.fromEntries([...document.documentElement.style].filter(k => k.startsWith('--vscode-')).map(k => [k, document.documentElement.style.getPropertyValue(k)]))
const page = async () => ({ colors, js: await read('alone.js'), css: await read('viewer.css'), data: { ...D, texts: T } })
const D = JSON.parse(document.getElementById('data').textContent), T = TEXTS[document.documentElement.lang]
const t = (key, ...args) => (T[key] ?? key).replace(/\\{(\\d+)\\}/g, (_, i) => String(args[i] ?? ''))
// #<file>: open at the piece of that file
const file = decodeURIComponent(location.hash.slice(1))
render(document.getElementById('diagram'), { focus: file ? { file, seq: 1 } : undefined, text: D.text, t, codeOf: async file => D.code[file] ?? null, embedded: true, files: true, page })` },
  outdir: diagramFolder, entryNames: 'viewer', chunkNames: '[name]-[hash]', splitting: true, format: 'esm', ...bundled,
})
// the viewer of an exported page: one file, nothing read after it
buildSync({ entryPoints: [join(viewer, 'viewer.tsx')], outfile: join(diagramFolder, 'alone.js'), format: 'iife', ...bundled })
rmSync(join(diagramFolder, 'alone.css'))
// the editors' palette (.studio of styles.css), by the names the viewer asks the editor for
const diagramColors = { 'editor-background': '#151d1a', 'sideBar-background': '#1d2723', foreground: '#dfe6e1', descriptionForeground: '#93a59b', focusBorder: '#e0a526', 'button-background': '#e0a526', 'button-foreground': '#151d1a',
  'charts-orange': '#ff9e5e', 'charts-blue': '#6cb8ff', 'charts-purple': '#c39bff', 'charts-green': '#7ddb8f', 'charts-yellow': '#ffd600', 'charts-red': '#ff7668' }
const diagramOf = item => {
  const copy = join(scratch, `diagram-${item.key}`), example = join(tree, item.example)
  for (const f of nucOf(example)) {
    mkdirSync(dirname(join(copy, f)), { recursive: true })
    copyFileSync(join(example, f), join(copy, f))
  }
  must(copy, 'nuclear check .')
  const file = join(copy, '.nuclear/diagram.nucd')
  if (!existsSync(file)) fail(`[home.diagrams] ${nuclear} writes no diagram of ${item.example}: update it`)
  const text = readFileSync(file, 'utf8')
  const code = Object.fromEntries([...new Set([...text.matchAll(/ file=(\S+)/g)].map(m => m[1]))].map(f => [f, readFileSync(join(copy, f), 'utf8')]))
  const data = JSON.stringify({ text, code }).replace(/</g, '\\u003c')
  for (const lang of ['en', ...translations])
    writeFileSync(join(diagramFolder, `${item.key}${lang === 'en' ? '' : `.${lang}`}.html`), `<!doctype html><html lang="${lang}" style="${Object.entries(diagramColors).map(([k, v]) => `--vscode-${k}:${v}`).join(';')}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><meta name="robots" content="noindex"><title>${esc(item.name)}</title><link rel="stylesheet" href="viewer.css"><style>html,body{margin:0;height:100%}:root{color-scheme:dark}</style></head><body><div id="diagram"></div><script type="application/json" id="data">${data}</script><script type="module" src="viewer.js"></script></body></html>\n`)
  return { key: item.key, name: item.name, src: `/static/diagram/${item.key}{{lang}}.html` }
}
writeTexts('home', {
  title: config.site.title,
  eyebrow: h.hero.eyebrow,
  lead: config.site.lead,
  tagline: config.site.tagline,
  actions: actions(h.actions),
  targets: { title: h.hero.targetsTitle, logos: h.hero.targets.map(t => logo('home.hero', t)) },
  agents: { title: h.hero.agentsTitle, logos: h.hero.agents.map(t => logo('home.hero', t)) },
  install: { title: h.install.title, text: h.install.text,
    systems: h.install.systems.map(x => ({ name: x.name, logos: x.logos.map(l => logo('home.install', l)), html: highlight(fillSite(x.command), 'shellscript') })) },
  architecture: canvasOf(h.architecture),
  layers: layersOf(h.layers),
  diagrams: { title: h.diagrams.title, text: h.diagrams.text, label: h.diagrams.label, path: pagesOf('home.diagrams', [h.diagrams.path])[0].path, items: h.diagrams.items.map(diagramOf) },
  extension: { title: h.extension.title, text: h.extension.text, editorsTitle: h.extension.editorsTitle,
    editors: h.extension.editors.map(e => ({ ...logo('home.extension', e.logo), path: `/tools/${e.tool}` })) },
  ai: { title: h.agents.title, text: h.agents.text, works: h.agents.works.map(w => logo('home.agents', w)),
    // the file from its example's folder: the example names it, the rest of the path does not help
    items: h.agents.items.map(i => ({ name: i.name, solves: i.solves, text: i.text, offers: i.offers, flow: i.flow,
      file: i.files[0].file.replace(/^.*\/examples\/[^/]+\//, ''), icon: icon(`[home.agents] ${i.name}`, i.icon),
      setup: highlight(i.setup, 'nuclear'), command: highlight(i.command, 'shellscript'), request: i.request ? highlight(i.request, 'shellscript') : '',
      files: i.files.map(f => ({ name: posix.basename(f.file), code: highlight(declaration(f.file, f.from), 'nuclear') })) })) },
  libraries: { title: h.libraries.title, text: h.libraries.text, registries: h.libraries.registries.map(r => logo('home.libraries', r)),
    items: h.libraries.items.map(i => ({ name: i.name, text: i.text, file: i.file, registry: logo('home.libraries', i.logo),
      command: highlight(`nuclear add ${i.name}`, 'shellscript'), code: highlight(declaration(i.file, i.from), 'nuclear') })) },
  showcase: { title: h.showcase.title, text: h.showcase.text, caption: h.showcase.caption, items: h.showcase.items.map(showcased) },
  // the editors are one card (the extension), and the editors' row of the extension's block names each
  tools: { title: h.tools.title, text: h.tools.text, items: tools.filter(t => !t.experimental && t.group !== 'Editors') },
})

// the extension's demonstration: the strip's icons are the extension's own, read from its source
const workspace = readFileSync(join(tree, 'extensions/vscode/src/workspace.ts'), 'utf8')
const stripIcon = (table, name, size) => {
  const at = workspace.indexOf(`const ${table}: Record`)
  const body = workspace.slice(at, workspace.indexOf('\n};', at)).match(new RegExp(`^  '?${name}'?: '(.*)',$`, 'm'))
  if (at < 0 || !body) fail(`extensions/vscode/src/workspace.ts: no icon "${name}" in ${table}`)
  return `<svg viewBox="0 0 ${size} ${size}" fill="none" stroke="currentColor" stroke-width="${size / 15}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body[1]}</svg>`
}
for (const t of studioConfig.tools)
  if (!config.tools.some(x => `/tools/${x.key}` === t.more)) fail(`studio.toml: ${t.key} links to no tool of site.toml (${t.more})`)
// a tool's words in the side bar are the extension's own: changed there, they change here
for (const t of studioConfig.tools)
  if (t.about && !workspace.includes(t.about.replace(/'/g, "\\'")) && !workspace.includes(t.about)) fail(`studio.toml: the about of ${t.key} is not the extension's (extensions/vscode/src/workspace.ts)`)
// an icon of the editor around the extension, in the colour of the text around it
const plainIcon = name => {
  const file = join(project, 'tools/node_modules/lucide-static/icons', `${name}.svg`)
  if (!existsSync(file)) fail(`studio: lucide has no icon "${name}"`)
  return readFileSync(file, 'utf8').replace(/<!--.*?-->\s*/s, '').replace(/ class="[^"]*"/, ' aria-hidden="true"')
}
const extensionIcon = readFileSync(join(tree, 'extensions/vscode/icons/nuclear.svg'), 'utf8').replace(/<svg [^>]*>/, '<svg viewBox="0 0 24 24" aria-hidden="true">')
const asJson = text => (text ? highlight(JSON.stringify(JSON.parse(text), null, 2), 'json') : '')
writeTexts('studio', {
  ...studioConfig,
  tools: studioConfig.tools.map(t => ({ experimental: false, about: '', ...t, icon: t.key === 'workspace' ? '' : stripIcon('TOOL_ICONS', t.key, 24) })),
  // VS Code around it: the activity bar (the Nuclear container last, open), the editor's actions of a Nuclear file
  mcp: { ...studioConfig.mcp, tools: studioConfig.mcp.tools.map(t => ({ log: '', ...t, structured: asJson(t.structured) })) },
  chrome: {
    logo: logo('studio', 'vscode').src, nuclear: extensionIcon,
    activity: ['files', 'search', 'git-branch', 'bug-play', 'blocks'].map(plainIcon),
    account: plainIcon('circle-user-round'), manage: plainIcon('settings'),
    actions: ['play', 'bug', 'hammer', 'flask-conical', 'check-check'].map(plainIcon),
    language: plainIcon('globe'), send: plainIcon('send'),
  },
  apps: demoApps.map(a => ({ ...a, logo: logo(a.name, a.logo).src, icon: stripIcon('GLYPHS', a.platform, 16) })),
  groups: studioConfig.groups.map(g => ({ ...g, calls: g.calls.map(c => ({ ...c, body: asJson(c.body), response: asJson(c.response) })) })),
  log: studioConfig.log.map(l => ({ verb: '', path: '', status: '', message: '', where: '', ...l })),
  spots: studioConfig.spots.map(x => ({ hint: '', ...x })),
  variables: studioConfig.variables.map(v => ({ required: false, secret: false, ...v })),
  spec: { ...studioConfig.spec, stations: studioConfig.spec.stations.map(x => ({ gate: false, ...x })) },
  clients: studioConfig.clients.map(c => ({ ...c, logo: logo(c.name, c.logo).src })),
  toolchains: studioConfig.toolchains.map(c => ({ ...c, logo: logo(c.name, c.logo).src })),
})
for (const l of translations) localize[l].close()

// the plain pages: the documents, the home page, the tools and the platforms
const homeData = JSON.parse(readFileSync(join(out, 'content', 'home.json'), 'utf8'))
for (const d of plainDocs) plainRoutes.add(d.path)
for (const r of ['/', '/tools', '/platforms', '/university', ...tools.map(t => `/tools/${t.key}`), ...platforms.flatMap(p => [`/platforms/${p.key}`, `/start/${p.key}`])]) plainRoutes.add(r)
// two pages never share a title in a search engine: a guide named as its tool, or as a reference, says it is the guide
const titled = new Set([...tools, ...platforms].map(x => x.name))
for (const d of plainDocs) {
  const parts = d.path.split('/'), kind = parts[2]
  const full = [d.title, `${d.title}: ${kind}`, `${d.title}: ${parts.slice(1).join(' ')}`].find(x => !titled.has(x))
  titled.add(full)
  plain(d.path, full, summaryOf(d.html) || `${d.title}: the ${kind} of ${config.site.title}.`, d.html, { ...article, headline: d.title })
}
const pageLinks = pages => list(pages.map(x => `<li><a href="${x.path}">${esc(x.title)}</a></li>`))
plain('/', config.site.searchTitle, config.site.searchText, [
  `<h1>${esc(config.site.lead)}</h1><p>${esc(config.site.tagline)}</p>`,
  section(homeData.install.title, homeData.install.text, homeData.install.systems.map(x => `<h3>${esc(x.name)}</h3>${code(x.html)}`).join('')),
  section(homeData.architecture.title, homeData.architecture.text),
  section(homeData.ai.title, homeData.ai.text, homeData.ai.items.map(i => `<h3>${esc(i.name)}</h3><p><strong>${esc(i.solves)}</strong></p><p>${esc(i.text)}</p>` +
    list(i.offers.map(o => `<li>${esc(o)}</li>`)) + `<ol>${i.flow.map(f => `<li>${esc(f)}</li>`).join('')}</ol>` + i.files.map(f => `<h4>${esc(f.name)}</h4>${code(f.code)}`).join('') + (i.request ? code(i.request) : '')).join('')),
  section(homeData.layers.title, homeData.layers.text, homeData.layers.platforms.map(p => `<h3>${esc(p.name)}</h3>` +
    `<ol>${p.nodes.map(n => `<li><strong>${esc(n.name)}</strong> (<code>${esc(n.folder)}</code>): ${esc(n.text)} ${esc(n.rule)}</li>`).join('')}</ol>`).join('')),
  section(homeData.diagrams.title, homeData.diagrams.text, `<p><a href="${homeData.diagrams.path}">${esc(homeData.diagrams.label)}</a></p>`),
  section(homeData.extension.title, homeData.extension.text),
  section(homeData.libraries.title, homeData.libraries.text),
  section(homeData.showcase.title, homeData.showcase.text, list(homeData.showcase.items.map(t => `<li><a href="/tools/${t.key}">${esc(t.name)}</a> (${esc(t.shortcut)}): ${esc(t.tagline)} ${esc(t.pitch)}</li>`))),
  section(interpreter.title, interpreter.text, interpreter.systems.map(x => `<h3>${esc(x.name)}</h3>${code(x.html)}` + list(x.files.map(f => `<li><a href="${f.path}">${esc(f.path.split('/').pop())}</a></li>`))).join('')),
  section(homeData.tools.title, homeData.tools.text, list(tools.map(t => `<li><a href="/tools/${t.key}">${esc(t.name)}</a>: ${esc(t.tagline)}</li>`))),
  section('Platforms', '', list(platforms.map(p => `<li><a href="/platforms/${p.key}">${esc(p.name)}</a> (${esc(p.dialects)}): ${esc(p.tagline)}. <a href="/start/${p.key}">Start</a></li>`))),
].join(''), {
  '@type': 'SoftwareApplication', name: config.site.title, applicationCategory: 'DeveloperApplication', operatingSystem: 'Linux, macOS, Windows',
  license: 'https://www.apache.org/licenses/LICENSE-2.0', offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }, sameAs: [org],
})
plain('/tools', homeData.tools.title, homeData.tools.text, `<h1>${esc(homeData.tools.title)}</h1><p>${esc(homeData.tools.text)}</p>` +
  list(tools.map(t => `<li><a href="/tools/${t.key}">${esc(t.name)}</a>: ${esc(t.tagline)}</li>`)), { ...article, headline: homeData.tools.title })
for (const t of tools) plain(`/tools/${t.key}`, t.name, `${t.tagline} ${t.pitch}`.slice(0, 300), `<h1>${esc(t.name)}</h1><p><strong>${esc(t.tagline)}</strong></p><p>${esc(t.pitch)}</p>` +
  list(t.highlights.map(x => `<li><strong>${esc(x.title)}</strong>: ${esc(x.text)}</li>`)) +
  t.examples.map(e => section(e.title, e.text, e.panes.map(p => `<h3>${esc(p.name)}</h3>${code(p.html)}`).join('') + list(e.points.map(x => `<li>${esc(x)}</li>`)))).join('') + code(t.demo) + pageLinks(t.pages), { ...article, headline: t.name })
plain('/platforms', 'Platforms', config.platform.summary ?? '', `<h1>Platforms</h1>` +
  list(platforms.map(p => `<li><a href="/platforms/${p.key}">${esc(p.name)}</a> (${esc(p.dialects)}): ${esc(p.tagline)}</li>`)), { ...article, headline: 'Platforms' })
plain('/university', university.title, university.text, `<h1>${esc(university.title)}</h1><p>${esc(university.text)}</p>` +
  university.tracks.map(t => `<h2>${esc(t.title)}</h2><p>${esc(t.text)}</p><ol>${t.lessons.map(l => `<li>${l.path ? `<a href="${l.path}">${esc(l.title)}</a>` : esc(l.title)}: ${esc(l.text)}</li>`).join('')}</ol>`).join(''), { ...article, headline: university.title })
for (const p of platforms) {
  plain(`/platforms/${p.key}`, p.name, `${p.tagline} ${p.pitch}`.slice(0, 300), `<h1>${esc(p.name)}</h1><p>${esc(p.dialects)}</p><p><strong>${esc(p.tagline)}</strong></p><p>${esc(p.pitch)}</p>` +
    p.levels.map(l => `<h2>${esc(l.level)}: ${esc(l.title)}</h2><p>${esc(l.text)}</p>`).join('') + `<h2>The code</h2>${code(p.code.html)}<p>${esc(p.stats ? finish(p).summary : '')}</p>` + p.guides.map(g => `<h2>${esc(g.title)}</h2><p>${esc(g.text)}</p>${pageLinks(g.pages)}`).join('') +
    `<p><a href="/start/${p.key}">Start</a></p>`, { ...article, headline: p.name })
  plain(`/start/${p.key}`, `Start: ${p.name}`, p.steps.map(x => x.title).join(', '), `<h1>Start: ${esc(p.name)}</h1>` +
    (p.sample ? `<h2>${esc(p.sample.title)}</h2><p>${esc(p.sample.text)}</p><p><a href="${p.sample.repository}">${p.sample.repository}</a></p>${p.sample.shots.map(s => `<img src="${s.src}" alt="${esc(s.caption)}" width="432" height="970">`).join('')}` : '') +
    p.steps.map(x => `<h2>${esc(x.title)}</h2><p>${esc(x.text)}</p><pre><code>$ ${esc(x.command)}</code></pre>`).join('') +
    `<h2>With your agent</h2>` + list(p.prompts.map(x => `<li>${esc(x)}</li>`)), { ...article, '@type': 'HowTo', name: `Start: ${p.name}`, step: p.steps.map(x => ({ '@type': 'HowToStep', name: x.title, text: `${x.text} $ ${x.command}` })) })
}

// llms.txt (llmstxt.org): what an AI agent reads first; llms-full.txt carries the short sheets and the reference
const briefs = pages.filter(p => p.includes('/07-reference/brief/'))
  .sort((a, b) => (a.endsWith('nuclear-base.md') ? -1 : b.endsWith('nuclear-base.md') ? 1 : a.localeCompare(b)))
const link = p => `- [${titleOf(p)}](${plainUrl(route(p))})`
writeFileSync(join(out, 'llms.txt'), [
  `# ${config.site.title}`, '',
  `> ${config.site.tagline} Its syntax is not TypeScript, Dart nor Python: read the sheet of the dialect before`,
  '> writing. With the CLI: `nuclear spec --brief --dialect <d>`.',
  '', homeData.ai.text, '',
  `The whole site, without JavaScript: [home](${plainUrl('/')}), [tools](${plainUrl('/tools')}), [platforms](${plainUrl('/platforms')}), [university](${plainUrl('/university')}).`,
  '', '## Sheets (read first)', '', ...briefs.map(link), '',
  '## Platforms', '', ...platforms.flatMap(p => [`- [${p.name}: ${p.tagline}](${plainUrl(`/platforms/${p.key}`)})`, `- [Start: ${p.name}](${plainUrl(`/start/${p.key}`)})`]), '',
  '## Tools', '', ...tools.map(t => `- [${t.name}: ${t.tagline}](${plainUrl(`/tools/${t.key}`)})`), '',
  // the side menu's sections, the same order as the site
  ...sections.flatMap(sec => [`## ${sec.title}`, '', ...sec.items.map(i => `- [${i.title}](${site}/static/${i.path.slice(1)}.html)`), '']),
].join('\n'))
writeFileSync(join(out, 'llms-full.txt'), [...briefs, 'nuclearlang/docs/08-guides/reference.md'].map(p => `<!-- ${p} -->\n${read(p).trim()}\n`).join('\n'))
writeFileSync(join(out, 'sitemap.xml'), '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' +
  [...plainRoutes].map(pageUrl).map(u => `  <url><loc>${u}</loc></url>`).join('\n') + '\n</urlset>\n')
// the installers (curl … | sh, irm … | iex) are the tree's own, served at the site's root
for (const f of ['install.sh', 'install.ps1']) copyFileSync(join(tree, 'installer/release', f), join(out, f))
// every crawler, the AI ones named: the site is meant to be read and cited by models
const crawlers = ['*', 'GPTBot', 'OAI-SearchBot', 'ChatGPT-User', 'ClaudeBot', 'Claude-SearchBot', 'Claude-User', 'PerplexityBot', 'Perplexity-User', 'Google-Extended', 'Applebot-Extended', 'CCBot', 'Meta-ExternalAgent', 'Amazonbot', 'DuckAssistBot', 'MistralAI-User']
writeFileSync(join(out, 'robots.txt'), crawlers.map(c => `User-agent: ${c}\nAllow: /\n`).join('\n') + `\nSitemap: ${site}/sitemap.xml\n`)

// what the app adds to the address of its content (config/versioned_content.nuc): it changes when the content does
const version = createHash('sha256')
for (const f of readdirSync(join(out, 'content'), { recursive: true }).sort()) if (f.endsWith('.json')) version.update(f).update(readFileSync(join(out, 'content', f)))
writeFileSync(join(project, '.env'), `CONTENT_VERSION=${version.digest('hex').slice(0, 12)}\n`)

console.log(`content: ${pages.length} pages from ${roots.length} repositories (${roots.map(repoOf).join(', ')}) → public/`)
