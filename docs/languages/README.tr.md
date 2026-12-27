<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  Roblox oyunundaki hataları, bozuk scriptleri, hacklenebilir kodu, gizli kodu ve sohbet kuralı sorunlarını bulur<br>
  ve basit bir İngilizceyle açıklar. Doğrudan Roblox Studio içinde, üstelik ücretsiz.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/checks-47-e2441b?style=for-the-badge" alt="47 checks">
  <img src="https://img.shields.io/badge/made%20with-Rust-b7410e?style=for-the-badge&amp;logo=rust" alt="Made with Rust">
  <img src="https://img.shields.io/badge/plugin-Luau-2563eb?style=for-the-badge&amp;logo=lua" alt="Plugin in Luau">
  <img src="https://img.shields.io/badge/license-MIT%20or%20Apache%202.0-16a34a?style=for-the-badge" alt="License: MIT or Apache 2.0">
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest"><img src="https://img.shields.io/github/v/release/Berserker181/chat-rule-checker?style=flat&amp;label=version" alt="Newest version"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml"><img src="https://github.com/Berserker181/chat-rule-checker/actions/workflows/test.yml/badge.svg?branch=main" alt="Automatic tests"></a>
  <img src="https://img.shields.io/badge/Windows-one%20download-0078d4?style=flat" alt="Windows: one download">
  <img src="https://img.shields.io/badge/price-free-16a34a?style=flat" alt="Free">
  <a href="https://github.com/Berserker181/chat-rule-checker/stargazers"><img src="https://img.shields.io/github/stars/Berserker181/chat-rule-checker?style=flat&amp;logo=github" alt="Stars on GitHub"></a>
  <a href="https://github.com/Berserker181/chat-rule-checker/commits/main"><img src="https://img.shields.io/github/last-commit/Berserker181/chat-rule-checker?style=flat" alt="Last update"></a>
</p>

<p align="center">
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ Windows için indir</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">Yenilikler ve tüm dosyalar</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">Neler yapar</a> · <a href="#install">Kurulum</a> · <a href="../guide.md">Rehber (İngilizce)</a> · <a href="#how">Nasıl çalışır</a> · <a href="#next">Sonraki sürüm</a> · <a href="#mac">Mac mi kullanıyorsun?</a> · <a href="#help">Yardım</a>
</p>

> Eklenti ve rehber İngilizcedir. Bu sayfa [İngilizce sayfanın](../../README.md) çevirisidir.

Her sorunda nerede olduğunu, neden önemli olduğunu ve ne yapman gerektiğini görürsün.

- **Oyunun tamamını kontrol eder** ve bir değeri scriptten scripte izler.
- **Sormadan hiçbir şeyi değiştirmez.** Her düzeltmeyi önce görürsün ve geri alabilirsin.
- **Kodun bilgisayarında kalır.** Program yapay zekâ kullanmaz.

<a id="does"></a>

## Neler yapar

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="Hackerların kötüye kullanabileceği yerleri bulur"></picture>
<h3>Hackerların kötüye kullanabileceği yerleri bulur</h3>
Oyuncunun belirlediği para, hasar veya fiyatlar, bedava eşyalar ve herkesin bir şeyleri silmesine izin veren remote'lar. Oyuncudan zarara giden yolu, aradaki her scriptle birlikte görürsün.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="Ücretsiz modeller konusunda uyarır"></picture>
<h3>Ücretsiz modeller konusunda uyarır</h3>
Gizli kod içeren bir model eklediğinde hemen bir uyarı çıkar. Koda bakabilir, modeli kaldırabilir veya tutabilirsin.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="Bir şeyi değiştirmeden önce düzeltmeyi gösterir"></picture>
<h3>Bir şeyi değiştirmeden önce düzeltmeyi gösterir</h3>
Basit sorunlarda <b>Fix it</b> düğmesi vardır. Diğerleri için <b>Ask your AI</b>, istediğin yapay zekâya yapıştırabileceğin bir soru yazar.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="Uzun listeyi kolay kullanılır tutar"></picture>
<h3>Uzun listeyi kolay kullanılır tutar</h3>
Ara, filtrele ve aramalarını kaydet. Sen çalışırken liste kendiliğinden güncellenir ve oyun testlerindeki hatalar da eklenir.</td>
</tr>
</table>

