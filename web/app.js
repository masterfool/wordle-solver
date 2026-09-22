const WORD_LENGTH = 5;
const MAX_ROWS = 6;
// Cycle order for Space/↑/click; ↓ goes the other way.
const COLOR_CYCLE = ['black', 'yellow', 'green'];

// Board state: up to MAX_ROWS rows of { letters: [...], colors: [...] }.
// A row with fewer than WORD_LENGTH letters is still being typed.
let rows = [];
let solverReady = false;
let thinking = false;
let requestId = 0;
let firstGuess = null; // Precomputed opening word, delivered by the worker.
// Column whose color Space/↑/↓ adjust, within the last non-empty row;
// null means the most recently entered letter.
let selectedCol = null;

const boardEl = document.getElementById('board');
const statusEl = document.getElementById('status');
const keyboardEl = document.getElementById('keyboard');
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
    tile.addEventListener('click', () => {
      const row = rows[r];
      if (r === rows.length - 1 && row && c < row.letters.length) {
        selectedCol = c; // Keep ↑/↓ on the tile that was just clicked.
      }
      cycleTileColor(r, c, 1);
    });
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
    setSuggestEnabled(true);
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

// On-screen keyboard, so the solver is usable on a phone: mobile browsers
// only raise their own keyboard for a focused text input, and there are none.
const KEYBOARD_ROWS = [
  ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'],
  ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'],
  ['suggest', 'z', 'x', 'c', 'v', 'b', 'n', 'm', 'backspace'],
];
const suggestKey = buildKeyboard();

function buildKeyboard() {
  let suggestButton = null;
  for (const keys of KEYBOARD_ROWS) {
    const rowEl = document.createElement('div');
    rowEl.className = 'key-row';
    // The middle row is a key short, so it sits half a key in on each side.
    const indented = keys.length === 9 && keys.every((key) => key.length === 1);
    if (indented) {
      rowEl.appendChild(spacer());
    }
    for (const key of keys) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = key.length > 1 ? 'key wide' : 'key';
      if (key === 'suggest') {
        button.textContent = 'Suggest';
        button.disabled = true; // Until the solver reports itself ready.
        button.addEventListener('click', requestSuggestion);
        suggestButton = button;
      } else if (key === 'backspace') {
        button.textContent = '⌫';
        button.className += ' icon';
        button.setAttribute('aria-label', 'backspace');
        button.addEventListener('click', deleteLetter);
      } else {
        button.textContent = key;
        button.addEventListener('click', () => addLetter(key));
      }
      // Don't let a key take focus: the document-level key handling assumes
      // keystrokes reach the document, not a button that would swallow them.
      button.addEventListener('mousedown', (event) => event.preventDefault());
      rowEl.appendChild(button);
    }
    if (indented) {
      rowEl.appendChild(spacer());
    }
    keyboardEl.appendChild(rowEl);
  }
  return suggestButton;
}

function spacer() {
  const el = document.createElement('div');
  el.className = 'key-spacer';
  return el;
}

function setSuggestEnabled(enabled) {
  suggestKey.disabled = !enabled;
}

function render() {
  const selected = selectedTile();
  for (let r = 0; r < MAX_ROWS; r++) {
    for (let c = 0; c < WORD_LENGTH; c++) {
      const tile = tiles[r][c];
      const row = rows[r];
      if (row && c < row.letters.length) {
        const isSelected = selected && selected.rowIndex === r && selected.col === c;
        tile.textContent = row.letters[c];
        tile.className = `tile filled ${row.colors[c]}${isSelected ? ' selected' : ''}`;
      } else {
        tile.textContent = '';
        tile.className = 'tile';
      }
    }
  }
}

// The tile Space/↑/↓ recolor: the selected column of the last non-empty row,
// defaulting to its most recent letter.
function selectedTile() {
  const rowIndex = rows.length - 1;
  const row = rows[rowIndex];
  if (!row || row.letters.length === 0) {
    return null;
  }
  const latest = row.letters.length - 1;
  const col = selectedCol === null ? latest : Math.min(selectedCol, latest);
  return { rowIndex, col };
}

function moveSelection(direction) {
  const selected = selectedTile();
  if (!selected) {
    return;
  }
  const max = rows[selected.rowIndex].letters.length - 1;
  selectedCol = Math.max(0, Math.min(selected.col + direction, max));
  render();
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
  selectedCol = null;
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
  selectedCol = null;
  boardChanged();
}

function cycleSelectedColor(direction) {
  const selected = selectedTile();
  if (!selected) {
    return;
  }
  cycleTileColor(selected.rowIndex, selected.col, direction);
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
  selectedCol = null;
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
    selectedCol = null;
    render();
    setStatus(`Suggested “${firstGuess}” — the precomputed best opening word.`);
    return;
  }
  thinking = true;
  setSuggestEnabled(false);
  setStatus('Thinking…');
  worker.postMessage({ id: ++requestId, type: 'suggest', clues: completedClues() });
}

function onSuggestion(message) {
  thinking = false;
  setSuggestEnabled(true);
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
  selectedCol = null;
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
  } else if (event.key === ' ' || event.key === 'ArrowUp') {
    cycleSelectedColor(1);
  } else if (event.key === 'ArrowDown') {
    cycleSelectedColor(-1);
  } else if (event.key === 'ArrowLeft') {
    moveSelection(-1);
  } else if (event.key === 'ArrowRight') {
    moveSelection(1);
  } else if (event.key === 'Enter' || event.key === 'Tab') {
    requestSuggestion();
  } else if (event.key === 'Escape') {
    clearBoard();
  } else {
    return;
  }
  event.preventDefault();
});

clearButton.addEventListener('click', clearBoard);
// Same as the on-screen keys: a focused Clear button would otherwise treat
// Enter/Space as a click and wipe the board.
clearButton.addEventListener('mousedown', (event) => event.preventDefault());

render();
