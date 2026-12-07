import { QUOTE_BANK } from "./quoteBank";

// Daily quotes: well-documented attributed lines first, then Momentum's own (unattributed) lines.
// Doubtful attributions were left out rather than guessed.
export interface Quote {
  text: string;
  by: string;
}

const ATTRIBUTED: Quote[] = [
  { text: "You do not rise to the level of your goals. You fall to the level of your systems.", by: "James Clear, Atomic Habits" },
  { text: "Every action you take is a vote for the type of person you wish to become.", by: "James Clear, Atomic Habits" },
  { text: "Amateurs sit and wait for inspiration, the rest of us just get up and go to work.", by: "Stephen King" },
  { text: "Practice isn't the thing you do once you're good. It's the thing you do that makes you good.", by: "Malcolm Gladwell, Outliers" },
  { text: "We are what we repeatedly do. Excellence, then, is not an act, but a habit.", by: "Will Durant, summarising Aristotle" },
  { text: "Talk is cheap. Show me the code.", by: "Linus Torvalds" },
  { text: "The only way to learn a new programming language is by writing programs in it.", by: "Kernighan and Ritchie, The C Programming Language" },
  { text: "Make it work, make it right, make it fast.", by: "Kent Beck" },
  { text: "Any fool can write code that a computer can understand. Good programmers write code that humans can understand.", by: "Martin Fowler" },
  { text: "Simplicity is prerequisite for reliability.", by: "Edsger W. Dijkstra" },
  { text: "Programs must be written for people to read, and only incidentally for machines to execute.", by: "Abelson and Sussman, SICP" },
  { text: "Hard choices, easy life. Easy choices, hard life.", by: "Jerzy Gregorek" },
  { text: "Show up, show up, show up, and after a while the muse shows up, too.", by: "Isabel Allende" },
  { text: "Success is the sum of small efforts, repeated day in and day out.", by: "Robert Collier" },
  { text: "The best time to plant a tree was 20 years ago. The second best time is now.", by: "Proverb" },
  { text: "Fall seven times, stand up eight.", by: "Japanese proverb" },
  { text: "Slow is smooth, and smooth is fast.", by: "Military saying" },
  { text: "Perfection is achieved, not when there is nothing more to add, but when there is nothing left to take away.", by: "Antoine de Saint-Exupéry" },
];

export const QUOTES: Quote[] = [...ATTRIBUTED, ...QUOTE_BANK.map((text) => ({ text, by: "" }))];

/** The same quote all day, a different one tomorrow; `shift` steps through the list. */
export function quoteFor(date: string, shift = 0): Quote {
  const day = Math.floor(Date.parse(`${date}T00:00:00Z`) / 86_400_000);
  const n = QUOTES.length;
  return QUOTES[(((day + shift) % n) + n) % n]!;
}
