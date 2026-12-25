/// Spotify Web API: PKCE girişi, istekler ve yanıtların modele çevrilmesi.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:crypto/crypto.dart';
import 'package:http/http.dart' as http;

/// Kullanıcıya gösterilebilecek hata.
class Hata implements Exception {
  const Hata(this.mesaj);
  final String mesaj;
  @override
  String toString() => mesaj;
}

/// Çalma için açık bir Spotify cihazı yok.
class CihazYok extends Hata {
  const CihazYok() : super('Açık bir Spotify cihazı bulunamadı.');
}

/// Oturum geçersiz, yeniden giriş gerekiyor.
class OturumBitti extends Hata {
  const OturumBitti() : super('Spotify oturumu sona erdi. Yeniden giriş yap.');
}

enum Tur { sarki, sanatci, album, liste }

class Oge {
  const Oge({
    required this.tur,
    required this.id,
    required this.ad,
    this.alt = '',
    this.kapak = '',
    this.sure = Duration.zero,
    this.calinir = true,
  });

  final Tur tur;
  final String id;
  final String ad;
  final String alt;
  final String kapak;
  final Duration sure;
  final bool calinir;

  String get uri => switch (tur) {
    Tur.sarki => 'spotify:track:$id',
    Tur.sanatci => 'spotify:artist:$id',
    Tur.album => 'spotify:album:$id',
    Tur.liste => 'spotify:playlist:$id',
  };

  @override
  bool operator ==(Object other) => other is Oge && other.uri == uri;
  @override
  int get hashCode => uri.hashCode;
}

class Sayfa {
  const Sayfa(this.ogeler, this.sonraki);
  final List<Oge> ogeler;

  /// Sonraki sayfanın başlangıcı, yoksa null.
  final int? sonraki;
}

enum Tekrar { off, context, track }

class Calan {
  const Calan({
    required this.sarki,
    required this.caliyor,
    required this.konum,
    required this.an,
    this.karisik = false,
    this.tekrar = Tekrar.off,
    this.cihaz = '',
    this.baglam = '',
  });

  final Oge sarki;
  final bool caliyor;
  final Duration konum;
  final DateTime an;
  final bool karisik;
  final Tekrar tekrar;
  final String cihaz;
  final String baglam;

  Duration simdi([DateTime? zaman]) {
    final gecen = caliyor
        ? (zaman ?? DateTime.now()).difference(an)
        : Duration.zero;
    final toplam = konum + gecen;
    return toplam > sarki.sure ? sarki.sure : toplam;
  }

  Calan degistir({
    bool? caliyor,
    Duration? konum,
    bool? karisik,
    Tekrar? tekrar,
  }) => Calan(
    sarki: sarki,
    caliyor: caliyor ?? this.caliyor,
    konum: konum ?? simdi(),
    an: DateTime.now(),
    karisik: karisik ?? this.karisik,
    tekrar: tekrar ?? this.tekrar,
    cihaz: cihaz,
    baglam: baglam,
  );
}

class Cihaz {
  const Cihaz(this.id, this.ad, this.tur, this.etkin);
  final String id;
  final String ad;
  final String tur;
  final bool etkin;
}

/// Yenileme anahtarının saklandığı yer. Testte bellekte tutulur.
abstract interface class Kasa {
  Future<String?> oku(String ad);
  Future<void> yaz(String ad, String? deger);
}

bool gecerliKimlik(String id) => RegExp(r'^[0-9a-fA-F]{32}$').hasMatch(id);
bool _gecerliId(String id) => RegExp(r'^[A-Za-z0-9]{1,64}$').hasMatch(id);

class Spotify {
  Spotify(this.kasa, {http.Client? istemci})
    : _istemci = istemci ?? http.Client();

  static const donus = 'http://127.0.0.1:43821/callback';
  static const _izinler =
      'user-library-read user-library-modify playlist-read-private '
      'playlist-read-collaborative user-read-playback-state '
      'user-modify-playback-state user-read-recently-played '
      'app-remote-control';

  final Kasa kasa;
  final http.Client _istemci;
  String _kimlik = '';
  String get kimlik => _kimlik;
  String _yenileme = '';
  String _erisim = '';
  DateTime _bitis = DateTime(0);
  DateTime _bekle = DateTime(0);
  Future<void>? _yenileniyor;
  HttpServer? _sunucu;

