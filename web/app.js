const WORD_LENGTH = 5;
const MAX_ROWS = 6;
// Cycle order for ↑/click; ↓ goes the other way.
const COLOR_CYCLE = ['black', 'yellow', 'green'];

// Board state: up to MAX_ROWS rows of { letters: [...], colors: [...] }.
// A row with fewer than WORD_LENGTH letters is still being typed.
let rows = [];
let solverReady = false;
let thinking = false;
let requestId = 0;
let firstGuess = null; // Precomputed opening word, delivered by the worker.

const boardEl = document.getElementById('board');
const statusEl = document.getElementById('status');
const suggestButton = document.getElementById('suggest');
const clearButton = document.getElementById('clear');

// Build the fixed 6x5 grid once; render() maps state onto it.
const tiles = [];
for (let r = 0; r < MAX_ROWS; r++) {
  const rowEl = document.createElement('div');
  rowEl.className = 'row';
  const rowTiles = [];
  for (let c = 0; c < WORD_LENGTH; c++) {
    const tile = document.createElement('div');
    tile.className = 'tile';
    tile.addEventListener('click', () => cycleTileColor(r, c, 1));
    rowEl.appendChild(tile);
    rowTiles.push(tile);
  }
  boardEl.appendChild(rowEl);
  tiles.push(rowTiles);
}

const worker = new Worker('worker.js', { type: 'module' });
worker.onmessage = (event) => {
  const message = event.data;
  if (message.type === 'ready') {
    solverReady = true;
    firstGuess = message.firstGuess;
    suggestButton.disabled = false;
    refreshCount();
  } else if (message.type === 'suggest') {
    onSuggestion(message);
  } else if (message.type === 'count') {
    onCount(message);
  }
};
worker.onerror = (event) => {
  setStatus(`Solver error: ${event.message}`, true);
};

function render() {
  for (let r = 0; r < MAX_ROWS; r++) {
    for (let c = 0; c < WORD_LENGTH; c++) {
      const tile = tiles[r][c];
      const row = rows[r];
      if (row && c < row.letters.length) {
        tile.textContent = row.letters[c];
        tile.className = `tile filled ${row.colors[c]}`;
      } else {
        tile.textContent = '';
        tile.className = 'tile';
      }
    }
  }
}

function setStatus(text, isError = false) {
  statusEl.textContent = text;
  statusEl.className = isError ? 'status error' : 'status';
}

function typingRow() {
  const last = rows[rows.length - 1];
  return last && last.letters.length < WORD_LENGTH ? last : null;
}

function completedClues() {
  return rows
    .filter((row) => row.letters.length === WORD_LENGTH)
    .map((row) => row.letters.join('') + ':' + row.colors.map((color) => color[0]).join(''))
    .join(' ');
}

function addLetter(letter) {
  let row = typingRow();
  if (!row) {
    if (rows.length >= MAX_ROWS) {
      return;
    }
    row = { letters: [], colors: [] };
    rows.push(row);
  }
  row.letters.push(letter);
  row.colors.push('black');
  boardChanged();
}

function deleteLetter() {
  const row = rows[rows.length - 1];
  if (!row) {
    return;
  }
  row.letters.pop();
  row.colors.pop();
  if (row.letters.length === 0) {
    rows.pop();
  }
  boardChanged();
}

function cycleLatestColor(direction) {
  const row = rows[rows.length - 1];
  if (!row || row.letters.length === 0) {
    return;
  }
  cycleTileColor(rows.length - 1, row.letters.length - 1, direction);
}

function cycleTileColor(rowIndex, colIndex, direction) {
  const row = rows[rowIndex];
  if (!row || colIndex >= row.letters.length) {
    return;
  }
  const index = COLOR_CYCLE.indexOf(row.colors[colIndex]);
  row.colors[colIndex] = COLOR_CYCLE[(index + direction + COLOR_CYCLE.length) % COLOR_CYCLE.length];
  boardChanged();
}

function clearBoard() {
  rows = [];
  thinking = false;
  boardChanged();
}

function boardChanged() {
  render();
  refreshCount();
}

function refreshCount() {
  if (!solverReady) {
    return;
  }
  worker.postMessage({ id: ++requestId, type: 'count', clues: completedClues() });
}

function onCount(message) {
  if (message.id !== requestId || thinking) {
    return; // A newer request or a suggestion is in flight.
  }
  if (message.error) {
    setStatus(message.error, true);
  } else if (message.count === 0) {
    setStatus('No words match these clues — check the colors.', true);
  } else {
    const plural = message.count === 1 ? '' : 's';
    setStatus(`${message.count.toLocaleString()} possible word${plural}`);
  }
}

function requestSuggestion() {
  if (!solverReady || thinking) {
    return;
  }
  if (typingRow()) {
    setStatus('Finish the current row first (5 letters).', true);
    return;
  }
  if (rows.length >= MAX_ROWS) {
    setStatus('Board is full — clear to start over.', true);
    return;
  }
  if (rows.length === 0 && firstGuess) {
    // The empty-board search takes minutes; the answer is precomputed.
    rows.push({
      letters: firstGuess.split(''),
      colors: Array(WORD_LENGTH).fill('black'),
    });
    render();
    setStatus(`Suggested “${firstGuess}” — the precomputed best opening word.`);
    return;
  }
  thinking = true;
  suggestButton.disabled = true;
  setStatus('Thinking…');
  worker.postMessage({ id: ++requestId, type: 'suggest', clues: completedClues() });
}

function onSuggestion(message) {
  thinking = false;
  suggestButton.disabled = false;
  if (message.id !== requestId) {
    return; // The board changed while this suggestion was being computed.
  }
  if (message.error) {
    setStatus(message.error, true);
    return;
  }
  const colorNames = { g: 'green', y: 'yellow', b: 'black' };
  rows.push({
    letters: message.word.split(''),
    // Pre-colored with the weakest feedback each letter could still get;
    // greens/yellows here are already certain from earlier clues.
    colors: message.coloring.split('').map((letter) => colorNames[letter]),
  });
  render();
  const plural = message.candidates === 1 ? '' : 's';
  setStatus(
    `Suggested “${message.word}” — ${message.candidates.toLocaleString()} ` +
      `possible word${plural}, ~${message.expectedGuesses.toFixed(2)} guesses expected.`
  );
}

document.addEventListener('keydown', (event) => {
  if (event.ctrlKey || event.metaKey || event.altKey) {
    return;
  }
  if (/^[a-zA-Z]$/.test(event.key)) {
    addLetter(event.key.toLowerCase());
  } else if (event.key === 'Backspace') {
    deleteLetter();
  } else if (event.key === 'ArrowUp') {
    cycleLatestColor(1);
  } else if (event.key === 'ArrowDown') {
    cycleLatestColor(-1);
  } else if (event.key === 'Tab') {
    requestSuggestion();
  } else {
    return;
  }
  event.preventDefault();
});

suggestButton.addEventListener('click', requestSuggestion);
clearButton.addEventListener('click', clearBoard);

render();
