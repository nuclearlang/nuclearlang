import { Todo } from '../../../domain/models/todo';
import { TodoError } from '../../../domain/models/todo_error';
import { TodosComponent } from '../../../todos_component';
import { TodoDetailState } from '../state_models/todo_detail_state';
import { Result, StateManager } from 'synapsis-web';

/** The state of the detail screen: the screen asks for the todo of its address. */
export class TodoDetailManager extends StateManager<TodoDetailState> {
  constructor(private readonly todos: TodosComponent) {
    super(TodoDetailState.initial());
  }

  loading(): void {
    this.emit(TodoDetailState.loading());
  }

  async load(id: number): Promise<void> {
    this.loading();
    const turn$ = this.stateTurn();
    const result = await this._load(id);
    if (!this.isLatestTurn(turn$)) return;
    this.emit(result.match(TodoDetailState.error, TodoDetailState.full));
  }

  private async _load(id: number): Promise<Result<TodoError, Todo>> {
    return await this.todos.getTodo(id);
  }
}
