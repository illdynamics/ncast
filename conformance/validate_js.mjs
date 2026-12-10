// Independent JavaScript oracle for the Ncast control envelope.
// Validates the deterministic vectors in conformance/vectors.json without
// depending on the Rust or Python implementations.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const vectors = JSON.parse(fs.readFileSync(path.join(here, 'vectors.json'), 'utf8'));

const HEADER = 24;
const MAX_PAYLOAD = 65536;

function fail(msg) {
  throw new Error(msg);
}

function decodeCbor(bytes, pos, depth, items) {
  if (depth > 16) fail('CBOR depth');
  if (items <= 0) fail('CBOR item limit');
  const b = bytes[pos];
  if (b === undefined) fail('truncated CBOR');
  const major = b >> 5;
  const a = b & 31;
  let n;
  let p = pos + 1;
  if (a < 24) {
    n = a;
  } else if (a >= 24 && a <= 27) {
    const len = 1 << (a - 24);
    if (p + len > bytes.length) fail('truncated CBOR length');
    let v = 0;
    for (let i = 0; i < len; i++) v = v * 256 + bytes[p + i];
    p += len;
    const min = [0, 24, 256, 65536, 4294967296][a - 23];
    if (v < min) fail('non-minimal CBOR');
    n = v;
  } else {
    fail('reserved/indefinite CBOR');
  }
  let value;
  if (major === 0) {
    value = n;
  } else if (major === 2) {
    if (p + n > bytes.length) fail('truncated bytes');
    value = bytes.slice(p, p + n);
    p += n;
  } else if (major === 3) {
    if (p + n > bytes.length) fail('truncated text');
    value = new TextDecoder('utf-8', { fatal: true }).decode(bytes.slice(p, p + n));
    p += n;
  } else if (major === 4) {
    if (n > items) fail('array limit');
    value = [];
    for (let i = 0; i < n; i++) {
      const r = decodeCbor(bytes, p, depth + 1, items - 1);
      value.push(r.value);
      p = r.pos;
    }
  } else if (major === 5) {
    if (n > items / 2) fail('map limit');
    value = new Map();
    let prev = -1;
    for (let i = 0; i < n; i++) {
      const k = decodeCbor(bytes, p, depth + 1, items - 1);
      if (k.major !== undefined && bytes[p] >> 5 !== 0) fail('map key not uint');
      // Re-parse key directly for strictness.
      const kb = bytes[p];
      if ((kb >> 5) !== 0) fail('map key not uint');
      if (k.value <= prev) fail('map key order');
      prev = k.value;
      p = k.pos;
      const v = decodeCbor(bytes, p, depth + 1, items - 1);
      value.set(prev, v.value);
      p = v.pos;
    }
  } else if (major === 7 && (n === 20 || n === 21 || n === 22)) {
    value = n === 20 ? false : n === 21 ? true : null;
  } else {
    fail('unsupported CBOR type');
  }
  return { value, pos: p, major };
}

function parsePayload(bytes) {
  if (!bytes.length || bytes.length > MAX_PAYLOAD || bytes[0] >> 5 !== 5) fail('root not map');
  const r = decodeCbor(bytes, 0, 0, 4096);
  if (r.pos !== bytes.length) fail('trailing CBOR');
  return r.value;
}

function decodeFrame(hex) {
  const data = Uint8Array.from(Buffer.from(hex, 'hex'));
  if (data.length < HEADER) fail('short header');
  const magic = Buffer.from(data.slice(0, 4)).toString('ascii');
  if (magic !== 'NCST') fail('magic');
  if (data[4] !== 1 || data[5] !== 0) fail('version');
  const kind = (data[6] << 8) | data[7];
  const flags = (data[8] << 8) | data[9];
  if (flags & ~1) fail('flags');
  if (data[10] !== 0 || data[11] !== 0) fail('reserved');
  const len = ((data[12] << 24) | (data[13] << 16) | (data[14] << 8) | data[15]) >>> 0;
  let id = 0n;
  for (let i = 16; i < 24; i++) id = (id << 8n) | BigInt(data[i]);
  if (len === 0 || len > MAX_PAYLOAD || data.length !== HEADER + len) fail('length');
  if (id === 0n) fail('id');
  const payload = data.slice(HEADER);
  const body = parsePayload(payload);
  const known = kind === 2 || kind === 3;
  if (known) {
    if (body.size !== 1 || !body.has(0) || typeof body.get(0) !== 'bigint' && typeof body.get(0) !== 'number') fail('probe schema');
  } else if (flags & 1) {
    fail('unknown critical');
  }
  return true;
}

let ok = 0;
for (const v of vectors) {
  let valid = true;
  try {
    decodeFrame(v.hex);
  } catch {
    valid = false;
  }
  if (valid !== v.valid) {
    throw new Error(`${v.name}: expected valid=${v.valid}, got ${valid}`);
  }
  ok++;
}
console.log(`JS oracle: ${ok} vectors OK`);
