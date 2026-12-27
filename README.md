# Spotirust

Windows için Rust ile yazılmış Türkçe Spotify arayüzü. Spotify masaüstünü kapatıp sesi resmî Spotify Soloist üzerinden aynı bilgisayardan alabilirsin. Masaüstü kumandası ve Spotify Connect modları da kullanılabilir.

Sol üstteki **Ana sayfa** düğmesi son dinlediğin sanatçıları, şarkıları ve çalma listelerini açar. Her bölümde en fazla sekiz öğe gösterilir. **Şimdi çalıyor** düğmesiyle oynatıcıya dönebilirsin. Soldaki kitaplık açık kalır. Listeye tıklayarak parçalarını görebilir, kapaktaki oynat simgesiyle listeyi başlatabilirsin.

## Çalma listeleri ve yerel müzik

Sol menüdeki **+** ile yeni bir gizli Spotify listesi oluştur. Bir listeyi açıp kalem simgesiyle adını, açıklamasını ve kapağını değiştirebilirsin. Kapak seçici JPG ve PNG dosyalarını ortadan kare kırpar, Spotify için JPEG olarak hazırlar. Spotify hesabın üzerinde değişiklik yapmaya yetkili olmalı. Mevcut listelerin gizliliği korunur. İlk kapak yüklemesinde tarayıcıda `ugc-image-upload` iznini onaylayıp yeniden **Kaydet** düğmesine basman gerekebilir.

**↓ İndirilenler → Dosya ekle** ile bilgisayarından MP3, WAV, FLAC, M4A, AAC ve WMA parçaları seçebilirsin. Destek, Windows'ta kurulu ses codec'lerine bağlıdır. Dosyalar Windows İndirilenler klasörünün altındaki `Spotirust` klasörüne kopyalanır. Aynı adlı dosyalar atlanır. **Klasörü aç** ile her yerel liste için ayrı bir alt klasör oluşturup müziklerini yerleştir ve **Yenile** düğmesine bas. Şarkı adları için `Sanatçı - Parça.mp3` biçimini kullanabilirsin. Çalmak için bir satıra tıkla. **Spotify’a dön** yerel oynatmayı kapatır.

