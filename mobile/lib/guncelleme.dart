/// GitHub'daki yeni APK'nın bulunması, indirilmesi ve kurulumun başlatılması.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;

import 'spotify.dart';
import 'yerel.dart';

const _depo = 'HakanGokdemir961/spotirust';

class Surum {
  const Surum(this.ad, this.adres, this.ozet, this.boyut);
  final String ad;
  final Uri adres;
  final String ozet;
  final int boyut;
}

List<int>? _sayilar(String s) {
  final m = RegExp(r'^v?(\d{1,4})\.(\d{1,4})\.(\d{1,4})$').firstMatch(s);
  return m == null ? null : [for (var i = 1; i < 4; i++) int.parse(m[i]!)];
}

/// Yayındaki APK, kurulu olandan eski değilse ve dosyası farklıysa.
/// Aynı APK birkaç sürümde yer alabildiği için ada bakmak yetmez.
Surum? yeniSurum(Object? yanit, String kurulu, String ozet) {
  if (yanit is! Map<String, dynamic>) return null;
  final ad = yanit['tag_name'];
  if (ad is! String || yanit['draft'] == true || yanit['prerelease'] == true) {
    return null;
  }
  final yeni = _sayilar(ad), eski = _sayilar(kurulu);
  if (yeni == null || eski == null || ozet.isEmpty) return null;
  for (var i = 0; i < 3 && yeni[i] <= eski[i]; i++) {
    if (yeni[i] < eski[i]) return null;
  }
  final dosyalar = yanit['assets'];
  if (dosyalar is! List) return null;
  final adres = 'https://github.com/$_depo/releases/download/$ad/spotirust.apk';
  for (final d in dosyalar.whereType<Map<String, dynamic>>()) {
    final dosyaOzeti = d['digest'], boyut = d['size'];
    if (d['browser_download_url'] == adres &&
        dosyaOzeti is String &&
        RegExp(r'^sha256:[0-9a-f]{64}$').hasMatch(dosyaOzeti) &&
        boyut is int &&
        boyut > 0 &&
        boyut < 200 << 20) {
      final sade = dosyaOzeti.substring(7);
      return sade == ozet ? null : Surum(ad, Uri.parse(adres), sade, boyut);
    }
  }
  return null;
}

class Guncelleme extends ChangeNotifier {
  Guncelleme(this.yerel, this.kasa, {http.Client? istemci})
    : _istemci = istemci ?? http.Client();
  final Yerel yerel;
  final Kasa kasa;
  final http.Client _istemci;

  bool acik = true;
  String kurulu = '';
  Surum? yeni;
  String durum = '';

  /// İndirme sürerken 0 ile 1 arası.
  double? ilerleme;
  File? _dosya;
  bool _bakiliyor = false;
  DateTime _son = DateTime(0);

  Future<void> basla() async {
    acik = await kasa.oku('guncelleme') != 'kapali';
    kurulu = (await yerel.surum()).$1;
    notifyListeners();
    if (acik) await bak();
  }

  void ayarla(bool v) {
    acik = v;
    notifyListeners();
    unawaited(kasa.yaz('guncelleme', v ? 'acik' : 'kapali'));
    if (v) unawaited(bak());
  }

  /// Uygulama öne gelince, en çok altı saatte bir.
  void gorundu() {
    if (acik && DateTime.now().difference(_son).inHours >= 6) unawaited(bak());
  }

  Future<void> bak() async {
    if (_bakiliyor || ilerleme != null) return;
    _bakiliyor = true;
    _son = DateTime.now();
    durum = 'Yeni sürüm aranıyor…';
    notifyListeners();
    try {
      final (ad, ozet) = await yerel.surum();
      final y = await _istemci
          .get(
            Uri.https('api.github.com', '/repos/$_depo/releases/latest'),
            headers: {'User-Agent': 'Spotirust', 'Cache-Control': 'no-cache'},
          )
          .timeout(const Duration(seconds: 20));
      if (y.statusCode != 200) throw const Hata('');
      final bulunan = yeniSurum(jsonDecode(utf8.decode(y.bodyBytes)), ad, ozet);
      if (bulunan?.ozet != yeni?.ozet) _dosya = null;
      yeni = bulunan;
      durum = bulunan == null
          ? 'Uygulama güncel.'
          : '${bulunan.ad} hazır (${(bulunan.boyut / 1e6).round()} MB).';
    } on Exception {
      durum = 'Güncelleme kontrol edilemedi.';
    }
    _bakiliyor = false;
    notifyListeners();
  }

  Future<void> guncelle() async {
    final s = yeni;
    if (s == null || ilerleme != null) return;
    try {
      _dosya ??= await _indir(s);
      durum = switch (await yerel.kur(_dosya!.path)) {
        'acildi' => 'Kurulumu Android ekranında onayla.',
        'izin' => 'Spotirust’a uygulama yükleme izni ver, sonra yeniden Güncelle’ye bas.',
        _ => 'Kurulum ekranı açılamadı.',
      };
    } on Hata catch (e) {
      durum = e.mesaj;
    } on Exception {
      durum = 'İndirme yarıda kaldı. Yeniden dene.';
    }
    ilerleme = null;
    notifyListeners();
  }

  Future<File> _indir(Surum s) async {
    ilerleme = 0;
    durum = '${s.ad} indiriliyor…';
    notifyListeners();
    final klasor = Directory(
      await yerel.klasor() ?? '${Directory.systemTemp.path}/guncelleme',
    );
    if (klasor.existsSync()) klasor.deleteSync(recursive: true);
    klasor.createSync(recursive: true);
    final dosya = File('${klasor.path}/spotirust.apk');
    final y = await _istemci
        .send(http.Request('GET', s.adres))
        .timeout(const Duration(seconds: 30));
    if (y.statusCode != 200) throw const Hata('APK indirilemedi.');
    final yaz = dosya.openWrite();
    late Digest ozet;
    final hesap = sha256.startChunkedConversion(
      ChunkedConversionSink.withCallback((d) => ozet = d.single),
    );
    var alinan = 0;
    try {
      await for (final parca in y.stream.timeout(const Duration(seconds: 30))) {
        alinan += parca.length;
        if (alinan > s.boyut) break;
        yaz.add(parca);
        hesap.add(parca);
        final oran = alinan / s.boyut;
        if (oran - (ilerleme ?? 0) > .01) {
          ilerleme = oran;
          notifyListeners();
        }
      }
    } finally {
      await yaz.close();
      hesap.close();
    }
    if (alinan != s.boyut || '$ozet' != s.ozet) {
      dosya.deleteSync();
      throw const Hata('İndirilen dosya doğrulanamadı. Yeniden dene.');
    }
    return dosya;
  }
}
