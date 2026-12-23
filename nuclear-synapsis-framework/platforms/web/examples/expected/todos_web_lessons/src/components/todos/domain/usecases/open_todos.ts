import { TodoRepository } from '../../data/todo_repository';
import { Todo } from '../models/todo';
import { TodoError } from '../models/todo_error';
import { Err, Ok, Result } from 'synapsis-web';

/** The todos that are not completed yet. */
export class OpenTodos {
  constructor(private readonly repository: TodoRepository) {}

  async exec(): Promise<Result<TodoError, Todo[]>> {
    const allResult = await this.repository.all();
    if (allResult.isErr) return Err(allResult.error);
    const all = allResult.value;
    return Ok(all.filter((todo) => !todo.completed));
  }
}
