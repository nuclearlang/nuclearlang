import 'package:bloc_test/bloc_test.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:fpdart/fpdart.dart';
import 'package:mocktail/mocktail.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis/testing.dart';
import 'package:todos_app/components/todos/data/todo_repository.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/usecases/list_todos.dart';
import 'package:todos_app/components/todos/domain/usecases/open_todos.dart';
import 'package:todos_app/components/todos/presentation/todo_detail/todo_detail_screen.dart';
import 'package:todos_app/components/todos/presentation/todos/managers/todos_manager.dart';
import 'package:todos_app/components/todos/presentation/todos/state_models/todos_state.dart';
import 'package:todos_app/components/todos/presentation/todos/todos_screen.dart';
import 'package:todos_app/synapsis.g.dart';

/// The tests of todos: the repository is a mock; everything else is the real code.
List<Todo> todos() {
  return [
    Todo(id: 1, title: 'Paint the door', completed: false),
    Todo(id: 2, title: 'Fix the lamp', completed: true),
  ];
}

class MockTodoRepository extends Mock implements TodoRepository {}

void main() {
  group('TodosTest', () {
    setUp(() async {
      await SynapsisTest.start(synapsisConfig(), registerSynapsis);
      SynapsisTest.replace<TodoRepository>(MockTodoRepository());
    });

    setUp(() async {
      when(() => inject<TodoRepository>().all()).thenReturnAsync(Right(todos()));
      when(() => inject<TodoRepository>().one(1)).thenReturnAsync(Right(todos()[0]));
    });

    test('ListTodos answers the todos of the API', () async {
      final result = await inject<ListTodos>().exec();
      expect(result, isOkWith(todos()));
    });

    test('OpenTodos leaves the completed ones out', () async {
      final result = await inject<OpenTodos>().exec();
      expect(result, isOkWith([todos()[0]]));
    });

    blocTest(
      'the manager shows only the open todos',
      build: () => inject<TodosManager>(),
      act: (manager) async {
        manager.showOpen();
      },
      expect: () => [TodosState.full([todos()[0]])],
    );

    testWidgets('the list shows every todo, and only the open ones after the button', (tester) async {
      await tester.pumpScreen(TodosScreen());
      expect(find.text('Fix the lamp'), findsOneWidget);
      await tester.tapText('Only open');
      expect(find.text('Fix the lamp'), findsNothing);
      expect(find.text('Paint the door'), findsOneWidget);
    });

    testWidgets('the detail shows one todo', (tester) async {
      await tester.pumpScreen(TodoDetailScreen(id: 1));
      expect(find.text('Paint the door'), findsOneWidget);
      expect(find.text('Open'), findsOneWidget);
    });
  });
}