  // Oturum

  Future<bool> geriYukle() async {
    _kimlik = await kasa.oku('kimlik') ?? '';
    _yenileme = await kasa.oku('yenileme') ?? '';
    return _kimlik.isNotEmpty && _yenileme.isNotEmpty;
  }

  Future<void> cikis() async {
    _yenileme = _erisim = '';
    _bitis = DateTime(0);
    await kasa.yaz('yenileme', null);
  }

  /// [ac] tarayıcıyı açar. Dönüş adresini yalnızca bu telefon dinler.
  Future<void> giris(String kimlik, Future<void> Function(Uri) ac) async {
    if (!gecerliKimlik(kimlik)) {
      throw const Hata('32 karakterli Spotify Client ID gir.');
    }
    await girisiBirak();
    final dogrulayici = _rastgele(64);
    final durum = _rastgele(32);
    final ozet = base64Url
        .encode(sha256.convert(ascii.encode(dogrulayici)).bytes)
        .replaceAll('=', '');
    final HttpServer sunucu;
    try {
      sunucu = await HttpServer.bind(InternetAddress.loopbackIPv4, 43821);
    } on SocketException {
      throw const Hata('43821 numaralı port kullanımda.');
    }
    _sunucu = sunucu;
    try {
      await ac(
        Uri.https('accounts.spotify.com', '/authorize', {
          'client_id': kimlik,
          'response_type': 'code',
          'redirect_uri': donus,
          'scope': _izinler,
          'state': durum,
          'code_challenge_method': 'S256',
          'code_challenge': ozet,
        }),
      );
      final kod = await _kodBekle(
        sunucu,
        durum,
      ).timeout(const Duration(minutes: 5));
      _kimlik = kimlik;
      await _anahtarAl({
        'grant_type': 'authorization_code',
        'client_id': kimlik,
        'redirect_uri': donus,
        'code_verifier': dogrulayici,
        'code': kod,
      });
      await kasa.yaz('kimlik', kimlik);
    } on TimeoutException {
      throw const Hata('Girişin süresi doldu.');
    } finally {
      await girisiBirak();
    }
  }

  Future<void> girisiBirak() async {
    final sunucu = _sunucu;
    _sunucu = null;
    await sunucu?.close();
  }

  static Future<String> _kodBekle(HttpServer sunucu, String durum) async {
    await for (final istek in sunucu) {
      final q = istek.uri.queryParameters;
      final bizim =
          istek.method == 'GET' &&
          istek.uri.path == '/callback' &&
          q['state'] == durum;
      final kod = q['code'] ?? '';
      final yanit = istek.response
        ..statusCode = bizim ? 200 : 400
        ..headers.contentType = ContentType('text', 'plain', charset: 'utf-8')
        ..headers.set('Cache-Control', 'no-store')
        ..write(
          !bizim
              ? 'Geçersiz istek.'
              : kod.isEmpty
              ? 'İzin verilmedi. Spotirust’a dönebilirsin.'
              : 'Giriş tamam. Spotirust’a dönebilirsin.',
        );
      await yanit.close();
      if (!bizim) continue;
      if (kod.isEmpty) throw const Hata('Spotify izni verilmedi.');
      return kod;
    }
    throw const Hata('Giriş iptal edildi.');
  }

  static String _rastgele(int uzunluk) {
    const harf =
        'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
    final r = Random.secure();
    return List.generate(uzunluk, (_) => harf[r.nextInt(harf.length)]).join();
  }

