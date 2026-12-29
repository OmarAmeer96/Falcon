import 'dart:convert';
import 'dart:io';

/// Everything the user can change. Stored as JSON next to the downloads (SQLite meta table).
class AppSettings {
  const AppSettings({
    this.theme = 'dark',
    this.locale = 'en',
    this.downloadDir = '',
    this.useCategoryFolders = true,
    this.categoryFolders = const {},
    this.connections = 16,
    this.adaptive = true,
    this.maxActive = 3,
    this.speedLimitOn = false,
    this.speedLimitKBps = 1024,
    this.quotaOn = false,
    this.quotaMBPerHour = 5120,
    this.siteRules = const {},
    this.toolbar = defaultToolbar,
    this.columns = defaultColumns,
    this.sortColumn = 'added',
    this.sortAscending = false,
    this.showDetails = true,
    this.clipboardWatch = true,
    this.notifyOnComplete = true,
    this.notifyOnError = true,
    this.minimizeToTray = true,
    this.startWithWindows = false,
    this.startMinimized = false,
    this.playSound = false,
    this.browserTakeover = true,
    this.takeoverTypes = defaultTakeoverTypes,
    this.takeoverMinKB = 0,
    this.takeoverSkipSites = const [],
    this.takeoverAlwaysSites = const [],
    this.browserAsk = true,
    this.videoButton = true,
    this.ffmpegPath = '',
    this.proxyMode = 'system',
    this.proxyHttp = '',
    this.proxyHttps = '',
    this.proxySocks = '',
    this.proxyBypass = '',
    this.scanOn = false,
    this.scanProgram = '',
    this.scanArgs = '{file}',
    this.autoUpdate = true,
  });

  /// 'dark' (default), 'light' or 'system'.
  final String theme;

  /// 'en' or 'ar'.
  final String locale;

  /// Main downloads folder; empty means the default (Downloads\Falcon).
  final String downloadDir;
  final bool useCategoryFolders;

  /// Category key → folder chosen by the user (absolute path).
  final Map<String, String> categoryFolders;
  final int connections;
  final bool adaptive;

  /// Downloads at the same time across all queues (0 = no overall limit).
  final int maxActive;
  final bool speedLimitOn;
  final int speedLimitKBps;
  final bool quotaOn;
  final int quotaMBPerHour;

  /// Site (host) → remembered category and folder.
  final Map<String, SiteRule> siteRules;
  final List<String> toolbar;
  final List<String> columns;
  final String sortColumn;
  final bool sortAscending;
  final bool showDetails;
  final bool clipboardWatch;
  final bool notifyOnComplete;
  final bool notifyOnError;
  final bool minimizeToTray;
  final bool startWithWindows;
  final bool startMinimized;
  final bool playSound;

  /// Browser: take downloads away from the browser (when Falcon is running).
  final bool browserTakeover;

  /// Space-separated file extensions to take over ("zip mp4 r0*").
  final String takeoverTypes;

  /// Leave files smaller than this to the browser (0 = any size).
  final int takeoverMinKB;

  /// Sites whose downloads stay in the browser.
  final List<String> takeoverSkipSites;

  /// Sites whose downloads always come to Falcon, whatever the file type.
  final List<String> takeoverAlwaysSites;

  /// Show the download dialog for each file from the browser (otherwise start right away).
  final bool browserAsk;

  /// Show the "Download this video" button on pages with video.
  final bool videoButton;

  /// FFmpeg file or folder for joining video and sound ('' = find it).
  final String ffmpegPath;

  /// Proxy: 'none', 'system' (Windows' settings) or 'manual'.
  final String proxyMode;
  final String proxyHttp;
  final String proxyHttps;
  final String proxySocks;
  final String proxyBypass;
  final bool scanOn;
  final String scanProgram;
  final String scanArgs;
  final bool autoUpdate;

  /// The proxy settings as the engine reads them.
  Map<String, Object?> proxyConfig() => switch (proxyMode) {
    'none' => {'mode': 'none'},
    'manual' => {
      'mode': 'manual',
      'http': proxyHttp.trim().isEmpty ? null : proxyHttp.trim(),
      'https': proxyHttps.trim().isEmpty ? null : proxyHttps.trim(),
      'socks': proxySocks.trim().isEmpty ? null : proxySocks.trim(),
      'bypass': [for (final b in proxyBypass.split(RegExp(r'[;,\s]+'))) if (b.isNotEmpty) b],
    },
    _ => {'mode': 'system'},
  };