[Spotify Web API](https://developer.spotify.com/documentation/web-api) tam şarkı dosyaları sağlamaz. Spotify Premium indirmelerini [resmî uygulamada](https://support.spotify.com/us/article/listen-offline/) yönetebilirsin. Bir listenin **Spotify’da aç** bağlantısı seni o listeye götürür.

**Ayarlar → Ana oynatıcı teması** ve **Mini oynatıcı teması** sekmelerinden Klasik, Yunuslar, Örümcek, Winamp, Retrowave, Piksel Bahçe, Gotik ve JDM seçeneklerini bağımsız seçebilirsin. Ana penceredeki ilerleme çubuğu da seçtiğin temaya göre değişir. Ana pencere çizimleri video kullanmaz. Her sekmenin kendi renk seçenekleri vardır. Mini oynatıcının teması ve rengi ana pencereyi etkilemez. Sağ üstteki **Temaları eşle** düğmesi, açık sekmedeki temayı diğer oynatıcıya da uygular.

## Arama

Üstteki arama çubuğuna tıkla veya **Ctrl+K** ile bir ad yaz. Sonuçlar sen yazarken gelir, Enter beklemeden arar. **Tümü** sonuçlarını şarkı, sanatçı, albüm veya çalma listesi olarak filtreleyebilirsin. Sanatçıya tıklayarak albümlerini, albüme tıklayarak şarkılarını aç. **Geri** veya Esc ile önceki görünüme dön. Uygulama içindeki katalog ve Spotify geçmişi için Web API erişimi gerekir.

[Windows x64 sürümleri](https://github.com/HakanGokdemir961/spotirust/releases) · [Spotify Developer Dashboard](https://developer.spotify.com/dashboard)

![Spotirust ana ekranı](preview.png)

## Spotify masaüstü kapalıyken dinleme

1. **Kitaplığın** başlığının yanındaki profil simgesine tıkla ve **Soloist → İndir ve kur** düğmesine bas. Uygulama Windows x64 ZIP’ini doğrudan Spotify’dan indirir, içindeki `soloist.exe` dosyasını çıkarır ve seçer. Otomatik indirme başarısız olursa **Resmî sayfa** üzerinden paketi indirip çıkar ve **Dosya seç** ile dosyayı göster.
2. Premium hesabınla [Soloist API anahtarı](https://developer.spotify.com/dashboard/soloist) oluştur. Anahtarı yalnızca Spotirust’ın Soloist alanına yapıştır ve **Kaydet ve başlat** düğmesine bas. Web API Client ID ayrı bir değerdir.
3. Telefon ve bilgisayar aynı yerel ağdayken telefonda Spotify’ı aç. Cihaz listesinden **Spotirust**’ı seç. İlk [eşleştirme](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication) tamamlandığında telefondaki uygulamayı kapatabilirsin.
4. **Ara** alanına bir Spotify parça, albüm, bölüm veya çalma listesi bağlantısı yapıştırıp Enter’a bas. Bağlantıdan çalmak için Web API girişi gerekmez. İsimle arama, beğeniler ve çalma listelerini görüntülemek için **Hesap** bölümünden Web API’yi bağla.

![Soloist kurulum ekranı](soloist.png)

### Otomatik başlatma ve gizlilik

- Spotirust, anahtarı ve seçtiğin dosyanın yoluyla özetini Windows Kimlik Bilgileri Yöneticisi’ne kaydeder. Soloist her açılışta bu dosyayla arka planda çalışır. Spotirust kapandığında başlattığı Soloist işlemi de kapanır. Dosya değiştiğinde tekrar seçmen ve anahtarını girmen gerekir.
- [Soloist komut satırı](https://developer.spotify.com/personal/documentation/soloist/reference/command-line) anahtarı başlangıç parametresi olarak alır. İşlem komut satırını görebilen yazılımlar anahtarı okuyabilir. Bu bilgiyi içeren ekran görüntülerini veya işlem günlüklerini paylaşma.
- [Yerel WebSocket](https://developer.spotify.com/personal/documentation/soloist/reference/websocket-api) yalnızca 127.0.0.1 üzerinde rastgele bir port kullanır. Soloist bu bağlantılarda kimlik doğrulamaz. Bilgisayarındaki diğer işlemler de oynatmayı kontrol edebilir.
- **Durdur ve anahtarı unut** kayıtlı anahtarı kaldırır. Spotify’daki anahtarı iptal etmez. Soloist eşleştirmesi `%LOCALAPPDATA%\Spotirust\Soloist\data` klasöründe korunur. Oynatma önbelleği 256 MB ile sınırlandırılır.
- Spotify’ın [resmî Windows x64 paketi](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates) ayrı indirilir. Spotirust yalnızca `soloist.exe` dosyasını Windows’un `tar.exe` aracıyla açar ve `%LOCALAPPDATA%\Spotirust\Soloist\bin` altında dosya özetine göre ayrı bir dizine koyar. İndirmenin ardından dosya çalıştırılmaz. **Kaydet ve başlat** ile ilk çalıştırma yapılır.
- Spotify sürümün süresinin dolduğunu bildirirse **İndir ve kur** veya **Tekrar indir** ile güncel paketi al ve anahtarını tekrar gir. İndirme hatasında mevcut kurulum korunur.

## Spotify masaüstü ile kullanım

1. Sürümler sayfasından `spotirust.exe` dosyasını indir veya aşağıdaki komutlarla derle.
2. Windows için Spotify masaüstü uygulamasında bir şarkı başlat.
3. Spotirust’ı çalıştır. Alttaki düğmelerle parçayı değiştir veya duraklat. İlerleme çubuğuna tıklayarak parçanın içinde gez.

| Özellik | Yerel mod | Spotify Connect |
| --- | --- | --- |
| Gereksinim | Spotify masaüstü medya oturumu | Spotify Web API erişimi ve etkin cihaz |
| Arama | Sonuçlar Spotify’da açılır | Parçalar Spotirust’ta listelenir |
| Beğeniler ve çalma listeleri | Spotify bağlantıları | Aşağı kaydırdıkça yüklenen sonuçlar |
| Ses düzeyi | Spotify’dan ayarlanır | Destekleyen cihazlarda ses çubuğu |
| Mini oynatıcı | Var | Var |

Arama sonuçlarında ve kitaplığında fare tekerleğiyle aşağı kaydırdıkça yeni sonuçlar listenin sonuna eklenir. Bir çalma listesinin sonunda, listedeki sanatçılara ve onların türüne göre Spotify aramasından seçilen **Önerilen şarkılar** yer alır. Ses çubuğundaki noktayı sürükleyebilir veya çubuğun üzerinde fare tekerleğini kullanabilirsin. Soloist veya Spotify Connect etkinken Spotirust, Windows’ta kullanılabilen oynat/duraklat, durdur, önceki ve sonraki medya tuşlarını arka planda da dinler. Ses tuşları sistem sesini yönetir.

Mini oynatıcıyı taşımak için ekranın düğme ve kaydırıcı olmayan bir yerinden tutup sürükle. Ana pencereye dönmek için oklu genişletme tuşuna bas.

**Ayarlar → Mini oynatıcı teması → Örümcek** seçeneğinde piksel figürü gece şehrinin üzerinde sallanır. Şarkıyı duraklattığında animasyon da durur. Sağdaki ekolayzır müziğin frekanslarını gösterir.

Mini oynatıcıdaki hoparlör simgeli çubuk sesi, hemen altındaki dama desenli çubuk şeffaflığı ayarlar. Alt çubuğu sağa sürükledikçe pencere %80’e kadar şeffaflaşır. Çubuğun üzerinde fare tekerleğini de kullanabilirsin. Şeffaflık ana pencereye uygulanmaz.

**Ayarlar → Mini oynatıcı teması → Retrowave** seçeneğinde palmiyelerin arasındaki araba gün batımına doğru gider, yol şarkıyla birlikte akar. Aynı tema ana pencerede de seçilebilir.

**Piksel Bahçe** mini oynatıcıyı el konsoluna çevirir: yön tuşlarının ortası oynatır, sağı ve solu şarkı değiştirir, üstü karıştırır, altı tekrarı değiştirir. **Gotik** temada ortadaki gül pencere, **JDM** temasında soldaki devir saati oynatma tuşudur.

**Ayarlar → Mini oynatıcı teması → Yunuslar** seçeneğiyle mini oynatıcıyı oto teybi görünümüne alabilirsin. Soldaki düğmenin halkasını tuttuğunda müzik duraklar. Saat yönünde çevirerek ileri, ters yönde çevirerek geri sarabilirsin. Tam tur 12 saniyedir. Halkayı bıraktığında müzik seçtiğin yerden devam eder. Önceden duraklatılmış bir parça duraklatılmış kalır. Merkeze tıklayarak oynatmayı duraklatabilir veya sürdürebilirsin. Plak efekti bilgisayarın varsayılan ses çıkışında üretilir.

**Karıştır** geçerli sırayı karıştırır. **Tekrar** düğmesi sırasıyla listeyi tekrarla, parçayı tekrarla ve kapalı seçeneklerine geçer. Yerel modda bu komutların çalışması Spotify masaüstü oturumunun Windows’a sunduğu denetimlere bağlıdır.

Çalma listesini doğrudan başlatmak için kapağındaki **▶** simgesine tıkla. Kartın geri kalanı listeyi açar. Liste başlığının yanındaki karıştır simgesi seçtiğin listeyi karışık çalar. Liste zaten çalıyorsa karıştırmayı açar veya kapatır.

**Ctrl + M** ile mini radyoyu açabilirsin. Sol kadran oynatır veya duraklatır. Klasik temada **RDM** karıştırır, **RPT** tekrarı değiştirir. Diğer temalarda bu tuşlar simge olarak gösterilir. Ses düzeyini destekleyen cihazlarda kadranın altındaki çubuğu veya fare tekerleğini kullanabilirsin.

Mavi çubuklar bu bilgisayarda Soloist veya Spotify masaüstünün çaldığı sesin frekans dağılımını soldan sağa bastan tize gösterir. Mini oynatıcı açıkken Windows işlem bazlı ses yakalama özelliğiyle 30 bant ölçülür. Mikrofon kullanılmaz ve ses diske kaydedilmez. Ses başka bir cihazdaysa veya Windows ses verisini sunmuyorsa gösterge boş kalır.

**Son dinlediğin listeler** bölümünde son sekiz farklı çalma listesi yer alır. Çalma başladığında liste kitaplığın en üstüne taşınır. **Son şarkılar** düğmesi bu oturumdaki parça geçmişini gösterir. Liste içindeki şarkı adlarının yanında albüm kapakları görünür.

Spotirust en fazla sekiz liste kimliğini şifreli Web API oturumuyla birlikte saklar. Bağlantıyı kestiğinde bu kayıt da silinir. Önceki sürümden gelen bağlantılarda yeni dinlemelerle geçmiş oluşur. Spotify’daki önceki dinlemeleri de almak için hesabını yeniden bağlayıp dinleme geçmişi iznini verebilirsin. Uygulama son 50 parçada Spotify’ın bildirdiği liste bilgilerini kullanır.

## Android

### Android Auto denemesi

Önce park hâlinde telefonda oturum aç ve Spotify’da müzik çal. Android Auto uygulama listesinde sunuluyorsa Spotirust Panel’i seç. Medya ekranı sistem tarafından çizilir. Bağlanınca varsayılan uygulama değişmez. GitHub’dan kurulan paket her araçta görünmeyebilir.

Widget destekleyen sistemlerde Spotirust Radyo paneli ayrıca eklenebilir. **Ayarlar → Araç görseli** altında otomatik boyut, hazır oranlar, özel en ve boy seçilebilir. Bu boyutlar yalnızca paneli etkiler. Yunuslar sabit karedir. Video oynatılmaz.

Giriş ekranındaki veya ayarlardaki **Araç görseli** bölümünde sekiz temadan birini seçip kaydet. Android Auto oynatıcısında şarkının gerçek albüm kapağı görünür. Arka planı ve süre çubuğunu Android Auto yönetir. Tema, Dinlemeye devam et görselinde ve ayrı radyo widget’ında kullanılır.

Deneme paketi `com.spotirust.mobile.panel` ayrı kurulur. Test imzası her derlemede değişebilir. Arka planda Spotify’ı uyandırma izni için aşağıdaki Android paket kaydında deneme paketini ve onun imza parmak izini kullan. Normal APK güncellemesi bu pakete uygulanmaz.

`mobile` klasöründeki uygulama telefondaki Spotify uygulamasını yönetir, sesi kendisi çalmaz. Spotify uygulaması ve Premium gerekir. Arama, kitaplık, sanatçı ve albüm sayfaları, sıra, cihaz seçimi, Jam ve masaüstündeki temaların hepsi vardır. Oturum, Android Keystore ile şifrelenerek yalnızca telefonda saklanır.

Giriş, masaüstündekiyle aynı Client ID ve yönlendirme adresini kullanır. Tarayıcıda izinleri onayladıktan sonra Spotirust'a dön.

**Spotify'a geçmeden çalma:** Spotify kapalıysa Spotirust onu arka planda başlatır. Bunun için bir kez ayar gerekir:

1. [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) içinde uygulamanı aç, **Settings → Edit** bölümünde **Android packages** alanına paket adı `com.spotirust.mobile` ve SHA-1 `47:8B:F3:93:6B:0F:87:6B:00:CA:00:C1:0D:42:44:EA:AC:24:61:2B` değerlerini ekleyip kaydet. APIs/SDKs altında **Android** seçili olsun.
2. Telefonda **Ayarlar → Arka planda çalma izni** seçeneğine bas ve Spotify'ın izin ekranını onayla.

**Bildirim:** Çalan şarkı ve oynatma tuşları bildirimde görünür. Spotify'ın kendi bildirimi de açık kalır.

**Güncelleme:** Yeni sürüm çıkınca uygulama haber verir. **Güncelle** dediğinde APK GitHub'dan iner, doğrulanır ve Android'in kurulum ekranı açılır. İlk seferde Android, Spotirust'a uygulama yükleme izni vermeni ister.

## Hesap bağlantısı

Spotify profil fotoğrafın sol üstte ve **Hesap** sayfasında görünür. Fotoğraf arka planda yüklenir ve yalnızca bellekte tutulur. Spotify bir fotoğraf döndürmezse hesap simgesi görünür.

**Hesap → Spotify ile giriş yap** düğmesine bas. Spotirust, Spotify’ın resmi sayfasını Google Chrome’da, Chrome açılamazsa varsayılan tarayıcıda açar. Spotify hesabınla giriş yapıp izinleri onayladıktan sonra Spotirust’a dön. Tarayıcıdaki Spotify oturumun açıksa yeniden şifre girmen gerekmeyebilir.

[Spotify erişim kurallarına](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers) göre Personal uygulamasının sahibi Premium kullanmalıdır. Sahibi dışında en fazla beş hesap Dashboard’daki **User Management** listesine eklenebilir. Tüm Spotify kullanıcılarına erişim için Business onayı gerekir.

Girişten sonra yalnızca çalan şarkı görünüyorsa **Hesap** ekranını kontrol et. Windows medya oturumu, Spotify kitaplığına erişim olmadan da çalan şarkıyı gösterebilir. Spotify 403 döndürürse uygulama sahibi [User Management](https://developer.spotify.com/personal/documentation/web-api/concepts/user-management) bölümünde dinleyicinin Spotify hesabında kullandığı e-posta adresinin doğru eklendiğini kontrol etmelidir. Ardından **Tekrar dene** ile kitaplığı yeniden yükle.

### Kendi uygulamanı kullanmak istersen

Hazır Client ID içermeyen derlemelerde veya farklı bir uygulamaya bağlanmak için bu adımları izle.

1. [Dashboard](https://developer.spotify.com/dashboard) üzerinden kendi kişisel Web API uygulamanı oluştur.
2. **Redirect URIs** alanına tam olarak `http://127.0.0.1:43821/callback` ekleyip kaydet.
3. Spotirust’ta **Hesap → Bağlantı ayarları** ekranına yalnızca **Client ID** değerini yapıştır. İstersen `SPOTIFY_CLIENT_ID` ortam değişkenini de kullanabilirsin.
4. **Bağlan** düğmesine bas ve tarayıcıda Spotify izinlerini inceleyip onayla. Spotify’da bir cihaz etkinleştir. Listede bir parçaya tıklamak o cihazda tek parçalık oynatma başlatır.

Giriş [Authorization Code + PKCE](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization-code-pkce-flow) kullanır. Client Secret veya parola girme. İlk başarılı bağlantıdan sonra Spotirust, Client ID, yenileme anahtarı ve varsa profil adını bu bilgisayarda geçerli Windows kullanıcısına bağlı olarak DPAPI ile şifreler ve `%LOCALAPPDATA%\Spotirust\spotify-session.bin` dosyasına kaydeder. Erişim anahtarı ve en fazla 25 parçalık geçmiş yalnızca bellekte tutulur. Soloist kullanırken Spotirust'ın sıraya kendi eklediği ve henüz çalmamış şarkıların bağlantıları (en fazla 10 şarkı, 7 gün) `%LOCALAPPDATA%\Spotirust\queued.txt` dosyasında durur. Yeni bir şey açınca bu eski şarkıları atlamak için kullanılır.

Sonraki açılışlarda uygulama kayıtlı hesabı otomatik bağlar. İnternet yoksa kayıt korunur ve bağlantı 30 saniyede bir yeniden denenir. Spotify izni sona erdiğinde veya iptal edildiğinde tekrar giriş gerekir. Paylaşılan Windows oturumlarında uygulamayı açan diğer kişiler kayıtlı hesabı kullanabilir. Hesabı değiştirmek veya kaydı silmek için **Hesap → Bağlantıyı kes** seçeneğini kullan. Soloist ayrı yönetilir. Kalıcı izinleri [Spotify hesabından](https://www.spotify.com/account/apps/) kaldırabilirsin.

Dağıtım için derleme sırasında `SPOTIRUST_CLIENT_ID` ortam değişkenine uygulamanın herkese açık Client ID değerini ver. Çalışırken önce `SPOTIFY_CLIENT_ID`, sonra son başarılı bağlantının uygulama kimliği, en son derlemeye eklenen kimlik kullanılır. Çıkıştan sonra `%LOCALAPPDATA%\Spotirust\spotify-session.client` içinde yalnızca herkese açık uygulama kimliği kalır.

Ana oynatıcının sol altındaki şarkı adına tıklayarak albümü, sanatçı adına tıklayarak sanatçı sayfasını açabilirsin. Birden fazla sanatçı varsa her ad ayrı çalışır. Kapak görseli **Şimdi çalıyor** ekranını açar.

## Oynatma sırası

Şarkı satırında veya ana sayfadaki şarkı kartında çizgili **+** simgesine basarak parçayı Spotify sırasına ekle. Alttaki **Sıra** düğmesi yaklaşan parçaları gösterir. Panelin üzerinde fare tekerleğiyle gezebilir, Esc ile kapatabilirsin. Mini oynatıcının içerik alanı %100 ölçekte 600 × 162 pikseldir. Windows ölçeği değiştiğinde 100:27 oranı korunur. Pencere elle boyutlandırılamaz. Üst satırda **SIRADA** yazısının yanında bir sonraki parçanın adı görünür.

Sıra özelliği Soloist veya Spotify Connect ile çalışır. Windows medya oturumu tek başına Spotify sırasına erişemez.

Soloist'te bir çalma listesi, albüm veya sanatçı bitince Spotirust, çalan sanatçılara ve türlere göre aramayla bulduğu farklı şarkıları sıraya ekler. Bunlar Spotify'ın kendi önerileri değildir ve Web API bağlantısı gerektirir. **Tekrar** açıksa liste başa döner. Bağlantı yoksa veya şarkı bulunamazsa Spotify'ın otomatik çalması devam eder.

### Şarkı sözleri

Alt çubukta **Karıştır**'ın solundaki mikrofon tuşu çalan şarkının sözlerini açar. Zamanlı sözler müziği izler. Tekerlekle başka bir yere bakarsan birkaç saniye sonra çalan satıra döner. Bir satıra tıklayınca şarkı oraya sarılır.

- Sözler [LRCLIB](https://lrclib.net) üzerinden gelir. Bu ekran açıkken şarkının adı, sanatçısı, albümü ve süresi LRCLIB'e gönderilir. Ekran kapalıyken hiçbir şey gönderilmez.
- Zamanlı söz yoksa düz metin gösterilir. Hiç yoksa **Genius’ta ara** düğmesi tarayıcıyı açar.

### Jam

Arkadaşlarınla aynı anda dinlemek için **Sıra** panelindeki **Jam** düğmesinden **Jam başlat** seçeneğine bas ve kopyalanan `JAM-…` kodunu gönder. Katılmak için **Kodla katıl** seçeneğine bas, kodu arama kutusuna yapıştır ve Enter'a bas. En fazla 10 kişi katılabilir.

- Müziği yalnızca Jam'i başlatan kişi yönetir. Diğerleri **sıraya ekle** simgesiyle onun sırasına şarkı gönderebilir.
- Bu, Spotify'ın Jam özelliği değildir. Herkesin Spotirust kullanması ve müziği kendi Premium hesabından çalması gerekir.
- Sunucuya (`jam-sunucu`) çalan şarkının kimliği, adı, sanatçısı, konumu ve çalıp çalmadığı gönderilir. Hesap bilgisi veya ses gönderilmez. Oda, Jam bitince veya 15 dakika boş kalınca silinir. Kodu bilen herkes katılabilir.

## Çalan şarkıyı ekleme

Normal ve mini oynatıcıdaki **+** düğmesi çalan şarkıyı son dinlediğin çalma listesi sana aitse o listeye ekler. Başkasının listesini dinlediysen, dinleme geçmişinde liste yoksa veya son liste artık bulunamıyorsa şarkı **Beğenilenler**’e kaydedilir. Sadece bir listeyi açmak hedefi değiştirmez. Liste sahibini doğrulamayı engelleyen bir hata olursa kayıt yapılmaz.

Çalma listesindeki bir şarkıyı kaldırmak için satırın en sağındaki **çöp kutusuna** tıkla. Yalnızca açık liste değişir. İşlem için listeyi düzenleme iznin olmalı. Aynı şarkı listede birden fazla kez varsa Spotify aynı kimlikteki tüm kopyaları kaldırabilir.

Bu özellik Spotify Web API bağlantısı gerektirir. Ekleme izni eksikse **+** düğmesi tarayıcıda Spotify onay ekranını açar. Aynı hesapla onayladığında ilk seçtiğin şarkı için ekleme işlemi bir kez denenir. **Hesap → İzinleri yenile** ile bağlantıyı kesmeden de onay ekranını açabilirsin.

## Tema renkleri

**Ayarlar → Ana oynatıcı teması** bölümünde arka plan, vurgu ve yazı renklerini seçebilirsin. **Mini oynatıcı teması** bölümünde ekran ve ışık rengini değiştirebilirsin. Renkleri sıfırlamak yalnızca o sekmeyi etkiler.

**Ayarlar → Sistem** bölümünde Windows oturum açılışında çalıştırmayı ve otomatik güncellemeyi ayrı ayrı açabilirsin. Otomatik güncelleme başlangıçta açık, Windows ile çalıştırma kapalıdır. Spotirust açılışta ve her saat GitHub üzerinden son kararlı sürümü kontrol eder. Açılışta bulunan sürüm kendiliğinden kurulur ve uygulama yeniden açılır. Uygulama açıkken çıkan sürüm ayarlar simgesinde sarı ünlemle, **Sistem** sekmesinde sarı noktayla gösterilir ve **Güncelle** ile kurulur. Paket boyutu ve SHA-256 özeti doğrulanır. Spotirust `C:\` veya `Program Files` gibi korumalı bir konumdaysa Windows güncelleme için izin ister.

Bir Spotify şarkısına sağ tıklayıp eklemek istediğin listeyi seç. Hedefte yazma iznin yoksa başka listeye kayıt yapılmaz. Liste başlığındaki çöp kutusu onaydan sonra listeyi kitaplığından kaldırır. Liste satırındaki bir şarkıyı başlatmak karışık çalmayı kapatır ve o şarkıdan itibaren listeyi çalar.

## Kısayollar

Arama, Client ID ve Soloist anahtarı alanlarında aşağıdaki kısayollar çalışır.

| Tuş | İşlev |
| --- | --- |
| Ctrl + A | Tüm metni seç |
| Ctrl + C / X / V | Kopyala, kes veya yapıştır |
| Ctrl + Z | Son düzenlemeyi geri al |
| Ctrl + Y veya Ctrl + Shift + Z | Geri alınan düzenlemeyi yinele |
| Ctrl + Sol / Sağ | Önceki veya sonraki kelimeye git |
| Ctrl + Shift + Sol / Sağ | Kelime kelime seç |
| Ctrl + Backspace / Delete | Seçimi veya soldaki / sağdaki kelimeyi sil |
| Home / End | Başa veya sona git. Shift ile birlikte metni seç |
| Enter | Alandaki işlemi onayla |

Soloist anahtarı gizlidir. Bu alana yapıştırabilir ve seçili metni değiştirebilirsin. Kopyalama ve kesme kapalıdır.

Metin yazarken Ctrl + K, Ctrl + M ve Esc de çalışır. Boşluk ve yön tuşları bu sırada metin kutusunu kontrol eder.

| Tuş | İşlev |
| --- | --- |
| Boşluk | Oynat veya duraklat |
| Sol / Sağ | Önceki / sonraki parça |
| Ctrl + K | Aramayı aç veya mevcut arama metnini seç |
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
- Son kapak bellekte yeniden kullanılır. Oynatıcı durumu normalde yerel modda 3, Web API modunda 8 saniyede bir güncellenir. Pencere simge durumundayken bu iki modun periyodik sorguları durur. Soloist modunda yerel WebSocket üzerinden olaylar ve bağlantı durumu takip edilir.
- Yerel mod yalnızca Windows’un erişime açtığı Spotify masaüstü oturumunu arar. Web tarayıcısı oturumlarını denetlemez. Erişim reddedilirse Hesap ekranından Spotify Connect’i deneyebilirsin.
- Listelerde müzik parçaları gösterilir. Spotify’dan kaldırılan veya bölgende açılmayan şarkılar ile Spotify kimliği olmayan yerel dosyalar çalma listesinde soluk ve **Kullanılamıyor** etiketiyle durur, çalınamaz. Podcast bölümleri atlanır. Liste düzenleme desteklenmez.

Kişisel kullanıma yönelik bağımsız projedir. Spotify ile resmî bir bağlantısı yoktur.

## Geliştiriciler

- [HakanGokdemir961](https://github.com/HakanGokdemir961)
- [ogurullah](https://github.com/ogurullah)
- [ArdaKartal16](https://github.com/ArdaKartal16)

Developed with OpenAI Codex

sa
as
