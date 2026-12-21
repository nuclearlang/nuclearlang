import 'package:fpdart/fpdart.dart';
import 'package:greetings/users/user_store.dart';

R _resultValue<L, R>(Either<L, R> result) => (result as Right<L, R>).value;

class Users {
  Either<String, User> find(String name) {
    return UserStore().find(name);
  }
}

Either<String, String> greet(String name) {
  final userResult = Users().find(name);
  if (userResult case Left(:final value)) return Left(value);
  final user = _resultValue(userResult);
  return Right('hello ${user.name}');
}
