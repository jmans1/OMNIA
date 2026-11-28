# OMNIA kullanım kılavuzu

OMNIA terminalde çalışan birleşik AI sohbet uygulamasıdır. Kurulumdan sonra PowerShell, Terminal veya desteklenen shell'de `omnia` yazarak açın. Rust ile kaynak koddan çalıştırıyorsanız proje dizininde `cargo run` kullanabilirsiniz.

> OMNIA 0.1.0 sohbet ve sağlayıcı yönlendirme sürümüdür. Bu sürüm proje dosyalarını Claude Code gibi incelemez/düzenlemez ve shell komutlarını çalıştırmaz.

## İlk kullanım

1. Uygulamayı başlatın.
2. `Tab` ile istediğiniz sağlayıcıyı seçin.
3. `Ctrl+K` ile o sağlayıcının API anahtarını ekleyin:
   - `Enter` veya `1`: yeni anahtar girin ya da mevcut anahtarı değiştirin.
   - Yazılan ve yapıştırılan anahtar ekranda maskelenir.
   - Anahtar işletim sisteminin parola kasasına kaydedilir; config ve sohbet geçmişine yazılmaz.
4. Mesajı yazın ve `Enter` ile gönderin. `Shift+Enter` yeni satır ekler.

Desteklenen sağlayıcı kimlikleri: `gemini`, `openai`, `claude`, `deepseek`, `kimi`, `grok`. Sağlayıcı API erişimi, model kullanılabilirliği, fiyatlandırma ve kullanım sınırları ilgili hesaba bağlıdır. OpenAI API kullanımı ChatGPT aboneliğinden ayrıdır.

## API anahtarını değiştirme veya silme

`Ctrl+K` etkin sağlayıcının anahtar menüsünü açar:

- `1` veya `Enter`: anahtarı girer/değiştirir.
- `D` (veya `2`), ardından onay ekranında `Y`: anahtarı güvenli depodan siler.
- `Esc`: menüyü kapatır veya işlemi iptal eder.

Komut satırı alternatifi:

```sh
omnia key set gemini
omnia key check gemini
omnia key delete gemini
```

Anahtarları kaynak dosyalara, terminal kayıtlarına, issue'lara veya sohbet mesajlarına eklemeyin. Bir anahtar açığa çıktıysa sağlayıcının geliştirici panelinden iptal edip yenisini oluşturun.

## Sohbet ve sağlayıcı kontrolleri

| Tuş | İşlem |
| --- | --- |
| `Enter` | Mesaj gönder |
| `Shift+Enter` | Mesajda yeni satır |
| `Tab` / `Shift+Tab` | Etkin sağlayıcıyı değiştir |
| `Ctrl+N` | Yeni sohbet |
| `Ctrl+O` / `F3` | Sohbet seçiciyi aç |
| Sohbet seçicide `D`, sonra `Y` | Seçili sohbeti sil |
| `Ctrl+D`, sonra `Y` | Açık sohbeti sil |
| `Ctrl+L` | Açık sohbetin mesajlarını temizle |
| `Ctrl+K` | Etkin sağlayıcının API anahtarını yönet |
| `PageUp` / `PageDown` veya mouse tekerleği | Sohbet geçmişinde kaydır |
| `Esc` / `Ctrl+C` | Uygulamadan çık |

Sohbet seçicide ok tuşlarıyla seçim yapın, `Enter` ile açın, `D` ile silme onayını başlatın. Silme işlemi `Y` ile kesinleşir; `Esc` iptal eder.

## Sağlayıcı ve bağlam ayarları

Kurulu ikili dosyanın yanındaki `config.toml` dosyasından `default_provider`, `default_model`, `[provider_models]`, `fallback_providers` ve `context_window_messages` ayarlarını değiştirebilirsiniz. Kaynak koddan çalıştırırken proje kökündeki `config.toml` kullanılır.

Fallback varsayılan olarak kapalıdır. Bir sağlayıcıyı `fallback_providers` listesine eklemek, başarısız isteklerde mesajların listedeki başka bir sağlayıcıya gönderilmesine neden olabilir ve ek kullanım ücreti oluşturabilir.

## Veri ve gizlilik

- Sohbetler yerel SQLite veritabanında saklanır; OMNIA veritabanını şifrelemez.
- API anahtarları işletim sistemi credential manager'ında saklanır.
- İstek ve konuşma bağlamı seçilen AI sağlayıcısına gönderilir ve o sağlayıcının API şartlarına tabidir.
- OMNIA REST API veya web dashboard içermez.
