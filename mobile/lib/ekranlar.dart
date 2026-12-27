import 'dart:async';
import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import 'arac.dart';
import 'jam_sayfasi.dart';
import 'manzaralar.dart';
import 'oynatici.dart';
import 'retrowave.dart';
import 'spotify.dart';
import 'tema.dart';
import 'tema_parcalari.dart';

/// Derlemeye eklenen, herkese açık uygulama kimliği.
const hazirKimlik = String.fromEnvironment('SPOTIRUST_CLIENT_ID');

class Kapak extends StatelessWidget {
  const Kapak(this.oge, {super.key, this.boy = 52, this.kose = 8});
  final Oge oge;
  final double boy;
  final double kose;

  @override
  Widget build(BuildContext context) {
    final bos = ColoredBox(
      color: context.r.yuksek,
      child: Icon(
        switch (oge.tur) {
          Tur.sarki => Icons.music_note,
          Tur.sanatci => Icons.person,
          Tur.album => Icons.album,
          Tur.liste => Icons.queue_music,
        },
        color: context.r.soluk,
        size: boy * .45,
      ),
    );
    return ClipRRect(
      borderRadius: BorderRadius.circular(
        oge.tur == Tur.sanatci ? boy / 2 : kose,
      ),
      child: SizedBox.square(
        dimension: boy,
        child: oge.kapak.isEmpty
            ? bos
            : Image.network(
                oge.kapak,
                fit: BoxFit.cover,
                errorBuilder: (_, _, _) => bos,
              ),
      ),
    );
  }
}

class GirisEkrani extends StatefulWidget {
  const GirisEkrani(this.o, {super.key});
  final Oynatici o;
  @override
  State<GirisEkrani> createState() => _GirisEkraniState();
}

class _GirisEkraniState extends State<GirisEkrani> {
  final _kimlik = TextEditingController(text: hazirKimlik);
  bool _ayar = hazirKimlik.isEmpty;

  @override
  void dispose() {
    _kimlik.dispose();
    super.dispose();
  }

  void _giris() => unawaited(
    widget.o.giris(_kimlik.text.trim(), (adres) async {
      if (!await launchUrl(adres, mode: LaunchMode.externalApplication)) {
        throw const Hata('Tarayıcı açılamadı.');
      }
    }),
  );

