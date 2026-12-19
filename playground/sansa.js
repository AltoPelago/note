const get = selector => document.querySelector(selector);
const queries = ['from $.books.*\nwhere .price > 20\nselect .title', '$.books.*.title', '$.books[0]'];
const query = get('#query');
const message = get('#message');
let file;
let worker;
let timer;

function clear() {
  clearTimeout(timer);
  worker?.terminate();
  worker = null;
  get('tbody').replaceChildren();
  message.textContent = '';
}

function cell(parent, tag, text) {
  const child = document.createElement(tag);
  child.textContent = text;
  parent.append(child);
  return child;
}

function show({ paths, info, rows, error }) {
  if (paths) {
    get('#info').textContent = info;
    get('#paths').replaceChildren();
    for (const [address, summary] of paths) {
      const button = cell(get('#paths'), 'button', '');
      button.title = address;
      button.setAttribute('aria-current', String(query.value.trim() === address));
      cell(button, 'span', address);
      cell(button, 'span', summary);
      button.onclick = () => run(address);
    }
  }
  if (error) {
    message.textContent = error;
    return;
  }
  message.textContent = rows.length + (rows.length === 1 ? ' match' : ' matches');
  for (const row of rows) {
    const tr = cell(get('tbody'), 'tr', '');
    for (const value of row) cell(tr, 'td', value);
  }
}

async function run(expression) {
  clear();
  if (expression !== undefined) query.value = expression;
  if (file?.size > 65536) return show({ error: 'Choose a file of 64 KiB or less.' });
  message.textContent = 'Reading…';
  const task = worker = new Worker('./sansa-worker.js', { type: 'module' });
  function finish(data) {
    if (worker !== task) return;
    clear();
    show(data);
  }
  timer = setTimeout(() => finish({ error: 'Time limit reached. Narrow your query.' }), 10000);
  task.onmessage = event => finish(event.data);
  task.onerror = () => finish({ error: 'Could not start SANSA. Reload and try again.' });
  try {
    const bytes = file && new Uint8Array(await file.arrayBuffer());
    if (worker === task) task.postMessage({ bytes, query: query.value.trim() });
  } catch {
    finish({ error: 'Could not read this file.' });
  }
}

function load(input) {
  file = input;
  get('#paths').replaceChildren();
  get('#info').textContent = '';
  get('#name').textContent = file?.name ?? 'catalog.note';
  get('#examples').hidden = Boolean(file);
  run(file ? '$.*' : queries[0]);
}

get('#run').onclick = () => run();
get('#demo').onclick = () => load();
get('#open').onclick = () => get('#file').click();
get('#file').onchange = ({ target }) => {
  if (target.files.length) load(target.files[0]);
  target.value = '';
};
get('#examples').onchange = ({ target }) => {
  run(queries[target.selectedIndex - 1]);
  target.selectedIndex = 0;
};
query.oninput = clear;
query.onkeydown = event => {
  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault();
    run();
  }
};
load();
