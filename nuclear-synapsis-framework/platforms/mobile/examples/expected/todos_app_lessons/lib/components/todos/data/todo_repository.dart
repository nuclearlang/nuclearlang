import 'package:fpdart/fpdart.dart';
import 'package:synapsis/synapsis.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/models/todo_error.dart';

/// The todos of the API (todos): each method is an http call.
class TodoRepository extends Repository {
  TodoRepository() : super(path: 'todos', connection: 'todos', saveLocal: true);

  Future<Either<TodoError, List<Todo>>> all() => attemptHttpRequest(
        () => sendHttpRequest(
          HttpMethod.get,
          '',
          local: 'TodoRepository.all',
          decode: Decode.list(Todo.fromJson),
        ),
        Right.new,
        (e) => Left(TodoError(message: e.message)),
      );

  /// What `all` last answered for these arguments, from the local database: no request.
  Future<Either<TodoError, List<Todo>>> allAsLocal() => attemptHttpRequest(
        () => recallHttpRequest(
          'TodoRepository.all',
          '',
          decode: Decode.list(Todo.fromJson),
        ),
        Right.new,
        (e) => Left(TodoError(message: e.message)),
      );

  Future<Either<TodoError, Todo>> one(int id) => attemptHttpRequest(
        () => sendHttpRequest(
          HttpMethod.get,
          ':id',
          params: {'id': id},
          local: 'TodoRepository.one',
          decode: Decode.one(Todo.fromJson),
        ),
        Right.new,
        (e) => Left(TodoError(message: e.message)),
      );

  /// What `one` last answered for these arguments, from the local database: no request.
  Future<Either<TodoError, Todo>> oneAsLocal(int id) => attemptHttpRequest(
        () => recallHttpRequest(
          'TodoRepository.one',
          ':id',
          params: {'id': id},
          decode: Decode.one(Todo.fromJson),
        ),
        Right.new,
        (e) => Left(TodoError(message: e.message)),
      );

  Future<Either<TodoError, Todo>> create(Todo input) => attemptHttpRequest(
        () => sendHttpRequest(
          HttpMethod.post,
          '',
          params: {'input': input},
          decode: Decode.one(Todo.fromJson),
        ),
        Right.new,
        (e) => Left(TodoError(message: e.message)),
      );
}
