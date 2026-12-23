// A lesson of Nuclear Playground's tutorial: what it teaches, the code the learner starts from, and the cases that
// say it is solved. The texts are in English and Spanish; the code and its comments are English, as all Nuclear is.

export interface Text {
  en: string;
  es: string;
}

/** One test of an exercise. With `call`: the expression whose printed value must be `expect`. Without: `expect`
 * is everything the program prints. */
export interface Case {
  call?: string;
  /** Lines added after the learner's code, before the call (a helper, an object the call uses). */
  before?: string;
  expect: string;
  /** Only said to pass or fail: its call and values are not shown. */
  hidden?: boolean;
}

export interface Exercise {
  /** `<topic>/<name>`: also where its progress is kept. */
  id: string;
  title: Text;
  /** What the lesson teaches and what to do: paragraphs; `code` between backticks. */
  text: Text[];
  starter: string;
  hint: Text;
  solution: string;
  cases: Case[];
}

export interface Topic {
  id: string;
  title: Text;
  exercises: Exercise[];
}
