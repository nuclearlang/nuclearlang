import 'package:flutter_test/flutter_test.dart';
import 'package:synapsis/synapsis.dart';
import 'package:synapsis/testing.dart';
import 'package:todos_app/components/todos/domain/models/todo.dart';
import 'package:todos_app/components/todos/domain/usecases/list_todos.dart';
import 'package:todos_app/synapsis.g.dart';

/// The local database: no mock here, the connection answers what each test says.
void main() {
  group('OfflineTest', () {
    setUp(() async {
      await SynapsisTest.start(synapsisConfig(), registerSynapsis);
    });

    test('the todos read once are there without network', () async {
      SynapsisTest.respondWith([{'id': 1, 'title': 'Paint the door', 'completed': false}]);
      await inject<ListTodos>().exec();
      SynapsisTest.respondWith({'message': 'down'}, status: 500);
      final result = await inject<ListTodos>().exec();
      expect(
        result,
        isOkWith([Todo(id: 1, title: 'Paint the door', completed: false)]),
      );
    });
  });
}