  @override
  Widget build(BuildContext context) {
    final giriyor = widget.o.giriyor;
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(28),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Icon(Icons.graphic_eq, size: 72, color: context.r.vurgu),
                const SizedBox(height: 16),
                const Text(
                  'Spotirust',
                  textAlign: TextAlign.center,
                  style: TextStyle(fontSize: 34, fontWeight: FontWeight.w800),
                ),
                const SizedBox(height: 10),
                Text(
                  giriyor
                      ? 'Tarayıcıda izinleri onayla, sonra Spotirust’a dön.'
                      : 'Müziği telefonundaki Spotify uygulaması çalar. '
                            'Spotirust onu yönetir. Premium gerekir.',
                  textAlign: TextAlign.center,
                  style: TextStyle(color: context.r.soluk, height: 1.4),
                ),
                const SizedBox(height: 28),
                if (_ayar) ...[
                  TextField(
                    controller: _kimlik,
                    enabled: !giriyor,
                    autocorrect: false,
                    decoration: const InputDecoration(
                      labelText: 'Spotify Client ID',
                      border: OutlineInputBorder(),
                    ),
                  ),
                  const SizedBox(height: 14),
                ],
                FilledButton(
                  onPressed: giriyor ? null : _giris,
                  child: const Padding(
                    padding: EdgeInsets.all(12),
                    child: Text('Spotify ile giriş yap'),
                  ),
                ),
                TextButton.icon(
                  onPressed: giriyor ? null : () => Navigator.of(context).push(
                    MaterialPageRoute<void>(builder: (_) => AracAyari(widget.o)),
                  ),
                  icon: const Icon(Icons.directions_car),
                  label: const Text('Araç görseli'),
                ),
                if (giriyor)
                  TextButton(
                    onPressed: () => unawaited(widget.o.spotify.girisiBirak()),
                    child: const Text('Vazgeç'),
                  )
                else if (!_ayar)
                  TextButton(
                    onPressed: () => setState(() => _ayar = true),
                    child: const Text('Başka bir Client ID kullan'),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class AnaEkran extends StatefulWidget {
  const AnaEkran(this.o, {super.key});
  final Oynatici o;
  @override
  State<AnaEkran> createState() => _AnaEkranState();
}

class _AnaEkranState extends State<AnaEkran> {
  int _sekme = 0;
  final _gezginler = List.generate(4, (_) => GlobalKey<NavigatorState>());

  @override
  Widget build(BuildContext context) {
    final o = widget.o;
    final sayfalar = [
      AnaSayfa(o),
      AramaSayfasi(o),
      KitaplikSayfasi(o),
      AyarSayfasi(o),
    ];
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (bitti, _) async {
        if (bitti) return;
        if (await _gezginler[_sekme].currentState?.maybePop() ?? false) return;
        if (_sekme != 0) {
          setState(() => _sekme = 0);
        } else if (context.mounted) {
          await SystemNavigator.pop();
        }
      },
      child: Scaffold(
        body: IndexedStack(
          index: _sekme,
          children: [
            for (final (i, sayfa) in sayfalar.indexed)
              HeroMode(
                enabled: i == _sekme,
                child: Navigator(
                  key: _gezginler[i],
                  onGenerateRoute: (_) =>
                      MaterialPageRoute<void>(builder: (_) => sayfa),
                ),
              ),
          ],
        ),
        bottomNavigationBar: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            _YeniSurum(o),
            MiniOynatici(o),
            NavigationBar(
              height: 64,
              selectedIndex: _sekme,
              onDestinationSelected: (i) {
                if (i == _sekme) {
                  _gezginler[i].currentState?.popUntil((r) => r.isFirst);
                }
                setState(() => _sekme = i);
              },
              destinations: [
                NavigationDestination(
                  icon: Icon(Icons.home_outlined),
                  selectedIcon: Icon(Icons.home),
                  label: 'Ana sayfa',
                ),
                NavigationDestination(icon: Icon(Icons.search), label: 'Ara'),
                NavigationDestination(
                  icon: Icon(Icons.library_music_outlined),
                  selectedIcon: Icon(Icons.library_music),
                  label: 'Kitaplık',
                ),
                NavigationDestination(
                  icon: Badge(
                    isLabelVisible: o.guncelleme.yeni != null,
                    child: const Icon(Icons.settings_outlined),
                  ),
                  selectedIcon: const Icon(Icons.settings),
                  label: 'Ayarlar',
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Yeni sürüm çıkınca mini oynatıcının üstünde görünür.
class _YeniSurum extends StatelessWidget {
  const _YeniSurum(this.o);
  final Oynatici o;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: o.guncelleme,
    builder: (context, _) {
      final g = o.guncelleme;
      final yeni = g.yeni;
      if (yeni == null || !g.acik) return const SizedBox.shrink();
      return Material(
        color: Theme.of(context).colorScheme.secondaryContainer,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 4, 8, 4),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  g.ilerleme == null
                      ? 'Spotirust ${yeni.ad} çıktı'
                      : 'İndiriliyor… %${(g.ilerleme! * 100).round()}',
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
              ),
              TextButton(
                onPressed: g.ilerleme == null ? g.guncelle : null,
                child: const Text('Güncelle'),
              ),
            ],
          ),
        ),
      );
    },
  );
}

class MiniOynatici extends StatelessWidget {
  const MiniOynatici(this.o, {super.key});
  final Oynatici o;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: o,
    builder: (context, _) {
      final c = o.calan;
      if (c == null) return const SizedBox.shrink();
      return Material(
        color: context.r.yuksek,
        child: InkWell(
          onTap: () => Navigator.of(context, rootNavigator: true).push(
            MaterialPageRoute<void>(
              fullscreenDialog: true,
              builder: (_) => OynaticiEkrani(o),
            ),
          ),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(12, 8, 4, 8),
            child: Row(
              children: [
                Kapak(c.sarki, boy: 44),
                const SizedBox(width: 12),
                Expanded(child: _Basliklar(c.sarki)),
                IconButton(
                  tooltip: c.caliyor ? 'Duraklat' : 'Çal',
                  onPressed: o.calDuraklat,
                  icon: Icon(c.caliyor ? Icons.pause : Icons.play_arrow),
                ),
                IconButton(
                  tooltip: 'Sonraki',
                  onPressed: o.ileri,
                  icon: const Icon(Icons.skip_next),
                ),
              ],
            ),
          ),
        ),
      );
    },
  );
}

class _Basliklar extends StatelessWidget {
  const _Basliklar(this.oge);
  final Oge oge;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    mainAxisSize: MainAxisSize.min,
    children: [
      Text(
        oge.ad,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: const TextStyle(fontWeight: FontWeight.w600),
      ),
      if (oge.alt.isNotEmpty)
        Text(
          oge.alt,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: TextStyle(color: context.r.soluk, fontSize: 13),
        ),
    ],
  );
}

