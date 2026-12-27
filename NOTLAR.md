# Notlar

Projenin ortak çalışma notları. Repoda tutulur, nasıl kullanılacağı `AGENTS.md` içinde yazar.

## Yapılacaklar

## Fikirler

24 Aralık 2026'da eklendi. Geliştirme, Arda'nın başlatacağı agent ile yapılacak. Önce aşağıdaki "Geliştirici agent için" bölümünü oku.

### Dinleme

- [ ] Jam yayınlanacak. Arda 25 Aralık 2026'da "yayınla" dedi, sunucu adresi koda varsayılan olarak eklendi (`src/ui/jam.rs` `SERVER`). Artık her derlemede Jam açık, boş `SPOTIRUST_JAM_SERVER` ile gizlenir.
  - 25 Aralık 2026: v0.8.2 ile yayınlandı, Jam artık herkese açık. Canlı sunucu `jam-sunucu/deneme.mjs` ile denendi, Windows'ta iki uygulama canlı sunucuda buluştu (`two_apps_meet`). Kalan: iki gerçek hesapla denemek.
  - 25 Aralık 2026: Sunucu olmadığı için Jam v0.8.0'da gizlendi (`jam::available`). Adres derlemeye eklenince düğme ve kodla katılma kendiliğinden geri gelir, sürüm notuna da o zaman yazılacak.
  - 25 Aralık 2026: Sunucu Cloudflare'de hazır: `wss://spotirust-jam.spotirust.workers.dev`. Kök adres "Spotirust Jam" cevabını verdi, oda bağlantısı canlı sunucuda denenmedi.
  - Yayınlarken: Canlı sunucuyu `jam-sunucu/deneme.mjs` ile dene, iki gerçek hesapla sına, `SPOTIRUST_JAM_SERVER` bu adresle derle, `CHANGELOG.md` dosyasına Jam'i ekle.
- [x] Spotirust'tan Jam başlatma ve Jam'e davet etme. Spotify'ın Jam'i değil, Spotirust'ın kendi özelliği olacak ("Kararlar" bölümüne bak).

### Arama

- [x] Arama alanına yazarken Enter'a basmadan öneriler çıksın.

### Sanatçı sayfası

- [x] Sanatçı sayfasında, sanatçı adının yanında oynat tuşu olsun. (Arda, 24 Aralık 2026)
  - Karıştır açıksa o sanatçının şarkılarını rastgele çalsın.
  - Karıştır kapalıysa en çok dinlenen parçadan başlayıp sırayla çalsın.
  - [Kod] Sayfa başlığı `ui/layout.rs` içinde `View::Album(item) | View::Artist(item)` dalında, albümle ortak. Çalma isteğinin gövdesi `api.rs` içinde `context_uri` ile kuruluyor.
  - Sanatçının popüler şarkıları ucu Şubat 2026'da kaldırıldı ("Çalma listesi altında öneriler" bölümüne bak), sıralama oradan alınamaz.
  - [Tahmin] Sanatçının kendisi (`spotify:artist:…`) bağlam olarak çalınırsa Spotify popüler parçalardan başlayabilir. Bu yolla yapıldı (`play_context`, `play_body`), gerçek hesapta denenmesi gerekiyor.

### Şarkı sözleri

- [x] Ana oynatıcıda şarkı sözleri olsun.
  - 25 Aralık 2026: Yapıldı, `src/ui/lyrics.rs`. Alt çubukta karıştırmanın solundaki mikrofon tuşu açar. Söz yalnızca bu ekran açıkken aranır. Satıra tıklayınca şarkı oraya sarılır.
  - [Kaynak] LRCLIB'in gerçek yanıtları denendi: `/get` süre 1 ile 3600 saniye arasında değilse 400, şarkı yoksa 404 dönüyor. İkisinde de `/search` ile aranıyor. Süresi 3 saniyeden fazla farklı kaydın zamanları kullanılmıyor.
  - Genius söz metni vermediği için yalnızca arama bağlantısı var.
  - 25 Aralık 2026: Gerçek Windows'ta LRCLIB ile denendi, sözler yaklaşık bir saniyede geldi.
  - İstenen (Arda, 25 Aralık 2026): Ana ekranın altındaki oynatıcı çubuğuna bir tuş konsun, basınca şarkı sözleri ekranı açılsın. Sözler şarkının süresiyle senkron ilerlesin.
  - Karar (Arda, 25 Aralık 2026): Spotify kuralları ve API erişimi riski anlatıldı, Arda riski kabul edip yapılmasını istedi. Temalardan sonra yapılacak.
  - Kaynak sırası: önce LRCLIB, orada bulunamazsa veya çalışmazsa yedek olarak Genius.
  - [Tahmin] Genius sözlerinde zaman bilgisi yok, resmî API'si de söz metnini vermiyor, yalnızca şarkı bilgisi ve sayfa bağlantısı veriyor. Yedekte senkron gösterim olmaz. Sayfadan metin kazımak yerine Genius sayfasını açan bağlantı düşünülebilir. Başlamadan önce doğrula.
  - LRCLIB'de zamanlı söz yoksa düz metin senkronsuz gösterilsin, hiç yoksa "Söz bulunamadı" yazsın.
  - Risk: Spotify kuralları başka servisten söz eklemeyi yasaklıyor. Aşağıdaki "Ana oynatıcıda şarkı sözleri" bölümüne bak.

### Çalma listeleri

- [x] Çalma listelerinin altında şarkı önerileri olsun.

### Şarkı indirme

