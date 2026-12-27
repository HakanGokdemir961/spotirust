import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import 'ekranlar.dart';
import 'oynatici.dart';
import 'spotify.dart';

/// Android Keystore ile şifrelenmiş saklama.
class GuvenliKasa implements Kasa {
  static const _depo = FlutterSecureStorage();
  @override
  Future<String?> oku(String ad) => _depo.read(key: ad);
  @override
  Future<void> yaz(String ad, String? deger) =>
      _depo.write(key: ad, value: deger);
}

Future<bool> spotifyUygulamasiniAc() async {
  try {
    return await launchUrl(
      Uri.parse('spotify:'),
      mode: LaunchMode.externalApplication,
    );
  } on PlatformException {
    return false;
  }
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  final oynatici = Oynatici(
    Spotify(GuvenliKasa()),
    spotifyAc: spotifyUygulamasiniAc,
  );
  if (WidgetsBinding.instance.lifecycleState == AppLifecycleState.detached) {
    oynatici.gorunurluk(false);
  }
  unawaited(oynatici.basla());
  runApp(Uygulama(oynatici: oynatici));
}

class Uygulama extends StatefulWidget {
  const Uygulama({super.key, required this.oynatici});
  final Oynatici oynatici;
  @override
  State<Uygulama> createState() => _UygulamaState();
}

class _UygulamaState extends State<Uygulama> {
  final _mesaj = GlobalKey<ScaffoldMessengerState>();
  late final AppLifecycleListener _yasam;
  late final StreamSubscription<Mesaj> _abone;

  @override
  void initState() {
    super.initState();
    _yasam = AppLifecycleListener(
      onShow: () => widget.oynatici.gorunurluk(true),
      onHide: () => widget.oynatici.gorunurluk(false),
    );
    _abone = widget.oynatici.mesajlar.listen((m) {
      _mesaj.currentState
        ?..hideCurrentSnackBar()
        ..showSnackBar(
          SnackBar(
            content: Text(m.metin),
            behavior: SnackBarBehavior.floating,
            persist: false,
            action: m.eylem == null
                ? null
                : SnackBarAction(label: m.ad!, onPressed: m.eylem!),
          ),
        );
    });
  }

  @override
  void dispose() {
    _yasam.dispose();
    unawaited(_abone.cancel());
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.oynatici,
    builder: (context, _) {
      final o = widget.oynatici;
      return MaterialApp(
        title: 'Spotirust',
        debugShowCheckedModeBanner: false,
        scaffoldMessengerKey: _mesaj,
        theme: o.tema.veri,
        home: !o.hazir
            ? const Scaffold(body: Center(child: CircularProgressIndicator()))
            : o.bagli
            ? AnaEkran(o)
            : GirisEkrani(o),
      );
    },
  );
}
