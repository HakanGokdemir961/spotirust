/// Android'e özgü işler. Karşılıkları `MainActivity.kt` içindedir.
library;

import 'dart:typed_data';
import 'package:flutter/services.dart';

import 'spotify.dart';

/// Spotify'a arka planda bağlanma denemesinin sonucu.
enum Baglanti {
  bagli,
  yok('Spotify bu telefonda kurulu değil.'),
  oturum('Önce Spotify uygulamasında hesabını aç.'),
  izin('Ayarlar’dan “Arka planda çalma” iznini ver.'),
  kayit(
    'Bu uygulama Spotify Dashboard’da Android uygulaması olarak kayıtlı değil.',
  ),
  sure('Spotify yanıt vermedi.'),
  hata('Spotify’a arka planda bağlanılamadı.');

  const Baglanti([this.mesaj = '']);
  final String mesaj;
}

class Yerel {
  static const _kanal = MethodChannel('spotirust');

  /// Bildirimdeki tuşlar.
  void Function(String ad, Duration konum)? komut;

  Future<List<Map<String, Object>>> Function(String)? katalog;

  Yerel() {
    _kanal.setMethodCallHandler((c) async {
      if (c.method == 'katalog') return katalog?.call(c.arguments as String);
      if (c.method != 'komut') return null;
      final m = c.arguments as Map;
      komut?.call(
        m['ad'] as String,
        Duration(milliseconds: (m['konum'] as num).toInt()),
      );
      return null;
    });
  }

  Future<T?> _sor<T>(String ad, [Map<String, Object?>? veri]) async {
    try {
      return await _kanal.invokeMethod<T>(ad, veri);
    } on PlatformException {
      return null;
    } on MissingPluginException {
      return null;
    }
  }

  Future<Baglanti> baglan(String kimlik, {bool sor = false}) async {
    final s = await _sor<String>('baglan', {
      'kimlik': kimlik,
      'donus': Spotify.donus,
      'sor': sor,
    });
    return Baglanti.values.firstWhere(
      (b) => b.name == s,
      orElse: () => Baglanti.hata,
    );
  }

  Future<bool> spotifyVar() async => await _sor<bool>('spotifyVar') ?? false;

  /// Yalnızca Spotify'a giden "çal" tuşu.
  Future<bool> uyandir() async => await _sor<bool>('uyandir') ?? false;

  /// Arka plandaki bağlantı üzerinden doğrudan çalar.
  Future<bool> cal(String uri) async =>
      await _sor<bool>('cal', {'uri': uri}) ?? false;

  Future<Uint8List?> aracKapak(String ad) async {
    try {
      return await _kanal.invokeMethod<Uint8List>('aracKapak', ad);
    } on PlatformException {
      return null;
    } on MissingPluginException {
      return null;
    }
  }

  Future<void> panel(String tema, int renk, int en, int boy) =>
      _sor<void>('panel', {'tema': tema, 'renk': renk, 'en': en, 'boy': boy});

  Future<void> aracDurum(Calan? c) =>
      _sor<void>('aracDurum', c == null ? null : _veri(c));

  Future<void> bildir(Calan c) => _sor<bool>('bildirim', _veri(c));
  Map<String, Object?> _veri(Calan c) => {
    'ad': c.sarki.ad,
    'alt': c.sarki.alt,
    'kapak': c.sarki.kapak,
    'caliyor': c.caliyor,
    'konum': c.simdi().inMilliseconds,
    'sure': c.sarki.sure.inMilliseconds,
  };
  Future<void> bildirimiKapat() => _sor<void>('bildirimiKapat');

  /// Kurulu sürümün adı ve APK dosyasının SHA-256 özeti.
  Future<(String, String)> surum() async {
    final m = await _sor<Map<Object?, Object?>>('surum');
    return (m?['ad'] as String? ?? '', m?['ozet'] as String? ?? '');
  }

  /// APK'nın indirileceği, kurulum ekranının okuyabildiği klasör.
  Future<String?> klasor() => _sor<String>('klasor');

  Future<String> kur(String dosya) async =>
      await _sor<String>('kur', {'dosya': dosya}) ?? 'hata';
}
