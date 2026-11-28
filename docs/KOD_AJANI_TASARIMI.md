# OMNIA kod ajanı için mimari öneri

Bu belge öneridir; aşağıdaki ajan davranışları henüz OMNIA 0.1.0'da uygulanmış değildir.

## Kullanım şekli

- `omnia` bulunduğun klasörü çalışma alanı kabul ederek kod ajanı TUI'sini başlatır.
- Mevcut sağlayıcı sohbeti korunur ve `omnia chat` ile açılır.
- Ajan mevcut `ProviderManager` ve sıralı router'ı kullanır; sağlayıcı API anahtarlarını yeni bir yerde saklamaz.
- İki mod da kurulu `config.toml`, API anahtar kasası ve mevcut sohbet geçmişiyle uyumlu olur.

## İlk sürüm ajan araçları

1. Çalışma alanındaki dosya ve klasörleri listeleme.
2. Dosya okuma ve metin arama.
3. Düzenleme önerisini diff olarak gösterme.
4. Kullanıcı diff'i onayladıktan sonra dosyayı yazma.
5. Test, formatlayıcı ve derleme komutlarını kullanıcıya tam komut satırıyla gösterip onay aldıktan sonra çalıştırma.

İlk sürüm otomatik dosya silmez, arka planda shell komutu çalıştırmaz ve ağdan indirilen araçları başlatmaz. Her dosya yazımı ve komut çalıştırması öncesinde açık onay ister.

## Çalışma alanı ve izin sınırları

- Başlangıç kökü `omnia` çalıştırıldığında geçerli olan klasördür; kullanıcı arayüzünde görünür.
- Dosya okuma/yazma, normalize edilmiş yolun bu kökün içinde kaldığını doğrular. Kök dışına çıkan `..` yolları ve dışarı yönlenen symlink yolları reddedilir.
- `.git`, credential dosyaları, özel anahtarlar ve işletim sistemi gizli depoları varsayılan olarak okunmaz.
- Komutlar varsayılan izin listesiyle sınırlandırılır. Bunun dışındaki komutlarda tam komut, çalışma dizini ve beklenen etkiler gösterilir; kullanıcı onaylamadan çalıştırılmaz.
- Her araç işlemi TUI içinde görünür bir olay olarak kaydedilir. API anahtarları prompt'a, olay günlüğüne veya hata mesajına eklenmez.

## Değişiklik planı

1. Araç çağrısı tipleri ve köke bağlı dosya sistemi katmanı.
2. Onay/iptal akışları ile diff önizlemesi.
3. Ajan döngüsü ve context yönetimi.
4. `omnia` ve `omnia chat` komut yönlendirmesi.
5. Her OS için izin sınırı ve kurulum kontrolleri; kullanım belgelerinin yeni modu anlatacak şekilde güncellenmesi.

Bu çalışma mevcut provider, router, keyring ve SQLite bileşenlerini korur; TUI uygulama durumuna ajan modu ekler. REST API veya web dashboard kapsamına girmez.
