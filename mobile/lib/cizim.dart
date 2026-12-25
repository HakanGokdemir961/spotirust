/// Masaüstündeki çizim katmanının (`src/draw.rs`) küçük karşılığı. Sahneler
/// aynı komutlarla ve tam sayılı konumlarla çizilir.
library;

import 'dart:math';
import 'dart:ui';

typedef Nokta = (double, double);

class Cizim {
  Cizim(this._c);
  final Canvas _c;
  final _duz = Paint()..isAntiAlias = false;
  final _yumusak = Paint();

  static Color _renk(int c, int yuzde) => Color((255 * yuzde ~/ 100) << 24 | c);

  void dol(int x, int y, int w, int h, int renk, [int yuzde = 100]) {
    if (w <= 0 || h <= 0) return;
    _c.drawRect(
      Rect.fromLTWH(x.toDouble(), y.toDouble(), w.toDouble(), h.toDouble()),
      _duz..color = _renk(renk, yuzde),
    );
  }

  void cokgen(List<Nokta> n, int renk, [int yuzde = 100]) => _c.drawPath(
    Path()..addPolygon([for (final (x, y) in n) Offset(x, y)], true),
    _yumusak..color = _renk(renk, yuzde),
  );

  void daire(double x, double y, double r, int renk, [int yuzde = 100]) =>
      _c.drawCircle(Offset(x, y), r, _yumusak..color = _renk(renk, yuzde));

  void cizgi(Nokta a, Nokta b, double kalin, int renk) => _c.drawLine(
    Offset(a.$1, a.$2),
    Offset(b.$1, b.$2),
    Paint()
      ..color = _renk(renk, 100)
      ..strokeWidth = kalin,
  );

  void yuvarlak(int x, int y, int w, int h, double r, int renk) => _c.drawRRect(
    RRect.fromLTRBR(
      x.toDouble(),
      y.toDouble(),
      (x + w).toDouble(),
      (y + h).toDouble(),
      Radius.circular(r),
    ),
    _yumusak..color = _renk(renk, 100),
  );

  /// Aynı harfin yan yana geldiği yerler tek dikdörtgen olur.
  void resim(
    int x,
    int y,
    int boy,
    List<String> satirlar,
    Map<String, int> renkler,
  ) {
    for (final (dy, satir) in satirlar.indexed) {
      var i = 0;
      while (i < satir.length) {
        var n = i + 1;
        while (n < satir.length && satir[n] == satir[i]) {
          n++;
        }
        final c = renkler[satir[i]];
        if (c != null) {
          dol(x + i * boy, y + dy * boy, (n - i) * boy, boy, c);
        }
        i = n;
      }
    }
  }
}

double sinus(num a) => sin(a);
double kosinus(num a) => cos(a);
