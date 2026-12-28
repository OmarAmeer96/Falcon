// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Arabic (`ar`).
class SAr extends S {
  SAr([String locale = 'ar']) : super(locale);

  @override
  String get appTitle => 'فالكون';

  @override
  String get adaptive => 'اتصالات تكيّفية';

  @override
  String get adaptiveHint => 'يضيف فالكون اتصالًا فقط ما دام يسرّع التنزيل.';

  @override
  String get adaptiveSub =>
      'أضف اتصالًا فقط ما دام يرفع السرعة الكلية. أوقفه لفتح الحد الأقصى دائمًا.';

  @override
  String get addToQueue => 'أضف إلى قائمة الانتظار';

  @override
  String get address => 'العنوان';

  @override
  String get addressHint => 'https://example.com/file.zip';

  @override
  String get atOnce => 'التنزيلات في الوقت نفسه';

  @override
  String get atOnceSub => 'عبر كل قوائم الانتظار. البقية تنتظر دورها.';

  @override
  String autoUpTo(int n) {
    return 'تلقائي · حتى $n';
  }

  @override
  String get batch => 'دفعة';

  @override
  String batchAddN(int n) {
    return 'أضف $n';
  }

  @override
  String batchAdded(int n) {
    return 'أُضيف $n تنزيل إلى قائمة الانتظار.';
  }

