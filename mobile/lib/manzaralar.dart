/// Tema sahneleri. Masaüstündeki `src/ui/radio/` dosyalarından aktarıldı.
/// [an] milisaniyedir ve yalnızca müzik çalarken ilerler.
library;

import 'dart:math';

import 'cizim.dart';
import 'pikseller.dart';
import 'tema.dart';

/// Sahnenin üstünde kalan alanın rengi.
int ustRenk(Tema t) => switch (t.gorunum) {
  Gorunum.yunuslar => 0x072341,
  Gorunum.orumcek => 0x1b2131,
  Gorunum.winamp => 0x1b1b2e,
  Gorunum.piksel => 0x7f74b8,
  Gorunum.gotik => 0x1a1526,
  Gorunum.jdm => 0x080b14,
  Gorunum.retrowave => 0x0c0720,
  Gorunum.klasik => karis(t.zemin, t.vurgu, 17),
};

void sahne(Cizim c, Tema t, int w, int h, int an) => switch (t.gorunum) {
  Gorunum.klasik || Gorunum.retrowave => _cubuklar(c, w, h, an, t.vurgu, false),
  Gorunum.winamp => _cubuklar(c, w, h, an, t.vurgu, true),
  Gorunum.yunuslar => _deniz(c, w, h, an),
  Gorunum.orumcek => _sehir(c, w, h, an),
  Gorunum.piksel => _bahce(c, w, h, an),
  Gorunum.gotik => _katedral(c, w, h, an),
  Gorunum.jdm => _otoyol(c, w, h, an, t.vurgu),
};

void _cubuklar(Cizim c, int w, int h, int an, int vurgu, bool winamp) {
  final (adim, en) = winamp ? (8, 6) : (11, 7);
  final n = w ~/ adim;
  final t = an / 200 * .35;
  final sol = (w - n * adim) ~/ 2;
  for (var i = 0; i < n; i++) {
    final dalga = .5 + .28 * sin(i * .55 + t) + .2 * sin(i * 1.31 - t * .7);
    final boy = ((h - 10) * dalga.clamp(.08, 1)).toInt();
    final x = sol + i * adim;
    if (winamp) {
      for (var k = 0; k < boy; k += 5) {
        final oran = k * 100 ~/ h;
        c.dol(
          x,
          h - 6 - k,
          en,
          3,
          oran > 78
              ? 0xff5032
              : oran > 58
              ? 0xffd341
              : vurgu,
        );
      }
    } else {
      c.yuvarlak(x, h - 4 - boy, en, boy, 3, karis(vurgu, 0, 30));
    }
  }
}

// Yunuslar

const _yunusRenk = {
  'o': 0x0a2642,
  'd': 0x1c6296,
  'm': 0x3896cd,
  'l': 0x7ad0f2,
  'g': 0xa6d6ec,
  'w': 0xe8faff,
  'e': 0x050e1c,
};
void yunus(Cizim c, int x, int y, List<String> resim, [int boy = 1]) =>
    c.resim(x, y, boy, resim, _yunusRenk);

void _su(Cizim c, int y, int w, int h, int an) {
  final evre = an ~/ 100 * .11;
  for (final (kat, govde, tepe, boy, kay) in const [
    (0, 0x0d4a78, 0x2a86bd, .085, 0),
    (1, 0x0a3860, 0x5fc4ee, .12, 3),
  ]) {
    for (var i = 0; i < w; i += 2) {
      final a = i * boy + (kat == 0 ? evre : -evre);
      final ust = kay + ((sin(a) + 1) * 1.8).round();
      c
        ..dol(i, y + ust, 2, h - ust, govde)
        ..dol(i, y + ust, 2, 1, sin(a) < -.86 ? 0xe8faff : tepe);
    }
  }
}

void _deniz(Cizim c, int w, int h, int an) {
  for (var i = 0; i < h; i += 2) {
    c.dol(0, i, w, 2, karis(0x072341, 0x0f4a78, i * 100 ~/ h));
  }
  final zipla = (sin(an / 900) * 3).round();
  final su = h - 22;
  yunus(c, w ~/ 9, su - 20 - zipla, kucukYunus);
  yunus(c, w - 56 - w ~/ 7, su - 31 + zipla, buyukYunus);
  for (final x in [w ~/ 9 + 5, w - 50 - w ~/ 7]) {
    for (final (dx, dy, b) in const [
      (-7, -3, 2),
      (-4, -7, 1),
      (-1, -5, 2),
      (4, -8, 1),
      (7, -4, 2),
      (11, -6, 1),
    ]) {
      c.dol(x + dx, su + dy, b, b, 0xc9efff);
    }
  }
  _su(c, su - 3, w, h - su + 3, an);
}

