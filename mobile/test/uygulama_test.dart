import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart' show Slider, TextField;
import 'package:spotirust_mobile/guncelleme.dart';
import 'package:spotirust_mobile/jam.dart';
import 'package:spotirust_mobile/main.dart';
import 'package:spotirust_mobile/oynatici.dart';
import 'package:spotirust_mobile/spotify.dart';
import 'package:spotirust_mobile/tema.dart';
import 'package:spotirust_mobile/yerel.dart';

class Bellek implements Kasa {
  Bellek([Map<String, String>? ilk]) : veri = {...?ilk};
  final Map<String, String> veri;
  @override
  Future<String?> oku(String ad) async => veri[ad];
  @override
  Future<void> yaz(String ad, String? d) async =>
      d == null ? veri.remove(ad) : veri[ad] = d;
}

/// Android tarafının yerine geçer.
class SahteYerel extends Yerel {
  final cagrilar = <String>[];
  Baglanti baglanti = Baglanti.bagli;
  bool uzaktanCalar = false;
  void Function()? uyaninca;
  (String, String) kuruluSurum = ('0.8.2', 'x');
  @override
  Future<Baglanti> baglan(String kimlik, {bool sor = false}) async {
    cagrilar.add(sor ? 'sor' : 'baglan');
    if (baglanti == Baglanti.bagli) uyaninca?.call();
    return baglanti;
  }

  @override
  Future<bool> uyandir() async {
    cagrilar.add('uyandir');
    uyaninca?.call();
    return true;
  }

  @override
  Future<bool> cal(String uri) async {
    cagrilar.add('cal $uri');
    return uzaktanCalar;
  }

  @override
  Future<void> bildir(Calan c) async =>
      cagrilar.add('bildir ${c.sarki.ad} ${c.caliyor}');
  @override
  Future<void> bildirimiKapat() async => cagrilar.add('kapat');
  @override
  Future<(String, String)> surum() async => kuruluSurum;
  @override
  Future<String?> klasor() async => null;
  @override
  Future<String> kur(String dosya) async {
    cagrilar.add('kur ${File(dosya).lengthSync()}');
    return 'acildi';
  }
}

final kimlik = 'a' * 32;
Bellek oturum() =>
    Bellek({'kimlik': kimlik, 'yenileme': 'eski', 'guncelleme': 'kapali'});

Map<String, Object?> sarki(String id, String ad, String sanatci) => {
  'type': 'track',
  'id': id,
  'name': ad,
  'duration_ms': 201000,
  'artists': [
    {'name': sanatci},
  ],
  'album': {'images': <Object>[]},
};
http.Response json(Object? v, [int durum = 200]) =>
    http.Response.bytes(utf8.encode(jsonEncode(v)), durum);

/// Sahte Spotify. Gelen istekleri kaydeder.
class Sahte {
  final istekler = <String>[];
  final govdeler = <String>[];
  bool cihazEtkin = true;
  String calan = 's1';
  List<Object> cihazlar = [
    {'id': 'pc', 'name': 'Bilgisayar', 'type': 'Computer', 'is_active': false},
    {'id': 'tel', 'name': 'Telefon', 'type': 'Smartphone', 'is_active': false},
  ];