  @override
  String batchCount(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n عنوان',
      many: '$n عنوانًا',
      few: '$n عناوين',
      two: 'عنوانان',
      one: 'عنوان واحد',
      zero: 'لا عناوين بعد',
    );
    return '$_temp0';
  }

  @override
  String get batchFolderHint =>
      'تُحفظ الملفات في مجلدات فئاتها ما لم تختر مجلدًا آخر.';

  @override
  String get batchListHint => 'الصق نصًا فيه روابط، رابط أو أكثر في كل سطر.';

  @override
  String get batchListTab => 'قائمة روابط';

  @override
  String get batchPatternHint =>
      'استخدم ‎[1-50]‎ أو ‎[001-120]‎ للأرقام و‎[a-z]‎ للحروف. يمكن استخدام أكثر من نطاق.';

  @override
  String get batchPatternTab => 'نمط';

  @override
  String get batchStartQueue => 'ابدأ قائمة الانتظار';

  @override
  String get batchTitle => 'تنزيل دفعة';

  @override
  String get browse => 'تصفّح';

  @override
  String get cancel => 'إلغاء';

  @override
  String get catCompressed => 'مضغوطة';

  @override
  String get catDocuments => 'مستندات';

  @override
  String get catGeneral => 'عام';

  @override
  String get catMusic => 'صوتيات';

  @override
  String get catPrograms => 'برامج';

  @override
  String get catVideo => 'فيديو';

  @override
  String get category => 'الفئة';

  @override
  String get categoryFolders => 'مجلدات الفئات';

  @override
  String get categoryFoldersSub =>
      'احفظ كل نوع من الملفات في مجلده داخل مجلد التنزيلات.';

  @override
  String get change => 'تغيير';

  @override
  String get changesApply => 'تُطبَّق التغييرات فورًا.';

  @override
  String get checksumHint => 'الصق قيمة MD5 أو SHA-1 أو SHA-256 من الموقع';

  @override
  String get checksumOptional => 'بصمة التحقق (اختيارية)';

  @override
  String get colAdded => 'أُضيف';

  @override
  String get colCategory => 'الفئة';

  @override
  String get colConnections => 'الاتصالات';

  @override
  String get colEta => 'الوقت المتبقي';

  @override
  String get colFolder => 'المجلد';

  @override
  String get colName => 'الاسم';

  @override
  String get colProgress => 'التقدّم';

  @override
  String get colSize => 'الحجم';

  @override
  String get colSpeed => 'السرعة';

  @override
  String get colStatus => 'الحالة';

  @override
  String get connections => 'الاتصالات';

  @override
  String get copyAddress => 'انسخ العنوان';

  @override
  String get delete => 'حذف';

  @override
  String get deleteBody =>
      'ستُزال من القائمة. تبقى الملفات المكتملة على القرص ما لم تحدد المربع.';

  @override
  String get deleteFilesToo => 'احذف الملفات من القرص أيضًا';

  @override
  String deleteManyTitle(int n) {
    return 'حذف $n تنزيلات؟';
  }

  @override
  String deleteOneTitle(String name) {
    return 'حذف $name؟';
  }

  @override
  String get done => 'اكتمل';

  @override
  String get downloadFolder => 'مجلد التنزيلات';

  @override
  String get downloadNow => 'نزّل الآن';

  @override
  String get emptyBody => 'الصق رابطًا، أو أفلته هنا، أو اضغط Ctrl+N.';

  @override
  String get emptyTitle => 'لا شيء هنا بعد';

  @override
  String exactly(int n) {
    return '$n بالضبط';
  }

  @override
  String get expiredLinks => 'الروابط المنتهية';

  @override
  String get expiredLinksSub =>
      'إذا توقف رابط عن العمل، أعطِ فالكون رابطًا جديدًا فيكمل الأجزاء نفسها.';

  @override
  String exportDone(int n) {
    return 'صُدّر $n تنزيل.';
  }

  @override
  String get exportEf2 => 'قائمة EF2 (برامج تنزيل أخرى)';

  @override
  String get exportJson => 'قائمة فالكون (JSON)';

  @override
  String get exportList => 'تصدير';

  @override
  String get exportTxt => 'ملف نصي (عنوان في كل سطر)';

  @override
  String get fixedHint => 'يفتح فالكون هذا العدد من الاتصالات دائمًا.';

  @override
  String get folder => 'المجلد';

  @override
  String get forgetAll => 'انسَ الكل';

  @override
  String freeSpace(String drive, String size) {
    return '$drive متاح $size';
  }

  @override
  String importDone(int n) {
    return 'أُضيف $n تنزيل من القائمة.';
  }

  @override
  String get importFromFile => 'استيراد من ملف…';

  @override
  String get importList => 'استيراد';

  @override
  String get importNone => 'لم تُعثر على روابط تنزيل في هذا الملف.';

  @override
  String importPartly(int n, String error) {
    return 'أُضيف $n. تعذّر بعضها: $error';
  }

  @override
  String get importTypes => 'قوائم التنزيل';

  @override
  String get limitThis => 'حدّد سرعة هذا التنزيل…';

  @override
  String get limitThisTitle => 'حد السرعة لهذا التنزيل';

  @override
  String get limitValue => 'الحد';

  @override
  String limitedTo(String speed) {
    return 'محدود بـ $speed';
  }

  @override
  String get listColumns => 'أعمدة القائمة';

  @override
  String get mbPerHour => 'م.ب في الساعة';

  @override
  String get monthsShort =>
      'يناير,فبراير,مارس,أبريل,مايو,يونيو,يوليو,أغسطس,سبتمبر,أكتوبر,نوفمبر,ديسمبر';

  @override
  String get mostConnections => 'أقصى عدد اتصالات لكل تنزيل';

  @override
  String get mostConnectionsSub =>
      'من 1 إلى 32. بعض الخوادم تحدّ الاتصالات لكل زائر، ويتراجع فالكون عندها.';

  @override
  String moveToQueue(String queue) {
    return 'انقل إلى $queue';
  }

  @override
  String nActive(int n) {
    return '$n نشط';
  }

  @override
  String nConnections(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n اتصال',
      many: '$n اتصالًا',
      few: '$n اتصالات',
      two: 'اتصالان',
      one: 'اتصال واحد',
    );
    return '$_temp0';
  }

  @override
  String get newDownload => 'تنزيل جديد';

  @override
  String get noLimit => 'بلا حد';

  @override
  String get noLimitShort => 'بلا حد';

  @override
  String get noMatches => 'لا تنزيلات تطابق بحثك';

  @override
  String get noQuota => 'بلا حصة';

  @override
  String get notResumable => 'لا يمكن الاستكمال';

  @override
  String get off => 'متوقف';

  @override
  String get openFile => 'افتح الملف';

  @override
  String get openFolder => 'افتح المجلد';

  @override
  String get pause => 'إيقاف مؤقت';

  @override
  String get queue => 'قائمة الانتظار';

  @override
  String get queueAdd => 'قائمة انتظار جديدة';

  @override
  String get queueAtOnce => 'التنزيلات في الوقت نفسه';

  @override
  String get queueAtOnceHint => 'البقية تنتظر دورها بترتيب هذه القائمة.';

  @override
  String get queueDefaultName => 'قائمة انتظار جديدة';

  @override
  String get queueDelete => 'احذف القائمة';

  @override
  String get queueDeleteBody =>
      'تنتقل تنزيلاتها إلى القائمة الرئيسية. لا تُحذف أي ملفات.';

  @override
  String queueDeleteTitle(String name) {
    return 'حذف $name؟';
  }

  @override
  String get queueEdit => 'عدّل القائمة';

  @override
  String get queueName => 'الاسم';

  @override
  String queueRunning(String names, int n) {
    return 'قائمة الانتظار: $names · $n بانتظار';
  }

  @override
  String get queueStart => 'ابدأ القائمة';

  @override
  String get queueStop => 'أوقف القائمة';

  @override
  String queuesStopped(int n) {
    return 'قوائم الانتظار متوقفة · $n بانتظار';
  }

  @override
  String get quota => 'الحصة بالساعة';

  @override
  String quotaLine(String used, String limit) {
    return 'الحصة $used من $limit هذه الساعة';
  }

  @override
  String get quotaSub =>
      'يوقف فالكون التنزيلات حين يُستهلك هذا القدر في ساعة، ويستأنف مع بداية الساعة التالية.';

  @override
  String get quotaValue => 'المسموح';

  @override
  String get rangesOk => 'يدعم الأجزاء';

  @override
  String refreshBody(String name) {
    return 'الصق رابطًا جديدًا لـ $name. يتأكد فالكون أنه الملف نفسه ويكمل من حيث توقف.';
  }

  @override
  String get refreshContinue => 'تابِع';

  @override
  String get refreshLink => 'حدّث الرابط';

  @override
  String get refreshTitle => 'أعطِ رابطًا جديدًا';

  @override
  String rememberForSite(String host) {
    return 'تذكّر الفئة والمجلد لـ $host';
  }

  @override
  String get removeLimit => 'أزل الحد';

  @override
  String get reset => 'إعادة';

  @override
  String get restoreDefaults => 'استعد الافتراضي';

  @override
  String get resumable => 'قابل للاستكمال';

  @override
  String get resume => 'استئناف';

  @override
  String get retries => 'إعادة المحاولة';

  @override
  String get retriesSub => 'ينتظر فالكون مدة أطول بعد كل محاولة فاشلة.';

  @override
  String get retriesValue => '10 محاولات، من ثانية واحدة وتتضاعف';

  @override
  String get save => 'حفظ';

  @override
  String get saveAs => 'احفظ باسم';

  @override
  String get search => 'بحث';

  @override
  String get setAppearance => 'شريط الأدوات والأعمدة';

  @override
  String get setAppearanceSub => 'اختر أزرار شريط الأدوات وأعمدة القائمة.';

  @override
  String get setCategories => 'الفئات';

  @override
  String get setCategoriesSub => 'أين يُحفظ كل نوع من الملفات.';

  @override
  String get setConnections => 'الاتصالات';

  @override
  String get setConnectionsSub => 'كيف يقسّم فالكون كل تنزيل ويعيد المحاولة.';

  @override
  String get setGeneral => 'عام';

  @override
  String get setGeneralSub => 'المظهر واللغة والمجلدات وعمل فالكون مع ويندوز.';

  @override
  String get setSpeed => 'السرعة والحصة';

  @override
  String get setSpeedSub => 'احتفظ ببعض سرعة الإنترنت لبقية الأشياء.';

  @override
  String get settings => 'الإعدادات';

  @override
  String get showDetails => 'لوحة التفاصيل';

  @override
  String get showDetailsSub => 'اعرض الاتصالات وخريطة الأجزاء للتنزيل المحدد.';

  @override
  String get sideAll => 'كل التنزيلات';

  @override
  String get sideCategories => 'الفئات';

  @override
  String get sideCompleted => 'المكتملة';

  @override
  String get sideDownloading => 'قيد التنزيل';

  @override
  String get sideDownloads => 'التنزيلات';

  @override
  String get sideFailed => 'المتعثرة';

  @override
  String get sideQueues => 'قوائم الانتظار';

  @override
  String get sideUnfinished => 'غير المكتملة';

  @override
  String get siteRules => 'المواقع المحفوظة';

  @override
  String get sizeUnknown => 'الحجم غير معروف';

  @override
  String get speedLimit => 'حد السرعة';

  @override
  String get speedLimitSub => 'أقصى ما تستخدمه كل التنزيلات معًا.';

  @override
  String get stChanged => 'تغيّر الملف';

  @override
  String get stChecksum => 'البصمة لا تطابق';

  @override
  String get stCompleted => 'مكتمل';

  @override
  String get stDiskFull => 'القرص ممتلئ';

  @override
  String get stDownloading => 'قيد التنزيل';

  @override
  String get stFailed => 'متعثّر';

  @override
  String get stNeedsLink => 'يحتاج رابطًا جديدًا';

  @override
  String get stPaused => 'متوقف مؤقتًا';

  @override
  String get stQueued => 'في الانتظار';

  @override
  String get stQuota => 'بانتظار الحصة';

  @override
  String get stVerifying => 'يتحقق';

  @override
  String get startQueue => 'ابدأ القائمة';

  @override
  String get stopAll => 'أوقف الكل';

  @override
  String get stopQueue => 'أوقف القائمة';

  @override
  String get theme => 'المظهر';

  @override
  String get themeDark => 'داكن';

  @override
  String get themeLight => 'فاتح';

  @override
  String get themeSystem => 'حسب ويندوز';

  @override
  String todayAt(String time) {
    return 'اليوم $time';
  }

  @override
  String get toolbarButtons => 'أزرار شريط الأدوات';

  @override
  String upToConnections(int n) {
    return 'حتى $n اتصال';
  }

  @override
  String get validatorChecked => 'تم التحقق من ETag';

  @override
  String get yesterday => 'أمس';

  @override
  String get trayShow => 'اعرض فالكون';

  @override
  String get trayPauseAll => 'أوقف الكل مؤقتًا';

  @override
  String get trayResumeAll => 'استأنف الكل';

  @override
  String get trayQuit => 'أغلق فالكون';

  @override
  String get notifyDone => 'اكتمل التنزيل';

  @override
  String notifyFailed(String name) {
    return 'توقف $name';
  }

  @override
  String get notifyLinkCopied => 'نُسخ رابط تنزيل';

  @override
  String get downloadEllipsis => 'تنزيل…';

  @override
  String get dropHere => 'أفلت الروابط هنا لتنزيلها';

  @override
  String get language => 'اللغة';

  @override
  String get clipboardWatch => 'راقب الحافظة';

  @override
  String get clipboardWatchSub => 'حين تنسخ رابط تنزيل، يعرض فالكون تنزيله.';

  @override
  String get closeToTray => 'استمر في العمل من شريط المهام';

  @override
  String get closeToTraySub =>
      'إغلاق النافذة يخفي فالكون بجوار الساعة، والتنزيلات تستمر.';

  @override
  String get startWithWindows => 'ابدأ مع ويندوز';

  @override
  String get startWithWindowsSub =>
      'يبدأ فالكون بجوار الساعة عند تسجيل الدخول، وتعمل قوائم الانتظار.';

  @override
  String get notifyComplete => 'أخبرني حين يكتمل تنزيل';

  @override
  String get notifyError => 'أخبرني حين يتوقف تنزيل بسبب مشكلة';

  @override
  String get playSound => 'شغّل صوتًا حين يكتمل تنزيل';

  @override
  String get fromBrowserNote =>
      'من متصفحك: تُنقل ملفات تعريف الارتباط والصفحة المحيلة، فتعمل الروابط التي تتطلب تسجيل الدخول.';

  @override
  String get downloadVideo => 'تنزيل الفيديو';

  @override
  String get readingVideo => 'جارٍ قراءة جودات الفيديو…';

  @override
  String get quality => 'الجودة';

  @override
  String get needsFfmpeg =>
      'صورة هذا الفيديو وصوته منفصلان. يُنزّلهما Falcon الآن ويدمجهما بعد إعداد FFmpeg في الإعدادات > المتصفح.';

  @override
  String get noDrmNote =>
      'لا تُنزَّل الفيديوهات المحمية (DRM) ولا البث المباشر.';

  @override
  String linksOnPage(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n رابط في الصفحة',
      many: '$n رابطًا في الصفحة',
      few: '$n روابط في الصفحة',
      two: 'رابطان في الصفحة',
      one: 'رابط واحد في الصفحة',
      zero: 'لا روابط في الصفحة',
    );
    return '$_temp0';
  }

  @override
  String get filterLinks => 'تصفية حسب الاسم أو العنوان';

  @override
  String get all => 'الكل';

  @override
  String pickedOf(int picked, int total) {
    return 'تم اختيار $picked من $total';
  }

  @override
  String get selectAll => 'تحديد الكل';

  @override
  String get selectNone => 'إلغاء التحديد';

  @override
  String get categoryFoldersHint =>
      'تُحفظ الملفات في مجلدات فئاتها ما لم تختر مجلدًا آخر.';

  @override
  String downloadCount(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: 'تنزيل $n ملف',
      many: 'تنزيل $n ملفًا',
      few: 'تنزيل $n ملفات',
      two: 'تنزيل ملفين',
      one: 'تنزيل ملف واحد',
      zero: 'تنزيل',
    );
    return '$_temp0';
  }

  @override
  String get setBrowser => 'المتصفح';

  @override
  String get setBrowserSub =>
      'استلام التنزيلات من Chrome وEdge وFirefox وتنزيل الفيديو من الصفحات.';

  @override
  String get browserNotSeen => 'لم تتصل إضافة المتصفح بـ Falcon منذ تشغيله.';

  @override
  String browserSeen(String time) {
    return 'إضافة المتصفح متصلة (آخر اتصال $time).';
  }

  @override
  String get check => 'تحقق';

  @override
  String get installExtensionChrome =>
      'Chrome أو Edge: افتح صفحة الإضافات، وفعّل وضع المطوّر، واختر تحميل إضافة غير مضغوطة، ثم اختر مجلد Chrome وEdge أدناه.';

  @override
  String get installExtensionFirefox =>
      'Firefox: افتح about:debugging واختر This Firefox ثم Load Temporary Add-on واختر manifest.json في مجلد Firefox. يزيلها Firefox عند إغلاقه إلى أن تُوقَّع الإضافة.';

  @override
  String get chromeEdgeFolder => 'مجلد Chrome وEdge';

  @override
  String get firefoxFolder => 'مجلد Firefox';

  @override
  String get takeover => 'استلام تنزيلات المتصفح';

  @override
  String get takeoverSub =>
      'عند تشغيل Falcon تُنزَّل الأنواع أدناه فيه بدل المتصفح. اضغط Alt أثناء النقر على الرابط ليُنزّله المتصفح.';

  @override
  String get askEachDownload => 'السؤال عن كل تنزيل';

  @override
  String get askEachDownloadSub =>
      'إظهار نافذة التنزيل لكل ملف. أوقفه لبدء الملفات مباشرة.';

  @override
  String get takeoverTypes => 'أنواع الملفات';

  @override
  String get takeoverTypesSub => 'الامتدادات مفصولة بمسافات.';

  @override
  String get takeoverMin => 'اترك للمتصفح الملفات الأصغر من (كيلوبايت)';

  @override
  String get skipSites => 'مواقع لا تُستلم تنزيلاتها';

  @override
  String get skipSitesSub => 'تبقى تنزيلاتها في المتصفح.';

  @override
  String get alwaysSites => 'استلم دائمًا من هذه المواقع';

  @override
  String get alwaysSitesSub => 'أي نوع ملف من هذه المواقع يأتي إلى Falcon.';

  @override
  String get videoButton => 'زر تنزيل الفيديو';

  @override
  String get videoButtonSub =>
      'إظهار زر في الصفحات التي فيها فيديو، وسرد الفيديوهات في قائمة الإضافة.';

  @override
  String get ffmpeg => 'FFmpeg (لدمج الصورة والصوت)';

  @override
  String get ffmpegMissing =>
      'غير موجود. تنتظر الفيديوهات التي صورتها وصوتها منفصلان حتى إعداده.';

  @override
  String ffmpegFound(String path) {
    return 'يُستخدم $path';
  }

  @override
  String get chooseFfmpeg => 'اختيار ffmpeg.exe';

  @override
  String get ffmpegWhere =>
      'لا يتضمن Falcon برنامج FFmpeg. تجد نسخ Windows على ffmpeg.org: فك ضغط إحداها واختر ffmpeg.exe هنا، أو ضعه بجانب falcon.exe.';

  @override
  String get tbScheduler => 'الجدولة';

  @override
  String get tbGrabber => 'جامع المواقع';

  @override
  String get schedTitle => 'الجدولة';

  @override
  String get schedStartAt => 'البدء في';

  @override
  String get schedStopAt => 'الإيقاف في';

  @override
  String get schedDays => 'الأيام';

  @override
  String get schedOnce => 'مرة واحدة، في';

  @override
  String get schedEnabled => 'استخدام هذه الجدولة';

  @override
  String get schedAfterDone => 'عند انتهاء قائمة الانتظار';

  @override
  String get afterNothing => 'لا شيء';

  @override
  String get afterQuit => 'إغلاق Falcon';

  @override
  String get afterSleep => 'السكون';

  @override
  String get afterHibernate => 'الإسبات';

  @override
  String get afterShutdown => 'إيقاف التشغيل';

  @override
  String get schedSync => 'فحص الملفات المكتملة بحثًا عن تغييرات';

  @override
  String get schedSyncSub => 'يعيد تنزيل أي ملف تغيّر على الخادم';

  @override
  String get syncOff => 'متوقف';

  @override
  String get syncM30 => 'كل 30 دقيقة';

  @override
  String get syncH1 => 'كل ساعة';

  @override
  String get syncH6 => 'كل 6 ساعات';

  @override
  String get syncD1 => 'كل يوم';

  @override
  String get startNow => 'ابدأ الآن';

  @override
  String get stopNow => 'أوقف الآن';

  @override
  String get removeSchedule => 'إزالة الجدولة';

  @override
  String get dayMon => 'الإثنين';

  @override
  String get dayTue => 'الثلاثاء';

  @override
  String get dayWed => 'الأربعاء';

  @override
  String get dayThu => 'الخميس';

  @override
  String get dayFri => 'الجمعة';

  @override
  String get daySat => 'السبت';

  @override
  String get daySun => 'الأحد';

  @override
  String get whenDoneTitle => 'انتهت قائمة الانتظار';

  @override
  String whenDoneBody(String action, int seconds) {
    return 'سيقوم Falcon بـ$action خلال $seconds ثانية.';
  }

  @override
  String get actSleep => 'وضع الكمبيوتر في وضع السكون';

  @override
  String get actHibernate => 'إسبات الكمبيوتر';

  @override
  String get actShutdown => 'إيقاف تشغيل الكمبيوتر';

  @override
  String get actQuit => 'الإغلاق';

  @override
  String get doItNow => 'نفّذ الآن';

  @override
  String notifySchedStarted(String queue) {
    return 'بدأت $queue حسب الجدولة';
  }

  @override
  String notifySchedStopped(String queue) {
    return 'توقفت $queue حسب الجدولة';
  }

  @override
  String notifySynced(int count) {
    return 'يُعاد تنزيل $count من الملفات المتغيرة';
  }

  @override
  String get zipPreview => 'معاينة المحتويات';

  @override
  String zipTitle(String name) {
    return 'محتويات $name';
  }

  @override
  String get zipDownloadSelected => 'تنزيل المحدد';

  @override
  String zipSelected(int count, String size) {
    return 'تم تحديد $count ملفات، $size';
  }

  @override
  String get zipSelectAll => 'تحديد الكل';

  @override
  String get zipProtected => 'محمي';

  @override
  String zipSaved(int count) {
    return 'تم حفظ $count ملفات';
  }

  @override
  String get zipLoading => 'جارٍ قراءة قائمة الملفات…';

  @override
  String get grabberTitle => 'جامع المواقع';

  @override
  String get grabberNew => 'مشروع جديد';

  @override
  String get grabberEmpty =>
      'لا توجد مشاريع بعد. يجمع المشروع الملفات التي يشير إليها موقع، ويمكنه حفظ نسخة من صفحاته لقراءتها دون اتصال.';

  @override
  String get grabberRun => 'تشغيل';

  @override
  String get grabberStop => 'إيقاف';

  @override
  String get grabberEdit => 'تعديل';

  @override
  String grabberRunning(int pages, int files) {
    return 'جارٍ قراءة الصفحات: $pages صفحة، $files ملف';
  }

  @override
  String grabberDone(int added, int pages) {
    return 'آخر تشغيل: أضيف $added ملف جديد (قُرئت $pages صفحة)';
  }

  @override
  String grabberFailed(String message) {
    return 'توقف: $message';
  }

  @override
  String get grabberNever => 'لم يُشغّل بعد';

  @override
  String grabberLastRun(String when) {
    return 'آخر تشغيل $when';
  }

  @override
  String get gName => 'الاسم';

  @override
  String get gStart => 'عنوان البداية';

  @override
  String get gDepth => 'تتبع الروابط';

  @override
  String get gDepthSub => 'كم رابطًا بعيدًا عن صفحة البداية';

  @override
  String get gTypes => 'أنواع الملفات';

  @override
  String get gTypesHint => 'مثلًا: pdf zip jpg';

  @override
  String get gSameSite => 'البقاء في هذا الموقع';

  @override
  String get gExclude => 'تخطي العناوين التي تحتوي على';

  @override
  String get gMaxPages => 'أقصى عدد للصفحات';

  @override
  String get gOffline => 'حفظ نسخة من الصفحات للقراءة دون اتصال';

  @override
  String get gRepeat => 'إعادة التشغيل';

  @override
  String get repeatNever => 'أبدًا';

  @override
  String get repeat6h => 'كل 6 ساعات';

  @override
  String get repeatDaily => 'كل يوم';

  @override
  String get repeatWeekly => 'كل أسبوع';

  @override
  String get gRobotsNote =>
      'يتبع Falcon ملف robots.txt لكل موقع، وينتظر بين الصفحات، ولا يشغّل نصوص الصفحات.';

  @override
  String get setNetwork => 'الشبكة';

  @override
  String get setNetworkSub => 'الوكيل وبيانات الدخول المحفوظة';

  @override
  String get proxy => 'الوكيل';

  @override
  String get proxyOff => 'بدون';

  @override
  String get proxySystem => 'إعدادات Windows';

  @override
  String get proxyManual => 'يدوي';

  @override
  String get proxySystemSub =>
      'يستخدم إعدادات الوكيل في Windows، بما فيها نصوص الإعداد والاكتشاف التلقائي.';

  @override
  String get proxyHttp => 'وكيل HTTP';

  @override
  String get proxyHttps => 'وكيل HTTPS';

  @override
  String get proxySocks => 'وكيل SOCKS5';

  @override
  String get proxyBypass => 'الاتصال المباشر بـ';

  @override
  String get proxyHint => 'المضيف:المنفذ';

  @override
  String get proxyCheck => 'فحص عنوان';

  @override
  String proxyResult(String result) {
    return 'سيستخدم Falcon: $result';
  }

  @override
  String get proxyDirect => 'اتصال مباشر';

  @override
  String get logins => 'بيانات الدخول المحفوظة';

  @override
  String get loginsSub =>
      'تُحفظ في مدير بيانات الاعتماد في Windows وتُستخدم عندما يطلب موقع من Falcon تسجيل الدخول. تُرسل البيانات فقط إلى الموقع الذي تكتبه؛ اكتب ‎*.example.com لتشمل نطاقاته الفرعية. مواقع شبكتك المحلية التي تستخدم تسجيل دخول Windows تعمل بحسابك في Windows.';

  @override
  String get loginAdd => 'إضافة بيانات دخول';

  @override
  String get loginSite => 'الموقع';

  @override
  String get loginUser => 'اسم المستخدم';

  @override
  String get loginPassword => 'كلمة المرور';

  @override
  String get loginsEmpty => 'لا توجد بيانات دخول محفوظة';

  @override
  String get setSafety => 'الأمان';

  @override
  String get setSafetySub => 'فحص الفيروسات عند انتهاء التنزيل';

  @override
  String get scanOn => 'فحص التنزيلات المكتملة';

  @override
  String get scanOnSub => 'يُعلَّم الملف الذي يكتشفه الفاحص على أنه فاشل.';

  @override
  String get scanWith => 'الفاحص';

  @override
  String get scanDefender => 'أمن Windows';

  @override
  String get scanOther => 'برنامج آخر';

  @override
  String get scanProgram => 'البرنامج';

  @override
  String scanArgs(Object file) {
    return 'الوسائط ($file هو الملف المنزّل)';
  }

  @override
  String get scanNoDefender =>
      'لم يُعثر على فاحص أمن Windows في هذا الكمبيوتر.';

  @override
  String get setUpdates => 'التحديثات';

  @override
  String get setUpdatesSub => 'الإصدارات الجديدة من GitHub';

  @override
  String updVersion(String version) {
    return 'لديك Falcon $version';
  }

  @override
  String get updToken => 'رمز الوصول إلى GitHub';

  @override
  String get updTokenSub =>
      'ما دام مستودع المشروع خاصًا، يحتاج Falcon إلى رمز GitHub يمكنه قراءته (دقيق الصلاحيات، قراءة المحتويات فقط). يُحفظ في مدير بيانات الاعتماد في Windows.';

  @override
  String get updTokenSaved => 'تم حفظ رمز';

  @override
  String get updTokenSave => 'حفظ الرمز';

  @override
  String get updTokenRemove => 'إزالة الرمز';

  @override
  String get updAuto => 'التحقق مرة يوميًا';

  @override
  String get updCheck => 'تحقق الآن';

  @override
  String get updChecking => 'جارٍ التحقق…';

  @override
  String get updUpToDate => 'Falcon محدَّث';

  @override
  String updAvailable(String version) {
    return 'الإصدار $version من Falcon متاح';
  }

  @override
  String get updInstall => 'تثبيت وإعادة التشغيل';

  @override
  String get updInstalling => 'جارٍ تنزيل التحديث…';

  @override
  String browserWaiting(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n تنزيل آخر من متصفحك',
      many: '$n تنزيلًا آخر من متصفحك',
      few: '$n تنزيلات أخرى من متصفحك',
      two: 'تنزيلان آخران من متصفحك',
      one: 'تنزيل آخر من متصفحك',
      zero: 'لا تنزيلات أخرى من متصفحك',
    );
    return '$_temp0';
  }

  @override
  String browserFull(int n) {
    return 'يوجد $n تنزيل في الانتظار في Falcon. ستبقى التنزيلات الجديدة في متصفحك.';
  }

  @override
  String get browserAgain =>
      'أغلقت هذا التنزيل في Falcon قبل لحظات، لذلك سيبقى في متصفحك.';

  @override
  String browserProblem(String reason) {
    return 'لا يستطيع متصفحك الوصول إلى Falcon: $reason';
  }

  @override
  String notifyMore(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n تنزيل آخر اكتمل أو توقف',
      many: '$n تنزيلًا آخر اكتمل أو توقف',
      few: '$n تنزيلات أخرى اكتملت أو توقفت',
      two: 'تنزيلان آخران اكتملا أو توقفا',
      one: 'تنزيل آخر اكتمل أو توقف',
      zero: 'لا تنزيلات أخرى',
    );
    return '$_temp0';
  }

  @override
  String get updPage => 'فتح صفحة التنزيل';

  @override
  String get updByHand => 'لا يستطيع Falcon التحقق من مصدره، لذا ثبّته بنفسك.';

  @override
  String get startSafe =>
      'توقف Falcon فجأة في آخر مرتين بدأ فيهما. كل شيء متوقف مؤقتًا الآن، والمتصفح يحتفظ بتنزيلاته. استأنف تنزيلاتك من هنا، وأعد تفعيل المتصفح من الإعدادات > المتصفح.';

  @override
  String get startRestored =>
      'كانت قائمة التنزيلات تالفة، ففتح Falcon أحدث نسخة منها (عمرها بضعة أيام على الأكثر).';

  @override
  String startSettingsProblem(String error) {
    return 'تعذر على Falcon تطبيق إعدادات الشبكة والأمان، لذلك لن يبدأ أي تنزيل: $error راجع الإعدادات ثم شغّل Falcon من جديد.';
  }

  @override
  String get startEmpty =>
      'كانت قائمة التنزيلات تالفة ولا توجد نسخة منها، لذا تبدأ فارغة. ملفاتك التي نزّلتها ما زالت موجودة.';

  @override
  String get startFailed => 'تعذّر بدء Falcon';

  @override
  String get startFailedSub =>
      'أغلق هذه النافذة ثم أعد تشغيل الجهاز وحاول مرة أخرى. ملفاتك التي نزّلتها لم تتأثر.';
}