// Örümcek

void _sehir(Cizim c, int w, int h, int an) {
  c.dol(0, 0, w, h, 0x1b2131);
  for (var i = 0; i < w ~/ 14; i++) {
    final x = (i * i * 29 + i * 61 + 17) % w, y = (i * 47 + 9) % (h * 6 ~/ 10);
    final parlak = (an ~/ 500 + i) % 4 == 0;
    c.dol(x, y, 2, 2, parlak ? 0xeef8ff : 0x73869e);
  }
  const boylar = [
    41,
    26,
    34,
    19,
    24,
    12,
    15,
    10,
    17,
    23,
    13,
    30,
    20,
    39,
    29,
    46,
  ];
  for (var i = 0; i < w / 12; i++) {
    final boy = boylar[i % 16] * h ~/ 95 + 6;
    final x = i * 12, y = h - boy;
    c.dol(x, y, 12, boy, 0x090e1a);
    if (boylar[i % 16] > 33) {
      c
        ..dol(x + 5, y - 9, 2, 9, 0x090e1a)
        ..dol(x + 5, y - 10, 2, 2, 0xff484f);
    }
    for (var k = 0; k < (boy - 4) ~/ 5; k++) {
      for (var s = 0; s < 2; s++) {
        final renk = switch ((i * 13 + k * 7 + s * 23) % 11) {
          0 => 0xffbe75,
          1 || 2 => 0x88c4df,
          >= 3 && <= 6 => 0x315174,
          _ => null,
        };
        if (renk != null) c.dol(x + 3 + s * 4, y + 3 + 5 * k, 2, 3, renk);
      }
    }
  }
  final evre = an % 3600 * 2 * pi / 3600;
  final aci = sin(evre) * .3;
  final boy = h * .24 + 2 * cos(evre * 2);
  final merkez = w * 3 ~/ 4;
  final x = merkez + (sin(aci) * boy).round(), y = (cos(aci) * boy).round();
  c.cizgi((merkez.toDouble(), 0), (x.toDouble(), y + 2.0), 1.6, 0xd9e7f5);
  const renkler = {
    '#': 0x080914,
    'r': 0xff484f,
    'd': 0xb7213c,
    'b': 0x309ed7,
    'w': 0xeef8ff,
    'g': 0x91cbea,
  };
  for (final (satir, metin) in orumcekYarim.indexed) {
    final kay = x + (sin(aci) * satir * 2 * .68).round();
    for (var i = 0; i < metin.length; i++) {
      final renk = renkler[metin[i]];
      if (renk == null) continue;
      for (final dx in [i - 8, 7 - i]) {
        c.dol(kay + 2 * dx, y + satir * 2, 2, 2, renk);
      }
    }
  }
}

// Piksel Bahçe

const _cicekler = [0xf4a6b7, 0xfff3e4, 0xc9b1f2, 0xffc98a];
const _kediRenk = {
  'o': 0x4a3350,
  'b': 0xffe0bd,
  's': 0xe79a6a,
  'l': 0xffffff,
  'e': 0x33233a,
  'p': 0xf08aa0,
};
void kedi(Cizim c, int x, int y, int boy, List<String> resim) =>
    c.resim(x, y, boy, resim, _kediRenk);

void cicek(Cizim c, int x, int taban, int sap, int boy, int i) {
  c.dol(x, taban - sap, boy, sap, 0x3f8a68);
  if (sap > 5 * boy) {
    c
      ..dol(x + boy, taban - sap ~/ 2, boy, boy, 0x3f8a68)
      ..dol(x + 2 * boy, taban - sap ~/ 2 - boy, boy, boy, 0x3f8a68);
  }
  final ust = taban - sap, renk = _cicekler[i % 4];
  c
    ..dol(x - boy, ust - boy, 3 * boy, boy, renk)
    ..dol(x, ust - 2 * boy, boy, 3 * boy, renk)
    ..dol(x, ust - boy, boy, boy, 0xf2b134);
}

void _bulut(Cizim c, int x, int y, int boy) {
  for (final (dx, dy, w, h) in const [
    (0, 3, 16, 3),
    (2, 1, 11, 2),
    (4, 0, 5, 1),
    (1, 6, 13, 1),
  ]) {
    c.dol(
      x + dx * boy,
      y + dy * boy,
      w * boy,
      h * boy,
      dy == 6 ? karis(0xfff3e4, 0x8f7fc4, 40) : 0xfff3e4,
    );
  }
}