void ogeAc(BuildContext context, Oynatici o, Oge oge, {Oge? icinde}) {
  if (oge.tur == Tur.sarki) {
    if (oge.calinir) {
      unawaited(o.cal(oge, icinde: icinde));
    } else {
      o.soyle('Bu şarkı artık Spotify’da çalınamıyor.');
    }
  } else {
    unawaited(
      Navigator.of(context)
          .push(MaterialPageRoute<void>(builder: (_) => IcerikSayfasi(o, oge))),
    );
  }
}

class OgeSatiri extends StatelessWidget {
  const OgeSatiri(this.o, this.oge, {super.key, this.icinde});
  final Oynatici o;
  final Oge oge;
  final Oge? icinde;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: o,
    builder: (context, _) {
      final caliyor = o.calan?.sarki == oge;
      return Opacity(
        opacity: oge.calinir ? 1 : .45,
        child: ListTile(
          leading: Kapak(oge, boy: 48),
          title: Text(
            oge.ad.isEmpty ? 'Adsız' : oge.ad,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(
              fontWeight: FontWeight.w600,
              color: caliyor ? context.r.vurgu : null,
            ),
          ),
          subtitle: oge.alt.isEmpty
              ? null
              : Text(
                  oge.alt,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(color: context.r.soluk),
                ),
          trailing: oge.tur == Tur.sarki
              ? IconButton(
                  tooltip: 'Sıraya ekle',
                  icon: Icon(Icons.playlist_add, color: context.r.soluk),
                  onPressed: oge.calinir ? () => o.sirayaEkle(oge) : null,
                )
              : Icon(Icons.chevron_right, color: context.r.soluk),
          onTap: () => ogeAc(context, o, oge, icinde: icinde),
        ),
      );
    },
  );
}

/// Aşağı kaydırdıkça devamını yükleyen liste.
class SayfaliListe extends StatefulWidget {
  const SayfaliListe(
    this.o, {
    super.key,
    required this.getir,
    this.icinde,
    this.bas = const [],
  });
  final Oynatici o;
  final Future<Sayfa> Function(int) getir;
  final Oge? icinde;
  final List<Widget> bas;
  @override
  State<SayfaliListe> createState() => _SayfaliListeState();
}

class _SayfaliListeState extends State<SayfaliListe> {
  final _ogeler = <Oge>[];
  int? _sonraki = 0;
  bool _yukleniyor = false;
  String? _hata;
  int _tur = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_yukle());
  }

  Future<void> _yukle() async {
    final bas = _sonraki;
    if (_yukleniyor || bas == null) return;
    final tur = _tur;
    setState(() {
      _yukleniyor = true;
      _hata = null;
    });
    try {
      final s = await widget.getir(bas);
      if (!mounted || tur != _tur) return;
      _ogeler.addAll(s.ogeler);
      _sonraki = s.sonraki;
    } on Hata catch (e) {
      if (!mounted || tur != _tur) return;
      _hata = e.mesaj;
    }
    setState(() => _yukleniyor = false);
    // Boş gelen bir sayfadan sonra kaydırma olmaz.
    if (_hata == null && _ogeler.length < 10 && _sonraki != null) {
      unawaited(_yukle());
    }
  }

  Future<void> _bastan() {
    _tur++;
    _ogeler.clear();
    _sonraki = 0;
    _yukleniyor = false;
    return _yukle();
  }

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollNotification>(
        onNotification: (n) {
          if (n.metrics.extentAfter < 600 && _hata == null) {
            unawaited(_yukle());
          }
          return false;
        },
        child: RefreshIndicator(
          onRefresh: _bastan,
          child: ListView.builder(
            physics: const AlwaysScrollableScrollPhysics(),
            itemCount: widget.bas.length + _ogeler.length + 1,
            itemBuilder: (context, i) {
              if (i < widget.bas.length) return widget.bas[i];
              i -= widget.bas.length;
              if (i < _ogeler.length) {
                return OgeSatiri(widget.o, _ogeler[i], icinde: widget.icinde);
              }
              return Padding(
                padding: const EdgeInsets.all(20),
                child: Center(
                  child: _yukleniyor
                      ? const CircularProgressIndicator()
                      : _hata != null
                      ? Column(
                          children: [
                            Text(_hata!, textAlign: TextAlign.center),
                            TextButton(
                              onPressed: _yukle,
                              child: const Text('Tekrar dene'),
                            ),
                          ],
                        )
                      : _ogeler.isEmpty
                      ? Text(
                          'Gösterilecek sonuç yok.',
                          style: TextStyle(color: context.r.soluk),
                        )
                      : const SizedBox.shrink(),
                ),
              );
            },
          ),
        ),
      );
}

