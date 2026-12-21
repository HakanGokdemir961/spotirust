# Arayüzü geliştirme

Pencere olayları ve uygulama durumu [ui.rs](../ui.rs) içinde yönetilir. [layout.rs](layout.rs) görünümü çizer ve her etkileşimli alanı bir eylemle eşler. [draw.rs](../draw.rs) yazı tiplerini, oynatıcı kapağını ve son açılan çalma listeleri sayfasının kapaklarını bellekte tutar.

Bir denetim eklediğinde normal pencereyi ve mini oynatıcıyı kontrol et. Windows üzerinde `cargo test --locked render_and_navigate_offscreen` komutu Spotify hesabına bağlanmadan iki görünümü de çizer ve gezinmeyi sınar.
