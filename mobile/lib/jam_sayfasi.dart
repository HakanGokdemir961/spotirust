import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'jam.dart';
import 'oynatici.dart';
import 'tema.dart';

/// Jam başlatma, koda katılma ve davet.
class JamSayfasi extends StatefulWidget {
  const JamSayfasi(this.o, {super.key});
  final Oynatici o;
  @override
  State<JamSayfasi> createState() => _JamSayfasiState();
}

class _JamSayfasiState extends State<JamSayfasi> {
  final _kod = TextEditingController();

  @override
  void dispose() {
    _kod.dispose();
    super.dispose();
  }

  void _katil() {
    FocusScope.of(context).unfocus();
    widget.o.jam.katil(_kod.text);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.o,
    builder: (context, _) {
      final jam = widget.o.jam;
      final kod = jam.kod;
      final soluk = TextStyle(color: context.r.soluk, height: 1.4);
      return Padding(
        padding: EdgeInsets.fromLTRB(
          24,
          0,
          24,
          20 + MediaQuery.viewInsetsOf(context).bottom,
        ),
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                kod == null ? 'Spotirust Jam' : jam.baslik,
                style: const TextStyle(
                  fontSize: 22,
                  fontWeight: FontWeight.w800,
                ),
              ),
              const SizedBox(height: 6),
              if (kod == null) ...[
                Text(
                  'Arkadaşlarınla aynı anda dinle. Herkesin Spotirust ve kendi '
                  'Premium hesabı olmalı. Bilgisayardan da katılabilirsiniz.',
                  style: soluk,
                ),
                const SizedBox(height: 18),
                FilledButton.icon(
                  onPressed: jam.baslat,
                  icon: const Icon(Icons.group_add),
                  label: const Text('Jam başlat'),
                ),
                const SizedBox(height: 18),
                TextField(
                  controller: _kod,
                  textCapitalization: TextCapitalization.characters,
                  autocorrect: false,
                  textInputAction: TextInputAction.go,
                  onSubmitted: (_) => _katil(),
                  decoration: InputDecoration(
                    labelText: 'Davet kodu',
                    hintText: 'JAM-ABCD-EFGH-JKLM',
                    border: const OutlineInputBorder(),
                    suffixIcon: IconButton(
                      tooltip: 'Kodla katıl',
                      icon: const Icon(Icons.arrow_forward),
                      onPressed: _katil,
                    ),
                  ),
                ),
              ] else ...[
                Text(
                  jam.baslatan
                      ? 'Müziği sen yönetiyorsun. Katılanlar sırana şarkı '
                            'ekleyebilir.'
                      : 'Müziği Jam’i başlatan kişi yönetiyor. Şarkı önermek '
                            'için sıraya ekle.',
                  style: soluk,
                ),
                const SizedBox(height: 18),
                Center(
                  child: SelectableText(
                    kodGoster(kod),
                    style: TextStyle(
                      fontSize: 22,
                      fontWeight: FontWeight.w700,
                      color: context.r.vurgu,
                    ),
                  ),
                ),
                const SizedBox(height: 14),
                FilledButton.icon(
                  onPressed: () {
                    unawaited(
                      Clipboard.setData(ClipboardData(text: kodGoster(kod))),
                    );
                    widget.o.soyle('Davet kodu kopyalandı.');
                  },
                  icon: const Icon(Icons.copy),
                  label: const Text('Davet kodunu kopyala'),
                ),
                const SizedBox(height: 8),
                OutlinedButton(
                  onPressed: jam.ayril,
                  child: Text(jam.baslatan ? 'Jam’i bitir' : 'Jam’den ayrıl'),
                ),
              ],
            ],
          ),
        ),
      );
    },
  );
}