  static const defaultTakeoverTypes =
      '3gp 7z aac ace aif apk arj asf avi bin bz2 deb dmg exe flac flv gz gzip img iso jar lzh m4a m4v mkv mov mp3 mp4 mpeg mpg msi msix msu ogg ogv opus pdf pkg ppt pptx rar rpm sit tar tgz wav webm wma wmv xz z zip zst';

  /// Rules for the browser extension (sent through the native host).
  Map<String, Object?> browserConfig() => {
    'enabled': browserTakeover,
    'types': takeoverTypes.split(RegExp(r'[\s,;]+')).map((e) => e.trim().toLowerCase().replaceFirst(RegExp(r'^\.'), '')).where((e) => e.isNotEmpty).toList(),
    'minSize': takeoverMinKB * 1024,
    'skipSites': takeoverSkipSites,
    'alwaysSites': takeoverAlwaysSites,
    'videoButton': videoButton,
  };

  static const defaultToolbar = ['resume', 'pause', 'stopAll', 'delete', '|', 'startQueue', 'scheduler', 'batch', 'grabber', '|', 'settings'];
  static const allToolbar = ['resume', 'pause', 'stopAll', 'delete', 'startQueue', 'stopQueue', 'scheduler', 'batch', 'grabber', 'import', 'export', 'openFolder', 'settings'];
  static const defaultColumns = ['name', 'size', 'progress', 'speed', 'eta', 'status', 'added'];
  static const allColumns = ['name', 'size', 'progress', 'speed', 'eta', 'status', 'added', 'category', 'connections', 'folder'];

  String get effectiveDownloadDir => downloadDir.isNotEmpty ? downloadDir : defaultDownloadDir();

  /// The folder for a category: the user's choice, else a subfolder of the main folder.
  String folderFor(String category, String folderName) {
    final custom = categoryFolders[category];
    if (custom != null && custom.isNotEmpty) return custom;
    if (!useCategoryFolders || folderName.isEmpty) return effectiveDownloadDir;
    return '$effectiveDownloadDir${Platform.pathSeparator}$folderName';
  }

  AppSettings copyWith({
    String? theme,
    String? locale,
    String? downloadDir,
    bool? useCategoryFolders,
    Map<String, String>? categoryFolders,
    int? connections,
    bool? adaptive,
    int? maxActive,
    bool? speedLimitOn,
    int? speedLimitKBps,
    bool? quotaOn,
    int? quotaMBPerHour,
    Map<String, SiteRule>? siteRules,
    List<String>? toolbar,
    List<String>? columns,
    String? sortColumn,
    bool? sortAscending,
    bool? showDetails,
    bool? clipboardWatch,
    bool? notifyOnComplete,
    bool? notifyOnError,
    bool? minimizeToTray,
    bool? startWithWindows,
    bool? startMinimized,
    bool? playSound,
    bool? browserTakeover,
    String? takeoverTypes,
    int? takeoverMinKB,
    List<String>? takeoverSkipSites,
    List<String>? takeoverAlwaysSites,
    bool? browserAsk,
    bool? videoButton,
    String? ffmpegPath,
    String? proxyMode,
    String? proxyHttp,
    String? proxyHttps,
    String? proxySocks,
    String? proxyBypass,
    bool? scanOn,
    String? scanProgram,
    String? scanArgs,
    bool? autoUpdate,
  }) => AppSettings(
    theme: theme ?? this.theme,
    locale: locale ?? this.locale,
    downloadDir: downloadDir ?? this.downloadDir,
    useCategoryFolders: useCategoryFolders ?? this.useCategoryFolders,
    categoryFolders: categoryFolders ?? this.categoryFolders,
    connections: connections ?? this.connections,
    adaptive: adaptive ?? this.adaptive,
    maxActive: maxActive ?? this.maxActive,
    speedLimitOn: speedLimitOn ?? this.speedLimitOn,
    speedLimitKBps: speedLimitKBps ?? this.speedLimitKBps,
    quotaOn: quotaOn ?? this.quotaOn,
    quotaMBPerHour: quotaMBPerHour ?? this.quotaMBPerHour,
    siteRules: siteRules ?? this.siteRules,
    toolbar: toolbar ?? this.toolbar,
    columns: columns ?? this.columns,
    sortColumn: sortColumn ?? this.sortColumn,
    sortAscending: sortAscending ?? this.sortAscending,
    showDetails: showDetails ?? this.showDetails,
    clipboardWatch: clipboardWatch ?? this.clipboardWatch,
    notifyOnComplete: notifyOnComplete ?? this.notifyOnComplete,
    notifyOnError: notifyOnError ?? this.notifyOnError,
    minimizeToTray: minimizeToTray ?? this.minimizeToTray,
    startWithWindows: startWithWindows ?? this.startWithWindows,
    startMinimized: startMinimized ?? this.startMinimized,
    playSound: playSound ?? this.playSound,
    browserTakeover: browserTakeover ?? this.browserTakeover,
    takeoverTypes: takeoverTypes ?? this.takeoverTypes,
    takeoverMinKB: takeoverMinKB ?? this.takeoverMinKB,
    takeoverSkipSites: takeoverSkipSites ?? this.takeoverSkipSites,
    takeoverAlwaysSites: takeoverAlwaysSites ?? this.takeoverAlwaysSites,
    browserAsk: browserAsk ?? this.browserAsk,
    videoButton: videoButton ?? this.videoButton,
    ffmpegPath: ffmpegPath ?? this.ffmpegPath,
    proxyMode: proxyMode ?? this.proxyMode,
    proxyHttp: proxyHttp ?? this.proxyHttp,
    proxyHttps: proxyHttps ?? this.proxyHttps,
    proxySocks: proxySocks ?? this.proxySocks,
    proxyBypass: proxyBypass ?? this.proxyBypass,
    scanOn: scanOn ?? this.scanOn,
    scanProgram: scanProgram ?? this.scanProgram,
    scanArgs: scanArgs ?? this.scanArgs,
    autoUpdate: autoUpdate ?? this.autoUpdate,
  );

