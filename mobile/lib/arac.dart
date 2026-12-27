import 'package:material_ui/material_ui.dart';
import 'dart:typed_data';
import 'package:flutter/services.dart';

import 'oynatici.dart';
import 'tema.dart';

double? panelOrani(String en, String boy) {
  final x = int.tryParse(en), y = int.tryParse(boy);
  if (x == null || y == null || x <= 0 || y <= 0) return null;
  final oran = x / y;
  return oran >= 0.5 && oran <= 6 ? oran : null;
}

class AracAyari extends StatefulWidget {
  const AracAyari(this.o, {super.key});
  final Oynatici o;

  @override
  State<AracAyari> createState() => _AracAyariState();
}

class _AracAyariState extends State<AracAyari> {
  late Gorunum tema = widget.o.radyo;
  late final en = TextEditingController(text: widget.o.en == 0 ? '' : widget.o.en.toString());
  late final boy = TextEditingController(text: widget.o.boy == 0 ? '' : widget.o.boy.toString());
  bool kayit = false;
  late final kapaklar = {
    for (final g in Gorunum.values) g: widget.o.yerel.aracKapak(g.name),
  };

  @override
  void dispose() {
    en.dispose();
    boy.dispose();
    super.dispose();
  }

  Widget alan(String ad, TextEditingController denetim) => Expanded(
    child: TextField(
      controller: denetim,
      decoration: InputDecoration(labelText: ad, border: const OutlineInputBorder()),
      inputFormatters: [FilteringTextInputFormatter.digitsOnly, LengthLimitingTextInputFormatter(5)],
      keyboardType: TextInputType.number,
      onChanged: (_) => setState(() {}),
    ),
  );

  Future<void> kaydet() async {
    setState(() => kayit = true);
    try {
      await widget.o.panelSec(tema, int.tryParse(en.text) ?? 0, int.tryParse(boy.text) ?? 0);
      if (mounted) Navigator.pop(context);
    } on Exception {
      if (!mounted) return;
      setState(() => kayit = false);
      ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Ayar kaydedilemedi.')));
    }
  }

  @override
  Widget build(BuildContext context) {
    final otomatik = en.text.isEmpty && boy.text.isEmpty;
    final oran = panelOrani(en.text, boy.text);
    return Scaffold(
      appBar: AppBar(title: const Text('Araç görseli')),
      body: ListView(padding: const EdgeInsets.all(20), children: [
        const Text('Radyo teması', style: TextStyle(fontWeight: FontWeight.bold)),
        const SizedBox(height: 8),
        const Text('Android Auto çalan şarkının albüm kapağını gösterir ve arka planı kendi belirler. Tema, Dinlemeye devam et görselinde ve ayrı radyo widget’ında görünür.'),
        const SizedBox(height: 14),
        GridView.count(
          crossAxisCount: MediaQuery.sizeOf(context).width > 600 ? 4 : 2,
          crossAxisSpacing: 10,
          mainAxisSpacing: 10,
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          children: [
            for (final g in Gorunum.values)
              Semantics(
                label: g.ad,
                selected: tema == g,
                button: true,
                child: GestureDetector(
                  onTap: () => setState(() => tema = g),
                  child: Container(
                    padding: const EdgeInsets.all(3),
                    decoration: BoxDecoration(
                      borderRadius: BorderRadius.circular(14),
                      border: Border.all(color: tema == g ? renk(g.vurgu) : Colors.transparent, width: 3),
                    ),
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(9),
                      child: FutureBuilder<Uint8List?>(
                        future: kapaklar[g],
                        builder: (context, s) => s.data == null
                            ? Center(child: Text(g.ad))
                            : Image.memory(s.data!, fit: BoxFit.cover),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
        const SizedBox(height: 14),
        FilledButton(onPressed: kayit || (!otomatik && oran == null) ? null : kaydet, child: Text('${tema.ad} temasını kaydet')),
        const Divider(height: 36),
        const Text('Radyo widget’ı', style: TextStyle(fontWeight: FontWeight.bold)),
        const Text('En ve boy yalnızca ayrı radyo widget’ını etkiler.'),
        const SizedBox(height: 12),
        Wrap(spacing: 6, children: [
          for (final (x, y) in [(0,0), (4,3), (16,9), (21,9), (600,162)])
            ChoiceChip(
              label: Text(x == 0 ? 'Otomatik' : '$x∶$y'),
              selected: x == 0 ? otomatik : en.text == '$x' && boy.text == '$y',
              onSelected: (_) => setState(() {
                en.text = x == 0 ? '' : '$x';
                boy.text = y == 0 ? '' : '$y';
              }),
            ),
        ]),
        const SizedBox(height: 12),
        Row(children: [alan('En', en), const Text('  ×  '), alan('Boy', boy)]),
        const SizedBox(height: 8),
        Text(otomatik ? 'Panel ayrılan alana sığar.' : oran == null ?
          'İki değer gir. En / boy 0,5 ile 6 arasında olmalı.' :
          'Oran ${oran.toStringAsFixed(2)} ∶ 1 • Düğmelerin sığması için boyut sınırlanabilir.'),
        const SizedBox(height: 22),
        const SizedBox(height: 20),
        FilledButton(onPressed: kayit || (!otomatik && oran == null) ? null : kaydet, child: const Text('Kaydet')),
      ]),
    );
  }
}
