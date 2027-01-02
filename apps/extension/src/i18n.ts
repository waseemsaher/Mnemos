// UI strings stay in the popup. No storage, downloads or browser locale permission.
export type Language = 'en' | 'ar'
export let language: Language = 'en'
export const strings = {
  lock: ['Lock', 'قفل'],
  locked: ['Locked', 'مقفلة'],
  connecting: ['Connecting', 'جارٍ الاتصال'],
  connected: ['Connected', 'متصل'],
  disconnected: ['Disconnected', 'غير متصل'],
  lockingSoon: ['Locking soon', 'سيتم القفل قريبًا'],
  extend: ['Keep open', 'إبقاء الجلسة مفتوحة'],
  reconnect: ['Reconnect', 'إعادة الاتصال'],
  automaticMemory: ['Automatic memory', 'الذاكرة التلقائية'],
  heading: ['Unlock your memory', 'افتح خزنة الذاكرة'],
  vaultHelp: ['Use your default Mnemos vault on this device.', 'استخدم خزنة Mnemos الافتراضية على هذا الجهاز.'],
  passphrase: ['Passphrase', 'عبارة المرور'],
  session: ['Session mode', 'وضع الجلسة'],
  local: ['Local session', 'جلسة محلية'],
  review: ['Review & copy', 'مراجعة ونسخ'],
  incognito: ['Incognito', 'جلسة خفية'],
  localHelp: ['Save and search locally. Copying context is disabled.', 'احفظ وابحث محليًا. نسخ السياق معطّل.'],
  reviewHelp: ['Review context and choose what to copy if the vault permits it.', 'راجع السياق واختر ما تنسخه عندما تسمح الخزنة بذلك.'],
  incognitoHelp: ['Search existing records only. Saving and copying are off.', 'ابحث في السجلات الحالية فقط. الحفظ والنسخ معطّلان.'],
  open: ['Unlock vault', 'فتح الخزنة'],
  projectLabel: ['Project', 'المشروع'],
  choose: ['Choose a project…', 'اختر مشروعًا…'],
  recent: ['Recent projects', 'المشاريع الأخيرة'],
  noneRecent: ['No recent projects available. Reconnect to refresh access.', 'لا توجد مشاريع حديثة متاحة. أعد الاتصال لتحديث الصلاحيات.'],
  actions: ['Actions', 'الإجراءات'],
  search: ['Search', 'بحث'],
  save: ['Save', 'حفظ'],
  prepare: ['Continue', 'متابعة'],
  searchProject: ['Search this project', 'ابحث في هذا المشروع'],
  find: ['Find', 'ابحث'],
  results: ['Search results', 'نتائج البحث'],
  shareable: ['Only records available for sharing appear here.', 'تظهر هنا السجلات المتاحة للمشاركة فقط.'],
  continueThread: ['Continue conversation', 'متابعة المحادثة'],
  source: ['Source', 'المصدر'],
  other: ['Other', 'مصدر آخر'],
  title: ['Title', 'العنوان'],
  titleHint: ['Conversation title', 'عنوان المحادثة'],
  transcript: ['Transcript', 'نص المحادثة'],
  paste: ['Paste text you have permission to save…', 'ألصق نصًا لديك إذن بحفظه…'],
  sensitive: ['Mark sensitive and exclude from context', 'تمييز المحتوى كحسّاس واستبعاده من السياق'],
  saveProject: ['Save to project', 'حفظ في المشروع'],
  focus: ['Focus', 'محور البحث'],
  keywords: ['Optional keywords', 'كلمات مفتاحية اختيارية'],
  clear: ['Clear', 'مسح'],
  detail: ['Detail', 'مستوى التفاصيل'],
  identity: ['L0 · Identity', 'L0 · الهوية'],
  brief: ['L1 · Brief', 'L1 · موجز'],
  progress: ['L2 · Progress', 'L2 · التقدم'],
  technical: ['L3 · Technical', 'L3 · تقني'],
  history: ['L4 · History', 'L4 · السجل'],
  budget: ['Token budget', 'حدّ الرموز'],
  destination: ['Destination reminder', 'تذكير بالوجهة'],
  destinationHint: ['App and account label', 'اسم التطبيق والحساب'],
  destinationHelp: ['For your review only. No website is contacted.', 'للمراجعة فقط. لا يتصل التطبيق بأي موقع.'],
  preview: ['Preview context', 'معاينة السياق'],
  back: ['Back', 'رجوع'],
  target: ['For', 'الوجهة'],
  edit: ['Edit before copying', 'حرّر النص قبل النسخ'],
  sources: ['Sources ({0})', 'المصادر ({0})'],
  reference: ['Conversation {0}, message {1}', 'المحادثة {0}، الرسالة {1}'],
  remove: ['Remove [{0}] and rebuild', 'إزالة [{0}] وإعادة الإعداد'],
  estimate: ['~{0} / {1} tokens', 'نحو {0} من {1} رمز'],
  reviewWarning: ['Check for secrets and unwanted instructions. Your clipboard history may sync to other devices.', 'تحقّق من الأسرار والتعليمات غير المرغوبة. قد تُزامَن الحافظة مع أجهزة أخرى.'],
  copy: ['Copy approved text', 'نسخ النص المعتمَد'],
  noPage: ['No page access', 'لا وصول إلى الصفحات'],
  timeout: ['Locks after 2 minutes', 'قفل تلقائي بعد دقيقتين'],
  privateCloud: ['Private Cloud marks new saves sensitive. Existing records keep their settings.', 'في وضع السحابة الخاصة، تُحفظ الإضافات الجديدة كمحتوى حسّاس. تحتفظ السجلات السابقة بإعداداتها.'],
  privateCloudRead: ['Private Cloud keeps existing sharing settings.', 'تظل إعدادات مشاركة السجلات الحالية كما هي في وضع السحابة الخاصة.'],
  localOnly: ['Local Only blocks context sharing, even in a Review session.', 'وضع الخزنة المحلي فقط يمنع مشاركة السياق حتى في جلسة المراجعة.'],
  readOnly: ['Browser access is read-only for this project.', 'وصول المتصفح إلى هذا المشروع للقراءة فقط.'],
  blockedImport: ['Conversation imports are disabled for this project.', 'استيراد المحادثات معطّل لهذا المشروع.'],
  unlock: ['Cannot unlock. Check your passphrase and default vault.', 'تعذّر فتح الخزنة. تحقّق من عبارة المرور والخزنة الافتراضية.'],
  invalid: ['Check your input or run a fresh search.', 'تحقّق من المدخلات أو ابدأ بحثًا جديدًا.'],
  failed: ['Operation failed. Check the input and retry.', 'تعذّر إكمال العملية. تحقّق من المدخلات وحاول مجددًا.'],
  denied: ['This session mode does not allow that action.', 'وضع الجلسة الحالي لا يسمح بهذا الإجراء.'],
  project: ['Project unavailable. Lock and reconnect to refresh.', 'المشروع غير متاح. اقفل الخزنة وأعد الاتصال للتحديث.'],
  project_access: ['Project access is unavailable or expired. Review browser permissions in Mnemos and reconnect.', 'صلاحية المشروع غير متاحة أو انتهت. راجع أذونات المتصفح في Mnemos ثم أعد الاتصال.'],
  policyChanged: ['Project permissions or privacy changed. Reconnect to review the current settings.', 'تغيّرت صلاحيات المشروع أو الخصوصية. أعد الاتصال لمراجعة الإعدادات الحالية.'],
  noProjects: ['No projects available. Create a project or check browser access in Mnemos.', 'لا توجد مشاريع متاحة. أنشئ مشروعًا أو راجع صلاحيات المتصفح في Mnemos.'],
  too_large: ['Too many results. Narrow your search in the desktop app.', 'النتائج كثيرة جدًا. ضيّق نطاق البحث في تطبيق سطح المكتب.'],
  idle: ['Session locked for inactivity.', 'أُقفلت الجلسة لعدم النشاط.'],
  offline: ['Native host unavailable. Check installation and reconnect.', 'المضيف المحلي غير متاح. تحقّق من التثبيت وأعد الاتصال.'],
  version: ['Update the extension and native host together, then reconnect.', 'حدّث الإضافة والمضيف المحلي معًا ثم أعد الاتصال.'],
  queryLength: ['Use up to 512 bytes of keywords.', 'استخدم كلمات مفتاحية لا تتجاوز 512 بايت.'],
  noHits: ['No shareable results in this project.', 'لا توجد نتائج متاحة للمشاركة في هذا المشروع.'],
  oversize: ['Paste exceeds 128 KiB. Import the file in Mnemos instead.', 'النص يتجاوز 128 كيبي بايت. استورد الملف في Mnemos.'],
  chooseSource: ['Choose a source.', 'اختر مصدرًا.'],
  titleLength: ['Use a title up to 200 bytes.', 'استخدم عنوانًا لا يتجاوز 200 بايت.'],
  pasteLength: ['Paste up to 128 KiB of text.', 'ألصق نصًا لا يتجاوز 128 كيبي بايت.'],
  saved: ['Saved locally. Detected sensitive text stays private.', 'حُفظ محليًا. سيظل النص الحسّاس المكتشَف خاصًا.'],
  savedPrivate: ['Saved locally. Hidden from extension search and context.', 'حُفظ محليًا. لن يظهر في بحث الإضافة أو سياقها.'],
  needDestination: ['Add an app and account reminder.', 'أضف تذكيرًا بالتطبيق والحساب.'],
  empty: ['No shareable context found. Try different keywords.', 'لا يوجد سياق متاح للمشاركة. جرّب كلمات مفتاحية أخرى.'],
  draftEdited: ['Draft edited. Remove unwanted lines directly in your draft.', 'عُدّلت المسودة. احذف الأسطر غير المطلوبة مباشرةً من المسودة.'],
  changed: ['Sources changed. Review a new preview.', 'تغيّرت المصادر. راجع معاينة جديدة.'],
  copied: ['Copied. Check the destination account before pasting.', 'تم النسخ. تحقّق من الحساب المقصود قبل اللصق.'],
  clipboard: ['Clipboard access blocked. Copy the selected text manually.', 'تعذّر الوصول إلى الحافظة. انسخ النص المحدد يدويًا.'],
  tooLong: ['Shorten this draft to fit your budget.', 'اختصر المسودة لتناسب حدّ الرموز.'],
  bidi: ['Remove invisible direction controls before copying.', 'احذف محارف الاتجاه غير المرئية قبل النسخ.'],
  address: ['Remove email addresses before copying.', 'احذف عناوين البريد الإلكتروني قبل النسخ.'],
  secrets: ['Remove possible credentials before copying.', 'احذف بيانات الاعتماد المحتملة قبل النسخ.']
} as const

