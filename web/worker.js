// Runs the WASM solver off the main thread so suggestions never freeze the UI.
import init, { suggest, remainingCount, firstGuess } from './pkg/wordle_solver.js';

const ready = init().then(() => self.postMessage({ type: 'ready', firstGuess: firstGuess() }));

self.onmessage = async (event) => {
  await ready;
  const { id, type, clues } = event.data;
  try {
    if (type === 'suggest') {
      const s = suggest(clues);
      self.postMessage({
        id,
        type,
        word: s.word,
        coloring: s.coloring,
        expectedGuesses: s.expectedGuesses,
        candidates: s.candidates,
      });
    } else if (type === 'count') {
      self.postMessage({ id, type, count: remainingCount(clues) });
    }
  } catch (err) {
    self.postMessage({ id, type, error: err?.message ?? String(err) });
  }
};