  Future<void> _anahtarAl(Map<String, String> form) async {
    final http.Response y;
    try {
      y = await _istemci
          .post(Uri.https('accounts.spotify.com', '/api/token'), body: form)
          .timeout(const Duration(seconds: 20));
    } on Exception {
      throw const Hata(
        'Spotify’a ulaşılamadı. İnternet bağlantını kontrol et.',
      );
    }
    final veri = _json(y.body);
    if (y.statusCode == 400 &&
        veri['error'] == 'invalid_grant' &&
        form['grant_type'] == 'refresh_token') {
      await cikis();
      throw const OturumBitti();
    }
    final erisim = veri['access_token'];
    if (y.statusCode != 200 || erisim is! String || erisim.isEmpty) {
      throw const Hata('Giriş başarısız. Client ID değerini kontrol et.');
    }
    _erisim = erisim;
    _bitis = DateTime.now().add(
      Duration(seconds: _sayi(veri['expires_in']) - 60),
    );
    final yenileme = veri['refresh_token'];
    if (yenileme is String && yenileme.isNotEmpty) {
      _yenileme = yenileme;
      await kasa.yaz('yenileme', yenileme);
    }
  }

  Future<void> _hazirla() async {
    if (DateTime.now().isBefore(_bitis)) return;
    if (_yenileme.isEmpty) throw const OturumBitti();
    // Aynı anda gelen istekler tek yenilemeyi bekler.
    await (_yenileniyor ??= _anahtarAl({
      'grant_type': 'refresh_token',
      'client_id': _kimlik,
      'refresh_token': _yenileme,
    }).whenComplete(() => _yenileniyor = null));
  }

  // İstekler

  Future<Map<String, dynamic>> _istek(
    String yontem,
    String yol, {
    Map<String, String>? sorgu,
    Object? govde,
    bool tekrar = true,
  }) async {
    if (DateTime.now().isBefore(_bekle)) {
      throw const Hata('Spotify istek sınırı. Biraz bekle.');
    }
    await _hazirla();
    final istek = http.Request(
      yontem,
      Uri.https('api.spotify.com', '/v1$yol', sorgu),
    )..headers['Authorization'] = 'Bearer $_erisim';
    if (govde != null) {
      istek.headers['Content-Type'] = 'application/json';
      istek.body = jsonEncode(govde);
    } else if (yontem != 'GET') {
      istek.headers['Content-Length'] = '0';
    }
    final http.Response y;
    try {
      y = await http.Response.fromStream(
        await _istemci.send(istek).timeout(const Duration(seconds: 20)),
      );
    } on Exception {
      throw const Hata(
        'Spotify’a ulaşılamadı. İnternet bağlantını kontrol et.',
      );
    }
    switch (y.statusCode) {
      case >= 200 && < 300:
        // Oynatma komutları JSON olmayan bir gövde döndürebilir.
        return yontem == 'GET' ? _json(utf8.decode(y.bodyBytes)) : const {};
      case 401 when tekrar:
        _bitis = DateTime(0);
        return _istek(yontem, yol, sorgu: sorgu, govde: govde, tekrar: false);
      case 401:
        throw const OturumBitti();
      case 403:
        throw const Hata(
          'Spotify reddetti. Premium üyeliğini ve uygulama iznini kontrol et.',
        );
      case 404 when yol.startsWith('/me/player'):
        throw const CihazYok();
      case 404:
        throw const Hata('İçerik bulunamadı.');
      case 429:
        final saniye = int.tryParse(y.headers['retry-after'] ?? '') ?? 30;
        _bekle = DateTime.now().add(Duration(seconds: max(1, saniye)));
        throw const Hata('Spotify istek sınırı. Biraz bekle.');
      default:
        throw const Hata('Spotify isteği tamamlanamadı.');
    }
  }

  Future<Sayfa> _sayfa(
    String yol,
    int bas,
    int adet,
    Oge? Function(Map<String, dynamic>) cevir, {
    Map<String, String> sorgu = const {},
    String? alan,
  }) async {
    var veri = await _istek(
      'GET',
      yol,
      sorgu: {...sorgu, 'limit': '$adet', 'offset': '$bas'},
    );
    if (alan != null) veri = _nesne(veri[alan]);
    return Sayfa([
      for (final satir in _liste(veri['items'])) ?cevir(satir),
    ], veri['next'] is String ? bas + adet : null);
  }

  Future<Sayfa> listeler(int bas) => _sayfa('/me/playlists', bas, 20, listeOku);
  Future<Sayfa> begenilenler(int bas) =>
      _sayfa('/me/tracks', bas, 50, _satirdanSarki);

