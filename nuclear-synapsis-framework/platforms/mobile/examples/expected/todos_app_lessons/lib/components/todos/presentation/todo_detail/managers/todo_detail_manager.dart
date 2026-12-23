import 'package:fpdart/fpdart.dart';
import 'package:synapsis/synapsis.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';
import 'package:todos_app/components/todos/presentation/todo_detail/state_models/todo_detail_state.dart';
import 'package:todos_app/components/todos/todos_component.dart';

/// The state of the detail screen: the screen asks for the todo of its address.
class TodoDetailManager extends StateManager<TodoDetailState> {
  TodoDetailManager(this.todos) : super(const TodoDetailState.initial());

  final TodosComponent todos;

  void loading() => emit(TodoDetailState.loading());

  Future<void> load(int id) async {
    loading();
    final turn$ = stateTurn();
    final result = await _load(id);
    if (!isLatestTurn(turn$)) return;
    emit(result.match(TodoDetailState.error, TodoDetailState.full));
  }

  Future<Either<TodoError, Todo>> _load(int id) async {
    return await todos.getTodo(id);
  }
}
