const $ = id => document.getElementById(id);
const source = $('source');
const format = $('format');
const examples = {
  station: `aeon:version = "1"

station = {
  name = "Cape Aurora",
  elevation = 1840,
  active = true
}

readings = [12.4, 11.8, 10.2]
location = ~station.name`,
  album: `<track("Ocean", 185)>
<album("Tides", 2026)>`,
  binary: `sample:base64 = &AQIDBA==
status = |ready|`,
  precision: 'reading = 1.00',
};

let profile = 'performance';
let target = 'note';
let output;
let job;
let pending;
let revision = 0;
let fileSource;
let opening = false;
let rowWidth = 8;
let copyTimer;
const hex = n => n.toString(16).padStart(2, '0');
const bytes = data => Array.from(data, hex).join(' ');
const length = value => typeof value === 'string' ? new TextEncoder().encode(value).length : value.length;

function status(message, bad = false) {
  $('status').classList.toggle('bad', bad);
  $('status').textContent = message;
}

function clear() {
  revision++;
  clearTimeout(pending);
  clearTimeout(copyTimer);
  job?.terminate();
  job = undefined;
  output = undefined;
  $('copy').disabled = $('save').disabled = true;
  $('copy').querySelector('span').textContent = 'Copy';
  $('preview').replaceChildren();
  $('size').textContent = '';
  $('length').textContent = '';
  for (const label of document.querySelectorAll('dd, #profiles span')) label.textContent = '—';
}

function warn(message) {
  const warning = document.createElement('div');
  warning.className = 'warning';
  warning.setAttribute('role', 'alert');
  warning.textContent = message;
  $('preview').replaceChildren(warning);
}

function fail(code) {
  const reason = {
    limit: 'Reduce the input. The playground accepts up to 64 KiB, with additional document and conversion limits.',
    hex: 'Enter hexadecimal byte pairs separated by optional whitespace.',
    runtime: 'The SDK could not finish. Check the WASM build and reload the page.',
    file: 'Choose a .note, .aeon, .telex or .film file. Text files must be valid UTF-8.',
    timeout: 'Conversion took too long. Try a smaller input.',
  }[code];
  status('Cannot read input', true);
  warn(reason || ('Check your ' + format.selectedOptions[0].text + ' input. SDK error: ' + code));
}

function inspect(result) {
  for (const b of $('profiles').children) {
    const size = result[b.dataset.profile];
    b.firstElementChild.textContent = size === undefined ? 'N/A' : size + ' B';
  }
  if (!result.header) return;
  const view = new DataView(result.header.buffer, result.header.byteOffset);
  $('magic').textContent = bytes(result.header.slice(0, 8));
  $('version').textContent = view.getUint16(8, true) + '.' + view.getUint16(10, true);
  $('profile').textContent = profile;
  $('sections').textContent = view.getUint16(24, true);
  $('payload').textContent = view.getBigUint64(40, true) + ' B';
}

function showHex(data) {
  const grid = document.createElement('div');
  grid.className = 'hex';
  const span = (className, text) => {
    const el = document.createElement('span');
    el.className = className;
    el.textContent = text;
    grid.append(el);
  };
  rowWidth = $('preview').clientWidth >= 594 ? 16 : 8;
  grid.classList.toggle('wide', rowWidth === 16);
  for (let i = 0; i < data.length; i += rowWidth) {
    const row = data.slice(i, i + rowWidth);
    span('offset', i.toString(16).padStart(6, '0'));
    const cells = document.createElement('span');
    for (let j = 0; j < row.length; j += 4) {
      const offset = i + j;
      const chunk = document.createElement('span');
      if (target === 'note') {
        chunk.className = offset < 8 ? 'signature' : offset < 28 ? 'envelope' : offset < 48 ? 'directory' : '';
      }
      chunk.textContent = (j ? ' ' : '') + bytes(row.slice(j, j + 4));
      cells.append(chunk);
    }
    grid.append(cells);
    span('ascii', Array.from(row, n => n >= 32 && n < 127 ? String.fromCharCode(n) : '·').join(''));
  }
  $('preview').append(grid);
}

new ResizeObserver(() => {
  if (output instanceof Uint8Array && ($('preview').clientWidth >= 594) !== (rowWidth === 16)) {
    $('preview').replaceChildren();
    showHex(output.slice(0, 4096));
  }
}).observe($('preview'));

