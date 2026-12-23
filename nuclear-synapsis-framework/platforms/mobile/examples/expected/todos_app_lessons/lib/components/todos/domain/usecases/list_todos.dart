import 'package:fpdart/fpdart.dart';
import 'package:todos_app/components/todos/data/todo_repository.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';

/// Every todo: from the API, or the ones the phone keeps when the API does not answer.
class ListTodos {
  ListTodos(this.repository);

  final TodoRepository repository;

  Future<Either<TodoError, List<Todo>>> exec() async {
    final Either<TodoError, List<Todo>> fresh = await repository.all();
    if (fresh.isRight()) {
      return fresh;
    }
    return await repository.allAsLocal();
  }
}
