# OMNIA indirme ve kurulum kılavuzu

OMNIA'nın kararlı sürümü GitHub deposunun **Releases** sayfasında yayımlanır. Depo oluşturulmadan önce aşağıdaki `OWNER/OMNIA` adresindeki `OWNER` bölümünü gerçek GitHub kullanıcı veya organizasyon adıyla değiştirin.

Releases sayfası: `https://github.com/OWNER/OMNIA/releases`

## Windows 10/11

1. Releases sayfasından `omnia-windows-x86_64.zip` ve isteğe bağlı olarak `SHA256SUMS` dosyasını indirin.
2. ZIP dosyasını ayrı bir klasöre çıkarın. PowerShell örneği:

   ```powershell
   Expand-Archive .\omnia-windows-x86_64.zip .\omnia-windows-x86_64
   Set-Location .\omnia-windows-x86_64
   ```

3. PowerShell'i çıkarılan klasörde açıp aşağıdaki komutları çalıştırın:

   ```powershell
   Set-ExecutionPolicy -Scope Process Bypass
   .\install.ps1
   ```

4. Terminali kapatıp yeniden açın ve `omnia` komutunu çalıştırın.
5. Kurulum `config.toml` dosyasını `%LOCALAPPDATA%\Programs\OMNIA` klasörüne koyar. Güncelleme kurulumunda mevcut config dosyası korunur.

Yönetici izni gerekmez. Uygulamayı güncellemeden önce çalışan OMNIA oturumunu normal şekilde kapatın. Windows, açık bir `.exe` dosyasının üzerine yazılmasına izin vermeyebilir.

Bu sürüm kod imzalama sertifikasıyla imzalanmıyor. Windows SmartScreen uyarısı gösterebilir; indirmeyi yalnızca projenin gerçek GitHub Releases sayfasından yaptığınızı doğrulayın.

İndirilen ZIP'in SHA-256 değerini kontrol etmek için:

```powershell
Get-FileHash .\omnia-windows-x86_64.zip -Algorithm SHA256
```

Sonucu `SHA256SUMS` dosyasındaki aynı dosya adıyla karşılaştırın.

## Linux

1. `omnia-linux-x86_64.tar.gz` ve `SHA256SUMS` dosyalarını Releases sayfasından indirin.
2. İndirme klasöründe checksum'ı doğrulayın, ardından arşivi çıkarıp kurulum betiğini çalıştırın:

   ```sh
   grep 'omnia-linux-x86_64.tar.gz$' SHA256SUMS | sha256sum -c -
   tar -xzf omnia-linux-x86_64.tar.gz
   cd omnia-linux-x86_64
   chmod +x install.sh
   ./install.sh
   ```

Kurulum ikili dosyayı `~/.local/opt/omnia` dizinine ve başlatıcıyı `~/.local/bin/omnia` yoluna koyar. `~/.local/bin` PATH içinde değilse betiğin yazdırdığı `export PATH="$HOME/.local/bin:$PATH"` satırını kullandığınız shell profil dosyasına ekleyip terminali yeniden açın.

Linux'ta API anahtarı saklamak için oturumda Secret Service uyumlu bir parola kasası çalışıyor olmalıdır.

## macOS

İşlemcinize uygun `omnia-macos-aarch64.tar.gz` (Apple Silicon) veya `omnia-macos-x86_64.tar.gz` (Intel) arşivini ve `SHA256SUMS` dosyasını indirin. İndirme klasöründe checksum'ı doğrulayın, sonra arşivi çıkarıp paket klasörüne girin:

```sh
grep 'omnia-macos-aarch64.tar.gz$' SHA256SUMS | shasum -a 256 -c -
tar -xzf omnia-macos-aarch64.tar.gz
cd omnia-macos-aarch64
```

Intel arşivi kullanıyorsanız checksum, arşiv ve klasör adlarında `aarch64` yerine `x86_64` yazın. Paket klasöründeyken kurulumu çalıştırın:

```sh
chmod +x install.sh
./install.sh
```

Kurulum başlatıcıyı `~/.local/bin/omnia` konumuna ekler. Bu dizin PATH içinde değilse Linux bölümündeki PATH adımını uygulayın.

Bu sürüm otomatik imzalama/noter onayı içermez. macOS ilk açılışta geliştirici doğrulama uyarısı gösterebilir. Yalnızca doğru GitHub deposundan indirdiğiniz dosyaları kullanın.

## Kaynaktan derleme

Rust stable ve Cargo kuruluysa proje klasöründe:

```powershell
cargo build --release --locked
```

İkili dosya `target/omnia-build/release/omnia.exe` (Windows) veya `target/omnia-build/release/omnia` (Linux/macOS) yolunda oluşur. `config.toml` dosyasını ikili dosyanın yanına kopyalayabilirsiniz.

## Projeyi GitHub'a yükleme ve sürüm yayımlama

Önce `OWNER` değerini GitHub kullanıcı/organizasyon adınızla değiştirip depoyu oluşturun. Proje klasöründe ilk push:

```sh
git init -b main
git add .
git commit -m "Prepare OMNIA 0.1.0"
git remote add origin https://github.com/OWNER/OMNIA.git
git push -u origin main
```

GitHub Actions ilk push'ta derleme kontrollerini çalıştırır. Tüm kontroller geçtikten sonra `v0.1.0` etiketi, Windows x64, Linux x64, macOS Apple Silicon ve macOS Intel paketlerini oluşturup GitHub Release yayımlar:

```sh
git tag v0.1.0
git push origin v0.1.0
```

Etiketi göndermek herkese açık bir sürüm yayımlar. Yeni bir sürüm hazırlarken önce `Cargo.toml` içindeki sürüm numarasını ve `CHANGELOG.md` dosyasını güncelleyin; ardından aynı sürüm numarasıyla etiket oluşturun.

## Sorun giderme

- `omnia` bulunamadıysa yeni terminal açın. Linux/macOS'ta `~/.local/bin` PATH içinde olmalı.
- Kurulum sırasında dosya erişim hatası varsa OMNIA'nın diğer pencerelerini kapatıp kurulumu yeniden çalıştırın.
- API anahtarını `docs/KULLANIM.md` içindeki güvenli anahtar yönetimi adımlarıyla ekleyin.
- Model erişimi hesap ve sağlayıcıya bağlıdır; anahtar, kota ve model adını sağlayıcının geliştirici panelinden kontrol edin.
