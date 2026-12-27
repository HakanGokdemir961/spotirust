# Spotirust: ajan rehberi

Windows için Rust ile yazılmış Türkçe Spotify arayüzü. Win32, GDI ve GDI+ kullanır.
Projede GitHub üzerinden birden fazla kişi ve onların ajanları çalışır. Bu dosya ve `NOTLAR.md` repoda tutulur, herkes aynı bilgiyi görür.

## Ortak dosyalar

- `AGENTS.md`: Kalıcı kurallar. Komutlar, kod haritası ve uyulacak sınırlar burada durur. Bunlardan biri değişirse dosyayı da güncelle.
- `NOTLAR.md`: Değişen çalışma notları. Yapılacaklar, fikirler, bilinen hatalar, alınan kararlar ve özelliklerle ilgili teknik incelemeler burada durur.
- `CHANGELOG.md`: Kullanıcıya yönelik sürüm notları.

`NOTLAR.md` kullanımı:

- İşe başlamadan önce oku. Konu daha önce incelenmiş, karara bağlanmış veya bekletilmiş olabilir. "Pasif", "bekliyor" ve "Yapılmayacak" işlerine kullanıcı istemeden başlama.
- İş bitince ilgili maddeyi `[x]` yap. Yeni hata, fikir veya kararı ilgili başlığa tarihiyle ekle.
- Teknik notlarda **[Kod]**, **[Kaynak]** ve **[Tahmin]** etiketlerini kullan. Notlar eskimiş olabilir, güvenmeden önce koda bak.
- Başkasının notunu silme. Yanlışsa düzelt ve nedenini yaz.
- Not değişikliğini ilgili kodla aynı commit'e koy. Başlamadan önce son değişiklikleri çek.
- İki dosyaya da anahtar, parola, oturum bilgisi veya kişisel veri yazma.

## Komutlar

Windows x64, Rust MSVC, Visual Studio C++ Build Tools ve Windows SDK (`rc.exe`) gerekir.

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\spotirust.exe
```

- Yalnızca arayüz çizimi ve gezinme: `cargo test --locked render_and_navigate_offscreen`
- Gerçek Spotify masaüstü oturumu (müzik açık olmalı): `cargo test --locked desktop_session_read_only -- --ignored --nocapture`

Jam sunucusu (Node gerekir, `jam-sunucu` içinde):

- Yerelde çalıştır: `npx wrangler dev`, sonra dene: `node deneme.mjs ws://127.0.0.1:8787`
- Uygulamayla birlikte: `SPOTIRUST_JAM_SERVER=ws://127.0.0.1:8787` ile `cargo test two_apps_meet -- --ignored`
- Yayın derlemesinde `SPOTIRUST_CLIENT_ID` herkese açık Client ID olmalı. Jam sunucusunun adresi `src/ui/jam.rs` içindedir. `SPOTIRUST_JAM_SERVER` başka bir adres verir, boş bırakılırsa Jam gizlenir.

Android uygulaması (Flutter gerekir, `mobile` içinde):

- Masaüstü tema görsellerini ve çubuklarını yeniden üretmek için kök dizinde `cargo test --locked export_android_radio -- --ignored`. PNG dosyaları Android drawable-nodpi dizinine yazılır.
- `flutter analyze` ve `flutter test`
- `flutter build apk --release --target-platform android-arm,android-arm64 --dart-define=SPOTIRUST_CLIENT_ID=<kimlik>`
- Canlı Jam sunucusuyla: `SPOTIRUST_JAM_DENE=wss://spotirust-jam.spotirust.workers.dev flutter test --plain-name "iki telefon"`
- Ekran görüntüleri: `SPOTIRUST_EKRAN=1 flutter test --update-goldens`, resimler `mobile/build/ekran` içinde.
- APK her sürümde GitHub yayınına `spotirust.apk` adıyla eklenir ve `pubspec.yaml` içindeki sürüm kodu (`+` sonrası) her APK'da artar. Uygulama içi güncelleme buna dayanır.
- `mobile/android/app/libs` içindeki App Remote kitaplığı Spotify'ın [android-sdk](https://github.com/spotify/android-sdk) deposundandır (Apache 2.0).
- İmza anahtarı `mobile/android/spotirust.jks` ve `key.properties` repoya girmez. Kaybolursa kurulu uygulama güncellenemez.

## Kod haritası

| Dosya | Görev |
| --- | --- |
| `src/main.rs` | Ortak türler (`Command`, `Reply`, `View`, `Player`) ve iş parçacığı kurulumu |
| `src/api.rs`, `src/auth.rs` | Spotify Web API ve PKCE girişi |
| `src/vault.rs` | Web API oturumunun DPAPI ile şifrelenmesi |
| `src/local.rs` | Spotify masaüstü medya oturumu |
| `src/soloist.rs`, `src/protocol.rs` | Soloist iş parçacığı ve JSON komutları |
| `src/engine.rs`, `src/install.rs` | Soloist işlemi, anahtarı ve indirilmesi |
| `src/spectrum.rs` | Ses bantlarının ölçülmesi |
| `src/ui.rs`, `src/ui/` | Pencere olayları, yerleşim, mini oynatıcı ve temalar |
| `src/ui/follow.rs` | Soloist'te liste bitince çalacak şarkılar |
| `src/ui/seek.rs` | İlerleme çubuğunu sürükleme |
| `src/ui/lyrics.rs` | Şarkı sözleri ekranı (LRCLIB) |
| `src/ui/jam.rs`, `jam-sunucu/` | Jam istemcisi ve sunucusu |
| `mobile/` | Flutter ile Android uygulaması. Android Auto için OynaticiServisi.kt, radyo kapakları için AracKapagi.kt ve src/ui/radio/android.rs, araç paneli için Radyo.kt ve lib/arac.dart. Kotlin tarafı bildirimi, arka plan bağlantısını ve kurulumu yapar (`lib/yerel.dart`) |
| `src/draw.rs`, `src/theme.rs` | Çizim katmanı ve tema |

Arayüz ayrıntıları `src/ui/README.md` içindedir.

## Uyulacak sınırlar

- Ağ, medya ve WinRT çağrılarını arayüz iş parçacığında yapma.
- Soloist anahtarını `Debug` çıktısına, hata mesajlarına veya günlüklere koyma.
- Web API oturumunu diske düz metin olarak yazma.
- Yerel mod yalnızca Spotify oturumuna erişir. Sistemin varsayılan oynatıcısına geçme.
- Başarısız bir Soloist komutunu başka bir Spotify cihazına yönlendirme.
- Bir denetim eklediğinde hem ana pencereyi hem mini oynatıcıyı kontrol et.

## Metinler

- Arayüz metinleri, README ve sürüm notları Türkçedir.
- Sürüm notları `CHANGELOG.md`, sürüm numarası `Cargo.toml` içindedir.
