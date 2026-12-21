// HTTP repositories: what a request carries of its parameters (the same test as synapsis-py's test_http.py).
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { splitParams } from '../src/http.js';

describe('an HTTP repository', () => {
  it('a date goes as its ISO text, in a body and in a query', () => {
    const at = new Date(Date.UTC(2026, 0, 15, 9, 30));
    assert.equal(JSON.stringify(splitParams('events', 'POST', { title: 'a', at }).body), '{"title":"a","at":"2026-01-15T09:30:00.000Z"}');
    assert.deepEqual(splitParams('events', 'GET', { since: at }).query, { since: '2026-01-15T09:30:00.000Z' });
  });
});
