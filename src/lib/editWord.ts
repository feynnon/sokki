/** A word from the dictionary pill's "Bearbeiten …" (dictionary.rs), waiting
 * for the Wörterbuch page to put it in its field. */
let pending: string | null = null;

export const EDIT_WORD_EVENT = "sokki-edit-word";

export const setPendingWord = (word: string) => {
  pending = word;
  window.dispatchEvent(new CustomEvent(EDIT_WORD_EVENT));
};

/** The waiting word, once. */
export const takePendingWord = () => {
  const w = pending;
  pending = null;
  return w;
};
