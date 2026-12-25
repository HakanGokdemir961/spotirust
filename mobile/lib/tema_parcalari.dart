/// Temanın çizildiği parçalar: sahne, ilerleme çubuğu, seçim kartı ve renkler.
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'cizim.dart';
import 'ilerleme.dart';
import 'manzaralar.dart';
import 'oynatici.dart';
import 'retrowave.dart';
import 'spotify.dart';
import 'tema.dart';

String sureYaz(Duration d) =>
    '${d.inMinutes}:${(d.inSeconds % 60).toString().padLeft(2, '0')}';

class _SahneBoya extends CustomPainter {
  const _SahneBoya(this.tema, this.an, this.boy);
  final Tema tema;
  final int an;

  /// Bir sahne pikselinin ekrandaki boyu.
  final double boy;

  @override
  void paint(Canvas canvas, Size s) {
    canvas
      ..clipRect(Offset.zero & s)
      ..scale(boy);
    sahne(
      Cizim(canvas),
      tema,
      (s.width / boy).ceil(),
      (s.height / boy).ceil(),
      an,
    );
  }

  @override
  bool shouldRepaint(_SahneBoya e) =>
      e.an != an || e.tema != tema || e.boy != boy;
}

/// Müzikle birlikte akan sahne. Müzik durunca o da durur.
class Sahne extends StatefulWidget {
  const Sahne(this.tema, {super.key, this.akiyor = false, this.boy = 2});
  final Tema tema;
  final bool akiyor;
  final double boy;
  @override
  State<Sahne> createState() => _SahneState();
}

class _SahneState extends State<Sahne> {
  Timer? _saat;
  int _an = 20000;

  @override
  void initState() {
    super.initState();
    _ayarla();
  }

  @override
  void didUpdateWidget(Sahne eski) {
    super.didUpdateWidget(eski);
    _ayarla();
  }

  void _ayarla() {
    if (!widget.akiyor) {
      _saat?.cancel();
      _saat = null;
    } else {
      // Saniyede on iki kare piksel çizimler için yeterli.
      _saat ??= Timer.periodic(const Duration(milliseconds: 83), (_) {
        if (TickerMode.valuesOf(context).enabled) setState(() => _an += 83);
      });
    }
  }

  @override
  void dispose() {
    _saat?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(
      painter: _SahneBoya(widget.tema, _an, widget.boy),
      size: Size.infinite,
    ),
  );
}

class _CubukBoya extends CustomPainter {
  const _CubukBoya(this.tema, this.oran, this.an);
  final Tema tema;
  final double oran;
  final int an;
  @override
  void paint(Canvas canvas, Size s) =>
      ilerlemeCiz(Cizim(canvas), tema, s.width.round(), 18, oran, an);
  @override
  bool shouldRepaint(_CubukBoya e) =>
      e.oran != oran || e.an != an || e.tema != tema;
}

class IlerlemeCubugu extends StatefulWidget {
  const IlerlemeCubugu(this.o, this.c, {super.key});
  final Oynatici o;
  final Calan c;
  @override
  State<IlerlemeCubugu> createState() => _IlerlemeCubuguState();
}

class _IlerlemeCubuguState extends State<IlerlemeCubugu> {
  Timer? _saat;
  double? _tutulan;

  @override
  void initState() {
    super.initState();
    _saat = Timer.periodic(const Duration(milliseconds: 100), (_) {
      if (widget.c.caliyor && TickerMode.valuesOf(context).enabled) {
        setState(() {});
      }
    });
  }

