import 'package:flutter_test/flutter_test.dart';
import 'package:fpdart/fpdart.dart';
import 'package:mocktail/mocktail.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis/testing.dart';
import 'package:todos_app/components/todos/data/todo_repository.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/presentation/new_todo/managers/new_todo_form_manager.dart';
import 'package:todos_app/components/todos/presentation/new_todo/new_todo_screen.dart';
import 'package:todos_app/synapsis.g.dart';

/// The form of a new todo: its rules, and what a valid one sends.
class MockTodoRepository extends Mock implements TodoRepository {}

void main() {
  group('NewTodoTest', () {
    setUp(() async {
      await SynapsisTest.start(synapsisConfig(), registerSynapsis);
      SynapsisTest.replace<TodoRepository>(MockTodoRepository());
    });

    test('a title shorter than three letters is refused', () async {
      final form = inject<NewTodoFormManager>();
      form.change('title', 'ab');
      expect(await form.submit((f) => null), isFalse);
      form.change('title', 'Paint the door');
      expect(await form.submit((f) => null), isTrue);
    });

    testWidgets('a valid form adds the todo', (tester) async {
      final made = Todo(id: 201, title: 'Paint the door', completed: false);
      when(() => inject<TodoRepository>().create(Todo(id: 0, title: 'Paint the door', completed: false))).thenReturnAsync(Right(made));
      await tester.pumpScreen(NewTodoScreen());
      await tester.enterTextIn('Title', 'Paint the door');
      await tester.tapText('Add');
      expect(find.text('Added: Paint the door'), findsOneWidget);
    });
  });
}
