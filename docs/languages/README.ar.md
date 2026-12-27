<div dir="rtl">

<p align="center">
  <img src="../logo.svg" width="140" alt="Chat Rule Checker">
</p>

<h1 align="center">Chat Rule Checker</h1>

<p align="center">
  يجد الأخطاء والسكربتات المعطلة والكود القابل للاختراق والكود المخفي ومشاكل قواعد الدردشة في لعبتك على Roblox،<br>
  ويشرحها بإنجليزية بسيطة. داخل Roblox Studio مباشرة، ومجانًا.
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
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe"><b>⬇ تنزيل لنظام Windows</b></a><br>
  <a href="https://github.com/Berserker181/chat-rule-checker/releases/latest">الجديد وكل الملفات</a>
</p>

<p align="center"><!-- languages -->
  <a href="../../README.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.de.md">Deutsch</a> · <a href="README.id.md">Bahasa Indonesia</a>
</p>

<p align="center"><img src="../pictures/hero.webp" width="100%" alt="Chat Rule Checker"></p>

<p align="center">
  <a href="#does">ماذا يفعل</a> · <a href="#install">التثبيت</a> · <a href="../guide.md">الدليل (بالإنجليزية)</a> · <a href="#how">كيف يعمل</a> · <a href="#next">الإصدار القادم</a> · <a href="#mac">تستخدم Mac؟</a> · <a href="#help">المساعدة</a>
</p>

> الإضافة والدليل باللغة الإنجليزية. هذه الصفحة ترجمة [للصفحة الإنجليزية](../../README.md).

في كل مشكلة ترى مكانها، ولماذا هي مهمة، وماذا تفعل.

- **يفحص اللعبة كلها،** ويتتبع القيمة من سكربت إلى آخر.
- **لا يغيّر شيئًا أبدًا دون أن يسألك.** ترى كل إصلاح أولًا، ويمكنك التراجع عنه.
- **يبقى الكود على جهازك.** البرنامج لا يستخدم الذكاء الاصطناعي.

<a id="does"></a>

## ماذا يفعل

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/route-dark.webp"><img src="../pictures/route-light.webp" width="100%" alt="يجد ما يمكن أن يستغله المخترقون"></picture>
<h3>يجد ما يمكن أن يستغله المخترقون</h3>
عملات أو ضرر أو أسعار يحددها اللاعب، وعناصر مجانية، وريموتات تسمح لأي شخص بحذف الأشياء. ترى الطريق من اللاعب إلى مكان الضرر، عبر كل سكربت في الوسط.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/warning-dark.webp"><img src="../pictures/warning-light.webp" width="100%" alt="يحذّرك من النماذج المجانية"></picture>
<h3>يحذّرك من النماذج المجانية</h3>
عندما تضيف نموذجًا فيه كود مخفي، يظهر تحذير فورًا. يمكنك رؤية الكود أو حذف النموذج أو الاحتفاظ به.</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/fix-dark.webp"><img src="../pictures/fix-light.webp" width="100%" alt="يعرض الإصلاح قبل أن يغيّر أي شيء"></picture>
<h3>يعرض الإصلاح قبل أن يغيّر أي شيء</h3>
للمشاكل البسيطة زر <b>Fix it</b>. ولغيرها يكتب <b>Ask your AI</b> سؤالًا يمكنك لصقه في أي ذكاء اصطناعي.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/filters-dark.webp"><img src="../pictures/filters-light.webp" width="100%" alt="يجعل القائمة الطويلة سهلة الاستخدام"></picture>
<h3>يجعل القائمة الطويلة سهلة الاستخدام</h3>
ابحث وصفِّ النتائج واحفظ عمليات بحثك. تتحدث القائمة تلقائيًا أثناء عملك، وتضاف إليها الأخطاء التي تظهر عند تجربة اللعبة.</td>
</tr>
</table>

<sub>تعرض الصور لوحة الإضافة الحقيقية مع لعبة اختبار صغيرة. وهي مرسومة من كود الإضافة، خارج Studio.</sub>

### كل ما يبحث عنه

