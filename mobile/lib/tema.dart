/// Oynatıcı temaları ve kullanıcının seçtiği renkler.
library;

import 'package:material_ui/material_ui.dart';

/// Adlar ve ana renkler masaüstündeki `src/theme.rs` ile aynıdır.
enum Gorunum {
  klasik('Klasik', 0x0f1114, 0xb9f56a, 0xf4f6f5),
  yunuslar('Yunuslar', 0x05182e, 0x42e3ff, 0xe2fbff),
  orumcek('Örümcek', 0x191f31, 0xff5266, 0xf0f5ff),
  winamp('Winamp', 0x26263f, 0xacff43, 0xf7efd9),
  retrowave('Retrowave', 0x170d2e, 0xff5cb4, 0xfbeeff),
  piksel('Piksel Bahçe', 0x2b2640, 0xf4a6b7, 0xfff3e4),
  gotik('Gotik', 0x120e16, 0xd93a48, 0xe8dfd0),
  jdm('JDM', 0x0d111c, 0xff6a1a, 0xeef3f8);

  const Gorunum(this.ad, this.zemin, this.vurgu, this.yazi);
  final String ad;
  final int zemin;
  final int vurgu;
  final int yazi;
}

/// [a] ile [b] arasında yüzde [p].
int karis(int a, int b, int p) {
  int k(int s) => ((a >> s & 255) * (100 - p) + (b >> s & 255) * p) ~/ 100 << s;
  return k(16) | k(8) | k(0);
}

bool acikRenk(int c) =>
    (c >> 16) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114 > 145000;

Color renk(int c) => Color(0xff000000 | c);

class Tema {
  const Tema([this.gorunum = Gorunum.klasik, this.secilen = const {}]);
  final Gorunum gorunum;

  /// Arka plan (0), vurgu (1) ve yazı (2) için kullanıcının renkleri.
  final Map<int, int> secilen;

  int get zemin => secilen[0] ?? gorunum.zemin;
  int get vurgu => secilen[1] ?? gorunum.vurgu;
  int get yazi => secilen[2] ?? gorunum.yazi;
  int get _karsi => acikRenk(zemin) ? 0 : 0xffffff;
  int get panel => karis(zemin, _karsi, 6);
  int get yuksek => karis(zemin, _karsi, 11);
  int get soluk => karis(yazi, zemin, 36);
  int get vurguUstu => acikRenk(vurgu) ? 0x0e1012 : 0xffffff;

  Tema sec(Gorunum g) => Tema(g, secilen);
  Tema boya(int i, int c) => Tema(gorunum, {...secilen, i: c});
  Tema get sifirla => Tema(gorunum);

  String get renkMetni => [
    for (var i = 0; i < 3; i++)
      secilen[i]?.toRadixString(16).padLeft(6, '0') ?? '-',
  ].join(' ');

  static Tema oku(String? gorunum, String? renkler) {
    final secilen = <int, int>{};
    for (final (i, s) in (renkler ?? '').split(' ').take(3).indexed) {
      if (RegExp(r'^[0-9a-f]{6}$').hasMatch(s)) {
        secilen[i] = int.parse(s, radix: 16);
      }
    }
    return Tema(
      Gorunum.values.firstWhere(
        (g) => g.name == gorunum,
        orElse: () => Gorunum.klasik,
      ),
      secilen,
    );
  }

  ThemeData get veri {
    final zeminR = renk(zemin), panelR = renk(panel);
    final renkler =
        ColorScheme.fromSeed(
          seedColor: renk(vurgu),
          brightness: acikRenk(zemin) ? Brightness.light : Brightness.dark,
        ).copyWith(
          primary: renk(vurgu),
          onPrimary: renk(vurguUstu),
          surface: zeminR,
          onSurface: renk(yazi),
          onSurfaceVariant: renk(soluk),
          secondaryContainer: renk(karis(zemin, vurgu, 24)),
          onSecondaryContainer: renk(yazi),
        );
    return ThemeData(
      colorScheme: renkler,
      scaffoldBackgroundColor: zeminR,
      navigationBarTheme: NavigationBarThemeData(backgroundColor: panelR),
      appBarTheme: AppBarTheme(
        backgroundColor: zeminR,
        surfaceTintColor: Colors.transparent,
      ),
      bottomSheetTheme: BottomSheetThemeData(backgroundColor: panelR),
      dialogTheme: DialogThemeData(backgroundColor: panelR),
      extensions: [Renkler(this)],
    );
  }
}

/// Temanın renklerine `context.r` ile ulaşılır.
class Renkler extends ThemeExtension<Renkler> {
  const Renkler(this.tema);
  final Tema tema;
  Color get vurgu => renk(tema.vurgu);
  Color get vurguUstu => renk(tema.vurguUstu);
  Color get panel => renk(tema.panel);
  Color get yuksek => renk(tema.yuksek);
  Color get zemin => renk(tema.zemin);
  Color get soluk => renk(tema.soluk);

  @override
  Renkler copyWith() => this;
  @override
  Renkler lerp(Renkler? other, double t) => t < .5 ? this : other ?? this;
}

extension RenkBul on BuildContext {
  Renkler get r => Theme.of(this).extension<Renkler>()!;
}
