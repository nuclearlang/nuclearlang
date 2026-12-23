import 'package:fpdart/fpdart.dart';
import 'package:synapsis/synapsis.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';
import 'package:todos_app/components/todos/presentation/new_todo/forms/new_todo_form.dart';
import 'package:todos_app/components/todos/presentation/new_todo/state_models/new_todo_state.dart';
import 'package:todos_app/components/todos/todos_component.dart';

/// Sends a valid form to the component.
class NewTodoManager extends StateManager<NewTodoState> {
  NewTodoManager(this.todos) : super(const NewTodoState.initial());

  final TodosComponent todos;

  void loading() => emit(NewTodoState.loading());

  Future<void> add(NewTodoForm form) async {
    loading();
    final turn$ = stateTurn();
    final result = await _add(form);
    if (!isLatestTurn(turn$)) return;
    emit(result.match(NewTodoState.error, NewTodoState.done));
  }

  Future<Either<TodoError, Todo>> _add(NewTodoForm form) async {
    return await todos.createTodo(Todo(id: 0, title: form.title, completed: false));
  }
}
