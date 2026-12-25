/// Spotirust Jam istemcisi. Masaüstündeki `src/ui/jam.rs` ile aynı sunucuyu,
/// mesajları ve kuralları kullanır. Herkes müziği kendi hesabından çalar.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'oynatici.dart';
import 'spotify.dart';

const _sunucu = String.fromEnvironment(
  'SPOTIRUST_JAM_SERVER',
  defaultValue: 'wss://spotirust-jam.spotirust.workers.dev',
);
const _harfler = 'ABCDEFGHJKMNPQRSTUVWXYZ23456789';
const _sapma = Duration(milliseconds: 2500);

String kodGoster(String k) =>
    'JAM-${k.substring(0, 4)}-${k.substring(4, 8)}-${k.substring(8)}';

/// `JAM-ABCD-EFGH-JKLM` biçimindeki kodu okur. Baştaki JAM yazılmayabilir.
String? kodOku(String metin) {
  var k = metin.toUpperCase().replaceAll(RegExp(r'[\s-]'), '');
  if (k.length == 15 && k.startsWith('JAM')) k = k.substring(3);
  return RegExp('^[$_harfler]{12}\$').hasMatch(k) ? k : null;
}

class Paylasilan {
  Paylasilan(this.uri, this.ad, this.sanatci, this.konum, this.caliyor)
    : _an = DateTime.now();
  final String uri;
  final String ad;
  final String sanatci;
  final Duration konum;
  final bool caliyor;
  final DateTime _an;

  Duration simdi() => caliyor ? konum + DateTime.now().difference(_an) : konum;

  /// Aynı şarkının başka ülkede başka kimliği olabilir.
  bool ayni(Oge s) =>
      uri == s.uri || (ad.isNotEmpty && ad == s.ad && sanatci == s.alt);
}

String? _sarkiKimligi(Object? uri) {
  if (uri is! String) return null;
  final m = RegExp(r'^spotify:track:([A-Za-z0-9]{1,64})$').firstMatch(uri);
  return m?.group(1);
}

enum Duzelt { cal, duraklat, surdur, konum }

/// Konuğun, başlatan kişiyle aynı şeyi duyması için yapması gereken.
Duzelt? duzeltme(Paylasilan s, Calan? c) {
  final hedef = s.simdi();
  if (c == null || !s.ayni(c.sarki)) return s.caliyor ? Duzelt.cal : null;
  // Sonraki şarkı zaten başlamak üzere.
  if (c.sarki.sure > Duration.zero &&
      hedef + const Duration(seconds: 2) >= c.sarki.sure) {
    return null;
  }
  return switch ((s.caliyor, c.caliyor)) {
    (false, true) => Duzelt.duraklat,
    (true, false) => Duzelt.surdur,
    (true, true) when (c.simdi() - hedef).abs() > _sapma => Duzelt.konum,
    _ => null,
  };
}

class Jam {
  Jam(this.o, {this.sunucu = _sunucu});
  final Oynatici o;
  final String sunucu;

  String? kod;
  bool baslatan = false;
  bool cevrimici = false;
  int kisi = 1;

  /// Verilen komut kullanıcıdan değil Jam'den geliyor.
  bool uyguluyor = false;

  String _yol = '';
  WebSocket? _hat;
  Timer? _vurus;
  Paylasilan? _sarki;
  DateTime _gonderildi = DateTime(0);
  DateTime _bekle = DateTime(0);
  DateTime _duyuldu = DateTime(0);
  DateTime _yokla = DateTime(0);
  int _deneme = 0;
  int _tur = 0;

  bool get mumkun => sunucu.isNotEmpty;
  bool get acik => kod != null;
  bool get konuk => acik && !baslatan;
  bool get engelli => konuk && !uyguluyor;
  String get baslik => cevrimici ? 'Jam · $kisi kişi' : 'Jam · bağlanıyor…';

  static String _rastgele(String harfler, int n) {
    final r = Random.secure();
    return List.generate(n, (_) => harfler[r.nextInt(harfler.length)]).join();
  }

  void baslat() {
    final k = _rastgele(_harfler, 12);
    _ac(k, '/oda/$k?ev=${_rastgele('0123456789abcdef', 32)}', true);
  }

  bool katil(String metin) {
    final k = kodOku(metin);
    if (k == null) {
      o.soyle('Jam kodu eksik veya hatalı.');
      return false;
    }
    if (acik) {
      o.soyle('Önce bulunduğun Jam’den ayrıl.');
      return false;
    }
    _ac(k, '/oda/$k', false);
    return true;
  }

  void _ac(String k, String yol, bool ev) {
    kapat();
    kod = k;
    baslatan = ev;
    _yol = yol;
    kisi = 1;
    _sarki = null;
    _deneme = 0;
    _bekle = _gonderildi = DateTime(0);
    _vurus = Timer.periodic(const Duration(milliseconds: 500), (_) => tik());
    unawaited(_baglan(_tur));
    o.haberVer();
  }

  Future<void> _baglan(int tur) async {
    while (tur == _tur) {
      try {
        final hat = await WebSocket.connect('$sunucu$_yol')
            .timeout(const Duration(seconds: 15));
        if (tur != _tur) {
          unawaited(hat.close());
          return;
        }
        _hat = hat;
        _duyuldu = _yokla = DateTime.now();
        await for (final m in hat) {
          if (tur != _tur) return;
          _duyuldu = DateTime.now();
          if (m is String) _oku(m);
        }
      } on Exception {
        // Aşağıda yeniden denenir.
      }
      if (tur != _tur) return;
      _hat = null;
      cevrimici = false;
      // Başlatan kişi yeniden bağlanınca şarkıyı baştan bildirir.
      if (baslatan) _sarki = null;
      o.haberVer();
      await Future<void>.delayed(const Duration(seconds: 4));
    }
  }