void _bahce(Cizim c, int w, int h, int an) {
  const gok = [
    0x7f74b8,
    0x9483c4,
    0xb193cb,
    0xd0a2c9,
    0xecb0c0,
    0xf8c3b4,
    0xffd9b8,
  ];
  for (final (i, renk) in gok.indexed) {
    final ust = h * i ~/ 7;
    c.dol(0, ust, w, h * (i + 1) ~/ 7 - ust, renk);
    if (i > 0) {
      for (var dx = 0; dx < w; dx += 6) {
        c.dol(dx, ust - 2, 3, 2, renk);
      }
    }
  }
  final kayma = an ~/ 400;
  for (final (i, (dy, hiz)) in const [
    (6, 2),
    (20, 1),
    (11, 2),
    (28, 1),
  ].indexed) {
    final x = (i * 97 + 20 + kayma * hiz) % (w + 60) - 40;
    _bulut(c, x, dy * h ~/ 100, i.isEven ? 2 : 1);
  }
  for (final (boy, kalk, alt, renk, kenar) in const [
    (.021, .30, .42, 0x8f86c0, 0xa79bd0),
    (.034, .16, .26, 0x7cc79b, 0xa8e0b6),
  ]) {
    for (var i = 0; i < w; i += 2) {
      final a = i * boy + alt * 9;
      final yuk = (h * (alt + kalk * (sin(a) * .5 + .2))) ~/ 2 * 2;
      c
        ..dol(i, h - yuk, 2, yuk, renk)
        ..dol(i, h - yuk, 2, 2, kenar);
    }
  }
  c.dol(0, h - 12, w, 12, 0x5aa883);
  for (var i = 0; i < w; i += 10) {
    final yuk = 1 + i ~/ 2 * 7 % 3;
    c.dol(i, h - 12 - yuk, 2, yuk, 0x5aa883);
  }
  for (var i = 0; i < w ~/ 24; i++) {
    final kay = (an ~/ 600 + i) % 3 == 0 ? 1 : 0;
    cicek(c, 10 + i * 24 + kay, h - 4, (4 + i * 5 % 7) * 2, 2, i * 3);
  }
  kedi(c, w - 76, h - 34, 2, an ~/ 900 % 4 == 3 ? uyku2 : uyku1);
}

// Gotik

const _kursun = 0x0b080e;
const _kenar = 0x5a4f63;
const _ay = 0xf1e6cc;
const _cam = [0x2f4fa8, 0xb3202e, 0xd08a2e, 0x6d3a8c, 0x2c7a58];

/// Sivri kemer. Dikdörtgen çevresini, yanlar kemerin altını verir.
List<Nokta> _kemer(double x, double y, double w, double h) {
  final yuk = min(w * .866, h), omuz = y + yuk;
  Nokta egri(int i) {
    final a = pi / 3 * i / 8;
    return (cos(a) * w, sin(a) * w * yuk / (w * .866));
  }

  return [
    (x, y + h),
    for (var i = 0; i <= 8; i++) (x + w - egri(i).$1, omuz - egri(i).$2),
    for (var i = 7; i >= 0; i--) (x + egri(i).$1, omuz - egri(i).$2),
    (x + w, y + h),
  ];
}

void _yaprak(Cizim c, double x, double y, double r, int n, List<int> renkler) {
  for (var i = 0; i < n; i++) {
    final a = (i + .5) * 2 * pi / n, yari = pi / n * .8;
    Nokta at(double d, double k) =>
        (x + cos(a + d) * r * k, y + sin(a + d) * r * k);
    c.cokgen([
      at(0, .36),
      at(-yari, .66),
      at(-yari * .95, .84),
      at(-yari * .45, .95),
      at(0, .98),
      at(yari * .45, .95),
      at(yari * .95, .84),
      at(yari, .66),
    ], renkler[i % renkler.length]);
  }
}

