<p align="center">
  <img src="assets/banner.svg" alt="Rust Cop: Rust ve Bevy ile yazılmış, raylı bir ışın tabancası oyunu. BlackFlagBytes'ın açık betası." width="820">
</p>

<h3 align="center">Altı mermi, üç varil ve her kurşunu üstüne alınan bir araba.</h3>

<p align="center">
  Virtua Cop 2 ruhunda, raylı bir ışın tabancası oyunu; bağımsız oyun stüdyosu BlackFlagBytes tarafından Rust ve Bevy ile yapılıyor.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT lisansı"></a>
  <img src="https://img.shields.io/badge/rust-edition%202021-orange.svg" alt="Rust, 2021 sürümü">
  <img src="https://img.shields.io/badge/bevy-0.16-232326.svg" alt="Bevy 0.16">
  <img src="https://img.shields.io/badge/platform-Windows-lightgrey.svg" alt="Windows">
  <img src="https://img.shields.io/badge/status-open%20beta-orange.svg" alt="Durum: açık beta">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Türkçe</b> · <a href="README.zh-CN.md">简体中文</a>
</p>

---

<p align="center">
  <img src="assets/screens/gameplay.gif" alt="1. bölge: düşmanlar ortaya çıkıyor, bir varil ikisini birden uçuruyor, skor ikaz şeritli HUD'da artıyor. 5. bölge: mavi sedan tütmeye başlıyor, revolver doluyor ve araba alev alıyor" width="760">
</p>

## Neden bakmalı?

- **Nereden vurursanız oradan dağılan bir araba.** Cam, far, lastik, ayna ve kapılar ayrı ayrı gider; sonra duman, ardından alev, en sonunda da arkasına saklananlarla birlikte büyük bir gümbürtü.
- **Kalabalığı seven variller.** Üç tane var; etrafında ne kadar çok düşman toplanırsa o kadar çok puan.
- **Bölümü baştan sona oynayan bir test botu.** Sizinle aynı kod yolundan nişan alır, her kareyi not eder. Son koşu: 58,8 saniyede bitti, 37 atışın 37'si isabet, ortalama 238 FPS civarı.
- **Rust'la gerçekten yapılan bir oyun.** Düzenli çalışılıyor, iş açıkta gösteriliyor; aşağıda da "Rust'la oyun yapılır mı?" sorusuna dolambaçsız bir cevap var.

## Oyna

**İndir:** **Rust Cop 0.1.0 Open Beta** (`v0.1.0-beta.1`, ön sürüm olarak işaretli) Windows zip'ini [Releases sayfasından](https://github.com/hytztrk-ux/rust-cop/releases) indirin, açın ve `rust_cop.exe`'yi çalıştırın.

**Ya da derleyin** (kararlı Rust ile):

```sh
git clone https://github.com/hytztrk-ux/rust-cop
cd rust-cop
cargo run --release
```

İlk derleme Bevy'yi de derlediği için birkaç dakika sürer. Oyun dosyalarını `assets/` klasöründen okur, bu yüzden depo kökünden çalıştırın. Bu bir beta: tek bölüm var ve yalnızca Windows'ta denendi.

| Eylem | Tuş |
|---|---|
| Nişan | Fare |
| Ateş | Sol tık |
| Şarjör değiştir | Sağ tık, `R` ya da ekranın kenarına ateş (boş silah yalnızca tık eder; kendiliğinden dolmaz) |
| Duraklat | `Esc` |
| Sonuç / oyun bitti ekranından devam | Sol tık |

## 0.1.0-beta.1'de yeni neler var

- **Yepyeni bir araba.** 5. bölgedeki sedan artık kademe kademe dağılıyor: kaput, bagaj, kapılar, tamponlar, lastikler ve tavan; geriye yalnızca yanmış bir enkaz kalıyor.
- **Gardırobu olan karakterler.** Renkli kıyafetler, yüzler ve aksesuarlar. Siviller baret ve fosforlu yelekle ya da şapka ve çantayla geliyor; "onu vurma" demek artık çok daha kolay.
- **Şarjör artık sizin işiniz.** Boş silah hüzünlü küçük bir tık sesiyle boşa tetik çeker. Şarjörü sağ tık, `R` ya da ekranın kenarına ateşle değiştirin.
- **Baştan sona yeni görünüm.** HUD, giriş, duraklatma ve ayarlar ekranları ikaz şeritleri ve pas turuncusu çerçevelerle; mermi için fişekler, can için rozetler.