function display(result) {
  if (result.error) return fail(result.error);
  status(format.value === 'note' ? 'Valid · ' + result.original : 'Valid document');
  inspect(result);
  if (result.exportError) {
    const label = target === 'note' ? profile + ' Note' : target;
    warn('Cannot export this document to ' + label + ' (' + result.exportError +
      '). Try another profile or inspect the retained Tree.');
    return;
  }
  output = result.output;
  const text = typeof output === 'string';
  const cap = text ? 32768 : 4096;
  const preview = output.slice(0, cap);
  if (text) $('preview').textContent = preview;
  else showHex(preview);
  $('size').textContent = length(output) + ' B' + (output.length > cap ? ' · Preview clipped' : '');
  $('copy').disabled = $('save').disabled = false;
}

function refresh(delay = 0) {
  clear();
  opening = false;
  const ticket = revision;
  const value = fileSource ?? source.value;
  const binary = ['film', 'note'].includes(format.value);
  source.placeholder = binary ? 'Paste hexadecimal bytes…' : 'Enter source text…';
  if (value.length > (binary ? 262144 : 65536)) {
    $('lines').hidden = true;
    return fail('limit');
  }
  const lines = source.value.split('\n').length;
  $('lines').textContent = Array.from({ length: Math.min(lines, 9999) }, (_, i) => i + 1).join('\n');
  $('lines').hidden = lines > 9999;
  $('lines').scrollTop = source.scrollTop;
  const count = binary ? value.replace(/\s/g, '').length / 2 : length(value);
  $('length').textContent = Number.isInteger(count) ? count + ' B' : '';
  if (count > 65536) return fail('limit');
  status('Reading…');
  pending = setTimeout(() => {
    try {
      job = new Worker('./worker.js', { type: 'module' });
    } catch {
      return fail('runtime');
    }
    const worker = job;
    function finish(result) {
      if (revision !== ticket || worker !== job) return;
      clearTimeout(pending);
      worker.terminate();
      job = undefined;
      display(result);
    }
    worker.onmessage = event => finish(event.data);
    worker.onerror = () => finish({ error: 'runtime' });
    pending = setTimeout(() => finish({ error: 'timeout' }), 10000);
    worker.postMessage({ format: format.value, source: value, target, profile });
  }, delay);
}

function choose(group, key, change) {
  const buttons = $(group).children;
  for (const b of buttons) b.onclick = () => {
    for (const item of buttons) item.setAttribute('aria-pressed', item === b);
    change(b.dataset[key]);
    if (!opening) refresh();
  };
}
choose('tabs', 'target', value => target = value);
choose('profiles', 'profile', value => profile = value);

function example() {
  fileSource = undefined;
  format.value = 'aeon';
  source.value = examples[$('example').value];
  refresh();
}
$('example').onchange = example;
$('reset').onclick = () => {
  $('example').value = 'station';
  example();
};
source.onscroll = () => $('lines').scrollTop = source.scrollTop;
source.oninput = format.onchange = () => {
  fileSource = undefined;
  $('example').value = '';
  refresh(180);
};

$('open').onclick = () => $('file').click();
$('file').onchange = async () => {
  const file = $('file').files[0];
  if (!file) return;
  $('file').value = '';
  clear();
  const ticket = revision;
  opening = false;
  const type = file.name.split('.').pop().toLowerCase();
  if (!['note', 'film', 'aeon', 'telex'].includes(type)) return fail('file');
  if (file.size > 65536) return fail('limit');
  opening = true;
  status('Opening…');
  try {
    const data = new Uint8Array(await file.arrayBuffer());
    if (ticket !== revision) return;
    // Keep original newlines until the first edit. Textareas normalize CRLF.
    fileSource = ['note', 'film'].includes(type)
      ? bytes(data).replace(/((?:[a-f0-9]{2} ){16})/g, '$1\n').replaceAll(' \n', '\n')
      : new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(data);
    source.value = fileSource;
    format.value = type;
    $('example').value = '';
    refresh();
  } catch {
    if (ticket === revision) {
      opening = false;
      fail('file');
    }
  }
};

$('copy').onclick = async () => {
  const ticket = revision;
  let message;
  try {
    await navigator.clipboard.writeText(typeof output === 'string' ? output : bytes(output));
    message = 'Copied';
  } catch {
    message = 'Copy failed';
  }
  if (revision !== ticket) return;
  const label = $('copy').querySelector('span');
  label.textContent = message;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => label.textContent = 'Copy', 1800);
};

$('save').onclick = () => {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([output]));
  link.download = 'document.' + (target === 'tree' ? 'json' : target);
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
};
example();