  late final istemci = MockClient((r) async {
    istekler.add(
      '${r.method} ${r.url.path}${r.url.hasQuery ? '?${r.url.query}' : ''}',
    );
    govdeler.add(r.body);
    if (r.url.path == '/api/token') {
      return json({
        'access_token': 'erisim',
        'refresh_token': 'yeni',
        'expires_in': 3600,
      });
    }
    switch ('${r.method} ${r.url.path}') {
      case 'GET /v1/me/player':
        return json({
          'is_playing': true,
          'progress_ms': 64000,
          'shuffle_state': true,
          'repeat_state': 'context',
          'device': {'name': 'Telefon'},
          'item': sarki(
            calan,
            calan == 's1' ? 'Kıyıda Bir Gece' : 'Başka',
            'Ada Deniz',
          ),
        });
      case 'GET /v1/me/player/devices':
        return json({'devices': cihazlar});
      case 'PUT /v1/me/player/play' when !cihazEtkin && !r.url.hasQuery:
        return json({}, 404);
      case 'GET /v1/me/player/recently-played':
        return json({
          'items': [
            for (final (i, ad) in [
              'Kıyıda Bir Gece',
              'Uzak Yol',
              'Mavi',
              'Mavi',
            ].indexed)
              {'track': sarki('s${ad == 'Mavi' ? 9 : i + 1}', ad, 'Ada Deniz')},
          ],
        });
      case 'GET /v1/me/playlists':
        return json({
          'next': null,
          'items': [
            for (final ad in ['Gece sürüşü', 'Sakin', 'Spor'])
              {
                'id': 'l${ad.length}',
                'name': ad,
                'owner': {'display_name': 'Ada'},
              },
          ],
        });
      case 'GET /v1/artists/ada/albums':
        return json({
          'items': [
            {
              'id': 'al1',
              'name': 'Liman',
              'release_date': '2024-05-01',
              'artists': [],
            },
          ],
        });
      default:
        return http.Response('', 204);
    }
  });
}

Future<void> yaziTipleri() async {
  final kok = Platform.environment['FLUTTER_ROOT']!;
  Future<ByteData> oku(String ad) async => ByteData.sublistView(
    await File('$kok/bin/cache/artifacts/material_fonts/$ad').readAsBytes(),
  );
  for (final (aile, dosyalar) in [
    ('Roboto', ['Roboto-Regular.ttf', 'Roboto-Medium.ttf', 'Roboto-Bold.ttf']),
    ('MaterialIcons', ['MaterialIcons-Regular.otf']),
  ]) {
    final y = FontLoader(aile);
    for (final d in dosyalar) {
      y.addFont(oku(d));
    }
    await y.load();
  }
}

