import 'package:fpdart/fpdart.dart';
import 'package:todos_app/components/todos/data/todo_repository.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';

R _resultValue<L, R>(Either<L, R> result) => (result as Right<L, R>).value;

/// The todos that are not completed yet.
class OpenTodos {
  OpenTodos(this.repository);

  final TodoRepository repository;

  Future<Either<TodoError, List<Todo>>> exec() async {
    final allResult = await repository.all();
    if (allResult case Left(:final value)) return Left(value);
    final all = _resultValue(allResult);
    return Right(all.where((todo) => !todo.completed).toList());
  }
}