## Ekran görüntüleri

<p align="center">
  <img src="assets/screens/title.png" alt="Giriş ekranı: rozet logo, pas turuncusu ve sarı RUST COP yazısı, ikaz şeritleri" width="49%">
  <img src="assets/screens/hud.png" alt="Oyun içi HUD: skor, bölge sayacı, rozet canlar ve altı fişek" width="49%">
</p>

<p align="center">
  <img src="assets/screens/characters_closeup.png" alt="Yakın çekim: şapkalı, çantalı bir sivil ve fötr şapkalı, güneş gözlüklü bir düşman" width="49%">
  <img src="assets/screens/characters_civilian.png" alt="Baretli, fosforlu yelekli, elleri havada bir sivil; varilin yanındaki düşmanların arasında" width="49%">
</p>

<p align="center">
  <img src="assets/screens/car.png" alt="5. bölgedeki sedan, henüz tek parça" width="49%">
  <img src="assets/screens/car_damaged.png" alt="Aynı sedan birkaç kurşun sonra: tütüyor, parçaları kopmuş, revolver şarjör değiştiriyor" width="49%">
</p>

---

<details>
<summary><b>Betada neler var</b></summary>
<br>

Rust Cop'un örnek aldığı ve ilham kaynağı olan oyun Sega'nın *Virtua Cop 2*'si: oyun sizi sabit bir yol boyunca taşır, her bölgede durur; siz de silahlı adamları onlar size ateş etmeden vurursunuz, aralarındaki sivillere isabet ettirmeden. Bu, bir hayranın saygı duruşu. Kodun tamamı özgün, Sega oyunlarından hiçbir şey alınmadı; projenin Sega ile bir bağı yoktur ve Sega tarafından onaylanmamıştır.

- **Beş bölge, tek liman bölümü.** Kamera düz renkli, low-poly bir limanda ray üzerinde ilerler; bölgedeki bütün düşmanlar düşünce yoluna devam eder.
- **Altı mermili revolver.** Şarjör değiştirmek biraz zaman alır ve bunu sizin istemeniz gerekir: boş silahla tetiğe basınca yalnızca tık sesi gelir.
- **Vuruş bölgeleri.** Kafa, gövde, kollar-bacaklar ve silah ayrı hedeflerdir. Kafadan vuruş 500 puan; gövde ya da kol-bacak vuruşu 100 ile 400 arası, ne kadar erken ateş ederseniz o kadar çok.
- **Justice Shot.** Silahı düşmanın elinden vurup düşürmek 1.000 puan getirir, üstüne de vicdan rahatlığı.
- **Siviller.** Birini vurmak 500 puana ve bir cana mal olur.
- **Görünürlük kuralı.** Göremediğiniz düşman ateş edemez. Siperdekiler tehlike olmadan önce dışarı çıkmak zorundadır.
- **Patlayan variller.** Üç varil, 3 metrelik patlama. Yakalanan her düşman 1.000 puan; ilkinden sonraki her düşman 1.500 daha ekler, yani iki düşman birden 3.500 eder. Patlamada kalan sivil, vurulmuş sivil sayılır.
- **5. bölgedeki araba.** Düşmanlar onu siper, siz hedef olarak kullanırsınız. Cam ilk kurşunda kırılır, farlar söner, vurulan lastik köşeyi çökertir, aynalar düşer; kaput, bagaj ve kapılar önce göçer, sonra kopup yerde seker. Yeterince isabet alınca araba tütmeye, ardından yanmaya başlar; sonraki kurşun onu havaya uçurur, puanlama varille aynıdır. Düşman kurşunları da camlarını kırar.
- **Giriş ekranı, duraklatma ve sonuçlar.** Giriş ekranından başlayın, ayarlara girin ya da çıkın; `Esc` oyunu duraklatır. Sonuç ekranı isabet oranı, Justice Shot'lar ve kalan canlar için bonus ekler.
- **Oyun içi ayarlar.** Fare hassasiyeti, ana ses, nişangâh boyutu, ekran kipi, FPS sınırı ve ekran sarsıntısı.
- **Kaydedilen ayarlar.** Değişiklikler oyunun çalıştığı klasördeki `settings.cfg` dosyasına yazılır ve bir sonraki açılışta okunur.