  /// Liste ve albüm şarkıları, sanatçının albümleri.
  Future<Sayfa> icerik(Oge oge, int bas) {
    if (!_gecerliId(oge.id)) throw const Hata('Geçersiz içerik.');
    return switch (oge.tur) {
      Tur.liste => _sayfa(
        '/playlists/${oge.id}/items',
        bas,
        50,
        _satirdanSarki,
      ),
      Tur.album => _sayfa(
        '/albums/${oge.id}/tracks',
        bas,
        10,
        (s) => sarkiOku(s, kapak: oge.kapak),
      ),
      Tur.sanatci => _sayfa('/artists/${oge.id}/albums', bas, 10, albumOku),
      Tur.sarki => throw const Hata('Şarkının alt listesi yok.'),
    };
  }

  Future<Sayfa> ara(String metin, Tur tur, int bas) {
    final (ad, cevir) = switch (tur) {
      Tur.sarki => ('track', sarkiOku),
      Tur.sanatci => ('artist', sanatciOku),
      Tur.album => ('album', albumOku),
      Tur.liste => ('playlist', listeOku),
    };
    return _sayfa(
      '/search',
      bas,
      10,
      cevir,
      sorgu: {'q': metin, 'type': ad},
      alan: '${ad}s',
    );
  }

  Future<List<Oge>> sonCalinanlar() async {
    final veri = await _istek(
      'GET',
      '/me/player/recently-played',
      sorgu: {'limit': '50'},
    );
    return {for (final satir in _liste(veri['items'])) ?_satirdanSarki(satir)}
        .toList();
  }

  Future<List<Oge>> sira() async {
    final veri = await _istek('GET', '/me/player/queue');
    return [for (final satir in _liste(veri['queue'])) ?sarkiOku(satir)];
  }

  Future<List<Cihaz>> cihazlar() async {
    final veri = await _istek('GET', '/me/player/devices');
    return [
      for (final c in _liste(veri['devices']))
        if (c['id'] is String && c['is_restricted'] != true)
          Cihaz(
            c['id'] as String,
            _metin(c['name']),
            _metin(c['type']),
            c['is_active'] == true,
          ),
    ];
  }

  Future<Calan?> calan() async => calanOku(await _istek('GET', '/me/player'));

  // Komutlar

  /// Şarkıyı, varsa listesinin içinde, veya bütün listeyi başlatır.
  Future<void> cal(Oge oge, {Oge? icinde, String? cihaz, Duration? konum}) {
    final baglam =
        icinde != null && {Tur.album, Tur.liste}.contains(icinde.tur);
    return _istek(
      'PUT',
      '/me/player/play',
      sorgu: cihaz == null ? null : {'device_id': cihaz},
      govde: oge.tur != Tur.sarki
          ? {'context_uri': oge.uri}
          : baglam
          ? {
              'context_uri': icinde.uri,
              'offset': {'uri': oge.uri},
            }
          : {
              'uris': [oge.uri],
              if (konum != null) 'position_ms': konum.inMilliseconds,
            },
    );
  }

  Future<void> surdur({String? cihaz, Duration? konum}) => _istek(
    'PUT',
    '/me/player/play',
    sorgu: cihaz == null ? null : {'device_id': cihaz},
    govde: konum == null ? null : {'position_ms': konum.inMilliseconds},
  );
  Future<void> duraklat() => _istek('PUT', '/me/player/pause');
  Future<void> ileri() => _istek('POST', '/me/player/next');
  Future<void> geri() => _istek('POST', '/me/player/previous');
  Future<void> konumaGit(Duration k) => _istek(
    'PUT',
    '/me/player/seek',
    sorgu: {'position_ms': '${k.inMilliseconds}'},
  );
  Future<void> karistir(bool acik) =>
      _istek('PUT', '/me/player/shuffle', sorgu: {'state': '$acik'});
  Future<void> tekrarla(Tekrar t) =>
      _istek('PUT', '/me/player/repeat', sorgu: {'state': t.name});
  Future<void> sirayaEkle(Oge sarki) =>
      _istek('POST', '/me/player/queue', sorgu: {'uri': sarki.uri});
  Future<void> begen(Oge sarki) =>
      _istek('PUT', '/me/library', sorgu: {'uris': sarki.uri});
  Future<void> cihazaGec(Cihaz c) => _istek(
    'PUT',
    '/me/player',
    govde: {
      'device_ids': [c.id],
    },
  );
}

