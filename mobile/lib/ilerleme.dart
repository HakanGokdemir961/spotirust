/// Temaya göre ilerleme çubuğu. Masaüstündeki `radio/progress.rs` ile aynı
/// çizimler. Çizgi [y] yüksekliğinde, 0 ile [w] arasındadır.
library;

import 'dart:math';

import 'cizim.dart';
import 'manzaralar.dart';
import 'pikseller.dart';
import 'tema.dart';

void ilerlemeCiz(Cizim c, Tema t, int w, int y, double oran, int an) {
  final n = (w * oran.clamp(0, 1)).round();
  int icinde(int en) => (n - en ~/ 2).clamp(0, max(0, w - en));
  final cizgi = karis(t.zemin, acikRenk(t.zemin) ? 0 : 0xffffff, 22);
  if (t.gorunum != Gorunum.winamp && t.gorunum != Gorunum.piksel) {
    c.yuvarlak(0, y - 2, w, 4, 2, cizgi);
  }
  switch (t.gorunum) {
    case Gorunum.klasik:
      if (n > 0) c.yuvarlak(0, y - 2, n, 4, 2, t.vurgu);
      c
        ..daire(n.toDouble(), y.toDouble(), 10, t.vurgu, 14)
        ..daire(n.toDouble(), y.toDouble(), 7.5, t.vurgu, 24)
        ..daire(n.toDouble(), y.toDouble(), 5, t.vurgu)
        ..daire(n.toDouble(), y.toDouble(), 2, 0xffffff, 80);
    case Gorunum.yunuslar:
      final evre = an ~/ 100 * .22;
      for (var i = 0; i < n; i += 2) {
        final a = i * .16 - evre, ust = y - 3 + (sin(a) * 2).round();
        final en = min(2, n - i);
        c
          ..dol(i, ust, en, y + 5 - ust, 0x1b77ab)
          ..dol(i, ust + 3, en, y + 2 - ust, 0x105587)
          ..dol(i, ust, en, 1, sin(a) < -.8 ? 0xe8faff : t.vurgu);
      }
      yunus(c, icinde(44), y - 14 + (sin(evre) * 2).round(), kucukYunus);
    case Gorunum.orumcek:
      const bas = 6;
      if (n > 8) {
        for (var i = 0; i < n - bas; i++) {
          final genis = 2.2 * min(1, (n - bas - i) / 12);
          final dy = (sin(i * .42) * genis).round();
          c
            ..dol(bas + i, y + dy, 1, 1, 0xffffff)
            ..dol(bas + i, y - dy, 1, 1, 0xa9c4dc);
          if (i % 15 == 7) c.dol(bas + i, y - 2, 1, 5, 0xd9e7f5);
        }
        final (ux, uy) = (n.toDouble(), y + .5);
        for (var k = 0; k < 8; k++) {
          final a = k * pi / 4 + .2, r = k.isEven ? 5.5 : 3.6;
          c.cizgi((ux, uy), (ux + r * cos(a), uy + r * sin(a)), 1.3, 0xeef8ff);
        }
        c.daire(ux, uy, 2.3, 0xffffff);
      }
      c.resim(-5, y - 14, 1, kol, const {
        'o': 0x0a0b16,
        'r': 0xff484f,
        'd': 0xb7213c,
        'b': 0x2f7fc4,
        'n': 0x1f5a94,
        's': 0x8d9bb0,
        'w': 0xffffff,
      });
    case Gorunum.winamp:
      c.dol(-2, y - 6, w + 4, 12, 0x0e0d19);
      for (var i = 0; i < w; i += 6) {
        final en = min(4, w - i);
        c.dol(i, y - 4, en, 8, i < n ? t.vurgu : 0x25273a);
        if (i < n) c.dol(i, y + 1, en, 3, karis(t.vurgu, 0, 28));
      }
      final x = icinde(16);
      c
        ..dol(x, y - 8, 16, 16, 0x11121e)
        ..dol(x + 1, y - 7, 13, 13, 0xd0cde1)
        ..dol(x + 2, y - 6, 12, 12, 0x6c6c86);
      for (var i = 0; i < 3; i++) {
        c
          ..dol(x + 4 + i * 3, y - 4, 1, 8, 0x20202e)
          ..dol(x + 5 + i * 3, y - 4, 1, 8, 0xd0cde1);
      }
    case Gorunum.retrowave:
      c.dol(0, y - 3, n, 10, 0x0a0419);
      for (var i = 0; i < n; i += 4) {
        final renk = karis(0x8b3dff, t.vurgu, i * 100 ~/ w);
        c
          ..dol(i, y - 4, min(4, n - i), 1, renk)
          ..dol(i, y + 6, min(4, n - i), 2, renk);
      }
      for (var i = -(an ~/ 25 % 14); i < n; i += 14) {
        final bas = max(0, i);
        c.dol(bas, y + 1, min(i + 7, n) - bas, 1, 0xffd75e);
      }
      final zipla = an ~/ 110 % 4 == 0 ? 1 : 0;
      c.resim(icinde(36), y - 6 - zipla, 1, araba, const {
        'h': 0xb48cff,
        'b': 0x6a32d6,
        'd': 0x3c1a86,
        'w': 0xff8a6b,
        'p': 0xff3fa4,
        'r': 0xff2d55,
        'y': 0xffe9a8,
        'o': 0x59e6ff,
        '#': 0x07030f,
      });
    case Gorunum.piksel:
      c.dol(0, y + 5, w, 4, 0x4a4166);
      for (var i = 6; i < w; i += 18) {
        c.dol(i, y + 6, 2, 2, 0x64598a);
      }
      c
        ..dol(0, y + 5, n, 4, 0x5aa883)
        ..dol(0, y + 5, n, 1, 0x7cc79b);
      for (var i = 0; i < n - 1; i += 4) {
        final yuk = 1 + i ~/ 4 * 5 % 4;
        c.dol(i, y + 5 - yuk, 2, yuk, 0x7cc79b);
      }
      for (var i = 8, k = 0; i < n - 16; i += 22, k++) {
        cicek(c, i, y + 5, min(4 + k * 5 % 5, 1 + (n - 16 - i) ~/ 4), 2, k);
      }
      kedi(c, icinde(22), y - 7, 1, an ~/ 200 % 2 == 0 ? kedi1 : kedi2);
    case Gorunum.gotik:
      double dalga(int i) => y + sin(i * .075) * 2.5;
      for (var i = 0; i < n; i++) {
        final ust = dalga(i).round();
        c
          ..dol(i, ust - 1, 1, 2, 0x4c7a45)
          ..dol(i, ust + 1, 1, 1, 0x24402a);
      }
      for (var i = 9, k = 0; i < n - 6; i += 13, k++) {
        final x = i.toDouble(), sy = dalga(i);
        final yan = k.isEven ? -1 : 1;
        c.cokgen([
          (x - 2.5, sy),
          (x + 2.5, sy),
          (x + 4, sy + 6 * yan),
        ], 0x8d7f63);
        if (k % 3 == 1) {
          c.cokgen([
            (x + 6, sy),
            (x + 7.5, sy - 5 * yan),
            (x + 13, sy - 8 * yan),
            (x + 13.5, sy - 3 * yan),
          ], 0x3d6b3c);
        }
      }
      c.resim(icinde(14), y - 7, 1, gul, {
        'o': 0x2a060c,
        'r': karis(t.vurgu, 0xff3040, 30),
        'h': karis(t.vurgu, 0xffb0a8, 45),
        'd': karis(t.vurgu, 0, 38),
        'g': 0x4c7a45,
      });
    case Gorunum.jdm:
      c.dol(0, y, n, 9, 0x3a4558);
      for (var i = 0; i < n; i += 4) {
        final bas = karis(0x0d111c, t.vurgu, 45);
        c.dol(
          i,
          y - 2,
          min(4, n - i),
          2,
          karis(bas, t.vurgu, i * 100 ~/ max(1, n)),
        );
      }
      for (var i = 0; i < n; i++) {
        final kay = (sin(i * .045) * 1.6).round() ~/ 2;
        c
          ..dol(i, y + 2 + kay, 1, 1, 0x0a0d14)
          ..dol(i, y + 6 + kay, 1, 1, 0x0a0d14);
      }
      final sol = icinde(48);
      for (var i = 0; i < 6; i++) {
        final yas = (an ~/ 100 * .17 + i / 6) % 1;
        final x = sol + 6 - yas * 34;
        if (x > 3) {
          c.daire(
            x,
            y + 4 - yas * 6,
            2.5 + yas * 4,
            0xc4cedb,
            42 - (yas * 36).toInt(),
          );
        }
      }
      spor(
        c,
        sol + 1.0,
        y + 7.0,
        46 / 440,
        t.vurgu,
        egim: .06 + sin(an ~/ 100 * .3) * .025,
        don: an / 40 * .7,
      );
  }
}
