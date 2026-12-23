import 'package:fpdart/fpdart.dart';
import 'package:todos_app/components/todos/data/todo_repository.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';

/// Adds a todo.
class CreateTodo {
  CreateTodo(this.repository);

  final TodoRepository repository;

  Future<Either<TodoError, Todo>> exec(Todo input) async {
    return await repository.create(input);
  }
}
