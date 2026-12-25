import type { LocalizedDoc } from "./types"

/*
 * The public half of SECURITY.md, for someone deciding whether to trust an
 * instance before they read any code. It may say less than SECURITY.md and
 * must never say more, in either language. Changing a default, a header or a
 * limit means changing the code, SECURITY.md and both texts together.
 */
export const SECURITY: LocalizedDoc = {
  en: {
    title: "Security",
    description:
      "What krypta encrypts, what the server can still see, and what this design does not protect against.",
    lead: "Form questions, responses, file attachments, form titles and descriptions are encrypted in the browser before they are sent. The server stores and moves ciphertext and holds no key that opens any of it. That is the whole claim, and it is the only one worth trusting: a database dump, a stolen backup, a compromised host or a subpoena to the operator yields ciphertext for that content. The metadata listed below stays readable, and it includes the email address of every account that has one and which account owns which form.",
    intro: [
      "Your password or account code never reaches the server either. The browser derives a key from it and sends a one-way verifier instead, so it is absent from the wire, from request logs and from the memory of the server.",
    ],
    sections: [
      {
        title: "What the server can still see",
        blocks: [
          {
            kind: "text",
            text: "Zero knowledge is about content. Some metadata is unavoidable if the service is to work at all, and pretending otherwise would be dishonest.",
          },
          {
            kind: "list",
            items: [
              "Which account owns each form, and so the email address of its owner, if the account has one. A private account has no email address: the server holds an account number and the day it was created. The number is random, unless the account began with an email address and was made private later: then the number shows when it was first made. While you are signed in, the session record also holds the exact time you signed in.",
              "That an account exists for an address, and when it was created. The API never confirms this to an unauthenticated caller: registering an address that already exists returns the same response as a fresh signup.",
              "When forms and responses were created, and how many of each exist.",
              "The size of uploaded files, because storage quotas are counted against it. Ciphertext lengths for titles, questions and responses are padded to a floor of 1024 bytes, so those sizes reveal close to nothing.",
              "The close date and response cap of a form, which are readable because a limit the server cannot read is a limit it cannot enforce.",
              "Whether a form is accepting responses, and who collaborates on it in what role.",
              "Which language, English or Arabic, an account's email is written in, because the server has to pick a template before it sends. It is a display preference and says nothing about any form or answer.",
              "TOTP secrets, which must be readable to verify codes. That is an authentication factor rather than form content.",
            ],
          },
        ],
      },
      {
        title: "What this does not protect against",
        blocks: [
          {
            kind: "text",
            text: "These are real limits rather than oversights. Anyone relying on the guarantee above should read them.",
          },
          {
            kind: "limits",
            items: [
              {
                title: "An operator serving modified code",
                body: "The encryption happens in code the server delivers. An operator who changes that code could take keys out of the page before anything is encrypted. No protocol change fixes this. It is the irreducible limit of browser-delivered end-to-end encryption, and it is why the licence is AGPL and why building from source is a supported path: you can run code you have read instead of a binary someone handed you.",
              },
              {
                title: "A weak password, once the database leaks",
                body: "The server stores a hash of a verifier that is itself derived from your password. Someone holding the database can still guess offline. Each guess costs 256 MiB of memory and three passes of Argon2id, and a test pins those numbers so an upgrade cannot lower them, but strong passwords are still load-bearing. Signup requires twelve characters and cannot check more than that, because the server never receives the password to measure it.",
              },
              {
                title: "Losing both your password and your vault recovery code",
                body: "There is no password reset that recovers your data, no administrator who can help, and no key escrow. The vault becomes permanently unreadable. While you can still sign in you can mint a fresh vault recovery code from settings, so losing the code alone is survivable.",
              },
              {
                title: "Losing the account code of a private account",
                body: "A private account has no recovery code and no email to fall back on. If you lose its code and have no passkey, the account and everything in it are gone, and nobody can recover them, including the operator. With a passkey you can still sign in and replace the code in settings.",
              },
              {
                title: "Content validation",
                body: "The server cannot check what it cannot read. There is no MIME sniffing, no magic-number check and no virus scanning on uploads, because the bytes arrive already encrypted. Required fields and conditional questions are enforced in the browser only. Treat a downloaded attachment the way you would treat any file a stranger sent you.",
              },
              {
                title: "Removing a collaborator is not retroactive",
                body: "Removing someone, revoking an invitation or transferring ownership stops future access through the API. It cannot erase keys, ciphertext or plaintext they already copied.",
              },
              {
                title: "A form password is a gate, not encryption",
                body: "A password on a form is checked by the server before it serves the form, takes an answer or accepts a file. The content is still protected by the key in the link, exactly as on a form without one. An operator, or anyone who can write the database, can open the gate, and a weak form password can be guessed offline from a copy of the database. Anyone who got in once keeps what they saw, and the lock does not hide that a form exists.",
              },
              {
                title: "An administrator stopping a form",
                body: "An administrator of an instance can block a form, or suspend the account that owns it. Either stops everyone who has the link from opening or answering it. It never lets the administrator read the form. Members of a blocked form can still read, export and delete what they have.",
              },
              {
                title: "One response per person",
                body: "Submission is anonymous by design, so this is a courtesy enforced in the browser and nothing more. It cannot be enforced without collecting something identifying.",
              },
            ],
          },
        ],
      },
      {
        id: "making-an-account-private",
        title: "Making an email account private",
        blocks: [
          {
            kind: "text",
            text: "An account with an email address can be made private, for good. The server removes the address and the password from it. These are the places an old address can remain:",
          },
          {
            kind: "list",
            items: [
              "Database backups made before, until they are deleted. The backup script keeps copies on the server for 14 days unless the operator changed that, and copies stored elsewhere can be kept longer. An old copy can still be opened with your old password.",
              "The database's own files, until the space is used again. That has no fixed time.",
              "The records of the mail provider that delivered your emails.",
              "Stripe's records, if you ever paid. Stripe can still link them to the account.",
              "What other people already saw, such as your address in a form's member list.",
              "The name on passkeys you saved before, and sign-ins saved by the krypta command-line tool. Remove those passkeys and add them again, and log out of the tool.",
              "The server's short-term memory, for up to an hour: a recent signup for the address, and rate-limit counters stored under a hash of it. The file that memory is saved to can keep them longer, until the server next rewrites it.",
              "The numbers of the account, its passkeys and its form memberships do not hold the address, but they show when each was first made.",
            ],
          },
          {
            kind: "text",
            text: "If being linked to an address could put you in danger, sign up for a new private account instead of making the old one private.",
          },
        ],
      },
      {
        title: "How keys are handled",
        blocks: [
          {
            kind: "text",
            text: "A random 32-byte account key is generated in your browser and sits between your password or account code and everything else. Each unlock method wraps it separately, and those wrapped blobs are all the server stores: your password through Argon2id, your vault recovery code the same way, the account code of a private account through a single hash, and a passkey through its WebAuthn PRF output.",
          },
          {
            kind: "text",
            text: "That account key in turn wraps every form key and the sharing key of the account. Nothing below it is tied to the password, which is why recovering an account re-wraps rather than re-encrypts, and why adding a passkey is a new wrapper rather than a migration.",
          },
          {
            kind: "text",
            text: "Responses are sealed to the public key of a form with X-Wing, the hybrid of ML-KEM-768 and X25519, under XSalsa20-Poly1305. The hybrid is deliberate: a total break of ML-KEM leaves the seal exactly as safe as the X25519 it replaced. In your browser, all of this runs as pure Rust crates from the RustCrypto and dalek-cryptography projects, compiled to WebAssembly. Worth knowing before you depend on it, the post-quantum crates are fixed to exact versions, and their maintainers state that they have never been independently audited, while the XSalsa20-Poly1305 and Salsa20 crates state that they have had no security audit and have not been thoroughly assessed for constant-time operation.",
          },
          {
            kind: "text",
            text: "A collaborator receives a form's keys only from the owner's browser, and only for an address the owner invited or for someone who used a link the owner made. A member added to the database directly gets nothing.",
          },
          {
            kind: "text",
            text: "An invitation link carries a secret the owner's browser makes from their account key. The server is sent only a token derived from that secret, and stores only the token's hash, so it can recognise the link and cannot open it. Using a link sends a tag, made with the secret, over the recipient's own sharing key. The server stores that tag and cannot make one, so it can neither add someone nor put another key in the recipient's place. A link works once, for seven days, and ends if the owner cancels it or the form changes owner. Using one gives no access by itself: the owner's browser checks the tag and asks the owner before it hands over any keys, and the server refuses them for a member who came by a link unless the request repeats that member's tag.",
          },
        ],
      },
      {
        title: "Reporting a vulnerability",
        blocks: [
          {
            kind: "text",
            text: "Report privately through the security advisories of the repository rather than opening a public issue, and please include enough detail to reproduce. If you believe user data is at risk on a running instance, say so in the first line. You are welcome to test against your own instance. Do not test against instances you do not operate.",
          },
          {
            kind: "text",
            text: "The full text, including session lifetimes, the rate-limit table and the upload limits, ships with the source as SECURITY.md.",
          },
        ],
      },
    ],
  },
  ar: {
    title: "الأمان",
    description:
      "ما يشفّره krypta، وما يستطيع الخادم رؤيته رغم ذلك، وما لا يحمي منه هذا التصميم.",
    lead: "تُشفَّر أسئلة النماذج وردودها ومرفقاتها وعناوينها وأوصافها في المتصفح قبل إرسالها. يخزّن الخادم نصًا مشفرًا وينقله ولا يملك أي مفتاح يفتح شيئًا منه. هذا هو الادعاء كله، وهو الوحيد الذي يستحق الثقة: نسخة من قاعدة البيانات أو نسخة احتياطية مسروقة أو خادم مخترق أو أمر قضائي إلى المشغّل لا تُنتج من هذا المحتوى إلا نصًا مشفرًا. أما البيانات الوصفية المذكورة أدناه فتبقى مقروءة، ومنها عنوان بريد كل حساب له بريد، وأي حساب يملك أي نموذج. هذه الصفحة ترجمة للنص الإنجليزي، وعند أي اختلاف بين النصين يُعتمد النص الإنجليزي.",
    intro: [
      "كلمة مرورك أو رمز حسابك لا يصلان إلى الخادم أيضًا. يشتق المتصفح مفتاحًا ويرسل مُحقِّقًا أحادي الاتجاه بدلًا من السر نفسه، فيغيب السر عن الشبكة وعن سجلات الطلبات وعن ذاكرة الخادم.",
    ],
    sections: [
      {
        title: "ما يستطيع الخادم رؤيته رغم ذلك",
        blocks: [
          {
            kind: "text",
            text: "انعدام المعرفة يخص المحتوى. بعض البيانات الوصفية لا مفر منها كي تعمل الخدمة أصلًا، والتظاهر بغير ذلك غير صادق.",
          },
          {
            kind: "list",
            items: [
              "أي حساب يملك كل نموذج، ومن ثم عنوان بريد مالكه إن كان للحساب بريد. ليس للحساب الخاص بريد إلكتروني: يحتفظ الخادم برقم حساب ويوم إنشائه. الرقم عشوائي، إلا إذا بدأ الحساب ببريد إلكتروني ثم حُوّل إلى حساب خاص: عندها يُظهر الرقم متى أُنشئ أول مرة. وما دمت مسجّل الدخول، يحمل سجل الجلسة أيضًا وقت تسجيل دخولك بالضبط.",
              "أن لعنوان بريد حسابًا، ومتى أُنشئ. لا يؤكد الواجهة البرمجية ذلك أبدًا لمن لم يسجّل الدخول: التسجيل بعنوان موجود يعيد الاستجابة نفسها لتسجيل جديد.",
              "متى أُنشئت النماذج والردود، وكم يوجد من كل منهما.",
              "حجم الملفات المرفوعة، لأن حصص التخزين تُحتسب عليه. أما أطوال النصوص المشفرة للعناوين والأسئلة والردود فتُحشى إلى حد أدنى قدره 1024 بايت، لذا لا تكشف أحجامها شيئًا يُذكر.",
              "تاريخ إغلاق النموذج وحد ردوده، وهما مقروءان لأن الحد الذي لا يستطيع الخادم قراءته حد لا يستطيع تطبيقه.",
              "ما إذا كان النموذج يقبل ردودًا، ومن يتعاون عليه وبأي دور.",
              "اللغة، الإنجليزية أو العربية، التي تُكتب بها رسائل حساب ما، لأن الخادم يجب أن يختار قالبًا قبل الإرسال. وهي تفضيل للعرض ولا تقول شيئًا عن أي نموذج أو إجابة.",
              "أسرار TOTP، التي يجب أن تكون مقروءة للتحقق من الرموز. وهذا عامل مصادقة لا محتوى نموذج.",
            ],
          },
        ],
      },
      {
        title: "ما لا يحمي منه هذا التصميم",
        blocks: [
          {
            kind: "text",
            text: "هذه حدود حقيقية لا أوجه إغفال. على كل من يعتمد على الضمان أعلاه أن يقرأها.",
          },
          {
            kind: "limits",
            items: [
              {
                title: "مشغّل يقدّم شيفرة معدَّلة",
                body: "يحدث التشفير في شيفرة يسلّمها الخادم. والمشغّل الذي يغيّر تلك الشيفرة يستطيع سحب المفاتيح من الصفحة قبل أن يُشفَّر أي شيء. لا يعالج هذا أي تغيير في البروتوكول. إنه الحد الذي لا يُختزل للتشفير الطرفي المقدَّم عبر المتصفح، ولهذا الرخصة AGPL ولهذا بناء النسخة من المصدر مسار مدعوم: يمكنك تشغيل شيفرة قرأتها بدل ملف ثنائي سلّمه لك أحد.",
              },
              {
                title: "كلمة مرور ضعيفة، متى تسرّبت قاعدة البيانات",
                body: "يخزّن الخادم تجزئة لمُحقِّق مشتق هو نفسه من كلمة مرورك. ومن يحوز قاعدة البيانات يستطيع التخمين دون اتصال. تكلّف كل محاولة 256 ميبي بايت من الذاكرة وثلاث جولات من Argon2id، وهناك اختبار يثبّت هذه الأرقام كي لا يخفضها أي تحديث، لكن كلمات المرور القوية تبقى حاملة للثقل. يتطلب التسجيل اثني عشر حرفًا ولا يستطيع التحقق من أكثر من ذلك، لأن الخادم لا يتلقى كلمة المرور ليقيسها.",
              },
              {
                title: "فقدان كلمة مرورك ورمز استرداد خزنتك معًا",
                body: "لا توجد إعادة تعيين لكلمة المرور تسترد بياناتك، ولا مسؤول يستطيع المساعدة، ولا إيداع للمفاتيح. تصبح الخزنة غير قابلة للقراءة نهائيًا. ما دمت قادرًا على تسجيل الدخول يمكنك إصدار رمز استرداد جديد للخزنة من الإعدادات، فضياع الرمز وحده يمكن تجاوزه.",
              },
              {
                title: "فقدان رمز الحساب الخاص",
                body: "ليس للحساب الخاص رمز استرداد ولا بريد إلكتروني يُرجع إليه. إذا فقدت رمزه ولم يكن لديك مفتاح مرور، يضيع الحساب وكل ما فيه، ولا يستطيع أحد استرداده، ولا حتى المشغّل. أما مع مفتاح مرور فما زال بإمكانك تسجيل الدخول واستبدال الرمز من الإعدادات.",
              },
              {
                title: "التحقق من المحتوى",
                body: "لا يستطيع الخادم فحص ما لا يقرؤه. لا يوجد استنتاج لنوع MIME ولا فحص للأرقام السحرية ولا مسح للفيروسات على الملفات المرفوعة، لأن البايتات تصل مشفرة أصلًا. وتُفرض الحقول المطلوبة والأسئلة الشرطية في المتصفح فقط. تعامل مع أي مرفق تنزّله كما تتعامل مع أي ملف أرسله إليك غريب.",
              },
              {
                title: "إزالة متعاون ليست بأثر رجعي",
                body: "إزالة أحد أو إلغاء دعوة أو نقل الملكية توقف الوصول مستقبلًا عبر الواجهة البرمجية. ولا تستطيع محو المفاتيح أو النصوص المشفرة أو النصوص الصريحة التي نسخها بالفعل.",
              },
              {
                title: "كلمة مرور النموذج بوابة لا تشفير",
                body: "يتحقق الخادم من كلمة مرور النموذج قبل أن يقدّم النموذج أو يقبل إجابة أو ملفًا. أما المحتوى فيبقى محميًا بالمفتاح الذي في الرابط، تمامًا كما في نموذج بلا كلمة مرور. يستطيع المشغّل، أو أي أحد يستطيع الكتابة في قاعدة البيانات، فتح هذه البوابة، ويمكن تخمين كلمة مرور ضعيفة دون اتصال من نسخة من قاعدة البيانات. ومن دخل مرة يحتفظ بما رآه، والقفل لا يخفي وجود النموذج.",
              },
              {
                title: "إيقاف المسؤول لنموذج",
                body: "يستطيع مسؤول النسخة حجب نموذج، أو إيقاف الحساب الذي يملكه. وكلاهما يمنع كل من لديه الرابط من فتح النموذج أو الإجابة عنه. ولا يتيح ذلك للمسؤول قراءة النموذج أبدًا. ويبقى بإمكان أعضاء النموذج المحجوب قراءة ما لديهم وتصديره وحذفه.",
              },
              {
                title: "رد واحد لكل شخص",
                body: "الإرسال مجهول الهوية بالتصميم، لذا فهذا مجاملة تُفرض في المتصفح لا غير. ولا يمكن فرضه دون جمع شيء يعرّف بالشخص.",
              },
            ],
          },
        ],
      },
      {
        id: "making-an-account-private",
        title: "تحويل حساب بريد إلى حساب خاص",
        blocks: [
          {
            kind: "text",
            text: "يمكن تحويل حساب له بريد إلكتروني إلى حساب خاص، تحويلًا نهائيًا. يزيل الخادم منه العنوان وكلمة المرور. وهذه هي الأماكن التي قد يبقى فيها العنوان القديم:",
          },
          {
            kind: "list",
            items: [
              "النسخ الاحتياطية من قاعدة البيانات التي أُخذت من قبل، إلى أن تُحذف. يحتفظ برنامج النسخ بالنسخ على الخادم 14 يومًا ما لم يغيّر المشغّل ذلك، وقد تُحفظ النسخ المخزّنة في مكان آخر مدة أطول. وما زال يمكن فتح نسخة قديمة بكلمة مرورك القديمة.",
              "ملفات قاعدة البيانات نفسها، إلى أن يُعاد استخدام المساحة. وليس لذلك وقت محدد.",
              "سجلات مزوّد البريد الذي أوصل رسائلك.",
              "سجلات Stripe، إن سبق أن دفعت. وما زال بإمكان Stripe ربطها بالحساب.",
              "ما رآه الآخرون من قبل، مثل عنوانك في قائمة أعضاء أحد النماذج.",
              "الاسم الظاهر على مفاتيح المرور التي حفظتها من قبل، وعمليات الدخول المحفوظة في أداة krypta لسطر الأوامر. أزل تلك المفاتيح وأضفها من جديد، وسجّل الخروج من الأداة.",
              "الذاكرة المؤقتة للخادم، لمدة تصل إلى ساعة: تسجيل حديث بهذا العنوان، وعدّادات تحديد المعدل المخزّنة تحت بصمة مشفّرة (hash) له. وقد يحتفظ بها الملف الذي تُحفظ فيه هذه الذاكرة مدة أطول، إلى أن يعيد الخادم كتابته.",
              "أرقام الحساب ومفاتيح المرور وعضويات النماذج لا تحمل العنوان، لكنها تُظهر متى أُنشئ كل منها أول مرة.",
            ],
          },
          {
            kind: "text",
            text: "إن كان ربطك بعنوان ما قد يعرّضك للخطر، فأنشئ حسابًا خاصًا جديدًا بدلًا من تحويل الحساب القديم.",
          },
        ],
      },
      {
        title: "كيف تُعالَج المفاتيح",
        blocks: [
          {
            kind: "text",
            text: "يُولَّد مفتاح حساب عشوائي من 32 بايت في متصفحك ويقف بين كلمة مرورك أو رمز حسابك وكل شيء آخر. تلفّه كل طريقة فتح على حدة، وهذه الكتل الملفوفة هي كل ما يخزنه الخادم: كلمة مرورك عبر Argon2id، ورمز استرداد خزنتك بالطريقة نفسها، ورمز الحساب الخاص عبر تجزئة واحدة، ومفتاح المرور عبر مخرجات WebAuthn PRF.",
          },
          {
            kind: "text",
            text: "ويلفّ مفتاح الحساب هذا بدوره كل مفتاح نموذج ومفتاح المشاركة الخاص بالحساب. لا شيء تحته مرتبط بكلمة المرور، ولهذا يعيد استرداد الحساب اللفّ لا التشفير، ولهذا إضافة مفتاح مرور غلاف جديد لا ترحيل.",
          },
          {
            kind: "text",
            text: "تُختم الردود بالمفتاح العام للنموذج بخوارزمية X-Wing، وهي هجين من ML-KEM-768 وX25519، تحت XSalsa20-Poly1305. الهجين مقصود: كسر ML-KEM كسرًا كاملًا يترك الختم آمنًا تمامًا كما كان X25519 الذي حلّ محله. ويجري هذا كله في متصفحك عبر حزم مكتوبة بلغة Rust وحدها من مشروعي RustCrypto وdalek-cryptography، مُصرَّفة إلى WebAssembly. ومما يجدر معرفته قبل الاعتماد عليه أن حزم ما بعد الكم مثبّتة على إصدارات محددة، وأن القائمين عليها يذكرون أنها لم تُدقَّق قط تدقيقًا مستقلًا، وأن حزمتي XSalsa20-Poly1305 وSalsa20 تذكران أنهما لم تخضعا لأي تدقيق أمني ولم تُقيَّما تقييمًا وافيًا من حيث ثبات زمن التنفيذ.",
          },
          {
            kind: "text",
            text: "لا يتلقى المتعاون مفاتيح النموذج إلا من متصفح المالك، ولا يكون ذلك إلا لعنوان دعاه المالك أو لشخص استخدم رابطًا أنشأه المالك. ومن يُضاف إلى قاعدة البيانات مباشرة لا يحصل على شيء.",
          },
          {
            kind: "text",
            text: "يحمل رابط الدعوة سرًا يصنعه متصفح المالك من مفتاح حسابه. ولا يُرسل إلى الخادم إلا رمز مشتق من هذا السر، ولا يخزّن الخادم إلا تجزئة ذلك الرمز، فيستطيع التعرف على الرابط ولا يستطيع فتحه. وعند استخدام الرابط تُرسل علامة تحقق مصنوعة بالسر على مفتاح المشاركة الخاص بالمستلم نفسه. يخزّن الخادم هذه العلامة ولا يستطيع صنع مثلها، فلا يمكنه إضافة أحد ولا وضع مفتاح آخر مكان مفتاح المستلم. يعمل الرابط مرة واحدة خلال سبعة أيام، وينتهي إذا ألغاه المالك أو تغيّر مالك النموذج. ولا يمنح استخدامه أي وصول بحد ذاته: يفحص متصفح المالك العلامة ويسأل المالك قبل أن يسلّم أي مفاتيح، ويرفضها الخادم لعضو جاء عبر رابط ما لم يكرر الطلب علامة ذلك العضو.",
          },
        ],
      },
      {
        title: "الإبلاغ عن ثغرة",
        blocks: [
          {
            kind: "text",
            text: "أبلغ بسرية عبر الإشعارات الأمنية للمستودع بدل فتح مشكلة عامة، وأرفق تفاصيل تكفي لإعادة الإنتاج. وإذا رأيت أن بيانات مستخدمين معرضة للخطر على نسخة قيد التشغيل فاذكر ذلك في السطر الأول. أنت مرحّب بالاختبار على نسختك الخاصة. لا تختبر على نسخ لا تديرها.",
          },
          {
            kind: "text",
            text: "النص الكامل، بما فيه أعمار الجلسات وجدول حدود المعدل وحدود الرفع، يأتي مع الشيفرة المصدرية باسم SECURITY.md.",
          },
        ],
      },
    ],
  },
}