void main() {
  test('giriş, doğru durumu taşıyan yerel yanıtı kabul eder', () async {
    HttpOverrides.global = null;
    final s = Sahte();
    final kasa = Bellek();
    final spotify = Spotify(kasa, istemci: s.istemci);
    await spotify.giris(kimlik, (adres) async {
      expect(adres.host, 'accounts.spotify.com');
      final q = adres.queryParameters;
      expect(q['redirect_uri'], Spotify.donus);
      expect(q['code_challenge']!.length, 43);
      unawaited(() async {
        final kotu = await http.get(
          Uri.parse('${Spotify.donus}?state=x&code=1'),
        );
        expect(kotu.statusCode, 400);
        final iyi = await http.get(
          Uri.parse('${Spotify.donus}?state=${q['state']}&code=kod'),
        );
        expect(iyi.statusCode, 200);
      }());
    });
    expect(kasa.veri, {'kimlik': kimlik, 'yenileme': 'yeni'});
    expect(s.govdeler.single, contains('code=kod'));
  });

  test('vazgeçilen giriş portu bırakır', () async {
    final spotify = Spotify(Bellek(), istemci: Sahte().istemci);
    for (var i = 0; i < 2; i++) {
      await expectLater(
        spotify.giris(kimlik, (_) async => spotify.girisiBirak()),
        throwsA(isA<Hata>()),
      );
    }
    await expectLater(
      spotify.giris('kısa', (_) async {}),
      throwsA(isA<Hata>()),
    );
  });

  test('aynı anda gelen istekler oturumu bir kez yeniler', () async {
    final s = Sahte();
    final spotify = Spotify(oturum(), istemci: s.istemci);
    expect(await spotify.geriYukle(), isTrue);
    await Future.wait([
      spotify.calan(),
      spotify.listeler(0),
      spotify.cihazlar(),
    ]);
    expect(s.istekler.where((i) => i.contains('token')).length, 1);
  });

  test('iptal edilen izin oturumu siler', () async {
    final kasa = oturum();
    final spotify = Spotify(
      kasa,
      istemci: MockClient((_) async => json({'error': 'invalid_grant'}, 400)),
    );
    await spotify.geriYukle();
    await expectLater(spotify.calan(), throwsA(isA<OturumBitti>()));
    expect(kasa.veri.containsKey('yenileme'), isFalse);
  });

  test('istek sınırında yeni istek gönderilmez', () async {
    var n = 0;
    final spotify = Spotify(
      oturum(),
      istemci: MockClient((r) async {
        if (r.url.path == '/api/token') {
          return json({'access_token': 'e', 'expires_in': 3600});
        }
        n++;
        return http.Response('', 429, headers: {'retry-after': '60'});
      }),
    );
    await spotify.geriYukle();
    for (var i = 0; i < 3; i++) {
      await expectLater(spotify.calan(), throwsA(isA<Hata>()));
    }
    expect(n, 1);
  });

  const oge = Oge(tur: Tur.sarki, id: 's1', ad: 'Kıyı');
  const liste = Oge(tur: Tur.liste, id: 'l1', ad: 'Liste');
  const pc = {'id': 'pc', 'name': 'PC', 'type': 'Computer', 'is_active': false};
  const tel = {
    'id': 'tel',
    'name': 'Telefon',
    'type': 'Smartphone',
    'is_active': false,
  };
  (Oynatici, SahteYerel, int Function()) kur(Sahte s) {
    var acildi = 0;
    final y = SahteYerel();
    final o = Oynatici(
      Spotify(oturum(), istemci: s.istemci),
      spotifyAc: () async => ++acildi > 0,
      yerel: y,
      cihazBekle: Duration.zero,
    );
    addTearDown(o.dispose);
    return (o, y, () => acildi);
  }

  test('açık Spotify varsa telefon seçilir', () async {
    final s = Sahte()..cihazEtkin = false;
    final (o, y, _) = kur(s);
    await o.basla();
    expect(await o.cal(oge, icinde: liste), isTrue);
    final i = s.istekler.lastIndexWhere((i) => i.startsWith('PUT'));
    expect(s.istekler[i], endsWith('/play?device_id=tel'));
    expect(jsonDecode(s.govdeler[i]), {
      'context_uri': 'spotify:playlist:l1',
      'offset': {'uri': 'spotify:track:s1'},
    });
    expect(y.cagrilar, isNot(contains('baglan')));
  });

  test('kapalı Spotify ekrana getirilmeden arka planda başlar', () async {
    final s = Sahte()
      ..cihazEtkin = false
      ..cihazlar = [pc];
    final (o, y, acildi) = kur(s);
    await o.basla();
    y.uyaninca = () => s.cihazlar = [pc, tel];
    expect(await o.cal(oge), isTrue);
    expect(s.istekler.last, contains('device_id=tel'));

    // İzin yoksa yalnızca Spotify'a giden çal tuşu denenir.
    s.cihazlar = [];
    y
      ..baglanti = Baglanti.izin
      ..cagrilar.clear();
    expect(await o.cal(oge), isTrue);
    expect(y.cagrilar.take(2), ['baglan', 'uyandir']);

    // Cihaz görünmezse şarkı doğrudan bağlantıdan çalar.
    s.cihazlar = [];
    y
      ..uyaninca = null
      ..baglanti = Baglanti.bagli
      ..uzaktanCalar = true;
    expect(await o.cal(oge), isTrue);
    expect(y.cagrilar, contains('cal spotify:track:s1'));

    // Hiçbiri olmazsa Spotify kendiliğinden açılmaz, düğme gösterilir.
    y
      ..uzaktanCalar = false
      ..baglanti = Baglanti.izin;
    final mesaj = o.mesajlar.first;
    expect(await o.cal(oge), isFalse);
    expect(acildi(), 0);
    (await mesaj).eylem!();
    expect(acildi(), 1);
  });

  test('bildirim yalnızca değişince yenilenir ve kapatılabilir', () async {
    final s = Sahte();
    final (o, y, _) = kur(s);
    await o.basla();
    await o.yenile();
    await pumpEventQueue();
    await o.yenile();
    expect(y.cagrilar, ['bildir Kıyıda Bir Gece true']);
    o.gorunurluk(false);
    y.komut!('duraklat', Duration.zero);
    await pumpEventQueue();
    expect(s.istekler, contains('PUT /v1/me/player/pause'));
    expect(y.cagrilar.last, 'bildir Kıyıda Bir Gece false');
    o.bildirimSec(false);
    expect(y.cagrilar.last, 'kapat');
  });

  Map<String, Object?> yayin(String ad, List<int> apk, {String? ozet}) => {
    'tag_name': ad,
    'draft': false,
    'prerelease': false,
    'assets': [
      {
        'browser_download_url':
            'https://github.com/HakanGokdemir961/spotirust/releases/download/'
            '$ad/spotirust.apk',
        'digest': 'sha256:${ozet ?? sha256.convert(apk)}',
        'size': apk.length,
      },
    ],
  };

  test('güncelleme yalnızca yeni ve farklı APK için çıkar', () {
    final apk = [1, 2, 3];
    final ozet = '${sha256.convert(apk)}';
    expect(yeniSurum(yayin('v0.9.0', apk), '0.8.2', 'x')?.ad, 'v0.9.0');
    expect(yeniSurum(yayin('v0.8.2', apk), '0.8.2', 'x')?.ad, 'v0.8.2');
    expect(yeniSurum(yayin('v0.9.0', apk), '0.8.2', ozet), isNull);
    expect(yeniSurum(yayin('v0.8.1', apk), '0.8.2', 'x'), isNull);
    expect(yeniSurum(yayin('v0.7.9', apk), '0.8.2', 'x'), isNull);
    expect(yeniSurum(yayin('v1.0.0', apk), '0.8.2', 'x')?.ad, 'v1.0.0');
    expect(yeniSurum(yayin('v0.9.0', apk, ozet: 'kısa'), '0.8.2', 'x'), isNull);
    expect(
      yeniSurum({'tag_name': 'v0.9.0', 'assets': []}, '0.8.2', 'x'),
      isNull,
    );
    expect(yeniSurum(null, '0.8.2', 'x'), isNull);
  });

  test('bozuk APK kurulmaz, sağlam olan kurulum ekranına gider', () async {
    final apk = List.generate(5000, (i) => i % 251);
    var gelen = [...apk]..[7] = 0;
    final y = SahteYerel();
    final g = Guncelleme(
      y,
      Bellek(),
      istemci: MockClient(
        (r) async => r.url.host == 'api.github.com'
            ? json(yayin('v0.9.0', apk))
            : http.Response.bytes(gelen, 200),
      ),
    );
    await g.basla();
    expect(g.yeni?.ad, 'v0.9.0');
    await g.guncelle();
    expect(y.cagrilar, isEmpty);
    expect(g.durum, contains('doğrulanamadı'));
    gelen = apk;
    await g.guncelle();
    expect(y.cagrilar, ['kur 5000']);
    g.dispose();
  });

  test('jam düzeltmesi masaüstüyle aynı kurallara uyar', () {
    Paylasilan s({int konum = 60, bool caliyor = true, String id = 's1'}) =>
        Paylasilan(
          'spotify:track:$id',
          '',
          '',
          Duration(seconds: konum),
          caliyor,
        );
    Calan c({int konum = 60, bool caliyor = true}) => Calan(
      sarki: const Oge(
        tur: Tur.sarki,
        id: 's1',
        ad: 'Kıyı',
        sure: Duration(seconds: 200),
      ),
      caliyor: caliyor,
      konum: Duration(seconds: konum),
      an: DateTime.now(),
    );
    expect(duzeltme(s(), c()), isNull);
    expect(duzeltme(s(), c(konum: 50)), Duzelt.konum);
    expect(duzeltme(s(), c(caliyor: false)), Duzelt.surdur);
    expect(duzeltme(s(caliyor: false), c()), Duzelt.duraklat);
    expect(duzeltme(s(id: 'x'), c()), Duzelt.cal);
    expect(duzeltme(s(id: 'x', caliyor: false), c()), isNull);
    expect(duzeltme(s(konum: 199), c()), isNull);
    expect(kodOku(' jam-abcd-efgh-jkmn '), 'ABCDEFGHJKMN');
    expect(kodOku('ABCDEFGHJKMN'), 'ABCDEFGHJKMN');
    expect(kodOku('JAM-ABCD-EFGH-JKL0'), isNull);
    expect(kodGoster('ABCDEFGHJKMN'), 'JAM-ABCD-EFGH-JKMN');
  });

  // Yayındaki sunucuyla: SPOTIRUST_JAM_DENE=wss://… flutter test
  final canli = Platform.environment['SPOTIRUST_JAM_DENE'];
  test('iki telefon jam sunucusunda buluşur', () async {
    HttpOverrides.global = null;
    final (ev, konuk) = (Sahte(), Sahte());
    konuk.calan = 'baska';
    final (o1, _, _) = kur(ev);
    final (o2, _, _) = kur(konuk);
    for (final o in [o1, o2]) {
      await o.basla();
      await o.yenile();
    }
    final j1 = Jam(o1, sunucu: canli!), j2 = Jam(o2, sunucu: canli);
    j1.baslat();
    await Future<void>.delayed(const Duration(seconds: 3));
    expect(j2.katil(kodGoster(j1.kod!)), isTrue);
    await Future<void>.delayed(const Duration(seconds: 3));
    expect(j1.baslik, 'Jam · 2 kişi');
    final i = konuk.istekler.lastIndexWhere((i) => i.endsWith('player/play'));
    final govde = jsonDecode(konuk.govdeler[i]) as Map;
    expect(govde['uris'], ['spotify:track:s1']);
    expect(govde['position_ms'], greaterThan(64000));
    j2.oner(oge);
    await Future<void>.delayed(const Duration(seconds: 2));
    expect(
      ev.istekler,
      contains('POST /v1/me/player/queue?uri=spotify%3Atrack%3As1'),
    );
    j1.ayril();
    await Future<void>.delayed(const Duration(seconds: 2));
    expect(j2.acik, isFalse);
  }, skip: canli == null ? 'SPOTIRUST_JAM_DENE gerekir' : false);

  test('tema ve renkler saklanır', () {
    for (final g in Gorunum.values) {
      expect(Tema.oku(g.name, null).gorunum, g);
    }
    final t = const Tema(Gorunum.gotik).boya(1, 0x00ff10);
    final o = Tema.oku(t.gorunum.name, t.renkMetni);
    expect((o.gorunum, o.vurgu, o.zemin), (Gorunum.gotik, 0x00ff10, 0x120e16));
    expect(o.sec(Gorunum.jdm).vurgu, 0x00ff10);
    expect(o.sifirla.vurgu, Gorunum.gotik.vurgu);
    expect(Tema.oku('yok', 'zzz - 12').gorunum, Gorunum.klasik);
  });

  test('beklenmeyen yanıtlar çökertmez', () {
    expect(calanOku({'item': null}), isNull);
    expect(sarkiOku({'id': 'a"b', 'name': 'x'}), isNull);
    expect(sarkiOku({'id': 'a', 'type': 'episode'}), isNull);
    expect(
      kapakSec([
        {'url': 'https://kotu.example/a', 'width': 300},
      ]),
      '',
    );
    expect(
      kapakSec([
        for (final w in [640, 300, 64])
          {'url': 'https://i.scdn.co/image/$w', 'width': w},
      ]),
      'https://i.scdn.co/image/300',
    );
  });

  testWidgets('ekranlar', (t) async {
    await t.runAsync(yaziTipleri);
    t.view.physicalSize = const Size(1080, 2340);
    t.view.devicePixelRatio = 2.625;
    addTearDown(t.view.reset);
    final s = Sahte();
    final cikmis = Oynatici(
      Spotify(Bellek({'guncelleme': 'kapali'}), istemci: s.istemci),
      spotifyAc: () async => true,
      yerel: SahteYerel(),
    );
    await cikmis.basla();
    await t.pumpWidget(Uygulama(key: const ValueKey(1), oynatici: cikmis));
    await t.pumpAndSettle();
    expect(find.text('Spotify ile giriş yap'), findsOneWidget);
    final resim = Platform.environment['SPOTIRUST_EKRAN'] != null;
    Future<void> cek(String ad) async {
      if (resim) {
        await expectLater(
          find.byType(Uygulama),
          matchesGoldenFile('../build/ekran/$ad.png'),
        );
      }
    }

    await cek('1-giris');
    final o = Oynatici(
      Spotify(oturum(), istemci: s.istemci),
      spotifyAc: () async => true,
      yerel: SahteYerel(),
    );
    await o.basla();
    await t.pumpWidget(Uygulama(key: const ValueKey(2), oynatici: o));
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Son dinlediğin şarkılar'), findsOneWidget);
    expect(find.text('Mavi'), findsOneWidget);
    await cek('2-ana');

    await t.tap(find.byTooltip('Duraklat'));
    await t.pump();
    expect(s.istekler.last, 'PUT /v1/me/player/pause');
    expect(find.byTooltip('Çal'), findsOneWidget);
    await t.pump(const Duration(seconds: 1));

    await t.tap(find.text('Kıyıda Bir Gece').last);
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 500));
    expect(find.text('Sıradaki şarkılar'), findsOneWidget);
    await cek('3-klasik');
    for (final g in Gorunum.values.skip(1)) {
      o.temaSec(Tema(g));
      await t.pump(const Duration(milliseconds: 300));
      await t.pump(const Duration(milliseconds: 300));
      await cek('4-${g.name}');
    }
    // Çizilen çubuğun ortasına dokununca şarkı ortaya sarılır.
    final cubuk = t.getRect(find.byType(Slider));
    await t.tapAt(cubuk.center);
    await t.pump();
    final konum = Uri.parse(
      s.istekler.lastWhere((i) => i.contains('/seek')).split(' ').last,
    ).queryParameters['position_ms'];
    expect(int.parse(konum!), closeTo(100500, 1500));
    await t.tap(find.byTooltip('Jam'));
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 500));
    expect(find.text('Jam başlat'), findsOneWidget);
    await cek('6-jam');
    await t.tapAt(const Offset(200, 60));
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 500));
    await t.tap(find.byTooltip('Kapat'));
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 500));
    await t.tap(find.text('Kitaplık'));
    await t.pump(const Duration(milliseconds: 500));
    await t.tap(find.text('Sakin').last);
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 500));
    expect(find.text('Karışık çal'), findsOneWidget);
    await cek('5-liste');
    await t.tap(find.text('Ayarlar'));
    await t.pump(const Duration(milliseconds: 500));
    await cek('7-ayarlar');
    await t.drag(find.text('Tema'), const Offset(0, -700));
    await t.pump(const Duration(milliseconds: 500));
    await cek('8-renkler');
    await t.tap(find.text('Vurgu'));
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(milliseconds: 500));
    await t.enterText(find.byType(TextField).last, '33CC99');
    await t.pump();
    await cek('9-renk');
    await t.tap(find.text('Kullan'));
    await t.pump(const Duration(milliseconds: 500));
    expect(o.tema.vurgu, 0x33cc99);
    await t.pumpWidget(const SizedBox());
    o.dispose();
    cikmis.dispose();
  });
}
