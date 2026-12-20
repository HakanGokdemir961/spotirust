# Spotirust

Windows için Rust ile yazılmış Türkçe Spotify kumandası. Açık Spotify oturumunu küçük bir pencereden yönetebilir, hesabını bağladığında müzik kitaplığına göz atabilirsin. Ses, Spotify uygulamasından veya etkin Spotify Connect cihazından gelir. Spotirust bağımsız ses akışı sağlamaz.

[Windows x64 sürümleri](https://github.com/HakanGokdemir961/spotirust/releases) · [Spotify Developer Dashboard](https://developer.spotify.com/dashboard)

![Spotirust ana ekranı](preview.png)

## Başlangıç

1. Sürümler sayfasından `spotirust.exe` dosyasını indir veya aşağıdaki komutlarla derle.
2. Windows için Spotify masaüstü uygulamasında bir şarkı başlat.
3. Spotirust’ı çalıştır. Alttaki düğmelerle parçayı değiştir veya duraklat. İlerleme çubuğuna tıklayarak parçanın içinde gez.

| Özellik | Yerel mod | Spotify Connect |
| --- | --- | --- |
| Gereksinim | Spotify masaüstü medya oturumu | Kendi Spotify Web API uygulaman ve etkin cihaz |
| Arama | Sonuçlar Spotify’da açılır | Parçalar Spotirust’ta listelenir |
| Beğeniler ve çalma listeleri | Spotify bağlantıları | Sayfalı, salt okunur görünüm |
| Ses düzeyi | Spotify’dan ayarlanır | Destekleyen cihazlarda ses çubuğu |
| Mini oynatıcı | Var | Var |

## Hesap bağlantısı

Yerel mod ek geliştirici ayarı istemez. Uygulama içinde arama ve kitaplık için [Personal erişim koşullarını](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers) kontrol et. Uygulama sahibi için Premium gerekir.

1. [Dashboard](https://developer.spotify.com/dashboard) üzerinden kendi kişisel Web API uygulamanı oluştur.
2. **Redirect URIs** alanına tam olarak `http://127.0.0.1:43821/callback` ekleyip kaydet.
3. Spotirust’ta **Hesap** ekranına yalnızca **Client ID** değerini yapıştır. İstersen `SPOTIFY_CLIENT_ID` ortam değişkenini de kullanabilirsin.
4. **Bağlan** düğmesine bas ve tarayıcıda Spotify izinlerini inceleyip onayla. Spotify’da bir cihaz etkinleştir. Listede bir parçaya tıklamak o cihazda tek parçalık oynatma başlatır.

Giriş [Authorization Code + PKCE](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization-code-pkce-flow) kullanır. Client Secret veya parola girme. Oturum anahtarları ve en fazla 25 parçalık geçmiş yalnızca bellekte tutulur. Hesap bağlantısını kesmek yerel oturumu temizler. Kalıcı izinleri [Spotify hesabından](https://www.spotify.com/account/apps/) kaldırabilirsin.

## Kısayollar

Pencere odaktayken ve metin yazmıyorken kullanılır.

| Tuş | İşlev |
| --- | --- |
| Boşluk | Oynat veya duraklat |
| Sol / Sağ | Önceki / sonraki parça |
| Ctrl + K | Aramayı aç |
| Ctrl + M | Her zaman üstte kalan mini oynatıcıya geç veya geri dön |
| Esc | Mini oynatıcıdan çık veya ana ekrana dön |

## Kaynaktan derleme

Windows x64 üzerinde güncel [Rust MSVC](https://rustup.rs/) ve Visual Studio C++ Build Tools ile Windows SDK gerekir.

```powershell
git clone https://github.com/HakanGokdemir961/spotirust.git
cd spotirust
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\spotirust.exe
```

Yerel medya oturumunu komut göndermeden sınamak için Spotify’da müzik açıkken `cargo test --locked desktop_session_read_only -- --ignored --nocapture` çalıştır. Standart testler gerçek bir hesaba bağlanmadan PKCE, örnek API yanıtları ve pencere çizimini denetler.

## Tasarım ve sınırlar

- Arayüz Win32, GDI ve GDI+ kullanır. Ağ ve yerel medya çağrılarını ayrı iş parçacıkları yürütür.
- Son kapak bellekte yeniden kullanılır. Oynatıcı durumu normalde yerel modda 3, Web API modunda 8 saniyede bir güncellenir. Pencere simge durumundayken yeni periyodik sorgu gönderilmez.
- Yerel mod yalnızca Windows’un erişime açtığı Spotify masaüstü oturumunu arar. Web tarayıcısı oturumlarını denetlemez. Erişim reddedilirse Hesap ekranından Spotify Connect’i deneyebilirsin.
- Listelerde müzik parçaları gösterilir. Podcast bölümleri, erişilemeyen öğeler ve Spotify kimliği olmayan yerel dosyalar atlanır. Liste düzenleme desteklenmez.

Kişisel kullanıma yönelik bağımsız projedir. Spotify ile resmî bir bağlantısı yoktur.