  void _oku(String metin) {
    final Object? v;
    try {
      v = jsonDecode(metin);
    } on FormatException {
      return;
    }
    if (v is! Map<String, dynamic>) return;
    int sayi(String ad) =>
        v is Map && v[ad] is num ? max(0, (v[ad] as num).toInt()) : 0;
    cevrimici = true;
    switch (v['t']) {
      case 'kisi':
        kisi = sayi('sayi');
      case 'durum' when !baslatan && _sarkiKimligi(v['uri']) != null:
        final caliyor = v['caliyor'] == true;
        final yeni = Paylasilan(
          v['uri'] as String,
          '${v['ad'] ?? ''}',
          '${v['sanatci'] ?? ''}',
          Duration(milliseconds: sayi('konum') + (caliyor ? sayi('yas') : 0)),
          caliyor,
        );
        if (_sarki?.uri != yeni.uri) {
          _deneme = 0;
          _bekle = DateTime(0);
        }
        _sarki = yeni;
      case 'ekle' when baslatan:
        final id = _sarkiKimligi(v['uri']);
        if (id != null) {
          unawaited(o.sirayaEkle(Oge(tur: Tur.sarki, id: id, ad: '')));
        }
      case 'bitti':
        return _bitti('Jam’i başlatan kişi Jam’i bitirdi.');
      case 'yok':
        return _bitti('Bu kodla açık bir Jam yok.');
      case 'dolu':
        return _bitti('Bu Jam dolu.');
    }
    o.haberVer();
    tik();
  }

  void _bitti(String mesaj) {
    kapat();
    o.soyle(mesaj);
    o.haberVer();
  }

  void _yolla(Map<String, Object?> m) => _hat?.add(jsonEncode(m));

  void ayril() {
    if (!acik) return;
    final ev = baslatan;
    if (ev) _yolla({'t': 'bitir'});
    kapat();
    o.soyle(ev ? 'Jam bitti.' : 'Jam’den ayrıldın.');
    o.haberVer();
  }

  void kapat() {
    _tur++;
    _vurus?.cancel();
    final hat = _hat;
    _hat = null;
    unawaited(hat?.close());
    kod = null;
    cevrimici = false;
  }

  /// Konuğun şarkısı başlatan kişinin sırasına gider.
  void oner(Oge s) {
    _yolla({'t': 'ekle', 'uri': s.uri});
    o.soyle('Şarkı Jam sırasına gönderildi.');
  }

  void tik() {
    final simdi = DateTime.now();
    final hat = _hat;
    if (hat != null) {
      if (simdi.difference(_duyuldu).inSeconds > 45) {
        unawaited(hat.close());
      } else if (simdi.difference(_yokla).inSeconds >= 15) {
        _yokla = simdi;
        _yolla({'t': 'ping'});
      }
    }
    if (baslatan) {
      _paylas(simdi);
    } else {
      _izle(simdi);
    }
  }

  void _paylas(DateTime simdi) {
    final c = o.calan;
    if (!cevrimici || c == null) return;
    final eski = _sarki;
    final sessiz = simdi.difference(_gonderildi);
    final bilinen =
        eski != null &&
        eski.uri == c.sarki.uri &&
        eski.caliyor == c.caliyor &&
        (eski.simdi() - c.simdi()).abs().inMilliseconds < 1500;
    if ((bilinen && sessiz.inSeconds < 20) || sessiz.inMilliseconds < 400) {
      return;
    }
    String kis(String s) => s.length > 200 ? s.substring(0, 200) : s;
    final yeni = _sarki = Paylasilan(
      c.sarki.uri,
      kis(c.sarki.ad),
      kis(c.sarki.alt),
      c.simdi(),
      c.caliyor,
    );
    _gonderildi = simdi;
    _yolla({
      't': 'durum',
      'uri': yeni.uri,
      'ad': yeni.ad,
      'sanatci': yeni.sanatci,
      'konum': yeni.konum.inMilliseconds,
      'caliyor': yeni.caliyor,
    });
  }

  void _izle(DateTime simdi) {
    final s = _sarki;
    if (s == null || uyguluyor || simdi.isBefore(_bekle)) return;
    final is_ = duzeltme(s, o.calan);
    if (is_ == null) return;
    // Web API değişikliği birkaç saniye geç bildirir.
    _bekle = simdi.add(const Duration(seconds: 11));
    if (is_ == Duzelt.cal && ++_deneme > 3) {
      if (_deneme == 4) {
        o.soyle('Bu şarkı hesabında çalınamıyor. Sonraki şarkı bekleniyor.');
      }
      return;
    }
    unawaited(_uygula(is_, s));
  }

  Future<void> _uygula(Duzelt is_, Paylasilan s) async {
    uyguluyor = true;
    try {
      await switch (is_) {
        Duzelt.cal => o.cal(
          Oge(
            tur: Tur.sarki,
            id: _sarkiKimligi(s.uri)!,
            ad: s.ad,
            alt: s.sanatci,
          ),
          konum: s.simdi(),
        ),
        Duzelt.duraklat => o.duraklat(),
        Duzelt.surdur => o.surdur(konum: s.simdi()),
        Duzelt.konum => o.konumaGit(s.simdi()),
      };
    } finally {
      uyguluyor = false;
    }
  }
}
