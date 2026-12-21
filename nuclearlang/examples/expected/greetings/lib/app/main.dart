import 'package:fpdart/fpdart.dart';
import 'package:greetings/users/users.dart';

L _resultError<L, R>(Either<L, R> result) => (result as Left<L, R>).value;

R _resultValue<L, R>(Either<L, R> result) => (result as Right<L, R>).value;

void main() {
  final greetResult = greet('ana');
  if (greetResult.isRight()) {
    print(_resultValue(greetResult));
  } else {
    print(_resultError(greetResult));
  }
}
