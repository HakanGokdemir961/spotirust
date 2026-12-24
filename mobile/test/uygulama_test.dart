import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:spotirust_mobile/main.dart';
import 'package:spotirust_mobile/oynatici.dart';
import 'package:spotirust_mobile/spotify.dart';

class Bellek implements Kasa {
  Bellek([Map<String, String>? ilk]) : veri = {...?ilk};
  final Map<String, String> veri;
  @override
  Future<String?> oku(String ad) async => veri[ad];
  @override
  Future<void> yaz(String ad, String? d) async =>
      d == null ? veri.remove(ad) : veri[ad] = d;
}

final kimlik = 'a' * 32;
Bellek oturum() => Bellek({'kimlik': kimlik, 'yenileme': 'eski'});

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
          'item': sarki('s1', 'Kıyıda Bir Gece', 'Ada Deniz'),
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

  test('etkin cihaz yoksa telefon seçilir, hiç yoksa Spotify açılır', () async {
    final s = Sahte()..cihazEtkin = false;
    var acildi = 0;
    final o = Oynatici(
      Spotify(oturum(), istemci: s.istemci),
      spotifyAc: () async => ++acildi > 0,
    );
    await o.basla();
    const oge = Oge(tur: Tur.sarki, id: 's1', ad: 'Kıyı');
    const liste = Oge(tur: Tur.liste, id: 'l1', ad: 'Liste');
    expect(await o.cal(oge, icinde: liste), isTrue);
    final i = s.istekler.lastIndexWhere((i) => i.startsWith('PUT'));
    expect(s.istekler[i], endsWith('/play?device_id=tel'));
    expect(jsonDecode(s.govdeler[i]), {
      'context_uri': 'spotify:playlist:l1',
      'offset': {'uri': 'spotify:track:s1'},
    });
    s.cihazlar = [];
    expect(await o.cal(oge), isFalse);
    expect(acildi, 1);
    o.dispose();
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
      Spotify(Bellek(), istemci: s.istemci),
      spotifyAc: () async => true,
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
    o.gorunumSec(Gorunum.retrowave);
    await t.pump(const Duration(milliseconds: 300));
    await cek('4-retrowave');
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
    await t.pumpWidget(const SizedBox());
    o.dispose();
    cikmis.dispose();
  });
}