Oyun içi HUD İngilizce; menüler şimdilik Türkçe.

</details>

<details>
<summary><b>Nasıl yapıldı</b></summary>
<br>

```mermaid
flowchart LR
    IN[fare ya da test botu] --> MN[menu<br/>giriş, duraklatma, nişan]
    ST[settings<br/>settings.cfg] --> MN
    MN --> W[weapon<br/>ateş, şarjör, vuruş bölgeleri]
    L[level<br/>beş durak, düşmanlar] --> WD[world + characters<br/>sahneyi kurar]
    WD --> R[rail<br/>duraklar arası kamera]
    R --> E[enemy<br/>düşman yapay zekâsı]
    V[visibility<br/>görüş hattı] --> E
    W --> BC[barrel + car<br/>patlamalar, kırılan parçalar]
    W --> S[state<br/>skor, mermi, can]
    BC --> S
    E --> S
    W --> FX[fx + audio]
    S --> H[hud]
```

Oyun, `src/` altında yaklaşık yirmi modülde 6.000 satırı biraz aşan Rust kodu. Her modülde ortak bileşen ve kaynaklar üzerinde çalışan birkaç Bevy sistemi var; böylece görünürlük kuralı, vuruş bölgeleri, araba ve test botu, geri kalanı pek bilmeyen küçük kod parçaları olarak duruyor. `config` sabitleri ve kare sınırını tutar, `textures` dokuları üretir, `prelude` de modüllerin birbirini görmesini sağlar.