<sub>Resimler, eklentinin gerçek panelini küçük bir test oyunuyla gösterir. Studio dışında, eklentinin kodundan çizilmiştir.</sub>

### Aradığı her şey

| Bulduğu | Örnekler |
|---|---|
| **Sohbet kuralları** | filtresiz gösterilen oyuncu metni, eksik veya çok kısa bir dakikalık sınırlar, eski sohbet sistemi, mesaj gönderebilen yönetici araçları ve oyuncuların yazabildiği her kutu |
| **Hacklenebilir kod** | oyuncunun belirlediği para, hasar veya fiyatlar, sahte eşyalar, bedava eşyalar, herkese vurma veya herkesi atma, her şeyi silme ve yanlış yerde verilen ücretli eşyalar |
| **Gizli kod** | başka kod yükleyen scriptler (gizlenmiş olsa bile), kendini kopyalayan scriptler, gözden uzağa itilmiş kod, karıştırılmış kod ve adı boş olan veya bilinen virüs adları taşıyan scriptler |
| **Bozuk scriptler** | Roblox'un okuyamadığı, bu yüzden hiç çalışmayan kod ve yanlış yazılmış bir ad gibi nedenlerle her zaman hatayla duran satırlar |
| **Hatalar** | kaydetme veya yükleme başarısız olduğunda ya da sunucu kapandığında kaybolan ilerleme, oyunu donduran veya biriken döngüler, yanlış tarafta değiştirilen istatistikler ve artık hiçbir şey döndürmeyen eski bir metin filtresi |
| **Kopuk bağlantılar** | çağrıldığı modülde bulunmayan fonksiyonlar, karıştırılan `.` ve `:`, birbirini sonsuza dek bekleyen modüller, kimsenin dinlemediği remote'lar ve iki kez gönderilen oyuncu |
| **Doğma noktaları ve araçlar** | kapalı, sabitlenmemiş, dünyanın dışında kalan veya kimsenin kullanamadığı doğma noktaları, elde tutulamayan araçlar ve asla çalışmayacakları yerde duran scriptler |
| **Oyun testleri** | test ederken bir scripti durduran hatalar ve yanlış yerde beliren, düşen veya hemen ölen oyuncular |
| **2027 değişiklikleri** | Roblox'un çalışmayı bırakacağını söylediği sohbet kodu ve avatar kodu |

<details>
<summary><b>Etiketlerin anlamı</b></summary>

| Etiket | Anlamı |
|---|---|
| **Fix this** | Roblox'un yazılı sohbet kurallarının izin vermediği bir şeye benziyor |
| **Hackable** | Bir hileci bunu büyük olasılıkla kötüye kullanabilir |
| **Hidden code** | Görülmesi zor olan veya başka yerden yüklenen kod. Arka kapılar bunu sık yapar |
| **Bug** | Büyük olasılıkla oyununu bozar veya oyunculara ilerleme kaybettirir |
| **Check this** | Sorun olabilir. Senin bakman gerekir |
| **February 2027** | Roblox 18 Şubat 2027'de R15 avatarlarını değiştirdiğinde bozulabilir |
| **May 2027** | Roblox bunu yeni sohbet sisteminde desteklenmiyor olarak gösteriyor |

</details>

<a id="install"></a>

## Kurulum

1. [ChatRuleChecker.exe](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe) dosyasını **indir** ve aç. Eklentiyi senin için Roblox Studio'ya yerleştirir.
2. Mesajda **OK'e tıkla**. Program penceresiz olarak arka planda çalışmaya devam eder.
3. **Oyununu** Studio'da **aç**. Studio zaten açıksa önce yeniden başlat.
4. **Plugins** sekmesinde **Check game'e tıkla**, sonra **Check my game** düğmesine bas. Studio, eklentinin `localhost` adresine bağlanıp bağlanamayacağını sorarsa izin ver: orası senin kendi bilgisayarın.

