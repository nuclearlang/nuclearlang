import 'package:clean_flutter_project/components/characters/data/character_repository.dart';
import 'package:clean_flutter_project/components/characters/domain/models/character.dart';
import 'package:clean_flutter_project/components/characters/domain/models/character_error.dart';
import 'package:clean_flutter_project/components/characters/domain/services/character_names.dart';
import 'package:fpdart/fpdart.dart';
import 'package:synapsis/synapsis.dart';

R _resultValue<L, R>(Either<L, R> result) => (result as Right<L, R>).value;

class GetPageUseCase {
  GetPageUseCase(this.repository, this.names);

  final CharacterRepository repository;
  final CharacterNames names;

  Future<Either<CharacterError, List<Character>>> exec(int page) async {
    final denied = Guards.check(internet: true);
    if (denied != null) return Left(CharacterError(message: denied));
    final dataResult = await repository.getPage(page);
    if (dataResult case Left(:final value)) return Left(value);
    final data = _resultValue(dataResult);
    Log.d(
      'page loaded',
      data: {'page': page, 'count': data.results.length},
      at: 'characters › usecase › GetPageUseCase.exec · components/characters/domain/usecases/get_page_usecase.nuc:7',
    );
    return Right(names.alive(data.results));
  }
}
