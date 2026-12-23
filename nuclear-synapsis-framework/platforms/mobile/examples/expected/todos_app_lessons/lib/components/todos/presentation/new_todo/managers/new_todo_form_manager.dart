import 'package:synapsis/synapsis.dart';
import 'package:todos_app/components/todos/presentation/new_todo/forms/new_todo_form.dart';

/// The state of the form: its values and the errors of its rules.
class NewTodoFormManager extends FormManager<NewTodoForm> {
  NewTodoFormManager() : super(NewTodoForm.rules, NewTodoForm.initial, NewTodoForm.fromValues);

}