  @override
  void dispose() {
    _saat?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final sure = widget.c.sarki.sure;
    final son = sure.inMilliseconds.toDouble();
    final simdi = widget.c.simdi().inMilliseconds;
    final an = _tutulan ?? simdi.toDouble();
    return Column(
      children: [
        SizedBox(
          height: 42,
          child: Stack(
            children: [
              Positioned.fill(
                left: 10,
                right: 10,
                child: RepaintBoundary(
                  child: CustomPaint(
                    painter: _CubukBoya(
                      widget.o.tema,
                      son > 0 ? an / son : 0,
                      simdi,
                    ),
                  ),
                ),
              ),
              // Dokunma ve ekran okuyucu için görünmez kaydırıcı.
              Positioned.fill(
                bottom: 6,
                child: SliderTheme(
                  data: const SliderThemeData(
                    trackHeight: 1,
                    activeTrackColor: Colors.transparent,
                    inactiveTrackColor: Colors.transparent,
                    disabledActiveTrackColor: Colors.transparent,
                    disabledInactiveTrackColor: Colors.transparent,
                    thumbColor: Colors.transparent,
                    disabledThumbColor: Colors.transparent,
                    overlayColor: Colors.transparent,
                    overlayShape: RoundSliderOverlayShape(overlayRadius: 10),
                    thumbShape: RoundSliderThumbShape(
                      enabledThumbRadius: 10,
                      elevation: 0,
                      pressedElevation: 0,
                    ),
                  ),
                  child: Slider(
                    padding: EdgeInsets.zero,
                    max: son > 0 ? son : 1,
                    value: an.clamp(0, son > 0 ? son : 1),
                    semanticFormatterCallback: (v) =>
                        sureYaz(Duration(milliseconds: v.round())),
                    onChanged: son <= 0
                        ? null
                        : (v) => setState(() => _tutulan = v),
                    onChangeEnd: (v) {
                      unawaited(
                        widget.o.konumaGit(Duration(milliseconds: v.round())),
                      );
                      setState(() => _tutulan = null);
                    },
                  ),
                ),
              ),
            ],
          ),
        ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 10),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text(sureYaz(Duration(milliseconds: an.round()))),
              Text(sureYaz(sure)),
            ],
          ),
        ),
      ],
    );
  }
}

/// Ayarlar'daki tema kartları.
class TemaSecici extends StatelessWidget {
  const TemaSecici(this.o, {super.key});
  final Oynatici o;

