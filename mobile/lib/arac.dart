import 'package:material_ui/material_ui.dart';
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
        const Text('Android Auto’da Yunuslar, oynatıcı kapağını değiştirir. Diğer temalarda albüm kapağı görünür. En ve boy yalnızca ayrı radyo widget’ına uygulanır.'),
        const SizedBox(height: 18),
        const Text('En ve boy', style: TextStyle(fontWeight: FontWeight.bold)),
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
        const Text('Panel teması', style: TextStyle(fontWeight: FontWeight.bold)),
        Wrap(spacing: 6, children: [
          for (final g in Gorunum.values)
            ChoiceChip(
              avatar: CircleAvatar(backgroundColor: renk(g.vurgu)),
              label: Text(g.ad),
              selected: tema == g,
              onSelected: (_) => setState(() => tema = g),
            ),
        ]),
        const Text('Yunuslar kapağı sabittir. Android Auto düğmelerin yerleşimini belirler.'),
        const SizedBox(height: 20),
        FilledButton(onPressed: kayit || (!otomatik && oran == null) ? null : kaydet, child: const Text('Kaydet')),
      ]),
    );
  }
}
