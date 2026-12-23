// The portfolio's heading entrance (denmarkamanodaya.dev RevealText.tsx): each letter rises out of a
// clipping mask. It plays once per launch, on Home; style.css `.entering` holds the motion, and the
// reduced-motion rule there turns it off.
const STEP_MS = 22;
const DONE_MS = 2_000;

/**
 * Splits a title into words of letters, with a rising delay per letter.
 * @param text - The heading text.
 * @returns Words, each a list of `{ char, delay }`; `delay` is in milliseconds.
 */
export function revealWords(text) {
  let i = 0;
  return text.trim().split(/\s+/).filter(Boolean)
    .map((word) => [...word].map((char) => ({ char, delay: STEP_MS * i++ })));
}

function letterEl({ char, delay }) {
  const mask = document.createElement('span');
  const letter = document.createElement('span');
  mask.className = 'reveal-mask';
  letter.className = 'reveal-char';
  letter.style.animationDelay = `${delay}ms`;
  letter.textContent = char;
  mask.append(letter);
  return mask;
}

/**
 * Plays the Home entrance, then restores the plain title.
 * @param home - The Home section, holding `.home-title`.
 */
export function playEntrance(home) {
  const title = home.querySelector('.home-title');
  const text = title.textContent;
  const words = revealWords(text).map((letters) => {
    const word = document.createElement('span');
    word.className = 'reveal-word';
    word.append(...letters.map(letterEl));
    return word;
  });
  title.setAttribute('aria-label', text);
  title.replaceChildren(...words.flatMap((w, n) => (n ? [' ', w] : [w])));
  home.classList.add('entering');
  setTimeout(() => {
    home.classList.remove('entering');
    title.textContent = text;
    title.removeAttribute('aria-label');
  }, DONE_MS);
}
