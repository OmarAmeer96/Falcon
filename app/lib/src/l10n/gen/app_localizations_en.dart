// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class SEn extends S {
  SEn([String locale = 'en']) : super(locale);

  @override
  String get appTitle => 'Falcon';

  @override
  String get adaptive => 'Adaptive connections';

  @override
  String get adaptiveHint =>
      'Falcon adds a connection only while it makes the download faster.';

  @override
  String get adaptiveSub =>
      'Add a connection only while it raises the total speed. Turn off to always open the maximum.';

  @override
  String get addToQueue => 'Add to queue';

  @override
  String get address => 'Address';

  @override
  String get addressHint => 'https://example.com/file.zip';

  @override
  String get atOnce => 'Downloads at the same time';

  @override
  String get atOnceSub => 'Across all queues. Others wait in their queue.';

  @override
  String autoUpTo(int n) {
    return 'Auto · up to $n';
  }

  @override
  String get batch => 'Batch';

  @override
  String batchAddN(int n) {
    return 'Add $n';
  }

  @override
  String batchAdded(int n) {
    return 'Added $n downloads to the queue.';
  }

  @override
  String batchCount(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n addresses',
      one: '1 address',
      zero: 'No addresses yet',
    );
    return '$_temp0';
  }

  @override
  String get batchFolderHint =>
      'Files go to their category folders unless you choose another folder.';

  @override
  String get batchListHint => 'Paste text with links, one or many per line.';

  @override
  String get batchListTab => 'List of links';

  @override
  String get batchPatternHint =>
      'Use [1-50] or [001-120] for numbers and [a-z] for letters. Several ranges are allowed.';

  @override
  String get batchPatternTab => 'Pattern';

  @override
  String get batchStartQueue => 'Start the queue';

  @override
  String get batchTitle => 'Batch download';

  @override
  String get browse => 'Browse';

  @override
  String get cancel => 'Cancel';

  @override
  String get catCompressed => 'Compressed';

  @override
  String get catDocuments => 'Documents';

  @override
  String get catGeneral => 'General';

  @override
  String get catMusic => 'Music';

  @override
  String get catPrograms => 'Programs';

  @override
  String get catVideo => 'Video';

  @override
  String get category => 'Category';

  @override
  String get categoryFolders => 'Category folders';

  @override
  String get categoryFoldersSub =>
      'Save each file type in its own folder inside the downloads folder.';

  @override
  String get change => 'Change';

  @override
  String get changesApply => 'Changes apply right away.';

  @override
  String get checksumHint => 'Paste the MD5, SHA-1 or SHA-256 from the website';

  @override
  String get checksumOptional => 'Checksum (optional)';

  @override
  String get colAdded => 'Added';

  @override
  String get colCategory => 'Category';

  @override
  String get colConnections => 'Connections';

  @override
  String get colEta => 'Time left';

  @override
  String get colFolder => 'Folder';

  @override
  String get colName => 'Name';

  @override
  String get colProgress => 'Progress';

  @override
  String get colSize => 'Size';

  @override
  String get colSpeed => 'Speed';

  @override
  String get colStatus => 'Status';

  @override
  String get connections => 'Connections';

  @override
  String get copyAddress => 'Copy address';

  @override
  String get delete => 'Delete';

  @override
  String get deleteBody =>
      'They leave the list. Finished files stay on your disk unless you tick the box.';

  @override
  String get deleteFilesToo => 'Also delete the files from disk';

  @override
  String deleteManyTitle(int n) {
    return 'Delete $n downloads?';
  }

  @override
  String deleteOneTitle(String name) {
    return 'Delete $name?';
  }

  @override
  String get done => 'Done';

  @override
  String get downloadFolder => 'Downloads folder';

  @override
  String get downloadNow => 'Download now';

  @override
  String get emptyBody => 'Paste a link, drop one here, or press Ctrl+N.';

  @override
  String get emptyTitle => 'Nothing here yet';

  @override
  String exactly(int n) {
    return 'Exactly $n';
  }

  @override
  String get expiredLinks => 'Expired links';

  @override
  String get expiredLinksSub =>
      'When a link stops working, give Falcon a fresh one and it continues the same parts.';

  @override
  String exportDone(int n) {
    return 'Exported $n downloads.';
  }

  @override
  String get exportEf2 => 'EF2 list (other download managers)';

  @override
  String get exportJson => 'Falcon list (JSON)';

  @override
  String get exportList => 'Export';

  @override
  String get exportTxt => 'Text file (one address per line)';

  @override
  String get fixedHint => 'Falcon always opens this many connections.';

  @override
  String get folder => 'Folder';

  @override
  String get forgetAll => 'Forget all';

  @override
  String freeSpace(String drive, String size) {
    return '$drive $size free';
  }

  @override
  String importDone(int n) {
    return 'Added $n downloads from the list.';
  }

  @override
  String get importFromFile => 'Import from a file…';

  @override
  String get importList => 'Import';

  @override
  String get importNone => 'No download links found in that file.';

  @override
  String importPartly(int n, String error) {
    return 'Added $n. Some failed: $error';
  }

  @override
  String get importTypes => 'Download lists';

  @override
  String get limitThis => 'Limit this download\'s speed…';

  @override
  String get limitThisTitle => 'Speed limit for this download';

  @override
  String get limitValue => 'Limit';

  @override
  String limitedTo(String speed) {
    return 'limited to $speed';
  }

  @override
  String get listColumns => 'List columns';

  @override
  String get mbPerHour => 'MB per hour';

  @override
  String get monthsShort => 'Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec';

  @override
  String get mostConnections => 'Most connections per download';

  @override
  String get mostConnectionsSub =>
      'From 1 to 32. Some servers limit connections per visitor, and Falcon backs off when that happens.';

  @override
  String moveToQueue(String queue) {
    return 'Move to $queue';
  }

  @override
  String nActive(int n) {
    return '$n active';
  }

  @override
  String nConnections(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n connections',
      one: '1 connection',
    );
    return '$_temp0';
  }

  @override
  String get newDownload => 'New download';

  @override
  String get noLimit => 'No limit';

  @override
  String get noLimitShort => 'No limit';

  @override
  String get noMatches => 'No downloads match your search';

  @override
  String get noQuota => 'no quota';

  @override
  String get notResumable => 'Can\'t resume';

  @override
  String get off => 'Off';

  @override
  String get openFile => 'Open file';

  @override
  String get openFolder => 'Open folder';

  @override
  String get pause => 'Pause';

  @override
  String get queue => 'Queue';

  @override
  String get queueAdd => 'New queue';

  @override
  String get queueAtOnce => 'Downloads at the same time';

  @override
  String get queueAtOnceHint =>
      'The rest wait their turn in this queue\'s order.';

  @override
  String get queueDefaultName => 'New queue';

  @override
  String get queueDelete => 'Delete queue';

  @override
  String get queueDeleteBody =>
      'Its downloads move to the main queue. No files are deleted.';

  @override
  String queueDeleteTitle(String name) {
    return 'Delete $name?';
  }

  @override
  String get queueEdit => 'Edit queue';

  @override
  String get queueName => 'Name';

  @override
  String queueRunning(String names, int n) {
    return 'Queue: $names · $n waiting';
  }

  @override
  String get queueStart => 'Start queue';

  @override
  String get queueStop => 'Stop queue';

  @override
  String queuesStopped(int n) {
    return 'Queues stopped · $n waiting';
  }

  @override
  String get quota => 'Hourly quota';

  @override
  String quotaLine(String used, String limit) {
    return 'Quota $used of $limit this hour';
  }

  @override
  String get quotaSub =>
      'Falcon pauses downloads once this much is used in an hour, and continues when the hour resets.';

  @override
  String get quotaValue => 'Allowance';

  @override
  String get rangesOk => 'Ranges OK';

  @override
  String refreshBody(String name) {
    return 'Paste a fresh link to $name. Falcon checks it\'s the same file and continues where it stopped.';
  }

  @override
  String get refreshContinue => 'Continue';

  @override
  String get refreshLink => 'Refresh link';

  @override
  String get refreshTitle => 'Give a fresh link';

  @override
  String rememberForSite(String host) {
    return 'Remember category and folder for $host';
  }

  @override
  String get removeLimit => 'Remove limit';

  @override
  String get reset => 'Reset';

  @override
  String get restoreDefaults => 'Restore defaults';

  @override
  String get resumable => 'Resumable';

  @override
  String get resume => 'Resume';

  @override
  String get retries => 'Retries';

  @override
  String get retriesSub => 'Falcon waits longer after each failed try.';

  @override
  String get retriesValue => '10 tries, from 1 s, doubling';

  @override
  String get save => 'Save';

  @override
  String get saveAs => 'Save as';

  @override
  String get search => 'Search';

  @override
  String get setAppearance => 'Toolbar and columns';

  @override
  String get setAppearanceSub =>
      'Choose the toolbar buttons and the columns in the list.';

  @override
  String get setCategories => 'Categories';

  @override
  String get setCategoriesSub => 'Where each type of file is saved.';

  @override
  String get setConnections => 'Connections';

  @override
  String get setConnectionsSub =>
      'How Falcon splits and retries each download.';

  @override
  String get setGeneral => 'General';

  @override
  String get setGeneralSub =>
      'Look, language, folders and how Falcon runs with Windows.';

  @override
  String get setSpeed => 'Speed and quota';

  @override
  String get setSpeedSub => 'Keep some bandwidth for everything else.';

  @override
  String get settings => 'Settings';

  @override
  String get showDetails => 'Details panel';

  @override
  String get showDetailsSub =>
      'Show connections and the segment map for the selected download.';

  @override
  String get sideAll => 'All downloads';

  @override
  String get sideCategories => 'Categories';

  @override
  String get sideCompleted => 'Completed';

  @override
  String get sideDownloading => 'Downloading';

  @override
  String get sideDownloads => 'Downloads';

  @override
  String get sideFailed => 'Failed';

  @override
  String get sideQueues => 'Queues';

  @override
  String get sideUnfinished => 'Unfinished';

  @override
  String get siteRules => 'Remembered sites';

  @override
  String get sizeUnknown => 'Size unknown';

  @override
  String get speedLimit => 'Speed limit';

  @override
  String get speedLimitSub => 'The most all downloads may use together.';

  @override
  String get stChanged => 'File changed';

  @override
  String get stChecksum => 'Checksum mismatch';

  @override
  String get stCompleted => 'Completed';

  @override
  String get stDiskFull => 'Disk full';

  @override
  String get stDownloading => 'Downloading';

  @override
  String get stFailed => 'Failed';

  @override
  String get stNeedsLink => 'Needs new link';

  @override
  String get stPaused => 'Paused';

  @override
  String get stQueued => 'Queued';

  @override
  String get stQuota => 'Waiting for quota';

  @override
  String get stVerifying => 'Verifying';

  @override
  String get startQueue => 'Start queue';

  @override
  String get stopAll => 'Stop all';

  @override
  String get stopQueue => 'Stop queue';

  @override
  String get theme => 'Theme';

  @override
  String get themeDark => 'Dark';

  @override
  String get themeLight => 'Light';

  @override
  String get themeSystem => 'Windows setting';

  @override
  String todayAt(String time) {
    return 'Today $time';
  }

  @override
  String get toolbarButtons => 'Toolbar buttons';

  @override
  String upToConnections(int n) {
    return 'up to $n connections';
  }

  @override
  String get validatorChecked => 'ETag checked';

  @override
  String get yesterday => 'Yesterday';

  @override
  String get trayShow => 'Show Falcon';

  @override
  String get trayPauseAll => 'Pause all';

  @override
  String get trayResumeAll => 'Resume all';

  @override
  String get trayQuit => 'Quit Falcon';

  @override
  String get notifyDone => 'Download complete';

  @override
  String notifyFailed(String name) {
    return '$name stopped';
  }

  @override
  String get notifyLinkCopied => 'Download link copied';

  @override
  String get downloadEllipsis => 'Download…';

  @override
  String get dropHere => 'Drop links here to download';

  @override
  String get language => 'Language';

  @override
  String get clipboardWatch => 'Watch the clipboard';

  @override
  String get clipboardWatchSub =>
      'When you copy a download link, Falcon offers to download it.';

  @override
  String get closeToTray => 'Keep running in the tray';

  @override
  String get closeToTraySub =>
      'Closing the window hides Falcon next to the clock; downloads continue.';

  @override
  String get startWithWindows => 'Start with Windows';

  @override
  String get startWithWindowsSub =>
      'Falcon starts in the tray when you sign in, and its queues run.';

  @override
  String get notifyComplete => 'Notify when a download finishes';

  @override
  String get notifyError => 'Notify when a download stops with a problem';

  @override
  String get playSound => 'Play a sound when a download finishes';

  @override
  String get fromBrowserNote =>
      'From your browser: its cookies and referrer come along, so links that need you signed in still work.';

  @override
  String get downloadVideo => 'Download video';

  @override
  String get readingVideo => 'Reading the video\'s qualities…';

  @override
  String get quality => 'Quality';

  @override
  String get needsFfmpeg =>
      'This video\'s picture and sound come separately. Falcon downloads both now and joins them once FFmpeg is set up in Settings > Browser.';

  @override
  String get noDrmNote => 'Protected (DRM) and live videos aren\'t downloaded.';

  @override
  String linksOnPage(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n links on the page',
      one: '1 link on the page',
    );
    return '$_temp0';
  }

  @override
  String get filterLinks => 'Filter by name or address';

  @override
  String get all => 'All';

  @override
  String pickedOf(int picked, int total) {
    return '$picked of $total chosen';
  }

  @override
  String get selectAll => 'Select all';

  @override
  String get selectNone => 'Select none';

  @override
  String get categoryFoldersHint =>
      'Files go to their category folders unless you pick another folder.';

  @override
  String downloadCount(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: 'Download $n',
      one: 'Download 1',
      zero: 'Download',
    );
    return '$_temp0';
  }

  @override
  String get setBrowser => 'Browser';

  @override
  String get setBrowserSub =>
      'Take downloads over from Chrome, Edge and Firefox, and download videos from pages.';

  @override
  String get browserNotSeen =>
      'The browser extension hasn\'t contacted Falcon since it started.';

  @override
  String browserSeen(String time) {
    return 'The browser extension is connected (last contact $time).';
  }

  @override
  String get check => 'Check';

  @override
  String get installExtensionChrome =>
      'Chrome or Edge: open the extensions page, turn on Developer mode, choose Load unpacked, and pick the Chrome and Edge folder below.';

  @override
  String get installExtensionFirefox =>
      'Firefox: open about:debugging, choose This Firefox, then Load Temporary Add-on, and pick manifest.json in the Firefox folder. Firefox removes it when it closes until the add-on is signed.';

  @override
  String get chromeEdgeFolder => 'Chrome and Edge folder';

  @override
  String get firefoxFolder => 'Firefox folder';

  @override
  String get takeover => 'Take over browser downloads';

  @override
  String get takeoverSub =>
      'When Falcon is running, files of the types below download in Falcon instead of the browser. Hold Alt while clicking a link to let the browser download it.';

  @override
  String get askEachDownload => 'Ask for each download';

  @override
  String get askEachDownloadSub =>
      'Show the download window for each file. Turn off to start files right away.';

  @override
  String get takeoverTypes => 'File types';

  @override
  String get takeoverTypesSub => 'Extensions, separated by spaces.';

  @override
  String get takeoverMin => 'Leave files smaller than this to the browser (KB)';

  @override
  String get skipSites => 'Sites to leave alone';

  @override
  String get skipSitesSub => 'Their downloads stay in the browser.';

  @override
  String get alwaysSites => 'Always take over from these sites';

  @override
  String get alwaysSitesSub =>
      'Any file type from these sites comes to Falcon.';

  @override
  String get videoButton => 'Video download button';

  @override
  String get videoButtonSub =>
      'Show a button on pages with video, and list the videos found in the extension\'s menu.';

  @override
  String get ffmpeg => 'FFmpeg (joins video and sound)';

  @override
  String get ffmpegMissing =>
      'Not found. Videos whose picture and sound come separately wait until it\'s set up.';

  @override
  String ffmpegFound(String path) {
    return 'Using $path';
  }

  @override
  String get chooseFfmpeg => 'Choose ffmpeg.exe';

  @override
  String get ffmpegWhere =>
      'Falcon doesn\'t include FFmpeg. Windows builds are listed on ffmpeg.org: unzip one and choose its ffmpeg.exe here, or put ffmpeg.exe next to falcon.exe.';

  @override
  String get tbScheduler => 'Scheduler';

  @override
  String get tbGrabber => 'Grabber';

  @override
  String get schedTitle => 'Scheduler';

  @override
  String get schedStartAt => 'Start at';

  @override
  String get schedStopAt => 'Stop at';

  @override
  String get schedDays => 'Days';

  @override
  String get schedOnce => 'Once, on';

  @override
  String get schedEnabled => 'Use this schedule';

  @override
  String get schedAfterDone => 'When the queue is done';

  @override
  String get afterNothing => 'Do nothing';

  @override
  String get afterQuit => 'Close Falcon';

  @override
  String get afterSleep => 'Sleep';

  @override
  String get afterHibernate => 'Hibernate';

  @override
  String get afterShutdown => 'Shut down';

  @override
  String get schedSync => 'Check finished files for changes';

  @override
  String get schedSyncSub =>
      'Downloads again any file that changed on the server';

  @override
  String get syncOff => 'Off';

  @override
  String get syncM30 => 'Every 30 minutes';

  @override
  String get syncH1 => 'Every hour';

  @override
  String get syncH6 => 'Every 6 hours';

  @override
  String get syncD1 => 'Every day';

  @override
  String get startNow => 'Start now';

  @override
  String get stopNow => 'Stop now';

  @override
  String get removeSchedule => 'Remove schedule';

  @override
  String get dayMon => 'Mon';

  @override
  String get dayTue => 'Tue';

  @override
  String get dayWed => 'Wed';

  @override
  String get dayThu => 'Thu';

  @override
  String get dayFri => 'Fri';

  @override
  String get daySat => 'Sat';

  @override
  String get daySun => 'Sun';

  @override
  String get whenDoneTitle => 'Queue finished';

  @override
  String whenDoneBody(String action, int seconds) {
    return 'Falcon will $action in $seconds seconds.';
  }

  @override
  String get actSleep => 'put the computer to sleep';

  @override
  String get actHibernate => 'hibernate the computer';

  @override
  String get actShutdown => 'shut down the computer';

  @override
  String get actQuit => 'close';

  @override
  String get doItNow => 'Do it now';

  @override
  String notifySchedStarted(String queue) {
    return '$queue started on schedule';
  }

  @override
  String notifySchedStopped(String queue) {
    return '$queue stopped on schedule';
  }

  @override
  String notifySynced(int count) {
    return '$count changed files are downloading again';
  }

  @override
  String get zipPreview => 'Preview contents';

  @override
  String zipTitle(String name) {
    return 'Contents of $name';
  }

  @override
  String get zipDownloadSelected => 'Download selected';

  @override
  String zipSelected(int count, String size) {
    return '$count files selected, $size';
  }

  @override
  String get zipSelectAll => 'Select all';

  @override
  String get zipProtected => 'protected';

  @override
  String zipSaved(int count) {
    return 'Saved $count files';
  }

  @override
  String get zipLoading => 'Reading the list of files…';

  @override
  String get grabberTitle => 'Site grabber';

  @override
  String get grabberNew => 'New project';

  @override
  String get grabberEmpty =>
      'No projects yet. A project collects the files a site links to, and can keep a copy of its pages for reading offline.';

  @override
  String get grabberRun => 'Run';

  @override
  String get grabberStop => 'Stop';

  @override
  String get grabberEdit => 'Edit';

  @override
  String grabberRunning(int pages, int files) {
    return 'Reading pages: $pages read, $files files found';
  }

  @override
  String grabberDone(int added, int pages) {
    return 'Last run: $added new files added ($pages pages read)';
  }

  @override
  String grabberFailed(String message) {
    return 'Stopped: $message';
  }

  @override
  String get grabberNever => 'Not run yet';

  @override
  String grabberLastRun(String when) {
    return 'Last run $when';
  }

  @override
  String get gName => 'Name';

  @override
  String get gStart => 'Start address';

  @override
  String get gDepth => 'Follow links';

  @override
  String get gDepthSub => 'How many links away from the start page';

  @override
  String get gTypes => 'File types';

  @override
  String get gTypesHint => 'For example: pdf zip jpg';

  @override
  String get gSameSite => 'Stay on this site';

  @override
  String get gExclude => 'Skip addresses containing';

  @override
  String get gMaxPages => 'Most pages to read';

  @override
  String get gOffline => 'Keep a copy of the pages for reading offline';

  @override
  String get gRepeat => 'Run again';

  @override
  String get repeatNever => 'Never';

  @override
  String get repeat6h => 'Every 6 hours';

  @override
  String get repeatDaily => 'Every day';

  @override
  String get repeatWeekly => 'Every week';

  @override
  String get gRobotsNote =>
      'Falcon follows each site\'s robots.txt, waits between pages, and doesn\'t run page scripts.';

  @override
  String get setNetwork => 'Network';

  @override
  String get setNetworkSub => 'Proxy and saved logins';

  @override
  String get proxy => 'Proxy';

  @override
  String get proxyOff => 'None';

  @override
  String get proxySystem => 'Windows settings';

  @override
  String get proxyManual => 'Manual';

  @override
  String get proxySystemSub =>
      'Uses Windows\' proxy settings, including setup scripts and automatic detection.';

  @override
  String get proxyHttp => 'HTTP proxy';

  @override
  String get proxyHttps => 'HTTPS proxy';

  @override
  String get proxySocks => 'SOCKS5 proxy';

  @override
  String get proxyBypass => 'Connect directly to';

  @override
  String get proxyHint => 'host:port';

  @override
  String get proxyCheck => 'Check an address';

  @override
  String proxyResult(String result) {
    return 'Falcon would use: $result';
  }

  @override
  String get proxyDirect => 'a direct connection';

  @override
  String get logins => 'Saved logins';

  @override
  String get loginsSub =>
      'Kept in Windows Credential Manager and used when a site asks Falcon to sign in. A login is sent only to the site you enter; write *.example.com to include its subdomains. Sites on your own network that use Windows sign-in work with your Windows account.';

  @override
  String get loginAdd => 'Add login';

  @override
  String get loginSite => 'Site';

  @override
  String get loginUser => 'User name';

  @override
  String get loginPassword => 'Password';

  @override
  String get loginsEmpty => 'No saved logins';

  @override
  String get setSafety => 'Safety';

  @override
  String get setSafetySub => 'Virus scan when a download finishes';

  @override
  String get scanOn => 'Scan finished downloads';

  @override
  String get scanOnSub => 'A file the scanner flags is marked as failed.';

  @override
  String get scanWith => 'Scanner';

  @override
  String get scanDefender => 'Windows Security';

  @override
  String get scanOther => 'Other program';

  @override
  String get scanProgram => 'Program';

  @override
  String scanArgs(Object file) {
    return 'Arguments ($file is the downloaded file)';
  }

  @override
  String get scanNoDefender =>
      'Windows Security\'s scanner wasn\'t found on this computer.';

  @override
  String get setUpdates => 'Updates';

  @override
  String get setUpdatesSub => 'New versions from GitHub';

  @override
  String updVersion(String version) {
    return 'You have Falcon $version';
  }

  @override
  String get updToken => 'GitHub access token';

  @override
  String get updTokenSub =>
      'While the project\'s repository is private, Falcon needs a GitHub token that can read it (fine-grained, read-only Contents). It\'s kept in Windows Credential Manager.';

  @override
  String get updTokenSaved => 'A token is saved';

  @override
  String get updTokenSave => 'Save token';

  @override
  String get updTokenRemove => 'Remove token';

  @override
  String get updAuto => 'Check once a day';

  @override
  String get updCheck => 'Check now';

  @override
  String get updChecking => 'Checking…';

  @override
  String get updUpToDate => 'Falcon is up to date';

  @override
  String updAvailable(String version) {
    return 'Falcon $version is available';
  }

  @override
  String get updInstall => 'Install and restart';

  @override
  String get updInstalling => 'Downloading the update…';

  @override
  String browserWaiting(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n more downloads from your browser',
      one: '1 more download from your browser',
    );
    return '$_temp0';
  }

  @override
  String browserFull(int n) {
    return '$n downloads are already waiting in Falcon. New ones stay in your browser.';
  }

  @override
  String get browserAgain =>
      'You closed this download in Falcon a moment ago, so it stays in your browser.';

  @override
  String browserProblem(String reason) {
    return 'Your browser can\'t reach Falcon: $reason';
  }

  @override
  String notifyMore(int n) {
    String _temp0 = intl.Intl.pluralLogic(
      n,
      locale: localeName,
      other: '$n more downloads finished or stopped',
      one: '1 more download finished or stopped',
    );
    return '$_temp0';
  }

  @override
  String get updPage => 'Open the download page';

  @override
  String get updByHand =>
      'Falcon can\'t check who made it, so install it by hand.';

  @override
  String get startSafe =>
      'Falcon stopped unexpectedly the last two times it started. Everything is paused, and your browser keeps its downloads. Resume your downloads here, and turn the browser on again in Settings > Browser.';

  @override
  String get startRestored =>
      'The list of downloads was damaged, so Falcon opened its latest copy (at most a few days old).';

  @override
  String startSettingsProblem(String error) {
    return 'Falcon could not apply your network and safety settings, so no download starts: $error Check Settings, then start Falcon again.';
  }

  @override
  String get startEmpty =>
      'The list of downloads was damaged and there was no copy of it, so it starts empty. Your downloaded files are still there.';

  @override
  String get startFailed => 'Falcon can\'t start';

  @override
  String get startFailedSub =>
      'Close this window, restart the computer and try again. Your downloaded files aren\'t affected.';
}
