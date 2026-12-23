# Arayüzü geliştirme

Pencere olayları, sabit kitaplık paneli ve ana görünümün bağımsız kaydırma durumları [ui.rs](../ui.rs) içinde yönetilir. [layout.rs](layout.rs) görünümü çizer ve her etkileşimli alanı bir eylemle eşler. [draw.rs](../draw.rs) yazı tiplerini ve kapakları bellekte tutar. [radio.rs](radio.rs) mini oynatıcıyı çizer. [spectrum.rs](../spectrum.rs) ses bantlarını ayrı bir iş parçacığında hesaplar.

Bir denetim eklediğinde normal pencereyi ve mini oynatıcıyı kontrol et. Windows üzerinde `cargo test --locked render_and_navigate_offscreen` komutu Spotify hesabına bağlanmadan iki görünümü de çizer ve gezinmeyi sınar.
