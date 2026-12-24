/// Çalan şarkının durumu ve oynatma komutları.
library;

import 'dart:async';

import 'package:flutter/foundation.dart';

import 'spotify.dart';

enum Gorunum { klasik, retrowave }

class Oynatici extends ChangeNotifier {
  Oynatici(this.spotify, {required this.spotifyAc});

  final Spotify spotify;

  /// Telefondaki Spotify uygulamasını açar.
  final Future<bool> Function() spotifyAc;

  Calan? calan;
  bool hazir = false;
  bool bagli = false;
  bool giriyor = false;
  Gorunum gorunum = Gorunum.klasik;

  final _mesajlar = StreamController<String>.broadcast();
  Stream<String> get mesajlar => _mesajlar.stream;

  Timer? _saat;
  bool _gorunur = true;
  bool _okunuyor = false;
  int _komut = 0;

  Future<void> basla() async {
    try {
      bagli = await spotify.geriYukle();
      final kayitliGorunum = await spotify.kasa.oku('gorunum');
      gorunum = Gorunum.values.firstWhere(
        (g) => g.name == kayitliGorunum,
        orElse: () => Gorunum.klasik,
      );
    } on Exception {
      bagli = false;
    }
    hazir = true;
    notifyListeners();
    if (bagli) unawaited(yenile());
  }

  void soyle(String mesaj) => _mesajlar.add(mesaj);

  Future<void> giris(String kimlik, Future<void> Function(Uri) ac) async {
    giriyor = true;
    notifyListeners();
    try {
      await spotify.giris(kimlik, ac);
      bagli = true;
      unawaited(yenile());
    } on Hata catch (e) {
      soyle(e.mesaj);
    } on Exception {
      soyle('Tarayıcı açılamadı.');
    } finally {
      giriyor = false;
      notifyListeners();
    }
  }

  Future<void> cikis() async {
    await spotify.cikis();
    _kapat();
  }

  void _kapat() {
    _saat?.cancel();
    bagli = false;
    calan = null;
    notifyListeners();
  }

  void gorunumSec(Gorunum g) {
    gorunum = g;
    notifyListeners();
    unawaited(spotify.kasa.yaz('gorunum', g.name));
  }

  /// Uygulama arka plandayken Spotify'a istek gönderilmez.
  void gorunurluk(bool gorunur) {
    _gorunur = gorunur;
    if (gorunur && bagli) {
      unawaited(yenile());
    } else {
      _saat?.cancel();
    }
  }

  void _planla(Duration sure) {
    _saat?.cancel();
    if (_gorunur && bagli) _saat = Timer(sure, yenile);
  }

  Future<void> yenile() async {
    if (_okunuyor || !bagli) return;
    _okunuyor = true;
    final komut = _komut;
    var bekle = const Duration(seconds: 5);
    try {
      final yeni = await spotify.calan();
      // Bu sırada verilen komutun sonucu eski yanıtla ezilmesin.
      if (komut == _komut) {
        calan = yeni;
        notifyListeners();
        if (yeni != null && yeni.caliyor) {
          final kalan = yeni.sarki.sure - yeni.simdi();
          if (kalan < bekle) bekle = kalan + const Duration(milliseconds: 700);
        } else {
          bekle = const Duration(seconds: 10);
        }
      } else {
        bekle = const Duration(milliseconds: 700);
      }
    } on OturumBitti catch (e) {
      soyle(e.mesaj);
      _kapat();
    } on Hata {
      bekle = const Duration(seconds: 15);
    } finally {
      _okunuyor = false;
    }
    _planla(bekle);
  }

  /// Sonucu beklemeden ekranda gösterir, hata olursa gerçek durumu okur.
  Future<bool> _yap(Future<void> Function() is_, {Calan? sonra}) async {
    _komut++;
    if (sonra != null) {
      calan = sonra;
      notifyListeners();
    }
    try {
      await is_();
      _komut++;
      _planla(const Duration(milliseconds: 600));
      return true;
    } on OturumBitti catch (e) {
      soyle(e.mesaj);
      _kapat();
    } on Hata catch (e) {
      soyle(e.mesaj);
      _planla(const Duration(seconds: 1));
    }
    return false;
  }

  /// Etkin cihaz yoksa bu telefonu seçer. Spotify kapalıysa onu açar.
  Future<void> _cihazla(Future<void> Function(String?) is_) async {
    try {
      await is_(null);
      return;
    } on CihazYok {
      // Aşağıda bir cihaz seçilir.
    }
    final liste = await spotify.cihazlar();
    if (liste.isNotEmpty) {
      final secilen = liste.firstWhere(
        (c) => c.etkin,
        orElse: () => liste.firstWhere(
          (c) => c.tur == 'Smartphone',
          orElse: () => liste.first,
        ),
      );
      return is_(secilen.id);
    }
    if (!await spotifyAc()) throw const Hata('Önce Spotify uygulamasını kur.');
    throw const Hata('Spotify açıldı. Spotirust’a dönüp yeniden dene.');
  }

  Future<bool> cal(Oge oge, {Oge? icinde}) =>
      _yap(() => _cihazla((c) => spotify.cal(oge, icinde: icinde, cihaz: c)));

  /// Sanatçıda karıştırma ayarı olduğu gibi kalır: kapalıysa Spotify en çok
  /// dinlenen şarkılardan başlar.
  Future<bool> karisikCal(Oge oge) => _yap(() async {
    await _cihazla((c) => spotify.cal(oge, cihaz: c));
    await spotify.karistir(true);
  });

  Future<void> calDuraklat() async {
    final c = calan;
    if (c != null && c.caliyor) {
      await _yap(spotify.duraklat, sonra: c.degistir(caliyor: false));
    } else {
      await _yap(
        () => _cihazla((id) => spotify.surdur(cihaz: id)),
        sonra: c?.degistir(caliyor: true),
      );
    }
  }

  Future<void> ileri() => _yap(spotify.ileri);
  Future<void> geri() => _yap(spotify.geri);
  Future<void> konumaGit(Duration k) =>
      _yap(() => spotify.konumaGit(k), sonra: calan?.degistir(konum: k));
  Future<void> karistir() async {
    final acik = !(calan?.karisik ?? false);
    await _yap(
      () => spotify.karistir(acik),
      sonra: calan?.degistir(karisik: acik),
    );
  }

  Future<void> tekrarla() async {
    final t = switch (calan?.tekrar ?? Tekrar.off) {
      Tekrar.off => Tekrar.context,
      Tekrar.context => Tekrar.track,
      Tekrar.track => Tekrar.off,
    };
    await _yap(() => spotify.tekrarla(t), sonra: calan?.degistir(tekrar: t));
  }

  Future<void> sirayaEkle(Oge s) async {
    if (await _yap(() => spotify.sirayaEkle(s))) soyle('Sıraya eklendi.');
  }

  Future<void> begen(Oge s) async {
    if (await _yap(() => spotify.begen(s))) soyle('Beğenilenler’e eklendi.');
  }

  Future<void> cihazaGec(Cihaz c) => _yap(() => spotify.cihazaGec(c));

  @override
  void dispose() {
    _saat?.cancel();
    unawaited(_mesajlar.close());
    super.dispose();
  }
}
