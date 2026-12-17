import assert from 'node:assert/strict';
import test from 'node:test';
import { parseKey } from '@flyingrobots/bijou-tui';
import { editDraft } from '../dist/blocks/text-entry.js';

function insert(raw) {
  const draft = editDraft({ before: ['x'], after: ['y'] }, parseKey(raw));
  return [...draft.before, ...draft.after].join('');
}

test('inserts Space between existing characters', () => {
  assert.equal(insert(' '), 'x y');
});

test('preserves the case of typed ASCII letters', () => {
  for (const letter of 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz') {
    assert.equal(insert(letter), `x${letter}y`);
  }
});

test('inserts printable symbols and ignores non-text keys', () => {
  for (const symbol of '2@?!') {
    assert.equal(insert(symbol), `x${symbol}y`);
  }
  for (const key of ['\t', '\r', '\x01']) {
    assert.equal(insert(key), 'xy');
  }
});
