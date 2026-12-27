import 'package:flutter_test/flutter_test.dart';
import 'package:spotirust_mobile/arac.dart';
import 'package:spotirust_mobile/oynatici.dart';
import 'package:spotirust_mobile/spotify.dart';
import 'package:spotirust_mobile/tema.dart';

import 'uygulama_test.dart' show Bellek, SahteYerel;

class AracSpotify extends Spotify {
  AracSpotify(super.kasa);
  @override
  Future<Sayfa> listeler(int bas) async => Sayfa([
    Oge(tur: Tur.liste, id: 'abc', ad: 'Liste $bas'),
  ], bas == 0 ? 20 : null);
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  test('Araç oranları', () {
    expect(panelOrani('1280', '480'), 8/3);
    expect(panelOrani('600', '162'), 600/162);
    expect(panelOrani('0', '0'), isNull);
    expect(panelOrani('12', ''), isNull);
    expect(panelOrani('99999', '1'), isNull);
  });
  test('Panel ayarları ve araç kataloğu', () async {
    final kasa = Bellek({'guncelleme': 'kapali'});
    Oynatici ac() => Oynatici(AracSpotify(kasa), yerel: SahteYerel(), spotifyAc: () async => false);
    final ilk = ac();
    await ilk.basla();
    for (final g in Gorunum.values) {
      await ilk.panelSec(g, 1280, 480);
      expect(kasa.veri['aracPanel'], '${g.name} 1280 480');
    }
    await ilk.panelSec(Gorunum.winamp, 1280, 480);
    final o = ac();
    await o.basla();
    expect((o.radyo, o.en, o.boy), (Gorunum.winamp, 1280, 480));
    expect(await o.katalog('liste'), isEmpty);
    o.bagli = true;
    final sonuc = await o.katalog('liste');
    expect(sonuc.first['uri'], 'spotify:playlist:abc');
    expect(sonuc.last['uri'], 'liste:20');
    expect((await o.katalog('liste:20')).single['ad'], 'Liste 20');
    expect(await o.katalog('liste:-1'), isEmpty);
    ilk.dispose();
    o.dispose();
  });
}
