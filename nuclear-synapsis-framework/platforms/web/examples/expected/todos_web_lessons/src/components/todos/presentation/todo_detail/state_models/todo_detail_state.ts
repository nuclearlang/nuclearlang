import { Todo } from '../../../domain/models/todo';
import { TodoError } from '../../../domain/models/todo_error';
import { Element, createElement, useStateOf } from 'synapsis-web';

/** The states of the detail screen: each field is one. */
export enum TodoDetailStateStatus {
  initial = 'initial',
  full = 'full',
  error = 'error',
  loading = 'loading',
}

export class TodoDetailState {
  readonly status: TodoDetailStateStatus;
  readonly full?: Todo;
  readonly error?: TodoError;

  constructor(status: TodoDetailStateStatus, values: { full?: Todo; error?: TodoError; } = {}) {
    this.status = status;
    this.full = values.full;
    this.error = values.error;
  }

  static initial(): TodoDetailState {
    return new TodoDetailState(TodoDetailStateStatus.initial);
  }

  static full(full: Todo): TodoDetailState {
    return new TodoDetailState(TodoDetailStateStatus.full, { full });
  }

  static error(error: TodoError): TodoDetailState {
    return new TodoDetailState(TodoDetailStateStatus.error, { error });
  }

  static loading(): TodoDetailState {
    return new TodoDetailState(TodoDetailStateStatus.loading);
  }

  toString(): string {
    return `TodoDetailState.${this.status}`;
  }
}

export interface TodoDetailStateBuilders {
  initial?: () => Element;
  full?: (full: Todo) => Element;
  error?: (error: TodoError) => Element;
  loading?: () => Element;
  orElse?: () => Element;
}

/** One element for each state of TodoDetailState (read from the screen's provided manager); a state without a builder shows `orElse`. */
export function TodoDetailStateBuilder(builders: TodoDetailStateBuilders): Element {
  return createElement(TodoDetailStateBuilderView, builders);
}

function TodoDetailStateBuilderView(builders: TodoDetailStateBuilders): Element {
  const state = useStateOf(TodoDetailState);
  switch (state.status) {
    case TodoDetailStateStatus.initial:
      return builders.initial?.() ?? builders.orElse?.() ?? null;
    case TodoDetailStateStatus.full:
      return builders.full?.(state.full!) ?? builders.orElse?.() ?? null;
    case TodoDetailStateStatus.error:
      return builders.error?.(state.error!) ?? builders.orElse?.() ?? null;
    case TodoDetailStateStatus.loading:
      return builders.loading?.() ?? builders.orElse?.() ?? null;
  }
}
