import assert from 'node:assert'
import test from 'node:test'
import { pageOf } from './pages.mjs'

const shell = '<head>\n<title>App</title>\n<meta name="description" content="app" />\n<script src="/a.js"></script></head><body><div id="root"></div></body>'
const plain = '<head><title>MCP</title><meta name="description" content="mcp"><style>x</style><script src="count"></script></head><body><nav>n</nav><main><a href="/static/tools.html#a">$& cost</a><a href="/static/index.html">home</a><a href="/static/diagram/web.html">d</a></main></body>'

test('a page has the head and the text of its address, once, and the app', () => {
  const page = pageOf(shell, plain)
  assert.equal(page.match(/<title>/g).length, 1)
  assert.equal(page.match(/name="description"/g).length, 1)
  assert.ok(page.includes('<title>MCP</title>') && page.includes('src="/a.js"'))
  assert.ok(!page.includes('count') && !page.includes('<nav>'))
})
test('its links go to the addresses of the site; a diagram stays', () => {
  const page = pageOf(shell, plain)
  assert.ok(page.includes('<a href="/tools#a">$& cost</a><a href="/">home</a><a href="/static/diagram/web.html">'))
})
test('an index.html that changed its shape stops the build', () => assert.throws(() => pageOf('<head></head>', plain)))
