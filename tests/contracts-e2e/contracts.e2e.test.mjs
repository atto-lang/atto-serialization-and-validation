// The published JSON Schemas, checked with Ajv: a validator this project did not write, which is
// what somebody using the contracts would reach for. Run: npm ci && npm test
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import { rejectDuplicateJsonKeys } from '../../scripts/zorde-static-contract-ir.mjs';

const CONTRACTS = fileURLToPath(new URL('../../contracts/', import.meta.url));
const read = path => JSON.parse(readFileSync(join(CONTRACTS, path), 'utf8'));
const show = value => JSON.stringify(value).slice(0, 200);

function validator(schema, name) {
  const ajv = new Ajv2020({ strict: false, allErrors: true });
  if (!name) return ajv.compile(schema);
  ajv.addSchema(schema);
  return ajv.compile({ $ref: schema.$id + '#/$defs/' + name });
}

for (const [schemaFile, folder] of [
  ['zorde/scalars.schema.json', 'zorde/scalar-instances'],
  ['zorde/authored.schema.json', 'zorde/instances'],
  ['protobuf/authored.schema.json', 'protobuf/instances']
]) {
  const schema = read(schemaFile);
  for (const name of readdirSync(join(CONTRACTS, folder))) {
    const accepts = validator(schema, name);
    const examples = kind => readdirSync(join(CONTRACTS, folder, name, kind)).map(file => [file, read(join(folder, name, kind, file))]);

    test(name + ': every example gets the answer its folder says', () => {
      for (const [file, value] of examples('valid')) assert.ok(accepts(value), file + ': ' + show(accepts.errors));
      for (const [file, value] of examples('invalid')) assert.ok(!accepts(value), file + ' must be refused');
    });

    test(name + ': a value of the wrong kind, or with a field missing, added or replaced, is refused', () => {
      const refuse = (value, why) => assert.ok(!accepts(value), why + ' must be refused: ' + show(value));
      for (const value of [null, true, [], ...(schema.$defs[name].type === 'object' ? ['text', 1, {}] : [{}])]) refuse(value, 'the wrong kind');
      const walk = (value, whole, put) => {
        if (Array.isArray(value)) return value.forEach((item, i) => walk(item, whole, next => put(value.with(i, next))));
        if (value === null || typeof value !== 'object') return;
        refuse(whole(put({ ...value, extra: 1 })), 'an unknown field');
        for (const key of Object.keys(value)) {
          const { [key]: _, ...without } = value;
          refuse(whole(put(without)), 'without ' + key);
          refuse(whole(put({ ...value, [key]: null })), 'null for ' + key);
          walk(value[key], whole, next => put({ ...value, [key]: next }));
        }
      };
      for (const [, value] of examples('valid')) walk(value, x => x, x => x);
    });
  }
}

test('an actor envelope has exactly the fields that its event needs', () => {
  const accepts = validator(read('v1/actor-envelope.schema.json'));
  const optional = { target_actor: 'b', payload_utf8: '', error_code: 'E_FAILED' };
  const needed = { message: 'target_actor,payload_utf8', failure: 'error_code', shutdown: '', unknown: null };
  for (const event of Object.keys(needed)) for (let bits = 0; bits < 8; bits++) {
    const extra = Object.fromEntries(Object.entries(optional).filter((_, i) => bits & (1 << i)));
    const envelope = { version: 1, event, message_id: 'm', source_actor: 'a', ...extra };
    assert.equal(accepts(envelope), Object.keys(extra).join() === needed[event], show(envelope));
  }
  const message = { version: 1, event: 'message', message_id: 'm', source_actor: 'a', target_actor: 'b', payload_utf8: 'x' };
  const failure = { version: 1, event: 'failure', message_id: 'm', source_actor: 'a', error_code: 'E_FAILED' };
  for (const [base, change, ok] of [
    [message, { message_id: '🙂'.repeat(128) }, true], [message, { message_id: '🙂'.repeat(129) }, false],
    [message, { source_actor: '' }, false], [message, { target_actor: 'b'.repeat(129) }, false],
    [message, { payload_utf8: 'x'.repeat(65536) }, true], [message, { payload_utf8: 'x'.repeat(65537) }, false],
    [message, { version: 2 }, false], [message, { version: '1' }, false], [message, { trace: 'x' }, false],
    [failure, { error_code: 'E' + 'X'.repeat(63) }, true], [failure, { error_code: 'E' + 'X'.repeat(64) }, false],
    [failure, { error_code: 'E_FAILED\n' }, false], [failure, { error_code: 'e_failed' }, false], [failure, { error_code: '' }, false]
  ]) assert.equal(accepts({ ...base, ...change }), ok, show(change));
});

test('the duplicate key check agrees with JSON.parse on thousands of random documents', () => {
  let state = 7;
  const next = size => { state = Math.imul(state ^ (state >>> 15), 0x2c1b3c6d) + 0x9e3779b9 >>> 0; return (state >>> 8) % size; };
  const pick = list => list[next(list.length)];
  const names = ['a', 'b', '__proto__', 'constructor', 'toString', '', 'é', '🙂', '{', '"', '\\', 'a:', ',', '1'];
  const escape = text => '"' + [...text].map(c => next(3) ? JSON.stringify(c).slice(1, -1) : [...Array(c.length).keys()].map(i => '\\u' + c.charCodeAt(i).toString(16).padStart(4, '0')).join('')).join('') + '"';
  const space = () => pick(['', '', ' ', '\n', '\t\r']);
  let repeated;
  const document = depth => {
    const kind = depth > 4 ? 2 : next(4);
    const wrap = (open, items, close) => open + space() + items.join(space() + ',' + space()) + space() + close;
    if (kind === 0) return wrap('[', Array.from({ length: next(4) }, () => document(depth + 1)), ']');
    if (kind === 1) {
      const used = new Set();
      return wrap('{', Array.from({ length: next(6) }, () => {
        let name = pick(names);
        while (used.has(name) && next(2)) name = pick(names);
        if (used.has(name)) repeated = true;
        used.add(name);
        return escape(name) + space() + ':' + space() + document(depth + 1);
      }), '}');
    }
    return pick(['1', '-0.5e3', 'true', 'null', escape(pick(names))]);
  };
  const outcome = run => { try { run(); return 'ok'; } catch (error) { return /duplicate JSON object key/.test(error.message) ? 'duplicate' : 'invalid'; } };
  const seen = { ok: 0, duplicate: 0, broken: 0 };
  for (let i = 0; i < 6000; i++) {
    repeated = false;
    const text = space() + document(0) + space();
    const found = outcome(() => rejectDuplicateJsonKeys(text));
    assert.equal(found, repeated ? 'duplicate' : 'ok', text);
    seen[found]++;
    // Take out, repeat or change one character.
    const at = next(text.length);
    const damaged = text.slice(0, at) + pick(['', text[at] + text[at], pick([...'{}[],:"\\0 e'])]) + text.slice(at + 1);
    const parsed = outcome(() => JSON.parse(damaged));
    if (parsed !== 'ok') {
      assert.notEqual(outcome(() => rejectDuplicateJsonKeys(damaged)), 'ok', damaged);
      seen.broken++;
    } else if (!repeated) assert.notEqual(outcome(() => rejectDuplicateJsonKeys(damaged)), 'invalid', damaged);
  }
  assert.ok(Object.values(seen).every(count => count > 200), show(seen));
});
