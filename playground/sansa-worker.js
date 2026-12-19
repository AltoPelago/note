import { init, Note } from './sdk/browser.js';
import { evaluateQuery, parseQuery, resolveAddress } from '@altopelago/sansa';
import { getQueryValueMetadata } from '@altopelago/sansa/query-metadata';

const limits = { fileBytes: 1 << 20, payloadBytes: 1 << 20, records: 8192, listItems: 16384 };
const resolve = { maxBindings: 512 };
const budget = { maxFromBindings: 512, maxWhereCandidates: 512, maxOrderCandidates: 512, maxResultRecords: 512 };
const sample = 'books=[{title="The Salt Road",price=24},{title="Drift",price=12},{title="Night Trains",price=31}]';
const kinds = {
  1: 'document', 8: 'number', 9: 'infinity', 10: 'NaN', 11: 'null', 12: 'string',
  13: 'toggle', 14: 'boolean', 15: 'hex', 16: 'separator', 17: 'encoding', 18: 'radix',
  19: 'date', 20: 'date-time', 21: 'time', 22: 'address', 23: 'node', 24: 'list',
  25: 'tuple', 26: 'object', 27: 'reference', 30: 'trimtick', 48: 'symbol',
  49: 'base64', 50: 'inline bytes', 51: 'embedded bytes',
};

function demo() {
  const doc = Note.fromAeon(sample, limits);
  try { return doc.encode('compact'); } finally { doc.dispose(); }
}

// Keep ordered occurrences and preserve numeric spelling.
function namespace(tree) {
  const paths = [];
  let remaining = 524288;
  function visit(record, address, name, datatype) {
    if (record[0] === 7) return visit(record[4], address, name, record[2]);
    remaining -= address.length;
    if (remaining < 0 || address.length > 1024) throw Error('Document paths exceed the playground limit.');
    const tag = record[0];
    const binding = { address, name, datatype, label: kinds[tag] };
    const entry = [address, binding.label];
    if (paths.length < 256) paths.push(entry);
    if (tag === 1 || tag === 26) {
      binding.children = record.at(-1).map(([, key, , type, , value]) => {
        const member = /^[A-Za-z_][A-Za-z0-9_]*$/.test(key) ? key : '[' + JSON.stringify(key) + ']';
        return visit(value, address + '.' + member, key, type);
      });
    } else if ([23, 24, 25].includes(tag)) {
      binding.children = record.at(-1).map((value, i) => visit(value, address + '[' + i + ']'));
    } else {
      const raw = record[tag === 11 || tag === 22 ? 2 : 1];
      binding.value = tag === 14 && ['true', 'false'].includes(raw) ? raw === 'true' : raw;
      if (tag === 8) {
        binding.scalarKind = 'number';
        binding.numericLexeme = raw;
      }
      if (tag === 27) delete binding.value;
      entry[1] = String(tag === 27 ? 'reference' : binding.value).slice(0, 80);
    }
    return binding;
  }
  return { root: visit(tree, '$'), paths };
}

function search(root, query) {
  if (!query || query.length > 1024) throw Error('Enter an address or query of 1–1,024 characters.');
  const host = { root };
  // Let SANSA recognize leading comments. Keep query diagnostics for incomplete FROM clauses.
  const result = /^from\b/i.test(query) || parseQuery(query).ok
    ? evaluateQuery(query, host, { resolve, budget })
    : resolveAddress(query, host, resolve);
  if (!result.ok) throw Error(result.errors?.[0]?.message ?? result.error?.message ?? 'Invalid SANSA expression.');
  const rows = [];
  let remaining = 524288;
  function add(address, type, value) {
    const text = String(value);
    remaining -= text.length + address.length;
    if (rows.length >= 512 || remaining < 0) throw Error('Too many results. Narrow your query.');
    rows.push([address, type, text]);
  }
  function display(b) {
    add(b.address, b.label, b.children ? b.children.length + ' children' : b.value ?? 'opaque');
  }
  if (result.bindings) result.bindings.forEach(display);
  else for (const { candidateAddress, value } of result.results) {
    if (value.type === 'bindingSet') value.bindings.forEach(display);
    else if (value.type === 'scalar') {
      const metadata = getQueryValueMetadata(value);
      add(candidateAddress, metadata?.kind ?? typeof value.value, metadata?.numericLexeme ?? value.value);
    }
    else throw Error('Select a binding or scalar value.');
  }
  return rows;
}

self.onmessage = async ({ data }) => {
  const response = {};
  try {
    await init();
    const bytes = data.bytes ?? demo();
    const doc = Note.decode(bytes, limits);
    try {
      const { root, paths } = namespace(doc.toTree());
      response.paths = paths;
      response.info = doc.profile + ' · ' + bytes.length + ' B';
      response.rows = search(root, data.query);
    } finally {
      doc.dispose();
    }
  } catch (error) {
    response.error = response.paths ? String(error.message).slice(0, 400) : 'Cannot open Note. ' + (error.code ?? error.message);
  }
  self.postMessage(response);
};
