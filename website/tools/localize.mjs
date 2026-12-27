// The site in another language: a dictionary `site.<language>.toml` of `"English text" = "its translation"`. Each JSON
// of the app is walked and its texts replaced; a text with no translation, or a translation of no text, fails the build,
// so a page is never half translated.
import { readFileSync } from 'node:fs'
import { parse } from 'smol-toml'

export const languages = ['es']

// the keys that hold a text for people; `ui` holds only texts
const TEXT = new Set(['title', 'text', 'lead', 'tagline', 'pitch', 'footer', 'level', 'note', 'label', 'group', 'summary',
  'targetsTitle', 'agentsTitle', 'editorsTitle', 'codeTitle', 'ui', 'prompts', 'criteria', 'todos', 'question', 'answer',
  'role', 'who', 'day', 'hint', 'calls', 'eyebrow', 'caption', 'about', 'solves', 'offers', 'flow', 'rule', 'outside', 'outsideText', 'enters', 'reaches', 'points'])
// a name is translated when the dictionary has it: "Client apps" is, "React" is not
const NAME = new Set(['name', 'source', 'target', 'type'])
// the documentation, and what a command or the compiler wrote, stay as they are
const KEEP = new Set(['pages', 'outputs', 'diagnostics', 'problems', 'suggestions', 'log'])

export const localizer = file => {
  const dictionary = parse(readFileSync(file, 'utf8'))
  const used = new Set()
  const missing = new Set()
  const say = (text, required) => {
    if (text in dictionary) {
      used.add(text)
      return dictionary[text]
    }
    if (required && /\p{L}/u.test(text)) missing.add(text)
    return text
  }
  const walk = (value, key, text) => {
    if (typeof value === 'string') return text ? say(value, true) : NAME.has(key) ? say(value, false) : value
    if (Array.isArray(value)) return value.map(v => walk(v, key, text && typeof v === 'string'))
    if (!value || typeof value !== 'object') return value
    // every value of `ui` is a text, whatever its key; a list of links to pages keeps the pages' own titles
    const kept = (k, v) => key !== 'ui' && (KEEP.has(k) || (k === 'items' && v[0]?.path))
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, kept(k, v) ? v : walk(v, k, key === 'ui' || TEXT.has(k))]))
  }
  return {
    // `title` of the page itself (the product's name) needs its line too: "NuclearLang" = "NuclearLang"
    texts: value => walk(value, '', false),
    close: () => {
      const unused = Object.keys(dictionary).filter(k => !used.has(k))
      if (!missing.size && !unused.length) return
      for (const t of missing) console.error(`${file}: no translation of ${JSON.stringify(t)}`)
      for (const t of unused) console.error(`${file}: a translation of no text: ${JSON.stringify(t)}`)
      process.exit(1)
    },
  }
}