  @override
  Widget build(BuildContext context) => GridView.count(
    crossAxisCount: 2,
    shrinkWrap: true,
    primary: false,
    padding: const EdgeInsets.symmetric(horizontal: 16),
    mainAxisSpacing: 10,
    crossAxisSpacing: 10,
    childAspectRatio: 1.42,
    children: [
      for (final g in Gorunum.values)
        Semantics(
          button: true,
          selected: g == o.tema.gorunum,
          label: g.ad,
          excludeSemantics: true,
          child: Material(
            color: context.r.panel,
            clipBehavior: Clip.antiAlias,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(12),
              side: BorderSide(
                width: 2,
                color: g == o.tema.gorunum ? context.r.vurgu : context.r.yuksek,
              ),
            ),
            child: InkWell(
              onTap: () => o.temaSec(o.tema.sec(g)),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    child: ColoredBox(
                      color: renk(ustRenk(Tema(g))),
                      child: g == Gorunum.retrowave
                          ? const Retrowave(akiyor: false)
                          : Sahne(Tema(g), boy: 1),
                    ),
                  ),
                  Padding(
                    padding: const EdgeInsets.fromLTRB(12, 8, 12, 8),
                    child: Text(
                      g.ad,
                      style: TextStyle(
                        fontWeight: FontWeight.w700,
                        color: g == o.tema.gorunum ? context.r.vurgu : null,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
    ],
  );
}

class RenkAyarlari extends StatelessWidget {
  const RenkAyarlari(this.o, {super.key});
  final Oynatici o;

  @override
  Widget build(BuildContext context) {
    final t = o.tema;
    return Column(
      children: [
        for (final (i, (ad, c)) in [
          ('Arka plan', t.zemin),
          ('Vurgu', t.vurgu),
          ('Yazı', t.yazi),
        ].indexed)
          ListTile(
            leading: Container(
              width: 34,
              height: 34,
              decoration: BoxDecoration(
                color: renk(c),
                shape: BoxShape.circle,
                border: Border.all(color: context.r.soluk, width: 2),
              ),
            ),
            title: Text(ad),
            subtitle: Text(
              '#${c.toRadixString(16).padLeft(6, '0').toUpperCase()}',
              style: TextStyle(color: context.r.soluk),
            ),
            onTap: () async {
              final yeni = await showDialog<int>(
                context: context,
                builder: (_) => _RenkSec(ad, c),
              );
              if (yeni != null) o.temaSec(o.tema.boya(i, yeni));
            },
          ),
        ListTile(
          leading: const SizedBox(width: 34, child: Icon(Icons.restart_alt)),
          title: const Text('Renkleri sıfırla'),
          enabled: t.secilen.isNotEmpty,
          onTap: () => o.temaSec(t.sifirla),
        ),
      ],
    );
  }
}

class _RenkSec extends StatefulWidget {
  const _RenkSec(this.ad, this.ilk);
  final String ad;
  final int ilk;
  @override
  State<_RenkSec> createState() => _RenkSecState();
}

class _RenkSecState extends State<_RenkSec> {
  late var _c = HSVColor.fromColor(renk(widget.ilk));
  late final _kod = TextEditingController(text: _metin);

  int get _sayi => _c.toColor().toARGB32() & 0xffffff;
  String get _metin => _sayi.toRadixString(16).padLeft(6, '0').toUpperCase();

  @override
  void dispose() {
    _kod.dispose();
    super.dispose();
  }

  Widget _cubuk(
    String ad,
    double deger,
    double son,
    List<Color> renkler,
    HSVColor Function(double) yap,
  ) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Text(ad, style: TextStyle(color: context.r.soluk, fontSize: 13)),
      Stack(
        alignment: Alignment.center,
        children: [
          Container(
            height: 12,
            margin: const EdgeInsets.symmetric(horizontal: 10),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(6),
              gradient: LinearGradient(colors: renkler),
            ),
          ),
          SliderTheme(
            data: const SliderThemeData(
              activeTrackColor: Colors.transparent,
              inactiveTrackColor: Colors.transparent,
              thumbColor: Colors.white,
              overlayShape: RoundSliderOverlayShape(overlayRadius: 10),
            ),
            child: Slider(
              padding: EdgeInsets.zero,
              max: son,
              value: deger,
              label: ad,
              onChanged: (v) => setState(() {
                _c = yap(v);
                _kod.text = _metin;
              }),
            ),
          ),
        ],
      ),
    ],
  );

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(widget.ad),
    content: SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            height: 54,
            decoration: BoxDecoration(
              color: _c.toColor(),
              borderRadius: BorderRadius.circular(12),
              border: Border.all(color: context.r.soluk),
            ),
          ),
          const SizedBox(height: 14),
          _cubuk('Renk', _c.hue, 360, [
            for (var h = 0; h <= 360; h += 60)
              HSVColor.fromAHSV(1, h.toDouble(), 1, 1).toColor(),
          ], _c.withHue),
          _cubuk('Canlılık', _c.saturation, 1, [
            _c.withSaturation(0).toColor(),
            _c.withSaturation(1).toColor(),
          ], _c.withSaturation),
          _cubuk('Parlaklık', _c.value, 1, [
            Colors.black,
            _c.withValue(1).toColor(),
          ], _c.withValue),
          TextField(
            controller: _kod,
            maxLength: 6,
            autocorrect: false,
            decoration: const InputDecoration(
              prefixText: '#',
              labelText: 'Renk kodu',
              counterText: '',
            ),
            onChanged: (s) {
              if (RegExp(r'^[0-9a-fA-F]{6}$').hasMatch(s)) {
                setState(
                  () => _c = HSVColor.fromColor(renk(int.parse(s, radix: 16))),
                );
              }
            },
          ),
        ],
      ),
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.pop(context),
        child: const Text('Vazgeç'),
      ),
      FilledButton(
        onPressed: () => Navigator.pop(context, _sayi),
        child: const Text('Kullan'),
      ),
    ],
  );
}