void _pencere(Cizim c, double x, double y, double w, double h, int kay) {
  int cam(int i) => _cam[(i + kay) % 5];
  void ic(double d, int renk) =>
      c.cokgen(_kemer(x + d, y + d * 1.5, w - 2 * d, h - d * 1.5), renk);
  ic(0, _kenar);
  ic(2, 0x3b3342);
  ic(4, _kursun);
  final ix = x + 4, iy = y + 6, iw = w - 8, ih = h - 6;
  final yari = iw / 2 - 1.5, ust = iy + iw * .7;
  for (final (k, sol) in [ix + 1, ix + iw - yari - 1].indexed) {
    c.cokgen(_kemer(sol, ust, yari, ih - (ust - iy)), cam(k));
    final bas = ust + yari * .9, adim = (iy + ih - bas) / 3;
    for (var i = 0; i < 3; i++) {
      final sy = bas + i * adim;
      c
        ..cokgen([
          (sol, sy + 1),
          (sol + yari, sy + 1),
          (sol + yari, sy + adim),
          (sol, sy + adim),
        ], cam(k + 1 + i))
        ..cizgi((sol, sy + .5), (sol + yari, sy + .5), 1, _kursun);
      final mx = sol + yari / 2, my = sy + adim / 2;
      final dx = yari * .36, dy = adim * .36;
      c.cokgen([
        (mx, my - dy),
        (mx + dx, my),
        (mx, my + dy),
        (mx - dx, my),
      ], karis(cam(k + 3 + i), 0xffffff, 28));
    }
  }
  final mx = ix + iw / 2, my = iy + iw * .52, r = iw * .27;
  c.daire(mx, my, r, _kursun);
  _yaprak(c, mx, my, r, 6, const [0xb3202e, 0xd08a2e]);
  c.daire(mx, my, r * .26, _ay);
}

void _yarasa(Cizim c, double x, double y, double s, int an) {
  final k = an ~/ 160 % 2 == 0 ? -1.0 : .55;
  for (final t in const [-1, 1]) {
    c
      ..cokgen([
        (x, y - s * .1),
        (x + t * s * .45, y + s * .38 * k),
        (x + t * s, y + s * .2 * k),
        (x + t * s * .8, y + s * (.35 + .2 * k)),
        (x + t * s * .5, y + s * (.22 + .2 * k)),
        (x + t * s * .3, y + s * .4),
        (x, y + s * .3),
      ], 0x07050a)
      ..cokgen([
        (x, y),
        (x + t * s * .16, y - s * .3),
        (x + t * s * .18, y),
      ], 0x07050a);
  }
}

void _katedral(Cizim c, int w, int h, int an) {
  for (var i = 0; i < h; i += 2) {
    c.dol(0, i, w, 2, karis(0x1a1526, 0x44202f, i * 100 ~/ h));
  }
  final bolme = h * .46, sag = w - bolme / 4;
  final duvar = (sag - bolme * 2.42).round();
  final ax = duvar - bolme * .95, ay = h * .36, ar = h * .22;
  for (final (k, p) in const [(1.7, 7), (1.4, 9), (1.18, 14), (1.0, 100)]) {
    c.daire(ax, ay, ar * k, _ay, p);
  }
  for (final (dx, dy, k) in const [
    (-.35, -.2, .2),
    (.25, .3, .26),
    (.3, -.42, .12),
  ]) {
    c.daire(ax + ar * dx, ay + ar * dy, ar * k, 0xd3c6aa);
  }
  // Ara sıra bir yarasa geçer.
  final t = an % 15000 / 5000;
  if (t < 1) {
    _yarasa(
      c,
      12 + (duvar - 24) * t,
      h * (.35 + .16 * sin(t * 9)),
      h * .12,
      an,
    );
  }
  c.dol(duvar, 0, w - duvar, h, 0x241e2b);
  for (var s = 0; s <= h ~/ 10; s++) {
    c.dol(duvar, s * 10, w - duvar, 1, 0x1b1620);
    for (var x = duvar + s % 2 * 11; x < w; x += 22) {
      c.dol(x, s * 10, 1, 10, 0x1b1620);
    }
  }
  c.dol(duvar, 0, 3, h, _kenar);
  final alt = h * 8 ~/ 9;
  for (var i = 0; i < 2; i++) {
    final x = sag - (2 - i) * bolme * 1.14;
    _pencere(c, x, h / 16, bolme, alt - h / 16, i * 2);
    c.dol(x.round(), alt, bolme.round(), h - alt, 0x3a2430);
  }
  c.dol(duvar, alt, w - duvar, 2, _kenar);
  final ray = h - h ~/ 5;
  c.dol(0, ray, duvar, 2, _kursun);
  for (var x = 4; x < duvar; x += 9) {
    c.dol(x - 1, ray, 2, h - ray, _kursun);
    final b = h / 11, px = x.toDouble();
    c.cokgen([
      (px, ray - b),
      (px + b * .32, ray - b * .42),
      (px, ray + 1),
      (px - b * .32, ray - b * .42),
    ], _kursun);
  }
}