export type Key = keyof typeof strings

export function t(key: Key, ...numbers: number[]): string {
  return strings[key][language === 'ar' ? 1 : 0].replace(/\{(\d+)\}/g, (_, index) => String(numbers[Number(index)]))
}

// Only static message keys and numeric labels go in attributes. User content
// is always displayed with textContent or a form control's value.
export function label(element: HTMLElement, key: Key, ...numbers: number[]) {
  element.dataset.text = key
  if (numbers.length) element.dataset.numbers = numbers.join(',')
  else delete element.dataset.numbers
  element.textContent = t(key, ...numbers)
}

export function translate(next: Language) {
  language = next
  document.documentElement.lang = next
  document.documentElement.dir = next === 'ar' ? 'rtl' : 'ltr'
  for (const node of document.querySelectorAll<HTMLElement>('[data-text]')) {
    const args = node.dataset.numbers?.split(',').map(Number) ?? []
    node.textContent = t(node.dataset.text as Key, ...args)
  }
  for (const [attr, key] of [['placeholder', 'placeholder'], ['aria-label', 'aria']] as const) {
    for (const node of document.querySelectorAll<HTMLElement>('[data-' + key + ']')) {
      node.setAttribute(attr, t(node.dataset[key] as Key))
    }
  }
  const toggle = document.getElementById('language')!
  toggle.lang = next === 'ar' ? 'en' : 'ar'
  toggle.textContent = next === 'ar' ? 'English' : 'العربية'
}