- [ ] Kendi çalma listelerimizden, sanatçılardan ve benzeri yerlerden şarkı indirme seçeneği olsun. (Arda, 25 Aralık 2026) Şimdilik yalnızca not, Arda istemeden başlama.
  - Karar (Arda, 25 Aralık 2026): Şimdilik yapılmayacak.
  - Engel: README ve sürüm notlarına göre Web API tam şarkı dosyası vermiyor. Spotify'ın çevrimdışı indirmesi yalnızca resmî uygulamada yönetiliyor.
  - [Tahmin] Spotify sesini kaydetmek veya korumasını aşmak Spotify kurallarına aykırı olur, hesapları ve API erişimini riske atar. 25 Aralık 2026'da kural sayfası açılamadı, başlamadan önce [Developer Policy](https://developer.spotify.com/policy.md) okunmalı.
  - [Kod] Bilgisayardaki dosyaları çalan ayrı bir bölüm var: `src/ui/offline.rs`, İndirilenler içindeki `Spotirust` klasörünü kullanıyor.
  - [Tahmin] Kurallara uygun seçenekler: listeyi indirmek için Spotify uygulamasına yönlendirmek veya kullanıcının kendi dosyalarını ve indirmeye izin veren kaynakları çalmak.

### Temalar ve ayarlar

- [x] Oynatıcı temalarını eşleştirme tuşu. Ayarlar'da Sistem tuşunun yanına konacak.
- [x] Yunuslar temasında, mini oynatıcıdaki şarkı ekleme (artı) simgesi çirkin duruyor, iyileştirilsin.
- [x] Ana oynatıcının altındaki ilerleme çubuğu temaya göre farklı görünsün. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, `src/ui/radio/progress.rs`. Çizimler süre yazılarına girmez. Müzik çalarken yalnızca çubuk 100 ms'de bir yenilenir.
  - Örümcek: Çubuğun başında Örümcek Adam'ın kolu dursun, şarkı ilerledikçe bileğinden çıkan ağ uzasın.
  - Diğer temaların her birinin kendine özgü çubuğu olsun. Arda aşağıdakileri onayladı (25 Aralık 2026):
    - Yunuslar: Dalga ilerlesin, ucunda yunus yüzsün.
    - Retrowave: Neon yol uzasın, ucunda araba gitsin.
    - Winamp: Eski Winamp'teki gibi bölmeli çubuk ve kare tutamaç.
    - Klasik: Sade kalsın, ucunda parlayan bir nokta olsun.
  - [Kod] Çubuk `src/ui/layout.rs` içinde `Action::Seek` ile çiziliyor, ana tema `self.theme.2`. Tıklayıp sarma aynen çalışmalı, süre yazıları çizimin altında kalmamalı.
  - Mini oynatıcının çubukları ayrı (`src/ui/radio.rs`). Arda ana oynatıcıyı gösterdi, mini için istenmedi.
- [x] Üç yeni tema: yumuşak renkli piksel tema, gotik tema ve JDM araba teması. Üçü de hem ana oynatıcıda hem mini oynatıcıda olsun. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, `src/ui/radio/` altında `pixel.rs`, `gothic.rs` ve `jdm.rs`. Ortak tuşlar ve yazılar `deck.rs` içinde.
  - Gotik'in vurgu rengi `#b3202e` yerine `#d93a48` oldu, koyu zeminde yazılar okunmuyordu.
  - Gerçek Windows'ta çizdirilip bakıldı. Müzik çalarken akıcılığı henüz gözle denenmedi.
  - Arda tasarımı ajana bıraktı. Adlar, renkler ve çizimler aşağıdaki öneridir, yaparken ekranda ayarlanabilir.
  - **Piksel Bahçe** (yumuşak piksel tema)
    - Renkler: arka plan koyu lavanta `#2b2640`, vurgu şeftali pembesi `#f4a6b7`, yazı krem `#fff3e4`, mini ekran nane yeşili `#a8e6cf`.
    - Ana oynatıcı: Pastel gökyüzü, piksel bulutlar, tepeler ve çiçekler. Köşeler yuvarlak yerine basamaklı.
    - Mini oynatıcı: El konsolu görünümü. Ekranında çimende uyuyan bir kedi, müzik çalınca kulağı ve kuyruğu oynar, duraklayınca uyur. Ekolayzır çiçek saplarının boyu olur.
    - İlerleme çubuğu: Çimen uzar, ucunda kedi yürür, geçtiği yerde çiçek açar.
  - **Gotik**
    - Renkler: arka plan siyaha yakın mor `#120e16`, vurgu kan kırmızısı `#b3202e`, yazı kemik beyazı `#e8dfd0`, mini ekran mum sarısı `#e0a84e`.
    - Ana oynatıcı: Sivri kemerli katedral pencereleri, vitray ışığı, dolunay ve ince demir süslemeler.
    - Mini oynatıcı: Kemerli demir çerçeve, ortada gül pencere şeklinde oynat tuşu. Ekolayzır mum alevleri olur, duraklayınca mumlar söner. Arka planda ara sıra yarasa geçer.
    - İlerleme çubuğu: Dikenli gül dalı uzar, ucunda kırmızı gül durur.
  - **JDM** (gece Tokyo otoyolu)
    - Renkler: arka plan gece laciverti `#0d111c`, vurgu yarış turuncusu `#ff6a1a`, yazı buz beyazı `#eef3f8`, mini ekran gösterge camgöbeği `#4fe3d0`.
    - Ana oynatıcı: Yağmurlu gece otoyolu, ıslak asfaltta tabela yansımaları, uzakta şehir ışıkları ve park etmiş, modifiyeli bir 350Z.
    - Mini oynatıcı: Araba göstergesi görünümü. Soldaki devir saati oynat tuşudur, ibresi müziğin gücüyle oynar. Ekolayzır devir ışıkları gibi yeşilden kırmızıya yanar. Duraklayınca ibre rölantiye iner.
    - İlerleme çubuğu: Araba yan yan kayarak (drift) ilerler, arkasında lastik izi ve hafif duman bırakır.
    - Retrowave'deki arabadan farklı dursun: neon gün batımı yok, gerçekçi gece ve gösterge havası var. Marka logosu ve yazısı kullanılmasın.
    - Araba Nissan 350Z olsun. (Arda, 25 Aralık 2026) Uzun kaput, kısa arka, kavisli tavan, dikey kapı kolu ve dikey farlarıyla tanınsın. Hafif modifiyeli: alçak, geniş jantlı, arka kanatlı. Ana oynatıcıda ve ilerleme çubuğunda aynı araba görünsün.
  - [Kod] `src/theme.rs` `MiniTheme` içine üç yeni tür eklenir, mini çizimler `src/ui/radio/` altında ayrı dosya olur. Ayarlar'daki iki tema sekmesi, **Temaları eşle** ve ayarın kaydedilip okunması da kontrol edilmeli.
  - Okunabilirlik önce gelir: şarkı adları süslü veya piksel yazı tipiyle okunmaz hale gelmesin, Türkçe harfler çıksın. Karakterler ve çizimler özgün olsun.
  - Bütün temaları mobile aktarma işi bu üçünü de kapsar.