class AnaSayfa extends StatefulWidget {
  const AnaSayfa(this.o, {super.key});
  final Oynatici o;
  @override
  State<AnaSayfa> createState() => _AnaSayfaState();
}

class _AnaSayfaState extends State<AnaSayfa> {
  late Future<(List<Oge>, List<Oge>)> _veri = _oku();

  Future<(List<Oge>, List<Oge>)> _oku() async {
    final s = widget.o.spotify;
    final (son, listeler) = await (s.sonCalinanlar(), s.listeler(0)).wait;
    return (son.take(12).toList(), listeler.ogeler.take(8).toList());
  }

  Future<void> _yenile() async {
    final yeni = _oku();
    setState(() => _veri = yeni);
    try {
      await yeni;
    } on Object {
      // Hata listede gösterilir.
    }
  }

  @override
  Widget build(BuildContext context) {
    final saat = DateTime.now().hour;
    final selam = switch (saat) {
      >= 5 && < 11 => 'Günaydın',
      >= 11 && < 18 => 'İyi günler',
      >= 18 && < 23 => 'İyi akşamlar',
      _ => 'İyi geceler',
    };
    return Scaffold(
      appBar: AppBar(
        title: Text(selam, style: const TextStyle(fontWeight: FontWeight.w800)),
      ),
      body: RefreshIndicator(
        onRefresh: _yenile,
        child: FutureBuilder(
          future: _veri,
          builder: (context, d) {
            if (d.connectionState != ConnectionState.done) {
              return const Center(child: CircularProgressIndicator());
            }
            final (son, listeler) = d.data ?? (<Oge>[], <Oge>[]);
            return ListView(
              physics: const AlwaysScrollableScrollPhysics(),
              children: [
                if (d.hasError)
                  const Padding(
                    padding: EdgeInsets.all(24),
                    child: Text(
                      'Ana sayfa yüklenemedi. Yenilemek için aşağı çek.',
                      textAlign: TextAlign.center,
                    ),
                  ),
                if (listeler.isNotEmpty) ...[
                  const _Bolum('Listelerin'),
                  SizedBox(
                    height: 176,
                    child: ListView.separated(
                      scrollDirection: Axis.horizontal,
                      padding: const EdgeInsets.symmetric(horizontal: 16),
                      itemCount: listeler.length,
                      separatorBuilder: (_, _) => const SizedBox(width: 12),
                      itemBuilder: (context, i) => InkWell(
                        borderRadius: BorderRadius.circular(12),
                        onTap: () => ogeAc(context, widget.o, listeler[i]),
                        child: SizedBox(
                          width: 128,
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Kapak(listeler[i], boy: 128, kose: 12),
                              const SizedBox(height: 8),
                              Text(
                                listeler[i].ad,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: const TextStyle(
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
                if (son.isNotEmpty) ...[
                  const _Bolum('Son dinlediğin şarkılar'),
                  for (final s in son) OgeSatiri(widget.o, s),
                ],
              ],
            );
          },
        ),
      ),
    );
  }
}

class _Bolum extends StatelessWidget {
  const _Bolum(this.ad);
  final String ad;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 18, 16, 10),
    child: Text(
      ad,
      style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w700),
    ),
  );
}

class AramaSayfasi extends StatefulWidget {
  const AramaSayfasi(this.o, {super.key});
  final Oynatici o;
  @override
  State<AramaSayfasi> createState() => _AramaSayfasiState();
}

class _AramaSayfasiState extends State<AramaSayfasi> {
  Timer? _bekle;
  String _metin = '';
  Tur _tur = Tur.sarki;

  @override
  void dispose() {
    _bekle?.cancel();
    super.dispose();
  }

  void _yaz(String s, {bool hemen = false}) {
    _bekle?.cancel();
    _bekle = Timer(Duration(milliseconds: hemen ? 0 : 400), () {
      if (mounted) setState(() => _metin = s.trim());
    });
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: TextField(
        onChanged: _yaz,
        onSubmitted: (s) => _yaz(s, hemen: true),
        textInputAction: TextInputAction.search,
        decoration: InputDecoration(
          hintText: 'Şarkı, sanatçı, albüm veya liste',
          prefixIcon: const Icon(Icons.search),
          filled: true,
          fillColor: context.r.panel,
          isDense: true,
          border: OutlineInputBorder(
            borderRadius: BorderRadius.circular(24),
            borderSide: BorderSide.none,
          ),
        ),
      ),
    ),
    body: Column(
      children: [
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
          child: Row(
            children: [
              for (final (tur, ad) in const [
                (Tur.sarki, 'Şarkılar'),
                (Tur.sanatci, 'Sanatçılar'),
                (Tur.album, 'Albümler'),
                (Tur.liste, 'Listeler'),
              ])
                Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: ChoiceChip(
                    label: Text(ad),
                    selected: _tur == tur,
                    onSelected: (_) => setState(() => _tur = tur),
                  ),
                ),
            ],
          ),
        ),
        Expanded(
          child: _metin.isEmpty
              ? Center(
                  child: Text(
                    'Bugün ne dinlemek istersin?',
                    style: TextStyle(color: context.r.soluk),
                  ),
                )
              : SayfaliListe(
                  widget.o,
                  key: ValueKey((_metin, _tur)),
                  getir: (bas) => widget.o.spotify.ara(_metin, _tur, bas),
                ),
        ),
      ],
    ),
  );
}

class KitaplikSayfasi extends StatelessWidget {
  const KitaplikSayfasi(this.o, {super.key});
  final Oynatici o;
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text(
        'Kitaplık',
        style: TextStyle(fontWeight: FontWeight.w800),
      ),
    ),
    body: SayfaliListe(
      o,
      getir: o.spotify.listeler,
      bas: [
        ListTile(
          leading: Container(
            width: 48,
            height: 48,
            decoration: BoxDecoration(
              color: context.r.vurgu,
              borderRadius: BorderRadius.circular(8),
            ),
            child: Icon(Icons.favorite, color: context.r.vurguUstu),
          ),
          title: const Text(
            'Beğenilenler',
            style: TextStyle(fontWeight: FontWeight.w600),
          ),
          trailing: Icon(Icons.chevron_right, color: context.r.soluk),
          onTap: () => Navigator.of(context).push(
            MaterialPageRoute<void>(
              builder: (_) => Scaffold(
                appBar: AppBar(title: const Text('Beğenilenler')),
                body: SayfaliListe(o, getir: o.spotify.begenilenler),
              ),
            ),
          ),
        ),
      ],
    ),
  );
}

