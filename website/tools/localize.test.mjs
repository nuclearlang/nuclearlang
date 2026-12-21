import assert from 'node:assert'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { localizer } from './localize.mjs'

const using = toml => {
  const file = join(mkdtempSync(join(tmpdir(), 'localize-')), 'es.toml')
  writeFileSync(file, toml)
  const said = { exit: null, errors: [] }
  const l = localizer(file)
  return { texts: l.texts, close: () => {
    const [exit, error] = [process.exit, console.error]
    process.exit = code => { said.exit = code }
    console.error = e => said.errors.push(e)
    try { l.close() } finally { [process.exit, console.error] = [exit, error] }
    return said
  } }
}

test('texts are translated; code, pages and compiler messages are not', () => {
  const l = using('"Hello" = "Hola"\n"Screen" = "Pantalla"')
  assert.deepEqual(
    l.texts({ title: 'Hello', name: 'Screen', html: 'Hello', pages: [{ title: 'A page' }], problems: [{ text: 'Hello' }], items: [{ title: 'A page', path: '/a' }] }),
    { title: 'Hola', name: 'Pantalla', html: 'Hello', pages: [{ title: 'A page' }], problems: [{ text: 'Hello' }], items: [{ title: 'A page', path: '/a' }] })
  assert.equal(l.close().exit, null)
})

test('a text with no translation stops the build, also under a key of [ui] that is kept elsewhere', () => {
  const l = using('')
  l.texts({ ui: { problems: 'Problems' } })
  const said = l.close()
  assert.equal(said.exit, 1)
  assert.match(said.errors[0], /no translation of "Problems"/)
})

test('a translation of no text stops the build', () => {
  assert.equal(using('"Gone" = "Ido"').close().exit, 1)
})