- [x] Gotik temasındaki vitray pencereler iyileştirilsin. (Arda, 27 Aralık 2026)
  - Sorun: Şapel camı desenleri Paint'te çizilmiş gibi, ucuz duruyor.
  - [Kod] `src/ui/radio/gothic.rs` içinde `window`, `rosette` ve `arch`. Her pencere iki kemer, düz renkli yatay bantlar, ortalarında birer eşkenar dörtgen ve üstte altı yapraklı gülden oluşuyor.
  - [Tahmin] Çözüm yönü: Düz bantlar yerine küçük ve düzensiz cam parçaları, ince kurşun çizgiler, parça içinde ton farkı, arkadan vuran ışık ve taş çerçevede derinlik.
  - 27 Aralık 2026: Yapıldı, Codex çizdi. Arda'nın onayı bekleniyor. Hata ayıklama derlemesinde ana sayfanın tam çizimi yaklaşık 22 ms'den 35 ms'ye çıktı. Kaydırmada takılma görülürse pencereler bir kez çizilip bitmap olarak saklanabilir.
- [x] JDM temasındaki araba, en azından yandan, gerçekten 350Z gibi dursun. (Arda, 27 Aralık 2026)
  - Sorun: Önü basık ve biçimsiz duruyor, 350Z'ye benzemiyor.
  - Arda örnek olarak turuncu bir 350Z'nin tam yandan fotoğrafını verdi. Fotoğraf repoda yok, görünenler:
    - Uzun ama dolgun kaput, ön çamurluğun üstünde belirgin kabarıklık. Burun kısa ve yuvarlak iniyor, sivrilip yere yapışmıyor.
    - Tavan tek bir yay çiziyor, en yüksek yeri kapının üstünde, arkaya doğru kesintisiz alçalıyor.
    - Yan cam arkaya doğru daralıyor. Kapı camının hemen arkasında dikey, metal renkli kapı kolu, onun arkasında küçük üçgen cam var.
    - Arka kısa ve yüksek, çamurluk geniş. Bagajda ayaklı kanat, arka köşede kırmızı stop.
    - Büyük, koyu gri, altı kollu jantlar, ince lastikler, kırmızı fren kaliperleri. Tekerlekler köşelere yakın.
    - Alçak ön ek ve yan etek, gövdeyle aynı turuncu. Ön çamurlukta küçük yuvarlak amblem var, tema kararı gereği marka logosu çizilmesin.
  - [Kod] Araba `src/ui/radio/jdm.rs` içinde `Car::draw` ile çiziliyor. Kaput camdan sonra buruna kadar hızla alçalıyor, basık görüntü oradan geliyor. Jantlar da beş kollu ve açık gri. Manzara ve ilerleme çubuğu (`drift`) aynı çizimi kullanıyor, ikisinde de bakılmalı.
  - 27 Aralık 2026: Yapıldı, Codex fotoğrafa bakarak çizdi. İlerleme çubuğundaki küçük arabada ayrıntılar azaltılıyor. Arda'nın onayı bekleniyor.
- [x] Örümcek temasında, ana oynatıcının ilerleme çubuğundaki Örümcek Adam kolu yeniden çizilsin. (Arda, 27 Aralık 2026)
  - Sorun: Kolun çizimi çok kötü duruyor.
  - [Kod] Kol `src/ui/radio/progress.rs` içinde `ARM`: 28x38 piksellik, düz renkli ve kenarı yumuşatılmamış piksel resim. Çizim çubuğun en fazla 16 piksel üstüne ve 22 piksel altına taşabilir, yer dar.
  - [Tahmin] Çözüm yönü: Ağ atma hareketi (orta ve yüzük parmağı kapalı, diğerleri açık) küçük boyda da okunsun, eldivende ağ çizgileri olsun, ağ bilekten çıksın.
  - 27 Aralık 2026: Yapıldı, Codex çizdi (`spider_arm`, `spider_web`). Arda'nın onayı bekleniyor.
- [ ] Bu üç çizim mobilde hâlâ eski. [Kod] Mobil karşılıkları `mobile/lib/manzaralar.dart` (`_pencere`, araba için `spor`) ve `mobile/lib/ilerleme.dart` (`kol`) içinde. Arda mobili ayrıca söylemedi, masaüstü bitince sorulsun.

### Açılış

- [x] Uygulama açılırken ana sayfada açılsın. (Arda, 24 Aralık 2026)
  - [Kod] Başlangıç görünümü zaten `View::Discover`, yani menüdeki "Ana sayfa" (`View::Home` ise çalan şarkı ekranı). Ama açılışta hesap yoksa (`Reply::NoAccount`) Hesap sayfasına, Soloist eşleşme bekliyorsa (`Mode::Pairing`) Soloist sayfasına geçiliyor. 0.8'de bu iki geçiş kaldırıldı.