  Map<String, Object?> toJson() => {
    'theme': theme,
    'locale': locale,
    'downloadDir': downloadDir,
    'useCategoryFolders': useCategoryFolders,
    'categoryFolders': categoryFolders,
    'connections': connections,
    'adaptive': adaptive,
    'maxActive': maxActive,
    'speedLimitOn': speedLimitOn,
    'speedLimitKBps': speedLimitKBps,
    'quotaOn': quotaOn,
    'quotaMBPerHour': quotaMBPerHour,
    'siteRules': {for (final e in siteRules.entries) e.key: e.value.toJson()},
    'toolbar': toolbar,
    'columns': columns,
    'sortColumn': sortColumn,
    'sortAscending': sortAscending,
    'showDetails': showDetails,
    'clipboardWatch': clipboardWatch,
    'notifyOnComplete': notifyOnComplete,
    'notifyOnError': notifyOnError,
    'minimizeToTray': minimizeToTray,
    'startWithWindows': startWithWindows,
    'startMinimized': startMinimized,
    'playSound': playSound,
    'browserTakeover': browserTakeover,
    'takeoverTypes': takeoverTypes,
    'takeoverMinKB': takeoverMinKB,
    'takeoverSkipSites': takeoverSkipSites,
    'takeoverAlwaysSites': takeoverAlwaysSites,
    'browserAsk': browserAsk,
    'videoButton': videoButton,
    'ffmpegPath': ffmpegPath,
    'proxyMode': proxyMode,
    'proxyHttp': proxyHttp,
    'proxyHttps': proxyHttps,
    'proxySocks': proxySocks,
    'proxyBypass': proxyBypass,
    'scanOn': scanOn,
    'scanProgram': scanProgram,
    'scanArgs': scanArgs,
    'autoUpdate': autoUpdate,
  };

  String encode() => jsonEncode(toJson());

