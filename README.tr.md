<p align="center">
  <img src="assets/banner.svg" alt="Rust Cop: Rust ve Bevy ile yazılmış, raylı bir ışın tabancası oyunu. BlackFlagBytes'tan 1.0 sürümü." width="820">
</p>

<h3 align="center">Altı mermi, üç varil ve her kurşunu üstüne alınan bir araba.</h3>

<p align="center">
  Virtua Cop 2 ruhunda, raylı bir ışın tabancası oyunu; bağımsız oyun stüdyosu BlackFlagBytes tarafından Rust ve Bevy ile yapıldı.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT lisansı"></a>
  <img src="https://img.shields.io/badge/rust-edition%202021-orange.svg" alt="Rust, 2021 sürümü">
  <img src="https://img.shields.io/badge/bevy-0.16-232326.svg" alt="Bevy 0.16">
  <img src="https://img.shields.io/badge/platform-Windows-lightgrey.svg" alt="Windows">
  <img src="https://img.shields.io/badge/status-1.0%20final-green.svg" alt="Durum: 1.0, son sürüm">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Türkçe</b> · <a href="README.zh-CN.md">简体中文</a>
</p>

---

> **Proje durumu: tamamlandı.** Bu proje benim için bir denemeydi: Rust ile oyun yapmak nasıl bir şey, görmek istedim. Çok eğlenceliydi ve çok şey öğrendim. Rust Cop, 1.0 sürümüyle benim açımdan tamamlandı; bundan sonra aktif olarak geliştirmeyi planlamıyorum. Kod MIT lisanslı: isteyen herkes çatallayıp kaldığım yerden devam edebilir, değiştirebilir, kendi oyununa dönüştürebilir. Yolunuz açık olsun!

<p align="center">
  <img src="assets/screens/gameplay.gif" alt="1. bölge: düşmanlar ortaya çıkıyor, bir varil ikisini birden uçuruyor, skor ikaz şeritli HUD'da artıyor. 5. bölge: mavi sedan tütmeye başlıyor, revolver doluyor ve araba alev alıyor" width="760">
</p>

## Neden bakmalı?

- **Nereden vurursanız oradan dağılan bir araba.** Cam, far, lastik, ayna ve kapılar ayrı ayrı gider; sonra duman, ardından alev, en sonunda da arkasına saklananlarla birlikte büyük bir gümbürtü.
- **Kalabalığı seven variller.** Üç tane var; etrafında ne kadar çok düşman toplanırsa o kadar çok puan.
- **Bölümü baştan sona oynayan bir test botu.** Sizinle aynı kod yolundan nişan alır, her kareyi not eder. Son koşu: 64,4 saniyede bitti, 39 atışın 37'si isabet, ortalama 239 FPS civarı.
- **Rust'la gerçekten yapılan bir oyun.** İlk commit'ten 1.0'a kadar açıkta geliştirildi; aşağıda da "Rust'la oyun yapılır mı?" sorusuna dolambaçsız bir cevap var.

## Oyna

**1.0.0'ı kaynaktan derleyin** (kararlı Rust ile):

```sh
git clone https://github.com/hytztrk-ux/rust-cop
cd rust-cop
cargo run --release
```

İlk derleme Bevy'yi de derlediği için birkaç dakika sürer. Oyun dosyalarını `assets/` klasöründen okur, bu yüzden depo kökünden çalıştırın. Tek bölüm var ve yalnızca Windows'ta denendi.