Oyundaki modeller kodla kuruluyor: liman, sahne eşyaları, variller, araba ve elinizdeki tabanca açılışta koddan birleştirilen meshler. Karakterler [Quaternius](https://quaternius.com)'un CC0 lisanslı manken ve animasyon setini kullanıyor.

İki karar testlerden çıktı. Pencere 240 FPS sınırıyla Mailbox present modunu kullanıyor, çünkü varsayılan vsync modu 60 Hz harici monitörde gözle görülür takılmalara yol açıyordu. `Cargo.toml` da bağımlılıkları debug derlemede bile tam optimizasyonla derliyor; Bevy hızlı çalışırken oyunun kendi kodu yine çabuk derleniyor.

</details>

<details>
<summary><b>Test botu ve ölçülen sayılar</b></summary>
<br>

`RUSTCOP_BOT=1`, fareyi bir botla değiştirir; bot bir oyuncuyla aynı kod yolundan nişan alır, ateş eder ve şarjör değiştirir. Bölümün tamamını oynar, sonucu, skoru, isabeti ve kare sürelerini `test_log.txt` dosyasına yazar ve oyunu kapatır. Sessiz çalışır, kaydedilmiş ayarlarınıza dokunmaz.

```powershell
$env:RUSTCOP_BOT = "1"; cargo run --release
```

Son koşu, release derleme:

| | |
|---|---|
| Sonuç | bölüm 58,8 saniyede bitti |
| Skor | 42.000 |
| İsabet | 37 atışın 37'si hedefte |
| Kare hızı | ortalama 238 FPS civarı, 240 FPS sınırı, 33 ms'yi aşan kare yok |
| Donanım | NVIDIA GeForce RTX 4050 Laptop GPU, Vulkan, Windows 11 |

Ortam değişkenleri, hepsi isteğe bağlı:

| Değişken | Etkisi |
|---|---|
| `RUSTCOP_BOT=1` | Test botu bölümü oynar ve `test_log.txt` yazar |
| `RUSTCOP_MUTE` | Herhangi bir değer oyunu sessize alır |
| `RUSTCOP_VOLUME` | Ana ses `0`–`100`; yukarıdaki ikisini ezer |
| `RUSTCOP_FPS_CAP` | Kare sınırı, varsayılan `240`; `0` kapatır; ayardaki değeri ezer |
| `RUSTCOP_PRESENT` | Present modu: `mailbox` (varsayılan), `fifo`, `immediate`, `relaxed`, `auto` |
| `RUSTCOP_NOVSYNC=1` | Vsync yok, kare sınırı yok; ölçüm için |

</details>

<details>
<summary><b>Rust'la oyun yapılır mı?</b></summary>
<br>

Bu proje biraz da bu soruyu cevaplamak için var; cevap şu an şurada duruyor.

**İşe yarayanlar.** Bevy'nin ECS yapısı özellikleri birbirinden ayrı tutuyor. Görünürlük kuralı, vuruş bölgeleri, variller, araba ve test botu, tek bir oyun döngüsüne dağılmış değişiklikler yerine birkaç bağımsız sisteme dönüştü. Baştaki 4.000 satırlık tek dosya bir seferde modüllere bölündüğünde derleyici kopan her bağlantıyı tek tek gösterdi, oyun da ardından eskisiyle birebir aynı davrandı. Performans şimdiye kadar hiç ayar istemedi: dizüstü GPU'da ortalama 238 FPS civarı. `cargo build` kurulum gerektirmeyen tek bir çalıştırılabilir dosya üretiyor. Oyunun tamamı kod olduğu için otomatik bot testi de kendiliğinden yerine oturdu.

**İşe yaramayanlar.** Editör yok. Bölümdeki her konum kaynak dosyada bir sayı, her görsel kontrol yeni bir derleme demek; bir süre sonra metre cinsinden kafadan hesapta epey ustalaşıyorsunuz. Derleme süreleri çalışma biçiminizi belirliyor; manifest bağımlılıkları bu yüzden ayrı optimize ediyor. Bevy'nin API'si sürümden sürüme hâlâ değişiyor, bu yüzden eğitimler ve cevaplar çabuk eskiyor, hazır cevap da genel olarak az. Görsel, animasyon ve ses tarafındaki araç zinciri Unity, Unreal ya da Godot'nun yanında zayıf kalıyor.

**Karar.** Kodla yürüyen, görselleri sade bir oyun için, Rust öğrenmek için ya da kodla düşünen küçük bir ekip için: evet, üstelik keyifli. Ekipte sanatçılar ve tasarımcılar olan, içeriği bol bir oyun ya da kesin teslim tarihi olan bir iş için editörlü bir motor hâlâ en akılcı seçim. Oyun büyüdükçe bu cevabı güncellemeye devam edeceğiz.

</details>

<details>
<summary><b>Sınırlar</b></summary>
<br>

- **Tek bölüm.** Beş bölgeli liman; test botu bir dakikadan kısa sürede bitiriyor.
- **Yüzler yakın çekim için.** Gözler ve kaşlar yalnızca yakından okunuyor; limanın öbür ucundan bir yüz birkaç pikselden ibaret.
- **Denendiği kadarıyla yalnız Windows.** Bevy Linux ve macOS'u destekliyor ama oyunu orada henüz deneyen olmadı.
- **Menüler yalnızca Türkçe.** HUD İngilizce.
- **Yalnız fare.** Gamepad ve ışın tabancası desteği yok.
- **Enkaz enkaz olarak kalır.** Yeniden başlatınca variller ve araba geri gelmez; oyunu kapatıp açmak gerekir.

</details>

<details>
<summary><b>Yol haritası</b></summary>
<br>

Planlanan, henüz yapılmayan:

- Daha akıcı karakter animasyonu: yana adım, yukarı ve aşağı nişan
- Menüler için dil seçeneği, önce İngilizce
- Kombo puanlama
- Daha fazla düşman türü ve daha fazla bölüm
- Linux ve macOS'ta deneme
- Releases sayfasında düzenli beta sürümleri

</details>

---

Issue ve pull request'ler Türkçe ya da İngilizce olarak memnuniyetle karşılanır. Rust Cop [MIT](LICENSE) lisansıyla yayımlanıyor.

<p align="center"><sub>Kara bayrak altında çalışan küçük bir bağımsız oyun stüdyosu: <a href="https://www.blackflagbytes.com">BlackFlagBytes</a>.</sub></p>