Program imzalı olmadığı için Windows, onu kimin yaptığını bilmediğini söyleyebilir. [Sürüm sayfası](https://github.com/Berserker181/chat-rule-checker/releases/latest), dosyanın gerçek olup olmadığını nasıl anlayacağını gösterir. Uyarıda bir virüs veya tehdit adı geçiyorsa dosyayı açma ve [bize haber ver](https://github.com/Berserker181/chat-rule-checker/issues).

**İlk kez mi kullanıyorsun?** [Rehber (İngilizce)](../guide.md) ilk kontrolünü adım adım anlatır. Büyük oyunlar için ipuçları ve kodlu örnekler de içerir.

<a id="how"></a>

## Nasıl çalışır

Büyük bir oyunda hata çoğu zaman zararın olduğu scriptte değil, başka bir scripttedir. Tek başına okuduğunda her script doğru görünür. Bu yüzden program önce tüm scriptlerinin nasıl bağlandığını öğrenir, sonra oyuncuların gönderdiklerini kötü bir şey olana kadar izler.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

Oyun kurmanın birçok yolunu anlar: modüller ve sınıflar, başka sınıfları genişleten sınıflar, sinyaller, eylem tabloları, Knit, komutlar, reducer ve middleware kullanan store'lar, etiketler, bileşenler, öznitelikler, değer nesneleri, kuyruklar ve paylaşılan tablolar. Birkaç sorun aynı fonksiyondan geliyorsa nerede birleştiklerini söyler. Böylece tek bir düzeltme hepsini çözebilir.

### Ne geliştirdik

Eklenti gördüğün kısımdır. Kontrolü Rust ile yazdığımız kendi programımız yapar.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| Ne | Sayılar ve gerçeklerle |
|---|---|
| **Hız** | 277.000 satırlık 2.000 script yaklaşık bir saniyede |
| **Kendi Luau motorumuz** | Roblox scriptlerinin dili Luau'yu okur ve çalıştırır. Sıralama ve desen eşleştirme gibi birkaç bölüm [Luau'nun açık kaynak kodunu izler](../../sharp-luau/NOTICE) |
| **Güvenli Rust** | Hiç `unsafe` kod yok. Derleyici bunu reddeder |
| **Testler** | Studio benzetiminde 196 eklenti testi ve programı çökertmemesi gereken 18.900 hasarlı script. Testler Windows, Linux ve Mac'te çalışır |

Motor, Studio olmadan da çalışır. [`sharp-luau`](../../sharp-luau), Luau dosyalarındaki hataları bulur ve dosyaları komut satırından çalıştırır:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="next"></a>

## Sonraki sürüm

