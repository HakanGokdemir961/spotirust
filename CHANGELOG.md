# Sürüm notları

## v0.2.1

### Yenilikler

- **Spotify masaüstü kapalıyken dinleme.** Spotirust artık Spotify Soloist’i arka planda başlatıp kapatabiliyor. Bir parça, albüm, bölüm veya çalma listesi bağlantısını **Ara** alanına yapıştırıp Enter’a basabilirsin.
- **Tek tıkla Soloist kurulumu.** **Soloist → İndir ve kur** seçeneği Windows x64 paketini doğrudan Spotify’dan indirir, açar ve dosyayı seçer. İndirme başarısız olursa mevcut kurulum korunur.
- **Metin kutularında Ctrl+A düzeltildi.** Arama, Client ID ve Soloist anahtarı alanlarında tüm metni seçebilir, Ctrl+Z ile geri alabilir, Ctrl+Y veya Ctrl+Shift+Z ile yineleyebilirsin. Ctrl+Shift+ok tuşları kelime seçer. Ctrl+Backspace ve Ctrl+Delete kelime siler.
- **Ctrl+K** arama açıkken mevcut sorguyu seçer. **Ctrl+M** yazı yazarken de mini oynatıcıya geçer. Gizli anahtar alanına yapıştırabilirsin. Bu alanda kopyalama ve kesme kapalıdır.

### Windows x64 kurulumu

1. Aşağıdaki **spotirust.exe** dosyasını indir. Önceki sürüm açıksa kapatıp yeni dosyayı çalıştır.
2. Spotify masaüstü kapalıyken dinlemek için **Soloist → İndir ve kur** seçeneğini kullan. Premium hesabınla [kişisel Soloist anahtarını](https://developer.spotify.com/dashboard/soloist) oluştur, uygulamaya yapıştır ve **Kaydet ve başlat** düğmesine bas.
3. İlk eşleştirme için telefon ve bilgisayarı aynı ağa bağla. Telefonda Spotify’ın cihaz listesinden **Spotirust**’ı seç.

Spotify masaüstünü kumanda etmek için Soloist gerekmez. İsimle arama ve kitaplık için **Hesap** ekranından Web API bağlantısını ayrıca kurabilirsin.

### Test durumu

23 otomatik test geçti, 2 test atlandı. İndirme ve kurulum yerel test sunucusunda doğrulandı. Spotify sunucusundan canlı indirme ve gerçek hesapla ses çalma doğrulanmadı.