class IcerikSayfasi extends StatelessWidget {
  const IcerikSayfasi(this.o, this.oge, {super.key});
  final Oynatici o;
  final Oge oge;

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(),
    body: SayfaliListe(
      o,
      icinde: oge,
      getir: (bas) => o.spotify.icerik(oge, bas),
      bas: [
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 16),
          child: Column(
            children: [
              Kapak(oge, boy: 180, kose: 14),
              const SizedBox(height: 16),
              Text(
                oge.ad,
                textAlign: TextAlign.center,
                style: const TextStyle(
                  fontSize: 24,
                  fontWeight: FontWeight.w800,
                ),
              ),
              if (oge.alt.isNotEmpty)
                Text(oge.alt, style: TextStyle(color: context.r.soluk)),
              const SizedBox(height: 14),
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  FilledButton.icon(
                    onPressed: () => o.cal(oge),
                    icon: const Icon(Icons.play_arrow),
                    label: const Text('Çal'),
                  ),
                  const SizedBox(width: 12),
                  OutlinedButton.icon(
                    onPressed: () => o.karisikCal(oge),
                    icon: const Icon(Icons.shuffle),
                    label: const Text('Karışık çal'),
                  ),
                ],
              ),
            ],
          ),
        ),
        if (oge.tur == Tur.sanatci) const _Bolum('Albümler ve single’lar'),
      ],
    ),
  );
}

