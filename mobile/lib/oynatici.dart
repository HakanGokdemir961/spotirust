/// Çalan şarkının durumu ve oynatma komutları.
library;

import 'dart:async';

import 'package:flutter/foundation.dart';

import 'guncelleme.dart';
import 'jam.dart';
import 'spotify.dart';
import 'tema.dart';
import 'yerel.dart';

/// Kullanıcıya gösterilen kısa bilgi. [ad] ve [eylem] varsa bir düğmesi olur.
class Mesaj {
  const Mesaj(this.metin, [this.ad, this.eylem]);
  final String metin;
  final String? ad;
  final VoidCallback? eylem;
}

/// Spotify arka planda başlatılamadı, kullanıcının açması gerekiyor.
class SpotifyKapali extends Hata {
  SpotifyKapali(String neden)
    : super(
        neden.isEmpty
            ? 'Spotify arka planda başlatılamadı.'
            : 'Spotify arka planda başlatılamadı. $neden',
      );
}

class Oynatici extends ChangeNotifier {
  Oynatici(
    this.spotify, {
    required this.spotifyAc,
    Yerel? yerel,
    this.cihazBekle = const Duration(milliseconds: 700),
  }) : yerel = yerel ?? Yerel() {
    this.yerel.komut = _bildirimden;
    this.yerel.katalog = katalog;
  }

  final Spotify spotify;
  final Yerel yerel;
  late final jam = Jam(this);
  late final guncelleme = Guncelleme(yerel, spotify.kasa);

  /// Arka planda başlatılan Spotify'ın cihaz olarak görünmesi için ara.
  final Duration cihazBekle;

  /// Telefondaki Spotify uygulamasını ekrana getirir. Yalnızca kullanıcı
  /// düğmeye basınca çağrılır.
  final Future<bool> Function() spotifyAc;

  Calan? calan;
  bool hazir = false;
  final _baslangic = Completer<void>();
  bool _arac = false;
  Gorunum radyo = Gorunum.yunuslar;
  int en = 0, boy = 0;

  Future<void> panelSec(Gorunum g, int x, int y) async {
    radyo = g;
    en = x;
    boy = y;
    notifyListeners();
    await yerel.panel(g.name, g.vurgu, x, y);
    await spotify.kasa.yaz('aracPanel', '${g.name} $x $y');
  }
  bool bagli = false;
  bool giriyor = false;
  Tema tema = const Tema();
  bool bildirimAcik = true;

  final _mesajlar = StreamController<Mesaj>.broadcast();
  Stream<Mesaj> get mesajlar => _mesajlar.stream;

  Timer? _saat;
  bool _gorunur = true;
  bool _okunuyor = false;
  int _komut = 0;

  Future<void> basla() async {
    try {
      bagli = await spotify.geriYukle();
      tema = Tema.oku(
        await spotify.kasa.oku('gorunum'),
        await spotify.kasa.oku('renkler'),
      );
      final ayar = (await spotify.kasa.oku('aracPanel'))?.split(' ');
      if (ayar != null && ayar.length == 3) {
        radyo = Tema.oku(ayar.first, null).gorunum;
        en = int.tryParse(ayar[1]) ?? 0;
        boy = int.tryParse(ayar[2]) ?? 0;
      }
      bildirimAcik = await spotify.kasa.oku('bildirim') != 'kapali';
    } on Exception {
      bagli = false;
    }
    hazir = true;
    if (!_baslangic.isCompleted) _baslangic.complete();
    notifyListeners();
    if (bagli) unawaited(yenile());
    unawaited(guncelleme.basla());
  }