Şu anda sonraki sürümü test ediyoruz. **Bu sürüm henüz indirmede yok.** Gelişmeleri [`better-plugin`](https://github.com/Berserker181/chat-rule-checker/tree/better-plugin) dalından izleyebilirsin.

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-causes-dark.webp"><img src="../pictures/next-causes-light.webp" width="100%" alt="Tek neden, tek kayıt"></picture>
<h3>Tek neden, tek kayıt</h3>
20 script aynı yanlış fonksiyonu çağırıyorsa liste bunu her yere bir bağlantıyla birlikte yalnızca bir kez söyler.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-gaps-dark.webp"><img src="../pictures/next-gaps-light.webp" width="100%" alt="Kontrol edilmeyenler"></picture>
<h3>Kontrol edilmeyenler</h3>
Program nereye bakamadığını sana söyler. Böylece boş bir liste gereğinden fazla güven vermez.</td>
</tr>
</table>

- **Bir değişiklikten sonra** yalnızca etkilenebilecek scriptleri kontrol eder.
- **Son kontrolünden bu yana:** liste neyin yeni olduğunu, neyin geri geldiğini ve neyi çözdüğünü söyler.
- **Daha çok hata bulur, daha az yanlış alarm verir,** çünkü değerleri hesaplar ve koddaki her yolu izler.

Tam liste [yenilikler sayfasında (İngilizce)](https://github.com/Berserker181/chat-rule-checker/blob/better-plugin/CHANGELOG.md).

<a id="cant"></a>

## Neleri yapamaz

- **Oyununun kaldırılmayacağına veya hacklenmeyeceğine söz veremez.** Roblox, tespit sisteminin nasıl çalıştığını yayımlamıyor.
- Bazı şeyleri kaçırabilir. Her büyük oyun farklı kurulur ve bazen veriyi izleyemez. Daha önce hiç görmediği iki grup eksiksiz oyunda, bilerek yerleştirilmiş 62 sorunun 27'sini ilk denemede buldu ve 21 yanlış alarm verdi. Bunlardan öğrendikten sonra 62 sorunun 60'ını buluyor, ama senin oyunun da onun için yeni olacak. Bu yüzden bazılarını kaçırmasını bekle.
- Virüs tarayıcısı değildir. İyi gizlenmiş bir arka kapı gözünden kaçabilir.
- Oyun çalışırken yüklenen kodu veya aynı oyundaki diğer place'leri göremez.
- Yanılabilir. Değiştirmeden önce kodu oku.
- Yalnızca scriptlerin metnini değiştirir. Oyununda hiçbir şeyi taşımaz, yeniden adlandırmaz veya inşa etmez.
- Studio'yu kapattıktan sonra eski düzeltmeleri artık geri alamaz.

Roblox'un kendi belgelerine dayanır: [sohbet kuralları](https://create.roblox.com/docs/chat/guidelines), [metin filtreleme](https://create.roblox.com/docs/ui/text-filtering), [güvenlik](https://create.roblox.com/docs/scripting/security/security-tactics) ve [Mayıs 2027 değişikliği](https://devforum.roblox.com/t/4948433).

Bu bir topluluk projesidir. Roblox tarafından yapılmamış veya onaylanmamıştır.

<a id="help"></a>

## Yardım

### Düğme görünmüyorsa

- Yalnızca Studio'nun başlangıç sayfasının değil, bir oyunun açık olduğundan emin ol.
- **Manage Plugins** penceresine değil, **Plugins** sekmesine bak. O pencere yalnızca Roblox mağazasındaki eklentileri gösterir.
- `ChatRuleChecker.exe` dosyasını açtıktan sonra Studio'yu yeniden başlat.
- Hâlâ yok mu? [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx) dosyasını indir, Studio'nun Plugins sekmesinde **Plugins Folder** düğmesine tıkla, dosyayı o klasöre koy ve Studio'yu yeniden başlat.

### Programın çalışmadığını söylüyorsa

`ChatRuleChecker.exe` dosyasını yeniden aç. Liste kendiliğinden güncellenir. Başlamıyorsa eski bir `sharp-luau` penceresi hâlâ açık olabilir. Önce onu kapat.

### Başka bir şey ters giderse

Panelde **Help** sayfasını aç, **Copy details for help** düğmesine tıkla ve metni [yeni bir bildirime](https://github.com/Berserker181/chat-rule-checker/issues) yapıştır. İçinde oyunundan kod veya ad bulunmaz.

### Güncelleme, durdurma veya kaldırma

- **Güncelleme:** yeni sürümü indir ve aç. Eskisinin yerini alır ve eklentiyi günceller.
- **Durdurma:** programı yeniden aç ve **Cancel** düğmesine tıkla.
- **Kaldırma:** programı durdur ve sil, ardından Studio'nun eklenti klasöründen `ChatRuleChecker.rbxmx` dosyasını sil.

<a id="mac"></a>

### Mac'te

[Rust](https://rustup.rs) kur, `sharp-luau` klasöründe `cargo build --release` komutunu çalıştır ve `target/release/sharp-luau` programını başlat. Bu da eklentiyi Studio'ya yerleştirir. Eklentiyi kullanırken penceresini açık tut. Testler Mac'te de çalışıyor, ama orada henüz kimse Studio ile denemedi.

## Geliştiriciler için

Derleme, test etme ve katkıda bulunma bilgileri [İngilizce sayfada](../../README.md#for-developers) ve [CONTRIBUTING.md](../../CONTRIBUTING.md) dosyasındadır.

## Lisans

[MIT Lisansı](../../LICENSE-MIT) veya [Apache Lisansı 2.0](../../LICENSE-APACHE), hangisini istersen (`MIT OR Apache-2.0`).