  static AppSettings decode(String? text) {
    if (text == null || text.isEmpty) return const AppSettings();
    try {
      final j = jsonDecode(text) as Map<String, dynamic>;
      const d = AppSettings();
      T get<T>(String k, T def) => j[k] is T ? j[k] as T : def;
      List<String> list(String k, List<String> def, List<String> allowed) {
        final v = j[k];
        if (v is! List) return def;
        final out = [
          for (final e in v)
            if (e is String && (allowed.contains(e) || e == '|')) e,
        ];
        return out.isEmpty ? def : out;
      }

      return AppSettings(
        theme: get('theme', d.theme),
        locale: get('locale', d.locale),
        downloadDir: get('downloadDir', d.downloadDir),
        useCategoryFolders: get('useCategoryFolders', d.useCategoryFolders),
        categoryFolders: {
          for (final e in (j['categoryFolders'] as Map<String, dynamic>? ?? const {}).entries)
            if (e.value is String) e.key: e.value as String,
        },
        connections: get<int>('connections', d.connections).clamp(1, 32),
        adaptive: get('adaptive', d.adaptive),
        maxActive: get<int>('maxActive', d.maxActive).clamp(0, 32),
        speedLimitOn: get('speedLimitOn', d.speedLimitOn),
        speedLimitKBps: get<int>('speedLimitKBps', d.speedLimitKBps).clamp(1, 10000000),
        quotaOn: get('quotaOn', d.quotaOn),
        quotaMBPerHour: get<int>('quotaMBPerHour', d.quotaMBPerHour).clamp(1, 100000000),
        siteRules: {
          for (final e in (j['siteRules'] as Map<String, dynamic>? ?? const {}).entries)
            if (e.value is Map<String, dynamic>) e.key: SiteRule.fromJson(e.value as Map<String, dynamic>),
        },
        toolbar: list('toolbar', defaultToolbar, allToolbar),
        columns: list('columns', defaultColumns, allColumns),
        sortColumn: get('sortColumn', d.sortColumn),
        sortAscending: get('sortAscending', d.sortAscending),
        showDetails: get('showDetails', d.showDetails),
        clipboardWatch: get('clipboardWatch', d.clipboardWatch),
        notifyOnComplete: get('notifyOnComplete', d.notifyOnComplete),
        notifyOnError: get('notifyOnError', d.notifyOnError),
        minimizeToTray: get('minimizeToTray', d.minimizeToTray),
        startWithWindows: get('startWithWindows', d.startWithWindows),
        startMinimized: get('startMinimized', d.startMinimized),
        playSound: get('playSound', d.playSound),
        browserTakeover: get('browserTakeover', d.browserTakeover),
        takeoverTypes: get('takeoverTypes', d.takeoverTypes),
        takeoverMinKB: get<int>('takeoverMinKB', d.takeoverMinKB).clamp(0, 100000000),
        takeoverSkipSites: [for (final e in (j['takeoverSkipSites'] as List? ?? const [])) if (e is String) e],
        takeoverAlwaysSites: [for (final e in (j['takeoverAlwaysSites'] as List? ?? const [])) if (e is String) e],
        browserAsk: get('browserAsk', d.browserAsk),
        videoButton: get('videoButton', d.videoButton),
        ffmpegPath: get('ffmpegPath', d.ffmpegPath),
        proxyMode: get('proxyMode', d.proxyMode),
        proxyHttp: get('proxyHttp', d.proxyHttp),
        proxyHttps: get('proxyHttps', d.proxyHttps),
        proxySocks: get('proxySocks', d.proxySocks),
        proxyBypass: get('proxyBypass', d.proxyBypass),
        scanOn: get('scanOn', d.scanOn),
        scanProgram: get('scanProgram', d.scanProgram),
        scanArgs: get('scanArgs', d.scanArgs),
        autoUpdate: get('autoUpdate', d.autoUpdate),
      );
    } catch (_) {
      return const AppSettings();
    }
  }
}

class SiteRule {
  const SiteRule({required this.category, required this.folder});
  final String category;
  final String folder;
  Map<String, String> toJson() => {'category': category, 'folder': folder};
  static SiteRule fromJson(Map<String, dynamic> j) => SiteRule(category: j['category'] as String? ?? 'general', folder: j['folder'] as String? ?? '');
}

String defaultDownloadDir() {
  final home = Platform.environment['USERPROFILE'] ?? Platform.environment['HOME'] ?? Directory.systemTemp.path;
  return '$home${Platform.pathSeparator}Downloads${Platform.pathSeparator}Falcon';
}

/// Category keys in sidebar order, with their default folder names.
const categoryOrder = ['video', 'music', 'documents', 'compressed', 'programs', 'general'];
const categoryFolderNames = {'video': 'Video', 'music': 'Music', 'documents': 'Documents', 'compressed': 'Compressed', 'programs': 'Programs', 'general': ''};