### Güncelleme

- [x] Güncelleme kurulduktan hemen sonra uygulama kendini kapatıp yeniden açsın. Kullanıcı tekrar açmakla uğraşmasın.

- [ ] Güncelleme bitince uygulama kendini kapatıp yeniden açsın. Arda 24 Aralık 2026'da 0.7.1'den 0.7.2'ye geçerken uygulamanın kendiliğinden açılmadığını, elle kapatıp açtığını bildirdi.
  - Bu geçişte bekleniyordu: güncellemeyi 0.7.1'in eski güncelleyicisi yaptı, yeniden açma kodu 0.7.2 ile geldi.
  - 0.7.2'den sonraki ilk güncellemede doğrulanmalı. Yazılabilir bir klasörde açılıştaki akış denendi ve çalıştı. **Güncelle** düğmesi ve Arda'nın kullandığı `C:\` gibi izin isteyen konum gerçek güncellemeyle denenmedi.
  - 27 Aralık 2026: v0.8.3 yayınlandı. Yeniden açılma, 0.8.2'den bu sürüme geçerken doğrulanabilir.

### Mobil

- [x] Spotirust'ın mobil sürümü düz Flutter ile yapılsın. FlutterFlow kullanılmayacak. İlk sürüm 0.8 ile yazıldı. (Arda, 24 Aralık 2026)
  - Öneri: Önce Android. İlk sürümde Spotify girişi, çalan şarkı, oynatma tuşları ve listeler.
  - [Kaynak] Soloist Windows, Linux ve Mac için var, belgelerde Android ve iOS sürümü görünmüyor: [indirmeler](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates).
  - [Kaynak] Spotify'ın [Android SDK](https://developer.spotify.com/business/documentation/android)'sı sesi kendisi çalmıyor, telefonda kurulu Spotify uygulamasını yönetiyor. Mobil Spotirust kumanda ve arayüz olur.
  - [Kod] Mevcut arayüz Win32 ve GDI ile yazılı, mobile taşınamaz. Ekranlar ve temalar Flutter'da yeniden yazılır.
  - README'deki hesap sınırı (uygulama sahibi dışında en fazla beş hesap) mobilde de geçerli olur.
  - Kod bu repoda, `mobile` klasöründe. App Remote SDK yerine masaüstündeki gibi Web API kullanıyor.
  - Eksikler: ses düzeyi, liste düzenleme ve şarkı sözleri.
- [x] Şarkı, Spotify uygulamasına geçmeden doğrudan mobil Spotirust'tan başlatılabilsin. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, `mobile/lib/oynatici.dart` `_cihazla` ve `Uzaktan.kt`. Etkin cihaz yoksa Spotify'ın resmî App Remote kitaplığıyla arka planda bağlanılıyor, olmazsa yalnızca Spotify'a "çal" tuşu gönderiliyor. Spotify kendiliğinden ekrana gelmiyor, yalnızca **Spotify'ı aç** düğmesine basılırsa açılıyor.
  - [Kaynak] App Remote için Dashboard'daki uygulamaya **Android** paketi `com.spotirust.mobile` ve imzanın SHA-1 izi `47:8B:F3:93:6B:0F:87:6B:00:CA:00:C1:0D:42:44:EA:AC:24:61:2B` eklenmeli: [başlangıç](https://developer.spotify.com/documentation/android/tutorials/getting-started). Eklenmezse ikinci yola düşer. Gerçek telefonda denenmesi gerekiyor.
  - Spotify hiç kurulu değilken çalma yapılmadı, bilinen resmî yol yok.
  - Sorun: Mobilde şarkı başlatınca Spotify uygulaması açılıyor, Spotify olmadan çalınamıyor.
  - [Kod] Mobil uygulama sesi kendisi çalmıyor, Web API ile bir Spotify cihazına komut gönderiyor (`mobile/lib/spotify.dart` `cal`). Spotify yalnızca etkin veya seçilebilir cihaz bulunamayınca açılıyor: `mobile/lib/oynatici.dart` `_cihazla`, `mobile/lib/main.dart` `spotifyUygulamasiniAc`.
  - İki ayrı hedef var: Spotify kuruluyken ekranın Spotify'a geçmemesi ve Spotify hiç kurulu değilken çalma. İkincisi için sesi telefonda çalacak resmî bir yol gerekir. Yukarıdaki Soloist ve Android SDK notlarına göre şu an bilinen yok, başlamadan önce yeniden araştır.
- [x] Mobil uygulamaya Jam eklenecek. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, `mobile/lib/jam.dart`. Canlı sunucuda iki oynatıcıyla denendi (`SPOTIRUST_JAM_DENE`).
  - [Kod] Masaüstündeki Jam istemcisi `src/ui/jam.rs`, sunucusu `jam-sunucu/`. Mobil istemci aynı sunucuyu ve mesajları kullanmalı ki telefon ve bilgisayar aynı Jam'e katılabilsin.
  - Sunucu hazır, adresi "Dinleme" başlığında. Adres mobil derlemeye de verilmeli, verilmezse Jam masaüstündeki gibi gizli kalmalı.
- [x] Masaüstündeki temaların hepsi mobile aktarılsın. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, üç yeni tema ve temaya özel ilerleme çubukları dahil: `manzaralar.dart`, `ilerleme.dart`, `pikseller.dart`.
  - Mobilde Klasik ve Retrowave var. Eksikler: Yunuslar, Örümcek ve Winamp.
  - [Kod] Masaüstü çizimleri `src/ui/radio.rs`, `src/ui/layout.rs` ve `src/theme.rs` içinde. GDI kodu taşınamaz, temalar Flutter'da yeniden çizilir. Mobil tema seçimi `mobile/lib/ekranlar.dart` içinde.
- [x] Mobilde tema ayarları olsun. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, `tema.dart` ve `tema_parcalari.dart`.
  - Masaüstündeki gibi tema seçimi, renk seçenekleri ve renkleri sıfırlama. Yukarıdaki tema aktarma işiyle birlikte yapılması uygun.
- [x] Mobilde otomatik güncelleme olsun. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, `guncelleme.dart` ve `Kurulum.kt`. Yayında `spotirust.apk` adıyla farklı bir dosya varsa haber verir. Aynı APK birkaç sürümde kalabildiği için dosya özetine de bakılıyor. v0.8.0'da bu özellik olmadığı için ilk geçiş elle kurulmalı.
  - Yeni sürüm çıkınca uygulama haber versin, APK'yı indirip kurulumu başlatsın. Ayarlar'da masaüstündeki gibi açma/kapama olsun.
  - [Tahmin] Android, mağaza dışından kurulan uygulamada "bilinmeyen uygulama yükleme" izni ve genellikle kurulum onayı ister. Masaüstündeki gibi tamamen sessiz olmayabilir.
  - Her APK aynı imza anahtarıyla imzalanmalı ve sürüm kodu artmalı, yoksa güncelleme kurulmaz (`AGENTS.md`, "Android uygulaması").
- [x] Mobildeki mini oynatıcı bildirimlerde olsun. (Arda, 25 Aralık 2026)
  - 25 Aralık 2026: Yapıldı, `OynaticiServisi.kt`. Uygulama son kullanılanlardan atılınca veya on dakika duraklayınca bildirim kapanır.
  - Bildirimden çalan şarkı görülüp oynat/duraklat, önceki ve sonraki kullanılabilsin.
  - [Kod] Uygulama içindeki mini oynatıcı `mobile/lib/ekranlar.dart` `MiniOynatici`. Bildirim izni ve bildirim kodu henüz yok.
  - [Tahmin] Uygulama arka plandayken bildirimin güncel kalması için Android servisi gerekebilir. Spotify'ın kendi medya bildirimi de göründüğü için iki bildirim yan yana çıkabilir.
  - Karar (Arda, 25 Aralık 2026): İkisi de olsun. Uygulama içindeki mini oynatıcı kalacak.

### Pasif

Şimdilik geliştirilmeyecek, kenarda duruyor.

- Mini oynatıcıda anlık şarkı sözleri çıksın.

## Hatalar

- [x] Arama sonuçlarında ve tüm listelerde aşağı kaydırma çok kötü, hiç akışkan değil. Düzeltilmeli.
- [x] Çalma listesi bitince hep aynı önerilen şarkılar çalmaya başlıyor. Hem karışık hem normal çalmada oluyor. Düzeltilmeli. (Arda, 24 Aralık 2026)
  - Arda müziği Soloist'ten çalıyor, hata bu modda görüldü. Connect ve yerel modda olup olmadığı bilinmiyor.
  - Neden: [Kaynak] Soloist listeden sonra kendi otomatik çalmasına geçiyor. Sıradaki bu şarkılar `source: autoplay` ile işaretli: [belge](https://developer.spotify.com/documentation/soloist/reference/websocket-api). Kapatma ayarı bulunamadı.
  - Karar (Arda): Tekrar açıksa liste başa dönsün, kapalıysa farklı öneriler çalsın. `ui/follow.rs` son şarkıda sıraya kendi bulduğu şarkıları ekliyor. Gerçek Soloist ile denenmesi gerekiyor.
- [x] Ana oynatıcıda ilerleme çubuğu tutulup sürüklenirken fareyle birlikte gelmiyor, ancak bırakınca oraya atlıyor. Sürüklerken çubuk da fareyle birlikte ilerlesin. (Arda, 26 Aralık 2026)
  - Neden: [Kod] `Action::Seek` için sürükleme durumu yok. `src/ui.rs` içinde `WM_LBUTTONDOWN` yalnızca disk (`Jog`), saydamlık ve ses çubuğunu yakalıyor. Sarma `WM_LBUTTONUP` ile `click` içinde bir kez yapılıyor. Fare çubuğun dışında bırakılırsa sarma hiç olmuyor.
  - [Tahmin] Çözüm: Ses çubuğundaki gibi (`src/ui/volume.rs`, `volume.drag`) basınca fare yakalansın, sürüklerken çubuk ve soldaki süre yazısı farenin konumunu göstersin. `Command::Seek` yalnızca bırakınca bir kez gönderilsin, yakalama kaybolursa vazgeçilsin.
  - [Kod] Ana çubuk `src/ui/layout.rs` içinde `radio::progress` ile çiziliyor. Mini oynatıcının çubukları da aynı `Action::Seek` yolunu kullanıyor, düzeltirken bütün temalarda onları da kontrol et.
  - 27 Aralık 2026: Yapıldı, `src/ui/seek.rs`. Bıraktıktan sonra en fazla 3 saniye eski konum bildirimleri yok sayılır, çubuk geri zıplamaz. Gerçek hesapla henüz denenmedi.
- [ ] (Düzeltildi, gerçek Soloist ile doğrulanacak) Yeni bir şarkı açılınca sıranın başında önceki günün şarkıları kalıyor. (Arda, 27 Aralık 2026)
  - Görülen: Arda akşam kendi listesini dinleyip bilgisayarı kapattı. Ertesi gün Spotirust'ı açıp aramadan bambaşka bir şarkı başlattı. Sırada önce dünkü listeden 2 şarkı, sonra yeni şarkının türünde şarkılar vardı.
  - Beklenen: Yeni şarkı açılınca eski dinlemeden kalan şarkılar sırada olmasın.
  - [Kod] Spotirust sırayı diske yazmıyor, Soloist'ten (`get_queue`) veya Web API'den (`/me/player/queue`) okuyor. Yeni şarkı başlatmak `Follow` durumunu sıfırlıyor ama Spotify'daki sırayı temizlemiyor.
  - [Tahmin] Neden: `src/ui/follow.rs` liste bitmeye yakınken `Enqueue` ile sıraya 3 şarkı (`AHEAD`) ekliyor. Biri çalıp uygulama kapanınca kalan 2'si Spotify'ın sırasında kalmış olabilir. Bu şarkılar listenin kendisinden değil, benzer önerilerden gelir. Arda listeden olduklarını söyledi, o yüzden önce doğrula: kalan şarkılar `Follow` ile mi eklenmiş, elle mi eklenmiş, yoksa Soloist'in eski listesinden mi kalmış?
  - [Tahmin] Kullandığımız komutlar arasında sırayı temizleyen yok. Soloist ve Web API belgelerinde var mı bak. Yoksa eklenen şarkıların kaydı tutulup yeni bir şey açılınca atlanabilir. Kullanıcının elle eklediği şarkılar silinmemeli.
  - 27 Aralık 2026: `src/ui/follow.rs` artık sıraya bir seferde 1 şarkı ekliyor. Eklenip çalmamış şarkılar `queued.txt` dosyasında tutuluyor, yeni bir şey açılınca sıraları gelirse bir kez atlanıyor.
  - [Kaynak] Soloist ve Web API belgelerinde sırayı temizleyen veya sıradan şarkı silen komut yok: [Soloist](https://developer.spotify.com/documentation/soloist/reference/websocket-api), [Web API](https://developer.spotify.com/documentation/web-api/reference/get-queue).
  - [Tahmin] Kalan şarkıların `Follow` ile eklendiği doğrulanmadı. Soloist'in eski listesinden kaldılarsa bu düzeltme onları kapsamaz. 0.8.3'ten önce sırada kalmış şarkılar da kayıtta olmadığı için atlanmaz.
- [x] Soldaki "Çalma listelerim" bölümüne yalnızca dinlenen listeler de giriyor ve oradan kaldırılamıyor. (Arda, 27 Aralık 2026)
  - İstenen: Solda yalnızca kullanıcının kendi yaptığı veya kaydettiği listeler olsun. Açıp dinlediği başka listeler (örnek: bir house listesi) yalnızca ana sayfadaki "Son dinlediğin listeler" bölümünde görünsün.
  - Neden: [Kod] İki bölüm de `src/ui.rs` içindeki `Shelf.lists` listesini kullanıyor. Bir liste çalınca oraya ekleniyor, `Reply::PlaylistInfo` da son dinlenenleri ekliyor. Yenilemede `recent` içindekiler (son 8 liste) korunuyor. `recent` oturumla birlikte saklandığı için liste uygulama yeniden açılınca da geliyor.
  - [Tahmin] Kaldırılamama nedeni: `DeleteList` listeyi Spotify kitaplığından siliyor ama bu liste zaten kitaplıkta değil. Yerelden silinse bile Spotify'ın dinleme geçmişinden (`Command::Recent`) geri gelebilir.
  - [Tahmin] Çözüm: Kitaplık (`/me/playlists`) ve son dinlenenlerin bilgileri ayrı listelerde tutulsun. "Son dinlediğin listeler" ikisinden de bulabilsin. Soldaki bölüm, Çalma listeleri sayfası ve "Listeye ekle" menüsü yalnızca kitaplığı kullansın.
  - 27 Aralık 2026: Yapıldı. `Shelf.lists` yalnızca kitaplık, `Shelf.heard` kitaplıkta olmayan son dinlenenler. Kitaplığın sonraki sayfalarındaki listeler, o sayfa yüklenince solda çıkar.
  - Kitaplıkta olmayan bir liste açılınca çöp kutusu hâlâ "kitaplığından kaldır" diyor, aslında yalnızca son dinlenenlerden çıkarıyor. Metin değişsin mi, Arda karar verecek.

## Kararlar

- [Kod] 27 Aralık 2026. Panel denemesinde medya oturumunda albüm kapağı korunur. Tema ayrı widget’ın çevresine ve devam et satırına uygulanır. Android Auto için sabit turkuaz vurgu istenir. Dinamik araç arka planı uygulamanın denetiminde değildir.

- [Kod] 27 Aralık 2026. Temalar denemesinde sekiz masaüstü sahnesi ve yüzde 0–100 çubukları Rust çiziminden üretilir. Android Auto kapağındaki konum Spotify durumuna bağlıdır. Sistem çubuğu sarma işlevini korur.

- [Kod] 27 Aralık 2026. Android Auto bağlıyken Yunuslar teması oturumun statik medya görseline ve devam et satırına uygulanıyor. Widget bağlantısı gerekmiyor. Ayrı deneme paketi com.spotirust.mobile.yunuslar.

- [Kod] 26 Aralık 2026. Android Auto medya tarayıcısı ve statik radyo widget’ı ayrı çalışır. Deneme iş akışı farklı paket adı kullanır. Asıl imza olmadan spotirust.apk değiştirilmez.

- **Geliştirme sırası.** (Arda, 25 Aralık 2026) Arda notlardaki işlere başlanmasını istedi. Önce masaüstü temaları (yapıldı), sonra şarkı sözleri (yapıldı), ardından mobil işler. Arda aynı gün Jam için de "yayınla" dedi.
- **Jam, Spotirust üzerinden yapılacak.** (Arda, 24 Aralık 2026) Arda'ya göre Spotify'ın kendi Jam'i zaten düzgün çalışmıyor, ona dayanılmayacak.
  - Arada kendi küçük sunucumuz var: Cloudflare Workers, `jam-sunucu`. Yalnızca şarkı ve konum bilgisini iletir.
  - [Kaynak] Risk: Spotify kuralları tek kaynaktan birçok kişiye yayını yasaklıyor. Herkes kendi hesabından çalıyor ama Spotify'ın buna izin verdiğine dair resmî bir cevap bulunamadı. Arda bunu bilerek onayladı.
  - Jam'e yalnızca Spotirust kullananlar katılacak. Normal Spotify kullananların katılması gerekmiyor.

## Geliştirici agent için

24 Aralık 2026'da v0.7.1 kodu okunarak yazıldı. Kod çalıştırılmadı, ölçüm yapılmadı.
**[Kod]** kodda görüldü, **[Kaynak]** bağlantıdaki sayfada yazıyor, **[Tahmin]** doğrulanmadı.
Satır numaraları kayabilir, fonksiyon adıyla ara. Genel kurallar `AGENTS.md` içinde.

### Arda'nın cevapları (24 Aralık 2026)

1. Jam: Hem Spotirust hem normal Spotify kullananlarla çalışsın. Spotify'ın kendisiyle olmuyorsa Spotirust kullanıcıları kendi arasında başlatabilsin. Ayrı bir iş olarak planlanıyor.
   Güncellendi (24 Aralık 2026): Yalnızca Spotirust kullananlar arasında olacak, "Kararlar" bölümüne bak.
2. Tema tuşu: Ayarlar'ın sağ üstüne. Basınca ana tema ile mini oynatıcı teması aynı olur, başka bir şey değişmez.
3. Güncelleme: Uygulama yeni açılıyorsa güncelleme hemen iner, uygulama kapanıp yeni sürümle açılır. O sırada müzik çalıyorsa sol üstteki ayarlar simgesinde sarı ünlem, Sistem düğmesinin içinde sağda sarı nokta çıkar. Kullanıcı Güncelle'ye basınca güncellenip yeniden açılır.
   Uygulama açık ama müzik çalmıyorken gelen güncelleme sorulmadı. Yorum: o zaman da sarı işaret çıkar.
4. Öncelik: Fark etmez, en kritik olandan başlanır.
5. Şarkı sözleri: Şimdilik bekliyor, geliştirme.
6. Liste önerileri: Mümkünse aynı tür ve benzer sanatçılardan. Mümkün değilse fikir bekleyebilir.

### Kaydırma (hata)

- [Kod] `ui.rs` `WM_MOUSEWHEEL` tekerleğin miktarını atıp yalnızca yönünü (`signum`) kullanıyor. Her olay listeyi 2 satır (112 piksel) zıplatıyor, ızgarada 1 satır. `scroll` piksel değil satır indeksi, ara kare yok.
- [Kod] Touchpad gibi küçük adımlı olay gönderen aygıtlarda her küçük olay da tam zıplama sayılır.
- [Kod] Her olay tüm pencereyi yeniden çiziyor. `Canvas::paint` her seferinde yeni bitmap açıyor, `draw_image` kapakları her karede orijinal boyuttan bicubic ile küçültüyor. `image_url` ise en büyük kapağı seçiyor.
- [Kod] Sayfa boyu 10 (`LIMIT`) ve yeni sayfa ancak listenin sonuna gelince isteniyor. Cevaplar 200 ms'lik zamanlayıcıda işleniyor, yani en az bir bekleme hissedilir.
- [Kod] `rows` içinde 64'ten fazla kapak istenmişse `track_covers` tümüyle sıfırlanıyor, kapaklar yeniden iniyor.
- [Tahmin] Asıl neden satır satır zıplama, ikinci neden kapakların her karede ölçeklenmesi. Önce çizim süresini ölç.
- [Tahmin] Çözüm yönü: piksel tabanlı konum, tekerlek miktarını biriktirme, kısa animasyon, küçültülmüş kapak önbelleği, sayfayı sona gelmeden isteme.
- Dikkat: `scroll`, `scroll_pending`, `capacity` ve `columns` birlikte çalışıyor. Sol kitaplık (`scroll_shelf`) ve sıra paneli ayrı kaydırılıyor. Kısmi satırlar başlığın ve alt çubuğun üstüne taşmamalı, tıklama alanları da kırpılmalı. `continuous_scroll_appends_and_keeps_position` testi var.
- [Kaynak] Aramada `limit` üst sınırı 10, büyütme: [Şubat 2026 değişiklikleri](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide).

### Yazarken arama önerileri

- [Kod] Arama `App::search` içinde, Enter ile (`Action::Submit`) başlıyor. Metin değişimi `ui.rs` `WM_COMMAND` / `EN_CHANGE` olayına geliyor, şu an yalnızca yinele durumunu sıfırlıyor.
- [Kod] Tuzak: sorgu `View::Search(q, kind)` içinde. Görünüm değişince `sync_edit` kutuya metni yeniden yazıp tümünü seçiyor. Her harfte `navigate` çağrılırsa kullanıcının yazdığı silinir. `SetWindowTextW` de yeniden `EN_CHANGE` üretebilir.
- [Kod] Aynı kutu Client ID, Soloist anahtarı ve liste adı için de kullanılıyor. Öneri yalnızca `View::Search` iken çalışmalı, anahtar asla aramaya gitmemeli.
- [Kod] Hesap bağlı değilken `search` Spotify'ı açıyor, yapıştırılan bağlantı da hemen çalıyor. Bunlar yalnızca Enter ile olmalı.
- [Kod] Web istekleri tek iş parçacığında ve 8'lik sırada, 429 gelince tüm istekler bekliyor. Yazma durunca (yaklaşık 300 ms) tek istek at, eski cevapları ele.

### Güncellemeden sonra yeniden açılma

- [Kod] `ui/system.rs`: `Event::Installed` şu an yalnızca "Uygulamayı yeniden aç" diyor. Yeniden başlatma buraya bağlanır.
- [Kod] Sürüm yalnızca açılışta bir kez kontrol ediliyor. Otomatik güncelleme varsayılan olarak kapalı.
- [Kod] Soloist, uygulamaya bağlı bir Job içinde çalışıyor. Uygulama kapanınca Soloist de kapanır ve çalan müzik kesilir.
- Korumalı klasörde güncellemeyi yükseltilmiş ayrı bir süreç (`--update`) yapıyor. Yeni uygulamayı o süreç değil, normal yetkili uygulama başlatmalı. Yoksa uygulama yönetici olarak çalışır.
- [Tahmin] Eski süreç tam kapanmadan yenisi başlarsa Soloist veri klasörü çakışabilir ve `.old` dosyası silinemeyebilir. Exe yolunu güncellemeden önce sakla.
- Başarısız veya reddedilen güncellemede yeniden başlatma. Yeniden açılma döngüsü olmadığını sına.

### Tema eşleştirme tuşu

- [Kod] Sekmeler `ui/layout.rs` `settings` içinde. `Theme` yapısında `.1` mini, `.2` ana tema. Değişiklik `apply_theme` ile yapılıyor.
- [Kod] En dar pencerede (890) Sistem sekmesinin sağında yaklaşık 58 piksel kalıyor. Yazılı düğme sığmaz, simge veya daha dar sekmeler gerekir.
- [Kod] Renkler ortak değil: ilk üç renk ana pencerenin, dördüncü mini ekranın.

### Yunuslar temasında artı simgesi

- [Kod] `ui/radio.rs` `dolphin_radio`, alttaki dört tuşun üçüncüsü. `\u{e710}` yazı tipi simgesi, 21 boyutunda, diğerleri 17.
- [Kod] Aynı tuş eklerken `\u{e712}`, eklenince `\u{e73e}` gösteriyor. Üç durum da uyumlu olmalı.
- Dikkat: `draw.rs` `drawn_icon` içine `\u{e710}` eklersen sol menüdeki, ana oynatıcıdaki ve diğer mini temalardaki artılar da değişir.

### Çalma listesi altında öneriler

- [Kaynak] Spotify'ın öneri ve benzer sanatçı uçları 27 Kasım 2024'ten beri yeni ve geliştirme modundaki uygulamalara kapalı: [duyuru](https://developer.spotify.com/blog/2024-11-27-changes-to-the-web-api). Sanatçının popüler şarkıları ucu da Şubat 2026'da kaldırıldı.
- [Tahmin] Kalan yol: listedeki sanatçılardan birkaçını seçip aramayla veya albümlerinden şarkı bulmak, listede olanları elemek. Bu gerçek Spotify önerisi olmaz, arayüzde öyleymiş gibi sunma.
- [Kod] Görünüm `library` ve `rows` içinde. Liste sayfa sayfa geldiği için bölüm ancak `more` false olunca gösterilmeli. Önerileri `items` içine katma: sayfalama, silme ve sırayla çalma bozulur.
- [Kod] Şarkıyı listeye eklemek için `Command::AddTo` hazır. Sonuçları liste başına sakla, istek sınırını tüketme.

### Ana oynatıcıda şarkı sözleri

- [Kaynak] **Engel:** [Spotify Developer Policy](https://developer.spotify.com/policy.md) III. bölüm 5. madde, başka servislerden gelen içeriğin (şarkı sözleri açıkça sayılıyor) entegre edilmesini yasaklıyor. Uygulamanın API erişimi risk altına girebilir. Arda 25 Aralık 2026'da riski kabul etti.
- [Kaynak] [Soloist WebSocket](https://developer.spotify.com/personal/documentation/soloist/reference/websocket-api) belgelerinde söz bilgisi yok.
- [Kaynak] Teknik olarak olası kaynak [LRCLIB](https://context7.com/tranxuanthang/lrclib/llms.txt): `GET /api/get`, şarkı ve sanatçı adıyla, süre ±2 saniye eşleşiyor, zamanlı LRC metni dönüyor. Sözlerin telif durumu ve kullanım koşulları incelenmedi.
- [Kod] Yer: `ui/layout.rs` `home`. Konum `Player::progress` ile hesaplanıyor. Yerel modda 3, Web API modunda 8 saniyede bir yenilendiği için zamanlama kayabilir. Çalan şarkı adı dışarı gönderilecekse README'deki gizlilik bölümüne yazılmalı.

### Jam

- [Kaynak] Web API'de Jam yok. Spotify çalışanı 7 Nisan 2025'te yakında da gelmeyeceğini yazdı: [forum](https://community.spotify.com/t5/Spotify-for-Developers/Web-API-info-for-Jams/td-p/6235408). Soloist komutlarında da Jam görünmüyor.
- Gerçek Jam başlatma ve davet, bilinen resmî yollarla Spotirust içinden yapılamıyor. Belgelenmemiş özel Spotify uçlarını kullanma.
- [Tahmin] Olası alternatifler: kullanıcıyı Jam için Spotify uygulamasına yönlendirmek veya ortak çalma listesi. İkisi de gerçek Jam değildir. Ayrı iş olarak planlanıyor.

### Yapılmayacak

- Mini oynatıcıda şarkı sözleri **pasif**. Ana oynatıcı için söz eklerken miniye de ekleme.

### Önerilen sıra

[Tahmin] Arda sıra vermezse: kaydırma, arama önerileri, artı simgesi ve tema tuşu, yeniden açılma, liste önerileri. Jam ayrı iş, şarkı sözleri bekliyor.