// JDM

const _buz = 0xeef3f8;
const _asfalt = 0x161c29;

/// Yandan, sağa bakan araba. Noktalar 430'a 130'luk bir ızgaradadır.
void spor(
  Cizim c,
  double x,
  double yer,
  double k,
  int boya, {
  double egim = 0,
  double don = .3,
}) {
  final s = sin(egim), co = cos(egim);
  Nokta at(double px, double py) {
    final dx = px - 84, dy = py - 30;
    return (x + (84 + dx * co - dy * s) * k, yer - (30 + dx * s + dy * co) * k);
  }

  void parca(List<Nokta> n, int renk) =>
      c.cokgen([for (final (a, b) in n) at(a, b)], renk);
  final golge = karis(boya, 0x14060a, 42), isik = karis(boya, 0xffffff, 38);
  const koyu = 0x080b12;
  for (final a in const [20.0, 44.0]) {
    parca([(a, 82), (a + 7, 84), (a + 3, 113), (a - 3, 113)], golge);
  }
  parca(const [(-6, 121), (-4, 111), (54, 113), (58, 117), (50, 120)], koyu);
  parca(const [(-6, 121), (-5, 117), (56, 116.5), (50, 120)], boya);
  parca(const [
    (14, 14),
    (6, 26),
    (1, 46),
    (3, 64),
    (12, 82),
    (40, 93),
    (80, 106),
    (120, 117),
    (160, 123),
    (195, 124),
    (226, 119),
    (258, 106),
    (292, 88),
    (330, 82),
    (368, 73),
    (400, 60),
    (421, 45),
    (428, 32),
    (425, 14),
  ], boya);
  parca(const [
    (14, 14),
    (6, 26),
    (1, 44),
    (120, 50),
    (290, 47),
    (423, 42),
    (428, 32),
    (425, 14),
  ], golge);
  parca(const [(108, 8), (108, 17), (322, 17), (322, 8)], koyu);
  parca(const [(372, 7), (376, 15), (436, 15), (434, 7)], koyu);
  parca(const [(24, 84), (292, 86), (372, 70), (290, 81), (110, 76)], isik);
  for (final a in const [84.0, 348.0]) {
    final (mx, my) = at(a, 32);
    c.daire(mx, my, 41 * k, koyu);
  }
  parca(const [
    (92, 97),
    (126, 110),
    (162, 117),
    (196, 118),
    (222, 113),
    (250, 101),
    (274, 88),
    (180, 87),
  ], 0x101a2b);
  parca(const [(204, 117), (222, 113), (250, 101), (232, 101)], 0x8fb4d6);
  parca(const [(166, 87), (172, 87), (166, 117), (158, 116)], boya);
  parca(const [(276, 86), (278, 86), (270, 20), (267, 20)], golge);
  parca(const [(158, 82), (160, 82), (152, 20), (149, 20)], golge);
  parca(const [(163, 60), (170, 60), (173, 83), (166, 83)], 0xe6ebf2);
  parca(const [(246, 88), (264, 88), (262, 99), (249, 99)], golge);
  parca(const [(368, 71), (392, 62), (402, 45), (388, 47)], 0xfdf6d8);
  parca(const [(3, 60), (13, 81), (25, 85), (17, 58)], 0xff3b30);
  for (final a in const [84.0, 348.0]) {
    final (mx, my) = at(a, 32);
    c
      ..daire(mx, my, 34 * k, 0x05070b)
      ..daire(mx, my, 27 * k, 0xb9c3cf)
      ..daire(mx, my, 24 * k, 0x1b222e);
    for (var i = 0; i < 5; i++) {
      final b = don + i * 2 * pi / 5;
      c.cizgi(
        (mx, my),
        (mx + 25 * k * cos(b), my + 25 * k * sin(b)),
        7 * k,
        0xd8e0ea,
      );
    }
    c.daire(mx, my, 6 * k, 0x8b97a6);
  }
}