| ما يجده | أمثلة |
|---|---|
| **قواعد الدردشة** | نص لاعبين يظهر دون فلترة، وحدود دقيقة واحدة ناقصة أو قصيرة جدًا، ونظام الدردشة القديم، وأدوات المشرفين التي يمكنها إرسال رسائل، وكل مربع يمكن للاعبين الكتابة فيه |
| **كود قابل للاختراق** | عملات أو ضرر أو أسعار يحددها اللاعب، وعناصر مزيفة، وعناصر مجانية، وضرب أي لاعب أو طرده، وحذف أي شيء، وعناصر مدفوعة تُمنح في المكان الخطأ |
| **كود مخفي** | سكربتات تحمّل كودًا آخر (حتى لو كان متنكرًا)، وسكربتات تنسخ نفسها، وكود مدفوع بعيدًا عن النظر، وكود مشوّش عمدًا، وسكربتات بلا اسم أو بأسماء فيروسات معروفة |
| **سكربتات معطلة** | كود لا يستطيع Roblox قراءته فلا يعمل منه شيء، وأسطر تتوقف دائمًا بخطأ، مثل اسم مكتوب بشكل خاطئ |
| **أخطاء** | تقدم يضيع عندما يفشل الحفظ أو التحميل أو يُغلق الخادم، وحلقات تجمّد اللعبة أو تتراكم، وإحصائيات تتغير في الجهة الخطأ، وفلتر نص قديم لم يعد يُرجع شيئًا |
| **روابط معطلة** | دوال غير موجودة في الوحدة التي تُستدعى منها، والخلط بين `.` و `:`، ووحدات تنتظر بعضها إلى الأبد، وريموتات لا يستمع إليها أحد، وإرسال اللاعب مرتين |
| **نقاط الظهور والأدوات** | نقاط ظهور مسدودة أو غير مثبتة أو خارج العالم أو لا يستطيع أحد استخدامها، وأدوات لا يمكن حملها، وسكربتات في مكان لا تعمل فيه أبدًا |
| **تجربة اللعبة** | أخطاء توقف سكربتًا أثناء التجربة، ولاعبون يظهرون في المكان الخطأ أو يسقطون أو يموتون فورًا |
| **تغييرات 2027** | كود الدردشة وكود الشخصيات الذي يقول Roblox إنه سيتوقف عن العمل |

<details>
<summary><b>معنى التصنيفات</b></summary>

| التصنيف | المعنى |
|---|---|
| **Fix this** | يبدو كشيء لا تسمح به قواعد الدردشة المكتوبة لدى Roblox |
| **Hackable** | من المرجح أن يستطيع غشّاش استغلاله |
| **Hidden code** | كود تصعب رؤيته أو يُحمَّل من مكان آخر، وهذا ما تفعله الأبواب الخلفية غالبًا |
| **Bug** | من المرجح أن يعطل لعبتك أو يُفقد اللاعبين تقدمهم |
| **Check this** | قد تكون مشكلة. عليك أن تنظر بنفسك |
| **February 2027** | قد يتعطل عندما يغيّر Roblox شخصيات R15 في 18 فبراير 2027 |
| **May 2027** | يذكر Roblox أنه غير مدعوم في نظام الدردشة الجديد |

</details>

<a id="install"></a>

## التثبيت

