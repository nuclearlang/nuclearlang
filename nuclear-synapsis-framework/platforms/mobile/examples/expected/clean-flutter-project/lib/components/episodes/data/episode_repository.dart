import 'package:clean_flutter_project/components/episodes/domain/models/episode.dart';
import 'package:synapsis/synapsis.dart';

class EpisodeRepository extends Repository {
  EpisodeRepository() : super(path: 'episode');

  Future<List<Episode>> getMany(String ids) => sendHttpRequest(
        HttpMethod.get,
        ':ids',
        params: {'ids': ids},
        decode: Decode.list(Episode.fromJson),
      );
}
