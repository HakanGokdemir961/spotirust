import 'dart:math';

import 'package:flutter/widgets.dart';

/// Gün batımı, dağlar ve müzikle birlikte akan yol. Müzik durunca o da durur.
class Retrowave extends StatefulWidget {
  const Retrowave({super.key, required this.akiyor});
  final bool akiyor;
  @override
  State<Retrowave> createState() => _RetrowaveState();
}

class _RetrowaveState extends State<Retrowave>
    with SingleTickerProviderStateMixin {
  late final _saat = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1400),
  );

  @override
  void initState() {
    super.initState();
    _ayarla();
  }

  @override
  void didUpdateWidget(Retrowave eski) {
    super.didUpdateWidget(eski);
    _ayarla();
  }

  void _ayarla() {
    if (widget.akiyor && !_saat.isAnimating) {
      _saat.repeat();
    } else if (!widget.akiyor) {
      _saat.stop();
    }
  }

  @override
  void dispose() {
    _saat.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(painter: _Manzara(_saat), size: Size.infinite),
  );
}

class _Manzara extends CustomPainter {
  _Manzara(this.akis) : super(repaint: akis);
  final Animation<double> akis;

  static const _pembe = Color(0xffff4fa3);
  static const _mor = Color(0xff2a0f4f);

  @override
  void paint(Canvas c, Size s) {
    final ufuk = s.height * .60;
    final gok = Rect.fromLTWH(0, 0, s.width, ufuk);
    c.drawRect(
      gok,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff0c0720), _mor, Color(0xffa02c7d)],
          stops: [0, .55, 1],
        ).createShader(gok),
    );
    final r = Random(7);
    for (var i = 0; i < 50; i++) {
      c.drawCircle(
        Offset(r.nextDouble() * s.width, r.nextDouble() * ufuk * .6),
        .5 + r.nextDouble(),
        Paint()
          ..color = Color.fromRGBO(255, 255, 255, .3 + r.nextDouble() * .5),
      );
    }

    final cap = min(s.width * .3, ufuk * .42);
    final merkez = Offset(s.width / 2, ufuk - cap * .45);
    final gunes = Rect.fromCircle(center: merkez, radius: cap);
    c.saveLayer(gunes, Paint());
    c.drawCircle(
      merkez,
      cap,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xffffd84d), Color(0xffff7a59), _pembe],
        ).createShader(gunes),
    );
    for (var i = 0; i < 6; i++) {
      c.drawRect(
        Rect.fromLTWH(
          gunes.left,
          merkez.dy - cap * .1 + i * cap * .16,
          cap * 2,
          2.0 + i * 1.3,
        ),
        Paint()..blendMode = BlendMode.clear,
      );
    }
    c.restore();

    final dag = Path()..moveTo(0, ufuk);
    const tepe = [
      .05,
      .13,
      .06,
      .17,
      .07,
      .03,
      .02,
      .04,
      .09,
      .16,
      .08,
      .14,
      .04,
    ];
    for (var i = 0; i < tepe.length; i++) {
      dag.lineTo(
        s.width * i / (tepe.length - 1),
        ufuk - s.height * tepe[i] * .8,
      );
    }
    dag
      ..lineTo(s.width, ufuk)
      ..close();
    c.drawPath(dag, Paint()..color = const Color(0xff1a0a36));

    final yer = Rect.fromLTRB(0, ufuk, s.width, s.height);
    c
      ..save()
      ..clipRect(yer)
      ..drawRect(yer, Paint()..color = const Color(0xff12062b));
    final izgara = Paint()
      ..color = _pembe.withValues(alpha: .55)
      ..strokeWidth = 1.2;
    final derin = s.height - ufuk;
    for (var i = -14; i <= 14; i++) {
      c.drawLine(
        Offset(s.width / 2 + i * s.width * .03, ufuk),
        Offset(s.width / 2 + i * s.width * .28, s.height),
        izgara,
      );
    }
    for (var i = 0; i < 12; i++) {
      final z = (i + akis.value) / 12;
      final y = ufuk + derin * z * z;
      c.drawLine(Offset(0, y), Offset(s.width, y), izgara);
    }
    final yol = Path()
      ..moveTo(s.width * .485, ufuk)
      ..lineTo(s.width * .515, ufuk)
      ..lineTo(s.width * .80, s.height)
      ..lineTo(s.width * .20, s.height)
      ..close();
    c.drawPath(yol, Paint()..color = const Color(0xff0a0418));
    final serit = Paint()..color = const Color(0xffffd84d);
    for (var i = 0; i < 8; i++) {
      final a = (i + akis.value) / 8, b = a + .05;
      final ya = ufuk + derin * a * a, yb = ufuk + derin * b * b;
      c.drawPath(
        Path()
          ..moveTo(s.width / 2 - 5 * a, ya)
          ..lineTo(s.width / 2 + 5 * a, ya)
          ..lineTo(s.width / 2 + 5 * b, yb)
          ..lineTo(s.width / 2 - 5 * b, yb)
          ..close(),
        serit,
      );
    }
    c.restore();
    c.drawLine(
      Offset(0, ufuk),
      Offset(s.width, ufuk),
      Paint()
        ..color = _pembe
        ..strokeWidth = 2,
    );
  }

  @override
  bool shouldRepaint(_Manzara eski) => false;
}
