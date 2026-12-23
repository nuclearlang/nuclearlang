import { TodoRepository } from '../src/components/todos/data/todo_repository';
import { Todo } from '../src/components/todos/domain/models/todo';
import { GetTodo } from '../src/components/todos/domain/usecases/get_todo';
import { ListTodos } from '../src/components/todos/domain/usecases/list_todos';
import { OpenTodos } from '../src/components/todos/domain/usecases/open_todos';
import { SignIn } from '../src/components/todos/domain/usecases/sign_in';
import { TodoDetail } from '../src/components/todos/presentation/todo_detail/todo_detail';
import { TodosManager } from '../src/components/todos/presentation/todos/managers/todos_manager';
import { TodosState } from '../src/components/todos/presentation/todos/state_models/todos_state';
import { TodosScreen } from '../src/components/todos/presentation/todos/todos_screen';
import { registerSynapsis, synapsisConfig } from '../src/synapsis.g';
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { Ok, SessionManager, inject } from 'synapsis-web';
import { SynapsisTest, okOf, renderScreen, statesOf, when } from 'synapsis-web/testing';
import { afterEach, beforeEach, describe, expect, test } from 'vitest';

/** The tests of todos: the repository is a mock; everything else is the real code. */
export function todos(): Todo[] {
  return [
    new Todo({ id: 1, title: 'Paint the door', completed: false }),
    new Todo({ id: 2, title: 'Fix the lamp', completed: true }),
  ];
}

describe('TodosTest', () => {
  beforeEach(async () => {
    await SynapsisTest.start(synapsisConfig(), registerSynapsis);
    SynapsisTest.mock(TodoRepository);
  });

  // a screen a test rendered leaves the page before the next test
  afterEach(() => {
    cleanup();
  });

  beforeEach(async () => {
    when(inject(TodoRepository).all).thenReturn(Ok(todos()));
    when(inject(TodoRepository).one).thenReturn(Ok(todos()[0]));
    await inject(SessionManager).destroy();
  });

  test('ListTodos answers the todos of the API', async () => {
    const result = await inject(ListTodos).exec();
    expect(okOf(result)).toEqual(todos());
  });

  test('OpenTodos leaves the completed ones out', async () => {
    const result = await inject(OpenTodos).exec();
    expect(okOf(result)).toEqual([todos()[0]]);
  });

  test('the manager shows only the open todos', async () => {
    const manager = inject(TodosManager);
    const states = await statesOf(manager, async () => {
      await manager.showOpen();
    });
    expect(states).toEqual([TodosState.loading(), TodosState.full([todos()[0]])]);
  });

  test('the list shows every todo, and only the open ones after the button', async () => {
    renderScreen(TodosScreen());
    await screen.findByText('Fix the lamp');
    fireEvent.click(screen.getByText('Only open'));
    await waitFor(() => expect(screen.queryByText('Fix the lamp')).toBeNull());
    await screen.findByText('Paint the door');
  });

  test('the detail shows one todo to a member', async () => {
    await inject(SignIn).exec('ana');
    renderScreen(TodoDetail({ id: 1 }));
    await screen.findByText('Paint the door');
    await screen.findByText('Open');
  });

  test('a visitor cannot read one todo', async () => {
    const result = await inject(GetTodo).exec(1);
    expect(result.isErr).toBe(true);
  });
});
