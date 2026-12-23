import { Member } from '../../../../shared/guards/member';
import { TodoRepository } from '../../data/todo_repository';
import { Todo } from '../models/todo';
import { TodoError } from '../models/todo_error';
import { Err, Guards, Result } from 'synapsis-web';

/** One todo by its id. */
export class GetTodo {
  constructor(private readonly repository: TodoRepository) {}

  async exec(id: number): Promise<Result<TodoError, Todo>> {
    const forbidden = await Guards.verify({ guards: [Member] });
    if (forbidden !== null) return Err(new TodoError({ message: forbidden }));
    return await this.repository.one(id);
  }
}