// Yanıtların okunması. Beklenmeyen alanlar uygulamayı çökertmez.

Map<String, dynamic> _json(String metin) {
  try {
    return _nesne(jsonDecode(metin));
  } on FormatException {
    return const {};
  }
}

Map<String, dynamic> _nesne(Object? v) =>
    v is Map<String, dynamic> ? v : const {};
Iterable<Map<String, dynamic>> _liste(Object? v) =>
    v is List ? v.whereType<Map<String, dynamic>>() : const [];
String _metin(Object? v) => v is String ? v : '';
int _sayi(Object? v) => v is num ? v.toInt() : 0;

/// En az 300 piksellik en küçük kapak, yoksa en büyüğü.
String kapakSec(Object? gorseller) {
  final uygun = _liste(gorseller).where((g) {
    final adres = Uri.tryParse(_metin(g['url']));
    return adres != null &&
        adres.scheme == 'https' &&
        [
          '.scdn.co',
          '.spotifycdn.com',
          '.spotifycdn.net',
        ].any(adres.host.endsWith);
  }).toList()..sort((a, b) => _sayi(a['width']).compareTo(_sayi(b['width'])));
  if (uygun.isEmpty) return '';
  final secilen = uygun.firstWhere(
    (g) => _sayi(g['width']) >= 300,
    orElse: () => uygun.last,
  );
  return _metin(secilen['url']);
}

String _sanatcilar(Object? v) =>
    _liste(v)
        .map((s) => _metin(s['name']))
        .where((s) => s.isNotEmpty)
        .join(', ');

Oge? _oge(
  Tur tur,
  Map<String, dynamic> v, {
  String alt = '',
  String? kapak,
  bool calinir = true,
}) {
  final id = _metin(v['id']);
  if (!_gecerliId(id)) return null;
  return Oge(
    tur: tur,
    id: id,
    ad: _metin(v['name']),
    alt: alt,
    kapak: kapak ?? kapakSec(v['images']),
    sure: Duration(milliseconds: _sayi(v['duration_ms'])),
    calinir: calinir,
  );
}

Oge? sarkiOku(Map<String, dynamic> v, {String? kapak}) {
  final tur = _metin(v['type']);
  if (tur.isNotEmpty && tur != 'track') return null;
  return _oge(
    Tur.sarki,
    v,
    alt: _sanatcilar(v['artists']),
    kapak: kapak ?? kapakSec(_nesne(v['album'])['images']),
    calinir: v['is_playable'] != false && _metin(v['name']).isNotEmpty,
  );
}

/// Listelerde şarkı `item` veya `track` alanındadır.
Oge? _satirdanSarki(Map<String, dynamic> satir) =>
    sarkiOku(_nesne(satir['item'] ?? satir['track']));
Oge? sanatciOku(Map<String, dynamic> v) => _oge(Tur.sanatci, v, alt: 'Sanatçı');
Oge? albumOku(Map<String, dynamic> v) {
  final tarih = _metin(v['release_date']);
  return _oge(
    Tur.album,
    v,
    alt: [
      _sanatcilar(v['artists']),
      if (tarih.length >= 4) tarih.substring(0, 4),
    ].where((s) => s.isNotEmpty).join(' · '),
  );
}

Oge? listeOku(Map<String, dynamic> v) =>
    _oge(Tur.liste, v, alt: _metin(_nesne(v['owner'])['display_name']));

Calan? calanOku(Map<String, dynamic> v) {
  final sarki = sarkiOku(_nesne(v['item']));
  if (sarki == null) return null;
  return Calan(
    sarki: sarki,
    caliyor: v['is_playing'] == true,
    konum: Duration(milliseconds: _sayi(v['progress_ms'])),
    an: DateTime.now(),
    karisik: v['shuffle_state'] == true,
    tekrar: Tekrar.values.firstWhere(
      (t) => t.name == v['repeat_state'],
      orElse: () => Tekrar.off,
    ),
    cihaz: _metin(_nesne(v['device'])['name']),
    baglam: _metin(_nesne(v['context'])['uri']),
  );
}