1. **نزّل** [ChatRuleChecker.exe](https://github.com/Berserker181/chat-rule-checker/releases/latest/download/ChatRuleChecker.exe) وافتحه. يضع الإضافة في Roblox Studio بدلًا عنك.
2. **انقر OK** في الرسالة. يبقى البرنامج يعمل في الخلفية دون نافذة.
3. **افتح لعبتك** في Studio. إذا كان Studio مفتوحًا من قبل، فأعد تشغيله أولًا.
4. **انقر Check game** في تبويب **Plugins**، ثم **Check my game**. إذا سألك Studio هل يُسمح للإضافة بالاتصال بـ `localhost`، فاسمح بذلك: هذا جهازك أنت.

قد يحذّر Windows من أنه لا يعرف صانع البرنامج، لأنه غير موقّع. توضح [صفحة الإصدار](https://github.com/Berserker181/chat-rule-checker/releases/latest) كيف تتأكد من أن ملفك هو الأصلي. إذا ذكر التحذير اسم فيروس أو تهديد، فلا تفتح الملف، و[أخبرنا](https://github.com/Berserker181/chat-rule-checker/issues).

**أول مرة؟** يرشدك [الدليل (بالإنجليزية)](../guide.md) خطوة بخطوة في أول فحص. وفيه أيضًا نصائح للألعاب الكبيرة وأمثلة بالكود.

<a id="how"></a>

## كيف يعمل

في اللعبة الكبيرة يكون الخطأ غالبًا في سكربت غير الذي يظهر فيه الضرر. يبدو كل سكربت سليمًا عندما تقرؤه وحده. لذلك يتعلم البرنامج أولًا كيف ترتبط كل سكربتاتك، ثم يتتبع ما يرسله اللاعبون حتى يحدث شيء سيئ.

<p align="center"><img src="../checker-trace.svg" alt="ShopRemote, ShopService, Wallet"></p>

يفهم طرقًا كثيرة لبناء الألعاب: الوحدات والأصناف، والأصناف التي توسّع أصنافًا أخرى، والإشارات، وجداول الأوامر، وKnit، والأوامر، والمخازن مع reducers و middleware، والوسوم، والمكونات، والخصائص، وكائنات القيم، والطوابير، والجداول المشتركة. عندما تأتي عدة مشاكل من الدالة نفسها، يخبرك أين تلتقي، فقد يحلها كلها إصلاح واحد.

### ما الذي بنيناه

الإضافة هي الجزء الذي تراه. أما الفحص فيقوم به برنامجنا الخاص المكتوب بلغة Rust.

<p align="center"><img src="../checker-map.svg" alt="Roblox Studio, Rust"></p>

| ماذا | بالأرقام والحقائق |
|---|---|
| **السرعة** | 2,000 سكربت فيها 277,000 سطر في نحو ثانية واحدة |
| **محرك Luau خاص بنا** | يقرأ Luau، لغة سكربتات Roblox، وينفذها. بعض الأجزاء، مثل الترتيب ومطابقة الأنماط، [تتبع كود Luau المفتوح المصدر](../../sharp-luau/NOTICE) |
| **Rust آمن** | لا يوجد أي كود `unsafe`. المترجم يرفضه |
| **الاختبارات** | 196 اختبارًا للإضافة في Studio محاكى، و18,900 سكربت تالف يجب ألا تُسقط البرنامج. تعمل الاختبارات على Windows و Linux و Mac |

يعمل المحرك أيضًا دون Studio. يجد [`sharp-luau`](../../sharp-luau) الأخطاء في ملفات Luau وينفذها من سطر الأوامر:

<p align="center"><img src="../pictures/terminal.webp" width="760" alt="sharp-luau check, sharp-luau run"></p>

<a id="next"></a>

## الإصدار القادم

نختبر الآن الإصدار القادم. **هو غير موجود في التنزيل بعد.** يمكنك متابعته في الفرع [`better-plugin`](https://github.com/Berserker181/chat-rule-checker/tree/better-plugin).

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-causes-dark.webp"><img src="../pictures/next-causes-light.webp" width="100%" alt="سبب واحد، بند واحد"></picture>
<h3>سبب واحد، بند واحد</h3>
إذا استدعى 20 سكربتًا الدالة الخاطئة نفسها، تذكر القائمة ذلك مرة واحدة، مع رابط لكل مكان.</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="../pictures/next-gaps-dark.webp"><img src="../pictures/next-gaps-light.webp" width="100%" alt="ما لم يُفحص"></picture>
<h3>ما لم يُفحص</h3>
يخبرك البرنامج بالأماكن التي لم يستطع النظر فيها، حتى لا تعِدك القائمة الفارغة بأكثر مما ينبغي.</td>
</tr>
</table>

- **بعد أي تعديل** يفحص فقط السكربتات التي قد يؤثر فيها.
- **منذ آخر فحص لك:** تذكر القائمة ما هو جديد، وما عاد، وما قمت بحله.
- **أخطاء أكثر يجدها وإنذارات كاذبة أقل،** لأنه يحسب القيم ويتتبع كل مسار في الكود.

القائمة الكاملة في [الجديد (بالإنجليزية)](https://github.com/Berserker181/chat-rule-checker/blob/better-plugin/CHANGELOG.md).

<a id="cant"></a>

## ما لا يستطيع فعله

- **لا يستطيع أن يعِد بأن لعبتك لن تُحذف أو تُخترق.** لا ينشر Roblox كيف يعمل نظام الكشف لديه.
- قد تفوته أشياء. كل لعبة كبيرة مبنية بشكل مختلف، وأحيانًا لا يستطيع تتبع البيانات. في مجموعتين من الألعاب الكاملة التي لم يرها من قبل، وجد من أول مرة 27 من أصل 62 مشكلة زُرعت عمدًا، مع 21 إنذارًا كاذبًا. وبعد التعلم منها يجد 60 من 62، لكن لعبتك ستكون جديدة عليه أيضًا، فتوقع أن تفوته بعض المشاكل.
- ليس برنامجًا لمكافحة الفيروسات. قد يفلت منه باب خلفي مخفي جيدًا.
- لا يرى الكود الذي يُحمَّل أثناء تشغيل اللعبة، ولا الأماكن الأخرى في اللعبة نفسها.
- قد يخطئ. اقرأ الكود قبل أن تغيّره.
- يغيّر نص السكربتات فقط. لا ينقل أشياء في لعبتك ولا يعيد تسميتها ولا يبنيها.
- بعد أن تغلق Studio، لا يستطيع التراجع عن الإصلاحات القديمة.

يعتمد على وثائق Roblox الرسمية: [إرشادات الدردشة](https://create.roblox.com/docs/chat/guidelines) و[فلترة النص](https://create.roblox.com/docs/ui/text-filtering) و[الأمان](https://create.roblox.com/docs/scripting/security/security-tactics) و[تغيير مايو 2027](https://devforum.roblox.com/t/4948433).

هذا مشروع من المجتمع. لم يصنعه Roblox ولم يوافق عليه.

<a id="help"></a>

## المساعدة

### إذا لم يظهر الزر

- تأكد من أن لعبة مفتوحة، وليس فقط صفحة البداية في Studio.
- ابحث في تبويب **Plugins**، وليس في **Manage Plugins**. تلك النافذة تعرض فقط الإضافات من متجر Roblox.
- أعد تشغيل Studio بعد أن تفتح `ChatRuleChecker.exe`.
- ما زال غير ظاهر؟ نزّل [`ChatRuleChecker.rbxmx`](../../dist/ChatRuleChecker.rbxmx)، وانقر **Plugins Folder** في تبويب Plugins في Studio، وضع الملف في ذلك المجلد، ثم أعد تشغيل Studio.

### إذا قال إن البرنامج لا يعمل

افتح `ChatRuleChecker.exe` مرة أخرى. بعدها تتحدث القائمة تلقائيًا. إذا لم يبدأ، فقد تكون نافذة `sharp-luau` قديمة ما زالت مفتوحة. أغلقها أولًا.

### إذا حدث خطأ آخر

افتح **Help** في اللوحة، وانقر **Copy details for help**، والصق النص في [بلاغ جديد](https://github.com/Berserker181/chat-rule-checker/issues). لا يحتوي على كود ولا على أسماء من لعبتك.

### التحديث أو الإيقاف أو الإزالة

- **التحديث:** نزّل الإصدار الأحدث وافتحه. يحل محل القديم ويحدّث الإضافة.
- **الإيقاف:** افتح البرنامج مرة أخرى وانقر **Cancel**.
- **الإزالة:** أوقفه واحذفه، ثم احذف `ChatRuleChecker.rbxmx` من مجلد الإضافات في Studio.

<a id="mac"></a>

### على Mac

ثبّت [Rust](https://rustup.rs)، وشغّل `cargo build --release` في المجلد `sharp-luau`، ثم ابدأ `target/release/sharp-luau`. يضع هذا الإضافة في Studio أيضًا. اترك نافذته مفتوحة أثناء استخدام الإضافة. تعمل الاختبارات على Mac أيضًا، لكن لم يجربه أحد هناك مع Studio بعد.

## للمطورين

طريقة البناء والاختبار والمساهمة موجودة في [الصفحة الإنجليزية](../../README.md#for-developers) وفي [CONTRIBUTING.md](../../CONTRIBUTING.md).

## الترخيص

[ترخيص MIT](../../LICENSE-MIT) أو [ترخيص Apache 2.0](../../LICENSE-APACHE)، أيهما تفضل (`MIT OR Apache-2.0`).

</div>