void _otoyol(Cizim c, int w, int h, int an, int boya) {
  final yer = h * 62 ~/ 100;
  for (var i = 0; i < yer; i += 2) {
    c.dol(0, i, w, 2, karis(0x080b14, 0x2a3350, i * 100 ~/ yer));
  }
  c.dol(0, yer, w, h - yer, _asfalt);
  const isiklar = [0xffb765, 0x4fe3d0, 0xff5a4a, 0x6fb6d8];
  for (var i = 0; i <= w ~/ 9; i++) {
    final x = i * 9, boy = yer * (18 + (i * 37 + 11) % 40) ~/ 100;
    c.dol(x, yer - boy, 9, boy, 0x141b2b);
    for (var k = 0; k < boy ~/ 5; k++) {
      final renk = switch ((i * 13 + k * 7) % 11) {
        0 => 0xffb765,
        1 => 0x6fb6d8,
        >= 2 && <= 4 => 0x3a4a68,
        _ => null,
      };
      if (renk != null) {
        c.dol(x + 2 + (i + k) % 3 * 2, yer - boy + 2 + k * 5, 1, 2, renk);
      }
    }
    if (i % 3 == 0) {
      final derin = (h - yer) * (30 + i * 17 % 50) ~/ 100;
      for (var d = 0; d < derin; d += 2) {
        final p = 30 * (derin - d) ~/ max(1, derin);
        c.dol(
          x + 3 + (d ~/ 2 * 7 + i) % 3 - 1,
          yer + 2 + d,
          2,
          1,
          karis(_asfalt, isiklar[i * 5 % 4], p),
        );
      }
    }
  }
  final korkuluk = max(1, h ~/ 22);
  c
    ..dol(0, yer - korkuluk, w, korkuluk, 0x5d6b80)
    ..dol(0, yer - korkuluk, w, 1, 0x9fb0c6);
  for (var i = h ~/ 6; i < w; i += h ~/ 3) {
    c.dol(i, yer - korkuluk, max(1, h ~/ 40), korkuluk * 2, 0x3a4558);
  }
  for (var i = 0; i < w; i += h * 7 ~/ 10) {
    c.dol(i, h - h ~/ 10, h * 3 ~/ 10, max(1, h ~/ 36), 0x8c97a8);
  }
  final direk = max(4, w - h * 21 ~/ 10), kiris = h ~/ 9;
  c
    ..dol(direk, kiris, 2, yer - kiris, 0x4a566b)
    ..dol(direk, kiris, h * 13 ~/ 10, 2, 0x4a566b);
  final s = h * 24 ~/ 100;
  for (final (dx, renk) in [(h ~/ 10, 0x1d7a55), (h * 7 ~/ 10, 0x2457a6)]) {
    final x = direk + dx, y = kiris - s ~/ 4;
    c
      ..yuvarlak(x, y, s * 2, s, 2, 0xdfe8ef)
      ..yuvarlak(x + 1, y + 1, s * 2 - 2, s - 2, 2, renk);
    final px = x + s / 2, ust = y + s / 5, k = s * .6;
    c
      ..cizgi((px, ust + k), (px, ust + k * .3), k * .2, _buz)
      ..cokgen([
        (px, ust),
        (px + k * .32, ust + k * .42),
        (px - k * .32, ust + k * .42),
      ], _buz)
      ..dol(x + s, y + s * 3 ~/ 10, s * 9 ~/ 10, max(1, s ~/ 8), _buz)
      ..dol(x + s, y + s * 6 ~/ 10, s * 6 ~/ 10, max(1, s ~/ 8), _buz);
  }
  final k = h * 1.62 / 430, sol = max(4.0, w - h * 1.86), yol = h * 86 ~/ 100;
  for (final (dy, ic, p) in const [(1, 2, 26), (4, 5, 17), (8, 9, 9)]) {
    final dx = h * ic ~/ 100;
    c.dol(
      sol.toInt() + dx,
      yol + h * dy ~/ 100,
      h * 162 ~/ 100 - 2 * dx,
      max(1, h ~/ 30),
      karis(_asfalt, boya, p),
    );
  }
  final burun = sol + 392 * k, far = yol - 56 * k;
  c.cokgen(
    [
      (burun, far - 1),
      (w.toDouble(), far - h * .04),
      (w.toDouble(), far + h * .34),
    ],
    0xfdf6d8,
    15,
  );
  spor(c, sol, yol.toDouble(), k, boya);
  final damla = max(2, h ~/ 14);
  for (var i = 0; i < w ~/ 6; i++) {
    final y = (i * 71 + an ~/ 12 * (3 + i % 3) ~/ 3) % (h + damla) - damla;
    c.dol((i * 47 + 13) % w, y, 1, damla, i % 4 == 0 ? 0x8fa6c4 : 0x4d5f7c);
  }
}
