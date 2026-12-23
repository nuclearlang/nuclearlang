// The tutorial of Nuclear Playground: its topics in the order they are learned, each with its exercises.
import { BASICS } from './lessons/basics';
import { DATA } from './lessons/data';
import { MORE } from './lessons/more';
import { Exercise, Topic } from './lessons/types';

export * from './lessons/types';

export const TOPICS: Topic[] = [...BASICS, ...DATA, ...MORE];

export const EXERCISES: Exercise[] = TOPICS.flatMap((t) => t.exercises);

export const exercise = (id: string): Exercise | undefined => EXERCISES.find((e) => e.id === id);

/** The exercise after `id`, in the tutorial's order. */
export function following(id: string): Exercise | undefined {
  const at = EXERCISES.findIndex((e) => e.id === id);
  return at < 0 ? undefined : EXERCISES[at + 1];
}