**Ya da betayı indirin:** [Releases sayfasındaki](https://github.com/hytztrk-ux/rust-cop/releases) tek paketlenmiş sürüm hâlâ **Rust Cop 0.1.0 Open Beta** (`v0.1.0-beta.1`, ön sürüm olarak işaretli) Windows zip'i. Açın ve `rust_cop.exe`'yi çalıştırın. Aşağıdaki 1.0 değişiklikleri onda yok; 1.0.0 zip'i yüklenmedi.

| Eylem | Tuş |
|---|---|
| Nişan | Fare |
| Ateş | Sol tık |
| Şarjör değiştir | Sağ tık, `R` ya da ekranın kenarına ateş (boş silah yalnızca tık eder; kendiliğinden dolmaz) |
| Duraklat | `Esc` (pencere odağı kaybedince oyun kendiliğinden de duraklar) |
| Sonuç / oyun bitti ekranından yeniden başla | Sol tık |

## 1.0'da yeni neler var

Hepsi bir derleme ve baştan sona bir test botu koşusuyla denendi; sesler kulakla değerlendirildi.

- **Müzik ve yeni sesler.** Oynarken özgün, sentezlenmiş bir parça döngüde çalıyor; yeni sesler de var: gerçek bir patlama, ayrı bir "sivil vurdun" sesi ve bir "AREA CLEAR" nidası.
- **Duraklar arasında nefes payı.** Bir durağı temizleyince ray yola devam etmeden önce bir saniye ve sarı bir "AREA CLEAR" bandı geliyor.
- **Yeniden başlamak artık sıfırdan başlamak.** Variller ve araba geri geliyor.
- **Alt-Tab oyunu duraklatıyor.** Odak kaybı oyunu duraklatıyor; pencereye geri dönerken yapılan tık artık ateş etmiyor.
- **Canlar sıfırda duruyor.** Artık eksiye düşmüyor; canı bitmiş bir koşu da sonuç ekranına ulaşamıyor.
- **Hızlı gövde vuruşu 400 getiriyor.** Gövde vuruşu puanının en üst dilimine artık gerçekten ulaşılabiliyor.
- **Ayarlar gerektiğinde kaydediliyor.** Her karede değil, kaydırıcıyı bırakınca yazılıyor; `settings.cfg` da oyunu hangi klasörden başlatırsanız başlatın oyunun yanında bulunuyor.
- **Küçük performans temizlikleri.** Nişangâh için her karede arayüz yeniden yerleşmiyor, menülerde nişan testi yapılmıyor, puan yazıları yazı tipini doğarken alıyor, zemin de artık gölge düşürmüyor.
- **"CLICK TO RESTART".** Oyun bitti ekranı artık tıklamanın ne yaptığını söylüyor; eskiden "CLICK TO CONTINUE" yazıyordu.

<details>
<summary><b>0.1.0-beta.1'de neler gelmişti</b></summary>
<br>

- **Yepyeni bir araba.** 5. bölgedeki sedan kademe kademe dağılıyor: kaput, bagaj, kapılar, tamponlar, lastikler ve tavan; geriye yalnızca yanmış bir enkaz kalıyor.
- **Gardırobu olan karakterler.** Renkli kıyafetler, yüzler ve aksesuarlar. Siviller baret ve fosforlu yelekle ya da şapka ve çantayla geliyor; "onu vurma" demek çok daha kolay.
- **Şarjör sizin işiniz.** Boş silah hüzünlü küçük bir tık sesiyle boşa tetik çeker. Şarjörü sağ tık, `R` ya da ekranın kenarına ateşle değiştirin.
- **Baştan sona yeni görünüm.** HUD, giriş, duraklatma ve ayarlar ekranları ikaz şeritleri ve pas turuncusu çerçevelerle; mermi için fişekler, can için rozetler.

</details>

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
<summary><b>1.0'da neler var</b></summary>
<br>

Rust Cop'un örnek aldığı ve ilham kaynağı olan oyun Sega'nın *Virtua Cop 2*'si: oyun sizi sabit bir yol boyunca taşır, her bölgede durur; siz de silahlı adamları onlar size ateş etmeden vurursunuz, aralarındaki sivillere isabet ettirmeden. Bu, bir hayranın saygı duruşu. Kodun tamamı özgün, Sega oyunlarından hiçbir şey alınmadı; projenin Sega ile bir bağı yoktur ve Sega tarafından onaylanmamıştır.

- **Beş bölge, tek liman bölümü.** Kamera düz renkli, low-poly bir limanda ray üzerinde ilerler. Bölgedeki bütün düşmanlar düşünce bir saniyelik "AREA CLEAR" molası gelir, sonra yola devam edilir.
- **Altı mermili revolver.** Şarjör değiştirmek biraz zaman alır ve bunu sizin istemeniz gerekir: boş silahla tetiğe basınca yalnızca tık sesi gelir.
- **Vuruş bölgeleri.** Kafa, gövde, kollar-bacaklar ve silah ayrı hedeflerdir. Kafadan vuruş 500 puan. Size nişan almış bir düşmana gövde ya da kol-bacak vuruşu 100 ile 400 arası, ne kadar hızlı ateş ederseniz o kadar çok; henüz nişan almamış bir düşmanda 200.
- **Justice Shot.** Silahı düşmanın elinden vurup düşürmek 1.000 puan getirir, üstüne de vicdan rahatlığı.
- **Siviller.** Birini vurmak 500 puana ve bir cana mal olur.
- **Görünürlük kuralı.** Göremediğiniz düşman ateş edemez. Siperdekiler tehlike olmadan önce dışarı çıkmak zorundadır.
- **Patlayan variller.** Üç varil, 3 metrelik patlama. Yakalanan her düşman 1.000 puan; ilkinden sonraki her düşman 1.500 daha ekler, yani iki düşman birden 3.500 eder. Patlamada kalan sivil, vurulmuş sivil sayılır.
- **5. bölgedeki araba.** Düşmanlar onu siper, siz hedef olarak kullanırsınız. Cam ilk kurşunda kırılır, farlar söner, vurulan lastik köşeyi çökertir, aynalar düşer; kaput, bagaj ve kapılar önce göçer, sonra kopup yerde seker. Yeterince isabet alınca araba tütmeye, ardından yanmaya başlar; sonraki kurşun onu havaya uçurur, puanlama varille aynıdır. Düşman kurşunları da camlarını kırar.
- **Müzik ve ses.** Oynarken döngüde çalan özgün bir müzik (giriş, oyun bitti ve sonuç ekranlarında sessiz), ayrıca silah sesleri, patlamalar, sivil vuruş sesi ve bir "AREA CLEAR" nidası.
- **Giriş ekranı, duraklatma ve sonuçlar.** Giriş ekranından başlayın, ayarlara girin ya da çıkın; `Esc` oyunu duraklatır, pencereden başka yere geçmek de. Sonuç ekranı isabet oranı, Justice Shot'lar ve kalan canlar için bonus ekler. Yeniden başlamak, variller ve araba dahil, sıfırdan bir koşu verir.
- **Oyun içi ayarlar.** Fare hassasiyeti, ana ses, nişangâh boyutu, ekran kipi, FPS sınırı ve ekran sarsıntısı.
- **Kaydedilen ayarlar.** Değişiklikler kaydırıcıyı bırakınca `settings.cfg` dosyasına yazılır ve bir sonraki açılışta okunur. Dosya, oyunu `cargo run` ile başlatırsanız proje klasöründe, yoksa `rust_cop.exe`'nin yanında durur.

Oyun içi HUD İngilizce; menüler Türkçe.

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

Oyun, `src/` altında yaklaşık yirmi modülde 7.600 satır civarında Rust kodu. Her modülde ortak bileşen ve kaynaklar üzerinde çalışan birkaç Bevy sistemi var; böylece görünürlük kuralı, vuruş bölgeleri, araba ve test botu, geri kalanı pek bilmeyen küçük kod parçaları olarak duruyor. `config` sabitleri ve kare sınırını tutar, `textures` dokuları üretir, `prelude` de modüllerin birbirini görmesini sağlar.

Oyundaki modeller kodla kuruluyor: liman, sahne eşyaları, variller, araba ve elinizdeki tabanca açılışta koddan birleştirilen meshler. Karakterler [Quaternius](https://quaternius.com)'un CC0 lisanslı manken ve animasyon setini kullanıyor.

Müzik ve 1.0'daki ses efektleri de kodla üretiliyor. `tools/synth_music.py` ve `tools/synth_sounds.py` yalnızca Python standart kütüphanesini kullanır, her çalıştırmada aynı baytları üretir ve libvorbis'li bir ffmpeg ile Ogg Vorbis'e kodlar; ffmpeg'i önce `RUSTCOP_FFMPEG`, sonra `FFMPEG`, sonra `PATH` içinde arar.

İki karar testlerden çıktı. Pencere 240 FPS sınırıyla Mailbox present modunu kullanıyor, çünkü varsayılan vsync modu 60 Hz harici monitörde gözle görülür takılmalara yol açıyordu. `Cargo.toml` da bağımlılıkları debug derlemede bile tam optimizasyonla derliyor; Bevy hızlı çalışırken oyunun kendi kodu yine çabuk derleniyor.

</details>

<details>
<summary><b>Test botu ve ölçülen sayılar</b></summary>
<br>

`RUSTCOP_BOT=1`, fareyi bir botla değiştirir; bot bir oyuncuyla aynı kod yolundan nişan alır, ateş eder ve şarjör değiştirir. Bölümün tamamını oynar, sonucu, skoru, isabeti ve kare sürelerini `test_log.txt` dosyasına yazar ve oyunu kapatır. Sessiz çalışır, kaydedilmiş ayarlarınıza dokunmaz.

```powershell
$env:RUSTCOP_BOT = "1"; cargo run --release
```

Son koşu, 1.0 kodu, debug derleme (bağımlılıklar tam optimize):

| | |
|---|---|
| Sonuç | bölüm 64,4 saniyede bitti, 5 canın 5'i duruyor |
| Skor | 42.800 |
| İsabet | 39 atışın 37'si hedefte (%94), 2 Justice Shot |
| Kare hızı | ortalama 239 FPS civarı, 240 FPS sınırı, 33 ms'yi aşan kare yok |
| Donanım | NVIDIA GeForce RTX 4060 Laptop GPU, Vulkan, Windows 11 |

Ortam değişkenleri, hepsi isteğe bağlı:

| Değişken | Etkisi |
|---|---|
| `RUSTCOP_BOT=1` | Test botu bölümü oynar ve `test_log.txt` yazar |
| `RUSTCOP_MUTE` | Herhangi bir değer oyunu, müzik dahil, sessize alır |
| `RUSTCOP_VOLUME` | Ana ses `0`–`100`; yukarıdaki ikisini ezer |
| `RUSTCOP_FPS_CAP` | Kare sınırı, varsayılan `240`; `0` kapatır; ayardaki değeri ezer |
| `RUSTCOP_PRESENT` | Present modu: `mailbox` (varsayılan), `fifo`, `immediate`, `relaxed`, `auto` |
| `RUSTCOP_NOVSYNC=1` | Vsync yok, kare sınırı yok; ölçüm için |
| `RUSTCOP_FFMPEG` | Oyun için değil: `tools/` içindeki ses scriptleri için libvorbis'li ffmpeg yolu |

</details>

<details>
<summary><b>Rust'la oyun yapılır mı?</b></summary>
<br>

Bu proje biraz da bu soruyu cevaplamak için vardı; cevap sonunda şurada kaldı.

**İşe yarayanlar.** Bevy'nin ECS yapısı özellikleri birbirinden ayrı tutuyor. Görünürlük kuralı, vuruş bölgeleri, variller, araba ve test botu, tek bir oyun döngüsüne dağılmış değişiklikler yerine birkaç bağımsız sisteme dönüştü. Baştaki 4.000 satırlık tek dosya bir seferde modüllere bölündüğünde derleyici kopan her bağlantıyı tek tek gösterdi, oyun da ardından eskisiyle birebir aynı davrandı. Performans yalnızca küçük temizlikler istedi: dizüstü GPU'da ortalama 239 FPS civarı. `cargo build` kurulum gerektirmeyen tek bir çalıştırılabilir dosya üretiyor. Oyunun tamamı kod olduğu için otomatik bot testi de kendiliğinden yerine oturdu.

**İşe yaramayanlar.** Editör yok. Bölümdeki her konum kaynak dosyada bir sayı, her görsel kontrol yeni bir derleme demek; bir süre sonra metre cinsinden kafadan hesapta epey ustalaşıyorsunuz. Derleme süreleri çalışma biçiminizi belirliyor; manifest bağımlılıkları bu yüzden ayrı optimize ediyor. Bevy'nin API'si sürümden sürüme hâlâ değişiyor, bu yüzden eğitimler ve cevaplar çabuk eskiyor, hazır cevap da genel olarak az. Görsel, animasyon ve ses tarafındaki araç zinciri Unity, Unreal ya da Godot'nun yanında zayıf kalıyor; 1.0'daki müzik düpedüz bir Python scripti.

**Karar.** Kodla yürüyen, görselleri sade bir oyun için, Rust öğrenmek için ya da kodla düşünen küçük bir ekip için: evet, üstelik keyifli. Ekipte sanatçılar ve tasarımcılar olan, içeriği bol bir oyun ya da kesin teslim tarihi olan bir iş için editörlü bir motor hâlâ en akılcı seçim. Bu, 1.0 itibarıyla cevap; bu proje için son durak.

</details>

<details>
<summary><b>Sınırlar</b></summary>
<br>

- **Tek bölüm.** Beş bölgeli liman; test botu bir dakikadan biraz fazla sürede bitiriyor.
- **Yüzler yakın çekim için.** Gözler ve kaşlar yalnızca yakından okunuyor; limanın öbür ucundan bir yüz birkaç pikselden ibaret.
- **Denendiği kadarıyla yalnız Windows.** Bevy Linux ve macOS'u destekliyor ama oyunu orada henüz deneyen olmadı.
- **Menüler yalnızca Türkçe.** HUD İngilizce.
- **Yalnız fare.** Gamepad ve ışın tabancası desteği yok.
- **Tek ses ayarı.** Müzik ana sesi izler; ayrı bir müzik ayarı yok.

</details>

<details>
<summary><b>Devralacak olana fikirler</b></summary>
<br>

Ben devam etmiyorum; çatallarsanız, hiç yapılmamış olanlar şunlar:

- Daha akıcı karakter animasyonu: yana adım, yukarı ve aşağı nişan
- Menüler için dil seçeneği, önce İngilizce
- Kombo puanlama
- Daha fazla düşman türü ve daha fazla bölüm
- Her durakta daha çeşitli karşılaşma düzenleri ve gerçek bir final
- Linux ve macOS'ta deneme
- Ayrı bir müzik sesi ayarı
- Bir grafik kalitesi ayarı: gölge haritaları (4096² × 4 kademe) ve son işleme (SSAO, TAA, hareket bulanıklığı, bloom) GPU'daki olası darboğaz
- Mankenler için düzgün sınır kutuları; meshlerinde frustum culling şu an kapalı
- Bot koşusunun ötesinde otomatik testler ve bu kodda hiç çalıştırılmamış `cargo clippy` ile ilk bir tarama

</details>

---

Rust Cop [MIT](LICENSE) lisansıyla yayımlanıyor. Proje tamamlandığı için issue ve pull request'ler cevapsız kalabilir; projeyi ileri taşımanın en sağlam yolu çatallamak.

<p align="center"><sub>Kara bayrak altında çalışan küçük bir bağımsız oyun stüdyosu: <a href="https://www.blackflagbytes.com">BlackFlagBytes</a>.</sub></p>