class AyarSayfasi extends StatelessWidget {
  const AyarSayfasi(this.o, {super.key});
  final Oynatici o;
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text(
        'Ayarlar',
        style: TextStyle(fontWeight: FontWeight.w800),
      ),
    ),
    body: ListenableBuilder(
      listenable: o,
      builder: (context, _) => ListView(
        children: [
          _GuncellemeKarti(o),
          ListTile(
            leading: const Icon(Icons.directions_car),
            title: const Text('Araç görseli'),
            subtitle: Text(o.en == 0 ? '${o.radyo.ad} · Otomatik' : '${o.radyo.ad} · ${o.en} × ${o.boy}'),
            onTap: () => Navigator.of(context).push(
              MaterialPageRoute<void>(builder: (_) => AracAyari(o)),
            ),
          ),
          const _Bolum('Tema'),
          TemaSecici(o),
          const _Bolum('Renkler'),
          RenkAyarlari(o),
          const _Bolum('Oynatma'),
          ListTile(
            leading: const Icon(Icons.headphones),
            title: const Text('Arka planda çalma izni'),
            subtitle: const Text(
              'Spotify bir kez izin ister. Sonra şarkılar Spotify’a geçmeden '
              'çalar.',
            ),
            onTap: o.arkaPlanIzni,
          ),
          SwitchListTile(
            secondary: const Icon(Icons.notifications_outlined),
            title: const Text('Bildirimde oynatıcı'),
            subtitle: const Text('Çalan şarkı, önceki, çal ve sonraki tuşları'),
            value: o.bildirimAcik,
            onChanged: o.bildirimSec,
          ),
          if (o.jam.mumkun)
            ListTile(
              leading: const Icon(Icons.group_outlined),
              title: const Text('Jam'),
              subtitle: Text(
                o.jam.acik ? o.jam.baslik : 'Arkadaşlarınla aynı anda dinle',
              ),
              onTap: () => jamAc(context, o),
            ),
          const _Bolum('Hesap'),
          ListTile(
            leading: const Icon(Icons.logout),
            title: const Text('Bağlantıyı kes'),
            subtitle: const Text('Oturum bu telefondan silinir.'),
            onTap: o.cikis,
          ),
          Padding(
            padding: EdgeInsets.all(16),
            child: Text(
              'Müziği Spotify uygulaması çalar. Spotirust Spotify’a bağlı veya '
              'Spotify tarafından onaylanmış bir uygulama değildir.',
              style: TextStyle(color: context.r.soluk, fontSize: 13),
            ),
          ),
        ],
      ),
    ),
  );
}

class _GuncellemeKarti extends StatelessWidget {
  const _GuncellemeKarti(this.o);
  final Oynatici o;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: o.guncelleme,
    builder: (context, _) {
      final g = o.guncelleme;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const _Bolum('Uygulama'),
          ListTile(
            leading: const Icon(Icons.system_update),
            title: Text(
              g.kurulu.isEmpty ? 'Spotirust' : 'Spotirust ${g.kurulu}',
            ),
            subtitle: g.durum.isEmpty ? null : Text(g.durum),
            trailing: g.yeni == null
                ? TextButton(onPressed: g.bak, child: const Text('Kontrol et'))
                : FilledButton(
                    onPressed: g.ilerleme == null ? g.guncelle : null,
                    child: const Text('Güncelle'),
                  ),
          ),
          if (g.ilerleme != null)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: LinearProgressIndicator(value: g.ilerleme),
            ),
          SwitchListTile(
            secondary: const Icon(Icons.autorenew),
            title: const Text('Otomatik güncelleme'),
            subtitle: const Text('Yeni sürüm çıkınca haber verir'),
            value: g.acik,
            onChanged: g.ayarla,
          ),
        ],
      );
    },
  );
}