  void soyle(String mesaj) => _mesajlar.add(Mesaj(mesaj));
  void haberVer() => notifyListeners();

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
    if (jam.acik) jam.ayril();
    bagli = false;
    calan = null;
    _bildir();
    notifyListeners();
  }

  void temaSec(Tema t) {
    tema = t;
    notifyListeners();
    unawaited(spotify.kasa.yaz('gorunum', t.gorunum.name));
    unawaited(spotify.kasa.yaz('renkler', t.renkMetni));
  }

  void bildirimSec(bool acik) {
    bildirimAcik = acik;
    notifyListeners();
    unawaited(spotify.kasa.yaz('bildirim', acik ? 'acik' : 'kapali'));
    _bildirilen = null;
    _bildir();
  }

  Calan? _bildirilen;
  bool _bildirimVar = false;

  /// Bildirimi, gösterdiği bir şey değiştiyse yeniler.
  void _bildir() {
    final c = calan;
    unawaited(yerel.aracDurum(c));
    if (c == null || !bildirimAcik) {
      if (_bildirimVar) unawaited(yerel.bildirimiKapat());
      _bildirimVar = false;
      _bildirilen = null;
      return;
    }
    final e = _bildirilen;
    if (e != null &&
        e.sarki == c.sarki &&
        e.caliyor == c.caliyor &&
        (e.simdi() - c.simdi()).abs() < const Duration(seconds: 2)) {
      return;
    }
    // Yalnızca duraklatılmış bir şarkı için bildirim açılmaz.
    if (!_bildirimVar && !c.caliyor) return;
    // Android, bildirimi yalnızca uygulama ekrandayken başlatmaya izin verir.
    if (!_bildirimVar && !_gorunur) return;
    _bildirimVar = true;
    _bildirilen = c;
    unawaited(yerel.bildir(c));
  }

  Future<List<Map<String, Object>>> katalog(String id) async {
    await _baslangic.future;
    if (!bagli) return [];
    final parca = id.split(':');
    final bas = parca.length == 2 ? int.tryParse(parca.last) ?? -1 : 0;
    if (bas < 0 || bas > 10000) return [];
    try {
      final sayfa = switch (parca.first) {
        'liste' => await spotify.listeler(bas),
        'begen' => await spotify.begenilenler(bas),
        'son' => Sayfa(await spotify.sonCalinanlar(), null),
        _ => const Sayfa([], null),
      };
      return [
        for (final s in sayfa.ogeler)
          if (s.calinir) {'uri': s.uri, 'ad': s.ad, 'alt': s.alt},
        if (sayfa.sonraki != null)
          {'uri': '${parca.first}:${sayfa.sonraki}', 'ad': 'Devamı', 'klasor': true},
      ];
    } on Hata {
      return [];
    }
  }

  Future<void> _bildirimden(String ad, Duration konum) async {
    if (!hazir) await _baslangic.future;
    if (ad == 'aracAc' || ad == 'aracKapat') {
      _arac = ad == 'aracAc';
      if (_arac) {
        unawaited(yerel.aracDurum(calan));
        unawaited(yenile());
      } else if (!_calis) {
        _saat?.cancel();
      }
      return;
    }
    if (!bagli) return;
    if (ad.startsWith('spotify:')) {
      final p = ad.split(':');
      if (p.length == 3) {
        await cal(Oge(tur: p[1] == 'track' ? Tur.sarki : Tur.liste, id: p.last, ad: ''));
      }
      return;
    }
    if (ad.startsWith('ara:')) {
      try {
        final s = (await spotify.ara(ad.substring(4), Tur.sarki, 0)).ogeler;
        if (s.isNotEmpty) await cal(s.first);
      } on Hata catch (e) {
        soyle(e.mesaj);
      }
      return;
    }
    if (ad == 'degistir') {
      await yenile();
      await calDuraklat();
      return;
    }
    unawaited(switch (ad) {
      'cal' => surdur(),
      'duraklat' => duraklat(),
      'karistir' => karistir(),
      'tekrar' => tekrarla(),
      'ileri' => ileri(),
      'geri' => geri(),
      'konum' => konumaGit(konum),
      _ => Future<void>.value(),
    });
  }

  DateTime _durdu = DateTime.now();

  /// Arka planda yalnızca bildirim veya Jam açıkken istek gönderilir.
  bool get _calis => bagli && (_arac || _gorunur || _bildirimVar || jam.acik);

  void gorunurluk(bool gorunur) {
    _gorunur = gorunur;
    if (gorunur) guncelleme.gorundu();
    if (_calis) {
      unawaited(yenile());
    } else {
      _saat?.cancel();
    }
  }

  void _planla(Duration sure) {
    _saat?.cancel();
    if (_calis) _saat = Timer(sure, yenile);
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
        if (yeni?.caliyor ?? false) _durdu = DateTime.now();
        _bildir();
        notifyListeners();
        if (yeni != null && yeni.caliyor) {
          if (!_gorunur && !jam.acik) bekle = const Duration(seconds: 10);
          final kalan = yeni.sarki.sure - yeni.simdi();
          if (kalan < bekle) bekle = kalan + const Duration(milliseconds: 700);
        } else {
          bekle = Duration(seconds: _gorunur || jam.acik ? 10 : 30);
          // Uzun süre duraklatılmış müziğin bildirimi kendiliğinden kapanır.
          if (!_gorunur &&
              _bildirimVar &&
              DateTime.now().difference(_durdu).inMinutes >= 10) {
            _bildirimVar = false;
            _bildirilen = null;
            unawaited(yerel.bildirimiKapat());
          }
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
      _bildir();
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
    } on SpotifyKapali catch (e) {
      _mesajlar.add(
        Mesaj(e.mesaj, 'Spotify’ı aç', () => unawaited(spotifyAc())),
      );
      _planla(const Duration(seconds: 1));
    } on Hata catch (e) {
      soyle(e.mesaj);
      _planla(const Duration(seconds: 1));
    }
    return false;
  }

  /// Konuk, müziği başlatan kişiye bırakır.
  bool _konukEngeli() {
    if (!jam.engelli) return false;
    soyle(
      'Jam’de müziği başlatan kişi yönetiyor. Şarkı önermek için sıraya ekle.',
    );
    return true;
  }

  static Cihaz? _sec(List<Cihaz> liste) {
    for (final uygun in [
      (Cihaz c) => c.etkin,
      (Cihaz c) => c.tur == 'Smartphone',
    ]) {
      for (final c in liste) {
        if (uygun(c)) return c;
      }
    }
    return null;
  }

  /// Etkin cihaz yoksa bu telefonu seçer. Spotify kapalıysa onu ekrana
  /// getirmeden arka planda başlatır.
  Future<void> _cihazla(
    Future<void> Function(String?) is_, {
    String? uri,
  }) async {
    try {
      return await is_(null);
    } on CihazYok {
      // Aşağıda bir cihaz seçilir.
    }
    var liste = await spotify.cihazlar();
    var secilen = _sec(liste);
    var sonuc = Baglanti.bagli;
    if (secilen == null) {
      sonuc = await yerel.baglan(spotify.kimlik);
      if (sonuc == Baglanti.yok && liste.isEmpty) throw Hata(sonuc.mesaj);
      if (sonuc != Baglanti.bagli && sonuc != Baglanti.yok) {
        await yerel.uyandir();
      }
      for (var i = 0; i < 7 && secilen == null; i++) {
        await Future<void>.delayed(cihazBekle);
        liste = await spotify.cihazlar();
        secilen = _sec(liste);
        if (sonuc == Baglanti.yok) break;
      }
      // Bağlantı kuruldu ama Spotify cihaz olarak henüz görünmüyor.
      if (secilen == null &&
          sonuc == Baglanti.bagli &&
          uri != null &&
          await yerel.cal(uri)) {
        return;
      }
      secilen ??= liste.firstOrNull;
    }
    if (secilen == null) throw SpotifyKapali(sonuc.mesaj);
    for (var i = 0; ; i++) {
      try {
        return await is_(secilen.id);
      } on CihazYok {
        // Yeni açılan Spotify ilk komutu kaçırabilir.
        if (i == 2) throw SpotifyKapali(sonuc.mesaj);
        await Future<void>.delayed(cihazBekle);
      }
    }
  }

  /// Spotify'ın bir kez gösterdiği izin ekranını açar.
  Future<void> arkaPlanIzni() async {
    final s = await yerel.baglan(spotify.kimlik, sor: true);
    soyle(
      s == Baglanti.bagli
          ? 'Hazır. Şarkılar artık Spotify’a geçmeden çalar.'
          : s.mesaj,
    );
  }

  Future<bool> cal(Oge oge, {Oge? icinde, Duration? konum}) async {
    if (_konukEngeli()) return false;
    return _yap(
      () => _cihazla(
        (c) => spotify.cal(oge, icinde: icinde, cihaz: c, konum: konum),
        uri: oge.uri,
      ),
    );
  }

  /// Sanatçıda karıştırma ayarı olduğu gibi kalır: kapalıysa Spotify en çok
  /// dinlenen şarkılardan başlar.
  Future<bool> karisikCal(Oge oge) async {
    if (_konukEngeli()) return false;
    return _yap(() async {
      await _cihazla((c) => spotify.cal(oge, cihaz: c), uri: oge.uri);
      await spotify.karistir(true);
    });
  }

  Future<void> calDuraklat() => calan?.caliyor ?? false ? duraklat() : surdur();

  Future<void> duraklat() async {
    if (_konukEngeli()) return;
    await _yap(spotify.duraklat, sonra: calan?.degistir(caliyor: false));
  }

  Future<void> surdur({Duration? konum}) async {
    if (_konukEngeli()) return;
    await _yap(
      () => _cihazla(
        (id) => spotify.surdur(cihaz: id, konum: konum),
        uri: calan?.sarki.uri,
      ),
      sonra: calan?.degistir(caliyor: true, konum: konum),
    );
  }

  Future<void> ileri() async {
    if (!_konukEngeli()) await _yap(spotify.ileri);
  }

  Future<void> geri() async {
    if (!_konukEngeli()) await _yap(spotify.geri);
  }

  Future<void> konumaGit(Duration k) async {
    if (_konukEngeli()) return;
    await _yap(() => spotify.konumaGit(k), sonra: calan?.degistir(konum: k));
  }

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
    if (jam.konuk) return jam.oner(s);
    if (await _yap(() => spotify.sirayaEkle(s))) soyle('Sıraya eklendi.');
  }

  Future<void> begen(Oge s) async {
    if (await _yap(() => spotify.begen(s))) soyle('Beğenilenler’e eklendi.');
  }

  Future<void> cihazaGec(Cihaz c) => _yap(() => spotify.cihazaGec(c));

  @override
  void dispose() {
    _saat?.cancel();
    jam.kapat();
    guncelleme.dispose();
    unawaited(_mesajlar.close());
    super.dispose();
  }
}
