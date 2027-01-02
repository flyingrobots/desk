import { readFileSync, writeFileSync } from 'node:fs';

// Keep the Desk bindings and the wasm-bindgen runtime functions they use.
const allowed = new Set([
  'memory',
  '__wbg_pilotdraft_free', '__wbg_pilotreading_free',
  'pilotdraft_new', 'pilotdraft_read', 'pilotdraft_replace', 'pilotdraft_tickArtifact', 'pilotdraft_submitPrompt',
  'pilotdraft_openInspection', '__wbg_pilotinspection_free', 'pilotinspection_inspect',
  'pilotdraft_projectSegment', '__wbg_projectsegment_free', 'projectsegment_commit',
  'pilotreading_basis', 'pilotreading_commitId', 'pilotreading_submission', 'pilotreading_revision', 'pilotreading_text',
  '__abort_handler', '__instance_terminated',
  '__wbindgen_malloc', '__wbindgen_realloc', '__wbindgen_free', '__wbindgen_exn_store',
  '__externref_table_alloc', '__wbindgen_externrefs', '__externref_table_dealloc', '__wbindgen_start',
]);

function readUnsigned(bytes, offset) {
  let value = 0;
  for (let place = 1; place <= 2 ** 28; place *= 128) {
    const byte = bytes[offset++];
    if (byte === undefined) throw new Error('Truncated Wasm unsigned integer.');
    value += (byte % 128) * place;
    if (byte < 128 && value <= 0xffffffff) return { value, offset };
  }
  throw new Error('Invalid Wasm unsigned integer.');
}

function encodeUnsigned(value) {
  const bytes = [];
  while (value >= 128) {
    bytes.push((value % 128) + 128);
    value = Math.floor(value / 128);
  }
  return Buffer.from([...bytes, value]);
}

function filterExports(body) {
  const decoder = new TextDecoder('utf-8', { fatal: true });
  const count = readUnsigned(body, 0);
  const entries = [];
  let offset = count.offset;
  for (let index = 0; index < count.value; index += 1) {
    const start = offset;
    const nameLength = readUnsigned(body, offset);
    const nameEnd = nameLength.offset + nameLength.value;
    const name = decoder.decode(body.subarray(nameLength.offset, nameEnd));
    offset = readUnsigned(body, nameEnd + 1).offset;
    if (allowed.has(name)) entries.push(body.subarray(start, offset));
  }
  if (offset !== body.length) throw new Error('Invalid Wasm export section length.');
  return Buffer.concat([encodeUnsigned(entries.length), ...entries]);
}

const path = process.argv[2];
if (!path) throw new Error('Pass the generated Desk Echo Wasm file.');
const bytes = readFileSync(path);
const original = new WebAssembly.Module(bytes);
const sections = [bytes.subarray(0, 8)];
for (let offset = 8; offset < bytes.length;) {
  const id = bytes[offset];
  const size = readUnsigned(bytes, offset + 1);
  const end = size.offset + size.value;
  if (id === 7) {
    const exports = filterExports(bytes.subarray(size.offset, end));
    sections.push(Buffer.from([id]), encodeUnsigned(exports.length), exports);
  } else {
    sections.push(bytes.subarray(offset, end));
  }
  offset = end;
}
const restricted = Buffer.concat(sections);
const exported = WebAssembly.Module.exports(new WebAssembly.Module(restricted)).map(({ name }) => name);
if (exported.length !== allowed.size || exported.some((name) => !allowed.has(name))) {
  throw new Error('The Desk Echo Wasm exports differ from the pilot contract.');
}
writeFileSync(path, restricted);
if (process.env.DESK_QUIET_BUILD !== '1') {
  console.log(`Desk Echo Wasm retained ${exported.length} allowed exports out of ${WebAssembly.Module.exports(original).length}.`);
}