class OynaticiEkrani extends StatelessWidget {
  const OynaticiEkrani(this.o, {super.key});
  final Oynatici o;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: o,
    builder: (context, _) {
      final c = o.calan;
      final jam = o.jam;
      return Scaffold(
        extendBodyBehindAppBar: true,
        appBar: AppBar(
          backgroundColor: Colors.transparent,
          foregroundColor: Colors.white,
          leading: IconButton(
            tooltip: 'Kapat',
            icon: const Icon(Icons.keyboard_arrow_down, size: 32),
            onPressed: () => Navigator.of(context).pop(),
          ),
          centerTitle: true,
          title: Text(
            jam.acik ? jam.baslik : c?.cihaz ?? '',
            style: const TextStyle(fontSize: 14, color: Colors.white70),
          ),
          actions: [
            if (jam.mumkun)
              IconButton(
                tooltip: 'Jam',
                icon: Icon(jam.acik ? Icons.group : Icons.group_outlined),
                onPressed: () => jamAc(context, o),
              ),
            IconButton(
              tooltip: 'Cihazlar',
              icon: const Icon(Icons.devices),
              onPressed: () => _altSayfa(context, _Cihazlar(o)),
            ),
          ],
        ),
        body: c == null
            ? const Center(child: Text('Şu an çalan bir şarkı yok.'))
            : Column(
                children: [
                  Expanded(child: _KapakAlani(o.tema, c)),
                  SafeArea(
                    top: false,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(24, 0, 24, 12),
                      child: _denetimler(context, c),
                    ),
                  ),
                ],
              ),
      );
    },
  );

  Widget _denetimler(BuildContext context, Calan c) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      const SizedBox(height: 20),
      Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  c.sarki.ad,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 24,
                    fontWeight: FontWeight.w800,
                  ),
                ),
                const SizedBox(height: 4),
                Text(
                  c.sarki.alt,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(color: context.r.soluk, fontSize: 16),
                ),
              ],
            ),
          ),
          IconButton(
            tooltip: 'Beğenilenler’e ekle',
            icon: const Icon(Icons.favorite_border),
            onPressed: () => o.begen(c.sarki),
          ),
        ],
      ),
      const SizedBox(height: 10),
      IlerlemeCubugu(o, c),
      Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          IconButton(
            tooltip: 'Karıştır',
            onPressed: o.karistir,
            icon: Icon(
              Icons.shuffle,
              color: c.karisik ? context.r.vurgu : null,
            ),
          ),
          IconButton(
            tooltip: 'Önceki',
            iconSize: 42,
            onPressed: o.geri,
            icon: const Icon(Icons.skip_previous),
          ),
          IconButton.filled(
            tooltip: c.caliyor ? 'Duraklat' : 'Çal',
            iconSize: 44,
            padding: const EdgeInsets.all(14),
            onPressed: o.calDuraklat,
            icon: Icon(c.caliyor ? Icons.pause : Icons.play_arrow),
          ),
          IconButton(
            tooltip: 'Sonraki',
            iconSize: 42,
            onPressed: o.ileri,
            icon: const Icon(Icons.skip_next),
          ),
          IconButton(
            tooltip: 'Tekrar',
            onPressed: o.tekrarla,
            icon: Icon(
              c.tekrar == Tekrar.track ? Icons.repeat_one : Icons.repeat,
              color: c.tekrar == Tekrar.off ? null : context.r.vurgu,
            ),
          ),
        ],
      ),
      TextButton.icon(
        onPressed: () => _altSayfa(context, _Sira(o)),
        icon: const Icon(Icons.queue_music),
        label: const Text('Sıradaki şarkılar'),
      ),
    ],
  );
}

/// Kapak ve temanın sahnesi. Sahne kapağın altında ekranın iki yanına uzanır.
class _KapakAlani extends StatelessWidget {
  const _KapakAlani(this.tema, this.c);
  final Tema tema;
  final Calan c;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, k) {
      final ust = MediaQuery.paddingOf(context).top + 48;
      final w = k.maxWidth, h = k.maxHeight;
      final klasik = tema.gorunum == Gorunum.klasik;
      final retro = tema.gorunum == Gorunum.retrowave;
      final sahneBoyu = klasik || retro ? 0.0 : (w * .48).clamp(0.0, h * .42);
      final alan = h - ust - sahneBoyu - (klasik ? 20 : 16);
      final boy = (retro ? min(alan * .5, w * .5) : alan).clamp(40.0, w - 48);
      return Stack(
        children: [
          Positioned.fill(
            child: retro
                ? Retrowave(akiyor: c.caliyor)
                : DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [
                          renk(ustRenk(tema)),
                          klasik ? context.r.zemin : renk(ustRenk(tema)),
                        ],
                      ),
                    ),
                  ),
          ),
          if (sahneBoyu > 0)
            Positioned(
              left: 0,
              right: 0,
              bottom: 0,
              height: sahneBoyu,
              child: Sahne(tema, akiyor: c.caliyor),
            ),
          Positioned(
            top: ust + (retro ? 0 : (alan - boy).clamp(0, 999) / 2),
            left: (w - boy) / 2,
            child: DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(16),
                boxShadow: const [
                  BoxShadow(color: Colors.black54, blurRadius: 36),
                ],
              ),
              child: Kapak(
                c.sarki,
                boy: boy,
                // Piksel Bahçe'de köşeler masaüstündeki gibi keskindir.
                kose: tema.gorunum == Gorunum.piksel ? 0 : 16,
              ),
            ),
          ),
        ],
      );
    },
  );
}

void jamAc(BuildContext context, Oynatici o) => unawaited(
  showModalBottomSheet<void>(
    context: context,
    useRootNavigator: true,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => SafeArea(child: JamSayfasi(o)),
  ),
);

void _altSayfa(BuildContext context, Widget icerik) => unawaited(
  showModalBottomSheet<void>(
    context: context,
    showDragHandle: true,
    builder: (_) => SafeArea(child: icerik),
  ),
);

class _Sira extends StatelessWidget {
  _Sira(this.o) : _veri = o.spotify.sira();
  final Oynatici o;
  final Future<List<Oge>> _veri;
  @override
  Widget build(BuildContext context) => _Bekleyen(
    _veri,
    bos: 'Sıra boş.',
    satir: (Oge s) =>
        ListTile(leading: Kapak(s, boy: 44), title: _Basliklar(s)),
  );
}

class _Cihazlar extends StatelessWidget {
  _Cihazlar(this.o) : _veri = o.spotify.cihazlar();
  final Oynatici o;
  final Future<List<Cihaz>> _veri;
  @override
  Widget build(BuildContext context) => _Bekleyen(
    _veri,
    bos: 'Açık cihaz yok. Bir cihazda Spotify’ı aç.',
    satir: (Cihaz c) => ListTile(
      leading: Icon(switch (c.tur) {
        'Smartphone' => Icons.smartphone,
        'Computer' => Icons.computer,
        'Speaker' => Icons.speaker,
        'TV' => Icons.tv,
        _ => Icons.devices_other,
      }, color: c.etkin ? context.r.vurgu : null),
      title: Text(
        c.ad,
        style: TextStyle(color: c.etkin ? context.r.vurgu : null),
      ),
      onTap: () {
        unawaited(o.cihazaGec(c));
        Navigator.of(context).pop();
      },
    ),
  );
}

class _Bekleyen<T> extends StatelessWidget {
  const _Bekleyen(this.veri, {required this.bos, required this.satir});
  final Future<List<T>> veri;
  final String bos;
  final Widget Function(T) satir;
  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: veri,
    builder: (context, d) {
      final liste = d.data;
      if (liste != null && liste.isNotEmpty) {
        return ListView(shrinkWrap: true, children: liste.map(satir).toList());
      }
      return Padding(
        padding: const EdgeInsets.all(32),
        child: Center(
          heightFactor: 1,
          child: d.hasError
              ? Text('${d.error}', textAlign: TextAlign.center)
              : d.connectionState != ConnectionState.done
              ? const CircularProgressIndicator()
              : Text(bos, textAlign: TextAlign.center),
        ),
      );
    },
  );
}
