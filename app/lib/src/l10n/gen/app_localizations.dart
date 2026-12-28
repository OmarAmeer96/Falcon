import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:intl/intl.dart' as intl;

import 'app_localizations_ar.dart';
import 'app_localizations_en.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of S
/// returned by `S.of(context)`.
///
/// Applications need to include `S.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'gen/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: S.localizationsDelegates,
///   supportedLocales: S.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the S.supportedLocales
/// property.
abstract class S {
  S(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static S of(BuildContext context) {
    return Localizations.of<S>(context, S)!;
  }

  static const LocalizationsDelegate<S> delegate = _SDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegates.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        ...GlobalMaterialLocalizations.delegates,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('ar'),
    Locale('en'),
  ];

  /// No description provided for @appTitle.
  ///
  /// In en, this message translates to:
  /// **'Falcon'**
  String get appTitle;

  /// No description provided for @adaptive.
  ///
  /// In en, this message translates to:
  /// **'Adaptive connections'**
  String get adaptive;

  /// No description provided for @adaptiveHint.
  ///
  /// In en, this message translates to:
  /// **'Falcon adds a connection only while it makes the download faster.'**
  String get adaptiveHint;

  /// No description provided for @adaptiveSub.
  ///
  /// In en, this message translates to:
  /// **'Add a connection only while it raises the total speed. Turn off to always open the maximum.'**
  String get adaptiveSub;

  /// No description provided for @addToQueue.
  ///
  /// In en, this message translates to:
  /// **'Add to queue'**
  String get addToQueue;

  /// No description provided for @address.
  ///
  /// In en, this message translates to:
  /// **'Address'**
  String get address;

  /// No description provided for @addressHint.
  ///
  /// In en, this message translates to:
  /// **'https://example.com/file.zip'**
  String get addressHint;

  /// No description provided for @atOnce.
  ///
  /// In en, this message translates to:
  /// **'Downloads at the same time'**
  String get atOnce;

  /// No description provided for @atOnceSub.
  ///
  /// In en, this message translates to:
  /// **'Across all queues. Others wait in their queue.'**
  String get atOnceSub;

  /// No description provided for @autoUpTo.
  ///
  /// In en, this message translates to:
  /// **'Auto · up to {n}'**
  String autoUpTo(int n);

  /// No description provided for @batch.
  ///
  /// In en, this message translates to:
  /// **'Batch'**
  String get batch;

  /// No description provided for @batchAddN.
  ///
  /// In en, this message translates to:
  /// **'Add {n}'**
  String batchAddN(int n);

  /// No description provided for @batchAdded.
  ///
  /// In en, this message translates to:
  /// **'Added {n} downloads to the queue.'**
  String batchAdded(int n);

  /// No description provided for @batchCount.
  ///
  /// In en, this message translates to:
  /// **'{n, plural, =0{No addresses yet} =1{1 address} other{{n} addresses}}'**
  String batchCount(int n);

  /// No description provided for @batchFolderHint.
  ///
  /// In en, this message translates to:
  /// **'Files go to their category folders unless you choose another folder.'**
  String get batchFolderHint;

  /// No description provided for @batchListHint.
  ///
  /// In en, this message translates to:
  /// **'Paste text with links, one or many per line.'**
  String get batchListHint;

  /// No description provided for @batchListTab.
  ///
  /// In en, this message translates to:
  /// **'List of links'**
  String get batchListTab;

  /// No description provided for @batchPatternHint.
  ///
  /// In en, this message translates to:
  /// **'Use [1-50] or [001-120] for numbers and [a-z] for letters. Several ranges are allowed.'**
  String get batchPatternHint;

  /// No description provided for @batchPatternTab.
  ///
  /// In en, this message translates to:
  /// **'Pattern'**
  String get batchPatternTab;

  /// No description provided for @batchStartQueue.
  ///
  /// In en, this message translates to:
  /// **'Start the queue'**
  String get batchStartQueue;

  /// No description provided for @batchTitle.
  ///
  /// In en, this message translates to:
  /// **'Batch download'**
  String get batchTitle;

  /// No description provided for @browse.
  ///
  /// In en, this message translates to:
  /// **'Browse'**
  String get browse;

  /// No description provided for @cancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get cancel;

  /// No description provided for @catCompressed.
  ///
  /// In en, this message translates to:
  /// **'Compressed'**
  String get catCompressed;

  /// No description provided for @catDocuments.
  ///
  /// In en, this message translates to:
  /// **'Documents'**
  String get catDocuments;

  /// No description provided for @catGeneral.
  ///
  /// In en, this message translates to:
  /// **'General'**
  String get catGeneral;

  /// No description provided for @catMusic.
  ///
  /// In en, this message translates to:
  /// **'Music'**
  String get catMusic;

  /// No description provided for @catPrograms.
  ///
  /// In en, this message translates to:
  /// **'Programs'**
  String get catPrograms;

  /// No description provided for @catVideo.
  ///
  /// In en, this message translates to:
  /// **'Video'**
  String get catVideo;

  /// No description provided for @category.
  ///
  /// In en, this message translates to:
  /// **'Category'**
  String get category;

  /// No description provided for @categoryFolders.
  ///
  /// In en, this message translates to:
  /// **'Category folders'**
  String get categoryFolders;

  /// No description provided for @categoryFoldersSub.
  ///
  /// In en, this message translates to:
  /// **'Save each file type in its own folder inside the downloads folder.'**
  String get categoryFoldersSub;

  /// No description provided for @change.
  ///
  /// In en, this message translates to:
  /// **'Change'**
  String get change;

  /// No description provided for @changesApply.
  ///
  /// In en, this message translates to:
  /// **'Changes apply right away.'**
  String get changesApply;

  /// No description provided for @checksumHint.
  ///
  /// In en, this message translates to:
  /// **'Paste the MD5, SHA-1 or SHA-256 from the website'**
  String get checksumHint;

  /// No description provided for @checksumOptional.
  ///
  /// In en, this message translates to:
  /// **'Checksum (optional)'**
  String get checksumOptional;

  /// No description provided for @colAdded.
  ///
  /// In en, this message translates to:
  /// **'Added'**
  String get colAdded;

  /// No description provided for @colCategory.
  ///
  /// In en, this message translates to:
  /// **'Category'**
  String get colCategory;

  /// No description provided for @colConnections.
  ///
  /// In en, this message translates to:
  /// **'Connections'**
  String get colConnections;

  /// No description provided for @colEta.
  ///
  /// In en, this message translates to:
  /// **'Time left'**
  String get colEta;

  /// No description provided for @colFolder.
  ///
  /// In en, this message translates to:
  /// **'Folder'**
  String get colFolder;

  /// No description provided for @colName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get colName;

  /// No description provided for @colProgress.
  ///
  /// In en, this message translates to:
  /// **'Progress'**
  String get colProgress;

  /// No description provided for @colSize.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get colSize;

  /// No description provided for @colSpeed.
  ///
  /// In en, this message translates to:
  /// **'Speed'**
  String get colSpeed;

  /// No description provided for @colStatus.
  ///
  /// In en, this message translates to:
  /// **'Status'**
  String get colStatus;

  /// No description provided for @connections.
  ///
  /// In en, this message translates to:
  /// **'Connections'**
  String get connections;

  /// No description provided for @copyAddress.
  ///
  /// In en, this message translates to:
  /// **'Copy address'**
  String get copyAddress;

  /// No description provided for @delete.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get delete;

  /// No description provided for @deleteBody.
  ///
  /// In en, this message translates to:
  /// **'They leave the list. Finished files stay on your disk unless you tick the box.'**
  String get deleteBody;

  /// No description provided for @deleteFilesToo.
  ///
  /// In en, this message translates to:
  /// **'Also delete the files from disk'**
  String get deleteFilesToo;

  /// No description provided for @deleteManyTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete {n} downloads?'**
  String deleteManyTitle(int n);

  /// No description provided for @deleteOneTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete {name}?'**
  String deleteOneTitle(String name);

  /// No description provided for @done.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get done;

  /// No description provided for @downloadFolder.
  ///
  /// In en, this message translates to:
  /// **'Downloads folder'**
  String get downloadFolder;

  /// No description provided for @downloadNow.
  ///
  /// In en, this message translates to:
  /// **'Download now'**
  String get downloadNow;

  /// No description provided for @emptyBody.
  ///
  /// In en, this message translates to:
  /// **'Paste a link, drop one here, or press Ctrl+N.'**
  String get emptyBody;

  /// No description provided for @emptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Nothing here yet'**
  String get emptyTitle;

  /// No description provided for @exactly.
  ///
  /// In en, this message translates to:
  /// **'Exactly {n}'**
  String exactly(int n);

  /// No description provided for @expiredLinks.
  ///
  /// In en, this message translates to:
  /// **'Expired links'**
  String get expiredLinks;

  /// No description provided for @expiredLinksSub.
  ///
  /// In en, this message translates to:
  /// **'When a link stops working, give Falcon a fresh one and it continues the same parts.'**
  String get expiredLinksSub;

  /// No description provided for @exportDone.
  ///
  /// In en, this message translates to:
  /// **'Exported {n} downloads.'**
  String exportDone(int n);

  /// No description provided for @exportEf2.
  ///
  /// In en, this message translates to:
  /// **'EF2 list (other download managers)'**
  String get exportEf2;

  /// No description provided for @exportJson.
  ///
  /// In en, this message translates to:
  /// **'Falcon list (JSON)'**
  String get exportJson;

  /// No description provided for @exportList.
  ///
  /// In en, this message translates to:
  /// **'Export'**
  String get exportList;

  /// No description provided for @exportTxt.
  ///
  /// In en, this message translates to:
  /// **'Text file (one address per line)'**
  String get exportTxt;

  /// No description provided for @fixedHint.
  ///
  /// In en, this message translates to:
  /// **'Falcon always opens this many connections.'**
  String get fixedHint;

  /// No description provided for @folder.
  ///
  /// In en, this message translates to:
  /// **'Folder'**
  String get folder;

  /// No description provided for @forgetAll.
  ///
  /// In en, this message translates to:
  /// **'Forget all'**
  String get forgetAll;

  /// No description provided for @freeSpace.
  ///
  /// In en, this message translates to:
  /// **'{drive} {size} free'**
  String freeSpace(String drive, String size);

  /// No description provided for @importDone.
  ///
  /// In en, this message translates to:
  /// **'Added {n} downloads from the list.'**
  String importDone(int n);

  /// No description provided for @importFromFile.
  ///
  /// In en, this message translates to:
  /// **'Import from a file…'**
  String get importFromFile;

  /// No description provided for @importList.
  ///
  /// In en, this message translates to:
  /// **'Import'**
  String get importList;

  /// No description provided for @importNone.
  ///
  /// In en, this message translates to:
  /// **'No download links found in that file.'**
  String get importNone;

  /// No description provided for @importPartly.
  ///
  /// In en, this message translates to:
  /// **'Added {n}. Some failed: {error}'**
  String importPartly(int n, String error);

  /// No description provided for @importTypes.
  ///
  /// In en, this message translates to:
  /// **'Download lists'**
  String get importTypes;

  /// No description provided for @limitThis.
  ///
  /// In en, this message translates to:
  /// **'Limit this download\'s speed…'**
  String get limitThis;

  /// No description provided for @limitThisTitle.
  ///
  /// In en, this message translates to:
  /// **'Speed limit for this download'**
  String get limitThisTitle;

  /// No description provided for @limitValue.
  ///
  /// In en, this message translates to:
  /// **'Limit'**
  String get limitValue;

  /// No description provided for @limitedTo.
  ///
  /// In en, this message translates to:
  /// **'limited to {speed}'**
  String limitedTo(String speed);

  /// No description provided for @listColumns.
  ///
  /// In en, this message translates to:
  /// **'List columns'**
  String get listColumns;

  /// No description provided for @mbPerHour.
  ///
  /// In en, this message translates to:
  /// **'MB per hour'**
  String get mbPerHour;

  /// No description provided for @monthsShort.
  ///
  /// In en, this message translates to:
  /// **'Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec'**
  String get monthsShort;

  /// No description provided for @mostConnections.
  ///
  /// In en, this message translates to:
  /// **'Most connections per download'**
  String get mostConnections;

  /// No description provided for @mostConnectionsSub.
  ///
  /// In en, this message translates to:
  /// **'From 1 to 32. Some servers limit connections per visitor, and Falcon backs off when that happens.'**
  String get mostConnectionsSub;

  /// No description provided for @moveToQueue.
  ///
  /// In en, this message translates to:
  /// **'Move to {queue}'**
  String moveToQueue(String queue);

  /// No description provided for @nActive.
  ///
  /// In en, this message translates to:
  /// **'{n} active'**
  String nActive(int n);

  /// No description provided for @nConnections.
  ///
  /// In en, this message translates to:
  /// **'{n, plural, =1{1 connection} other{{n} connections}}'**
  String nConnections(int n);

  /// No description provided for @newDownload.
  ///
  /// In en, this message translates to:
  /// **'New download'**
  String get newDownload;

  /// No description provided for @noLimit.
  ///
  /// In en, this message translates to:
  /// **'No limit'**
  String get noLimit;

  /// No description provided for @noLimitShort.
  ///
  /// In en, this message translates to:
  /// **'No limit'**
  String get noLimitShort;

  /// No description provided for @noMatches.
  ///
  /// In en, this message translates to:
  /// **'No downloads match your search'**
  String get noMatches;

  /// No description provided for @noQuota.
  ///
  /// In en, this message translates to:
  /// **'no quota'**
  String get noQuota;

  /// No description provided for @notResumable.
  ///
  /// In en, this message translates to:
  /// **'Can\'t resume'**
  String get notResumable;

  /// No description provided for @off.
  ///
  /// In en, this message translates to:
  /// **'Off'**
  String get off;

  /// No description provided for @openFile.
  ///
  /// In en, this message translates to:
  /// **'Open file'**
  String get openFile;

  /// No description provided for @openFolder.
  ///
  /// In en, this message translates to:
  /// **'Open folder'**
  String get openFolder;

  /// No description provided for @pause.
  ///
  /// In en, this message translates to:
  /// **'Pause'**
  String get pause;

  /// No description provided for @queue.
  ///
  /// In en, this message translates to:
  /// **'Queue'**
  String get queue;

  /// No description provided for @queueAdd.
  ///
  /// In en, this message translates to:
  /// **'New queue'**
  String get queueAdd;

  /// No description provided for @queueAtOnce.
  ///
  /// In en, this message translates to:
  /// **'Downloads at the same time'**
  String get queueAtOnce;

  /// No description provided for @queueAtOnceHint.
  ///
  /// In en, this message translates to:
  /// **'The rest wait their turn in this queue\'s order.'**
  String get queueAtOnceHint;

  /// No description provided for @queueDefaultName.
  ///
  /// In en, this message translates to:
  /// **'New queue'**
  String get queueDefaultName;

  /// No description provided for @queueDelete.
  ///
  /// In en, this message translates to:
  /// **'Delete queue'**
  String get queueDelete;

  /// No description provided for @queueDeleteBody.
  ///
  /// In en, this message translates to:
  /// **'Its downloads move to the main queue. No files are deleted.'**
  String get queueDeleteBody;

  /// No description provided for @queueDeleteTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete {name}?'**
  String queueDeleteTitle(String name);

  /// No description provided for @queueEdit.
  ///
  /// In en, this message translates to:
  /// **'Edit queue'**
  String get queueEdit;

  /// No description provided for @queueName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get queueName;

  /// No description provided for @queueRunning.
  ///
  /// In en, this message translates to:
  /// **'Queue: {names} · {n} waiting'**
  String queueRunning(String names, int n);

  /// No description provided for @queueStart.
  ///
  /// In en, this message translates to:
  /// **'Start queue'**
  String get queueStart;

  /// No description provided for @queueStop.
  ///
  /// In en, this message translates to:
  /// **'Stop queue'**
  String get queueStop;

  /// No description provided for @queuesStopped.
  ///
  /// In en, this message translates to:
  /// **'Queues stopped · {n} waiting'**
  String queuesStopped(int n);

  /// No description provided for @quota.
  ///
  /// In en, this message translates to:
  /// **'Hourly quota'**
  String get quota;

  /// No description provided for @quotaLine.
  ///
  /// In en, this message translates to:
  /// **'Quota {used} of {limit} this hour'**
  String quotaLine(String used, String limit);

  /// No description provided for @quotaSub.
  ///
  /// In en, this message translates to:
  /// **'Falcon pauses downloads once this much is used in an hour, and continues when the hour resets.'**
  String get quotaSub;

  /// No description provided for @quotaValue.
  ///
  /// In en, this message translates to:
  /// **'Allowance'**
  String get quotaValue;

  /// No description provided for @rangesOk.
  ///
  /// In en, this message translates to:
  /// **'Ranges OK'**
  String get rangesOk;

  /// No description provided for @refreshBody.
  ///
  /// In en, this message translates to:
  /// **'Paste a fresh link to {name}. Falcon checks it\'s the same file and continues where it stopped.'**
  String refreshBody(String name);

  /// No description provided for @refreshContinue.
  ///
  /// In en, this message translates to:
  /// **'Continue'**
  String get refreshContinue;

  /// No description provided for @refreshLink.
  ///
  /// In en, this message translates to:
  /// **'Refresh link'**
  String get refreshLink;

  /// No description provided for @refreshTitle.
  ///
  /// In en, this message translates to:
  /// **'Give a fresh link'**
  String get refreshTitle;

  /// No description provided for @rememberForSite.
  ///
  /// In en, this message translates to:
  /// **'Remember category and folder for {host}'**
  String rememberForSite(String host);

  /// No description provided for @removeLimit.
  ///
  /// In en, this message translates to:
  /// **'Remove limit'**
  String get removeLimit;

  /// No description provided for @reset.
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get reset;

  /// No description provided for @restoreDefaults.
  ///
  /// In en, this message translates to:
  /// **'Restore defaults'**
  String get restoreDefaults;

  /// No description provided for @resumable.
  ///
  /// In en, this message translates to:
  /// **'Resumable'**
  String get resumable;

  /// No description provided for @resume.
  ///
  /// In en, this message translates to:
  /// **'Resume'**
  String get resume;

  /// No description provided for @retries.
  ///
  /// In en, this message translates to:
  /// **'Retries'**
  String get retries;

  /// No description provided for @retriesSub.
  ///
  /// In en, this message translates to:
  /// **'Falcon waits longer after each failed try.'**
  String get retriesSub;

  /// No description provided for @retriesValue.
  ///
  /// In en, this message translates to:
  /// **'10 tries, from 1 s, doubling'**
  String get retriesValue;

  /// No description provided for @save.
  ///
  /// In en, this message translates to:
  /// **'Save'**
  String get save;

  /// No description provided for @saveAs.
  ///
  /// In en, this message translates to:
  /// **'Save as'**
  String get saveAs;

  /// No description provided for @search.
  ///
  /// In en, this message translates to:
  /// **'Search'**
  String get search;

  /// No description provided for @setAppearance.
  ///
  /// In en, this message translates to:
  /// **'Toolbar and columns'**
  String get setAppearance;

  /// No description provided for @setAppearanceSub.
  ///
  /// In en, this message translates to:
  /// **'Choose the toolbar buttons and the columns in the list.'**
  String get setAppearanceSub;

  /// No description provided for @setCategories.
  ///
  /// In en, this message translates to:
  /// **'Categories'**
  String get setCategories;

  /// No description provided for @setCategoriesSub.
  ///
  /// In en, this message translates to:
  /// **'Where each type of file is saved.'**
  String get setCategoriesSub;

  /// No description provided for @setConnections.
  ///
  /// In en, this message translates to:
  /// **'Connections'**
  String get setConnections;

  /// No description provided for @setConnectionsSub.
  ///
  /// In en, this message translates to:
  /// **'How Falcon splits and retries each download.'**
  String get setConnectionsSub;

  /// No description provided for @setGeneral.
  ///
  /// In en, this message translates to:
  /// **'General'**
  String get setGeneral;

  /// No description provided for @setGeneralSub.
  ///
  /// In en, this message translates to:
  /// **'Look, language, folders and how Falcon runs with Windows.'**
  String get setGeneralSub;

  /// No description provided for @setSpeed.
  ///
  /// In en, this message translates to:
  /// **'Speed and quota'**
  String get setSpeed;

  /// No description provided for @setSpeedSub.
  ///
  /// In en, this message translates to:
  /// **'Keep some bandwidth for everything else.'**
  String get setSpeedSub;

  /// No description provided for @settings.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get settings;

  /// No description provided for @showDetails.
  ///
  /// In en, this message translates to:
  /// **'Details panel'**
  String get showDetails;

  /// No description provided for @showDetailsSub.
  ///
  /// In en, this message translates to:
  /// **'Show connections and the segment map for the selected download.'**
  String get showDetailsSub;

  /// No description provided for @sideAll.
  ///
  /// In en, this message translates to:
  /// **'All downloads'**
  String get sideAll;

  /// No description provided for @sideCategories.
  ///
  /// In en, this message translates to:
  /// **'Categories'**
  String get sideCategories;

  /// No description provided for @sideCompleted.
  ///
  /// In en, this message translates to:
  /// **'Completed'**
  String get sideCompleted;

  /// No description provided for @sideDownloading.
  ///
  /// In en, this message translates to:
  /// **'Downloading'**
  String get sideDownloading;

  /// No description provided for @sideDownloads.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get sideDownloads;

  /// No description provided for @sideFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get sideFailed;

  /// No description provided for @sideQueues.
  ///
  /// In en, this message translates to:
  /// **'Queues'**
  String get sideQueues;

  /// No description provided for @sideUnfinished.
  ///
  /// In en, this message translates to:
  /// **'Unfinished'**
  String get sideUnfinished;

  /// No description provided for @siteRules.
  ///
  /// In en, this message translates to:
  /// **'Remembered sites'**
  String get siteRules;

  /// No description provided for @sizeUnknown.
  ///
  /// In en, this message translates to:
  /// **'Size unknown'**
  String get sizeUnknown;

  /// No description provided for @speedLimit.
  ///
  /// In en, this message translates to:
  /// **'Speed limit'**
  String get speedLimit;

  /// No description provided for @speedLimitSub.
  ///
  /// In en, this message translates to:
  /// **'The most all downloads may use together.'**
  String get speedLimitSub;

  /// No description provided for @stChanged.
  ///
  /// In en, this message translates to:
  /// **'File changed'**
  String get stChanged;

  /// No description provided for @stChecksum.
  ///
  /// In en, this message translates to:
  /// **'Checksum mismatch'**
  String get stChecksum;

  /// No description provided for @stCompleted.
  ///
  /// In en, this message translates to:
  /// **'Completed'**
  String get stCompleted;

  /// No description provided for @stDiskFull.
  ///
  /// In en, this message translates to:
  /// **'Disk full'**
  String get stDiskFull;

  /// No description provided for @stDownloading.
  ///
  /// In en, this message translates to:
  /// **'Downloading'**
  String get stDownloading;

  /// No description provided for @stFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get stFailed;

  /// No description provided for @stNeedsLink.
  ///
  /// In en, this message translates to:
  /// **'Needs new link'**
  String get stNeedsLink;

  /// No description provided for @stPaused.
  ///
  /// In en, this message translates to:
  /// **'Paused'**
  String get stPaused;

  /// No description provided for @stQueued.
  ///
  /// In en, this message translates to:
  /// **'Queued'**
  String get stQueued;

  /// No description provided for @stQuota.
  ///
  /// In en, this message translates to:
  /// **'Waiting for quota'**
  String get stQuota;

  /// No description provided for @stVerifying.
  ///
  /// In en, this message translates to:
  /// **'Verifying'**
  String get stVerifying;

  /// No description provided for @startQueue.
  ///
  /// In en, this message translates to:
  /// **'Start queue'**
  String get startQueue;

  /// No description provided for @stopAll.
  ///
  /// In en, this message translates to:
  /// **'Stop all'**
  String get stopAll;

  /// No description provided for @stopQueue.
  ///
  /// In en, this message translates to:
  /// **'Stop queue'**
  String get stopQueue;

  /// No description provided for @theme.
  ///
  /// In en, this message translates to:
  /// **'Theme'**
  String get theme;

  /// No description provided for @themeDark.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get themeDark;

  /// No description provided for @themeLight.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get themeLight;

  /// No description provided for @themeSystem.
  ///
  /// In en, this message translates to:
  /// **'Windows setting'**
  String get themeSystem;

  /// No description provided for @todayAt.
  ///
  /// In en, this message translates to:
  /// **'Today {time}'**
  String todayAt(String time);

  /// No description provided for @toolbarButtons.
  ///
  /// In en, this message translates to:
  /// **'Toolbar buttons'**
  String get toolbarButtons;

  /// No description provided for @upToConnections.
  ///
  /// In en, this message translates to:
  /// **'up to {n} connections'**
  String upToConnections(int n);

  /// No description provided for @validatorChecked.
  ///
  /// In en, this message translates to:
  /// **'ETag checked'**
  String get validatorChecked;

  /// No description provided for @yesterday.
  ///
  /// In en, this message translates to:
  /// **'Yesterday'**
  String get yesterday;

  /// No description provided for @trayShow.
  ///
  /// In en, this message translates to:
  /// **'Show Falcon'**
  String get trayShow;

  /// No description provided for @trayPauseAll.
  ///
  /// In en, this message translates to:
  /// **'Pause all'**
  String get trayPauseAll;

  /// No description provided for @trayResumeAll.
  ///
  /// In en, this message translates to:
  /// **'Resume all'**
  String get trayResumeAll;

  /// No description provided for @trayQuit.
  ///
  /// In en, this message translates to:
  /// **'Quit Falcon'**
  String get trayQuit;

  /// No description provided for @notifyDone.
  ///
  /// In en, this message translates to:
  /// **'Download complete'**
  String get notifyDone;

  /// No description provided for @notifyFailed.
  ///
  /// In en, this message translates to:
  /// **'{name} stopped'**
  String notifyFailed(String name);

  /// No description provided for @notifyLinkCopied.
  ///
  /// In en, this message translates to:
  /// **'Download link copied'**
  String get notifyLinkCopied;

  /// No description provided for @downloadEllipsis.
  ///
  /// In en, this message translates to:
  /// **'Download…'**
  String get downloadEllipsis;

  /// No description provided for @dropHere.
  ///
  /// In en, this message translates to:
  /// **'Drop links here to download'**
  String get dropHere;

  /// No description provided for @language.
  ///
  /// In en, this message translates to:
  /// **'Language'**
  String get language;

  /// No description provided for @clipboardWatch.
  ///
  /// In en, this message translates to:
  /// **'Watch the clipboard'**
  String get clipboardWatch;

  /// No description provided for @clipboardWatchSub.
  ///
  /// In en, this message translates to:
  /// **'When you copy a download link, Falcon offers to download it.'**
  String get clipboardWatchSub;

  /// No description provided for @closeToTray.
  ///
  /// In en, this message translates to:
  /// **'Keep running in the tray'**
  String get closeToTray;

  /// No description provided for @closeToTraySub.
  ///
  /// In en, this message translates to:
  /// **'Closing the window hides Falcon next to the clock; downloads continue.'**
  String get closeToTraySub;

  /// No description provided for @startWithWindows.
  ///
  /// In en, this message translates to:
  /// **'Start with Windows'**
  String get startWithWindows;

  /// No description provided for @startWithWindowsSub.
  ///
  /// In en, this message translates to:
  /// **'Falcon starts in the tray when you sign in, and its queues run.'**
  String get startWithWindowsSub;

  /// No description provided for @notifyComplete.
  ///
  /// In en, this message translates to:
  /// **'Notify when a download finishes'**
  String get notifyComplete;

  /// No description provided for @notifyError.
  ///
  /// In en, this message translates to:
  /// **'Notify when a download stops with a problem'**
  String get notifyError;

  /// No description provided for @playSound.
  ///
  /// In en, this message translates to:
  /// **'Play a sound when a download finishes'**
  String get playSound;

  /// No description provided for @fromBrowserNote.
  ///
  /// In en, this message translates to:
  /// **'From your browser: its cookies and referrer come along, so links that need you signed in still work.'**
  String get fromBrowserNote;

  /// No description provided for @downloadVideo.
  ///
  /// In en, this message translates to:
  /// **'Download video'**
  String get downloadVideo;

  /// No description provided for @readingVideo.
  ///
  /// In en, this message translates to:
  /// **'Reading the video\'s qualities…'**
  String get readingVideo;

  /// No description provided for @quality.
  ///
  /// In en, this message translates to:
  /// **'Quality'**
  String get quality;

  /// No description provided for @needsFfmpeg.
  ///
  /// In en, this message translates to:
  /// **'This video\'s picture and sound come separately. Falcon downloads both now and joins them once FFmpeg is set up in Settings > Browser.'**
  String get needsFfmpeg;

  /// No description provided for @noDrmNote.
  ///
  /// In en, this message translates to:
  /// **'Protected (DRM) and live videos aren\'t downloaded.'**
  String get noDrmNote;

  /// No description provided for @linksOnPage.
  ///
  /// In en, this message translates to:
  /// **'{n, plural, =1{1 link on the page} other{{n} links on the page}}'**
  String linksOnPage(int n);

  /// No description provided for @filterLinks.
  ///
  /// In en, this message translates to:
  /// **'Filter by name or address'**
  String get filterLinks;

  /// No description provided for @all.
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get all;

  /// No description provided for @pickedOf.
  ///
  /// In en, this message translates to:
  /// **'{picked} of {total} chosen'**
  String pickedOf(int picked, int total);

  /// No description provided for @selectAll.
  ///
  /// In en, this message translates to:
  /// **'Select all'**
  String get selectAll;

  /// No description provided for @selectNone.
  ///
  /// In en, this message translates to:
  /// **'Select none'**
  String get selectNone;

  /// No description provided for @categoryFoldersHint.
  ///
  /// In en, this message translates to:
  /// **'Files go to their category folders unless you pick another folder.'**
  String get categoryFoldersHint;

  /// No description provided for @downloadCount.
  ///
  /// In en, this message translates to:
  /// **'{n, plural, =0{Download} =1{Download 1} other{Download {n}}}'**
  String downloadCount(int n);

  /// No description provided for @setBrowser.
  ///
  /// In en, this message translates to:
  /// **'Browser'**
  String get setBrowser;

  /// No description provided for @setBrowserSub.
  ///
  /// In en, this message translates to:
  /// **'Take downloads over from Chrome, Edge and Firefox, and download videos from pages.'**
  String get setBrowserSub;

  /// No description provided for @browserNotSeen.
  ///
  /// In en, this message translates to:
  /// **'The browser extension hasn\'t contacted Falcon since it started.'**
  String get browserNotSeen;

  /// No description provided for @browserSeen.
  ///
  /// In en, this message translates to:
  /// **'The browser extension is connected (last contact {time}).'**
  String browserSeen(String time);

  /// No description provided for @check.
  ///
  /// In en, this message translates to:
  /// **'Check'**
  String get check;

  /// No description provided for @installExtensionChrome.
  ///
  /// In en, this message translates to:
  /// **'Chrome or Edge: open the extensions page, turn on Developer mode, choose Load unpacked, and pick the Chrome and Edge folder below.'**
  String get installExtensionChrome;

  /// No description provided for @installExtensionFirefox.
  ///
  /// In en, this message translates to:
  /// **'Firefox: open about:debugging, choose This Firefox, then Load Temporary Add-on, and pick manifest.json in the Firefox folder. Firefox removes it when it closes until the add-on is signed.'**
  String get installExtensionFirefox;

  /// No description provided for @chromeEdgeFolder.
  ///
  /// In en, this message translates to:
  /// **'Chrome and Edge folder'**
  String get chromeEdgeFolder;

  /// No description provided for @firefoxFolder.
  ///
  /// In en, this message translates to:
  /// **'Firefox folder'**
  String get firefoxFolder;

  /// No description provided for @takeover.
  ///
  /// In en, this message translates to:
  /// **'Take over browser downloads'**
  String get takeover;

  /// No description provided for @takeoverSub.
  ///
  /// In en, this message translates to:
  /// **'When Falcon is running, files of the types below download in Falcon instead of the browser. Hold Alt while clicking a link to let the browser download it.'**
  String get takeoverSub;

  /// No description provided for @askEachDownload.
  ///
  /// In en, this message translates to:
  /// **'Ask for each download'**
  String get askEachDownload;

  /// No description provided for @askEachDownloadSub.
  ///
  /// In en, this message translates to:
  /// **'Show the download window for each file. Turn off to start files right away.'**
  String get askEachDownloadSub;

  /// No description provided for @takeoverTypes.
  ///
  /// In en, this message translates to:
  /// **'File types'**
  String get takeoverTypes;

  /// No description provided for @takeoverTypesSub.
  ///
  /// In en, this message translates to:
  /// **'Extensions, separated by spaces.'**
  String get takeoverTypesSub;

  /// No description provided for @takeoverMin.
  ///
  /// In en, this message translates to:
  /// **'Leave files smaller than this to the browser (KB)'**
  String get takeoverMin;

  /// No description provided for @skipSites.
  ///
  /// In en, this message translates to:
  /// **'Sites to leave alone'**
  String get skipSites;

  /// No description provided for @skipSitesSub.
  ///
  /// In en, this message translates to:
  /// **'Their downloads stay in the browser.'**
  String get skipSitesSub;

  /// No description provided for @alwaysSites.
  ///
  /// In en, this message translates to:
  /// **'Always take over from these sites'**
  String get alwaysSites;

  /// No description provided for @alwaysSitesSub.
  ///
  /// In en, this message translates to:
  /// **'Any file type from these sites comes to Falcon.'**
  String get alwaysSitesSub;

  /// No description provided for @videoButton.
  ///
  /// In en, this message translates to:
  /// **'Video download button'**
  String get videoButton;

  /// No description provided for @videoButtonSub.
  ///
  /// In en, this message translates to:
  /// **'Show a button on pages with video, and list the videos found in the extension\'s menu.'**
  String get videoButtonSub;

  /// No description provided for @ffmpeg.
  ///
  /// In en, this message translates to:
  /// **'FFmpeg (joins video and sound)'**
  String get ffmpeg;

  /// No description provided for @ffmpegMissing.
  ///
  /// In en, this message translates to:
  /// **'Not found. Videos whose picture and sound come separately wait until it\'s set up.'**
  String get ffmpegMissing;

  /// No description provided for @ffmpegFound.
  ///
  /// In en, this message translates to:
  /// **'Using {path}'**
  String ffmpegFound(String path);

  /// No description provided for @chooseFfmpeg.
  ///
  /// In en, this message translates to:
  /// **'Choose ffmpeg.exe'**
  String get chooseFfmpeg;

  /// No description provided for @ffmpegWhere.
  ///
  /// In en, this message translates to:
  /// **'Falcon doesn\'t include FFmpeg. Windows builds are listed on ffmpeg.org: unzip one and choose its ffmpeg.exe here, or put ffmpeg.exe next to falcon.exe.'**
  String get ffmpegWhere;

  /// No description provided for @tbScheduler.
  ///
  /// In en, this message translates to:
  /// **'Scheduler'**
  String get tbScheduler;

  /// No description provided for @tbGrabber.
  ///
  /// In en, this message translates to:
  /// **'Grabber'**
  String get tbGrabber;

  /// No description provided for @schedTitle.
  ///
  /// In en, this message translates to:
  /// **'Scheduler'**
  String get schedTitle;

  /// No description provided for @schedStartAt.
  ///
  /// In en, this message translates to:
  /// **'Start at'**
  String get schedStartAt;

  /// No description provided for @schedStopAt.
  ///
  /// In en, this message translates to:
  /// **'Stop at'**
  String get schedStopAt;

  /// No description provided for @schedDays.
  ///
  /// In en, this message translates to:
  /// **'Days'**
  String get schedDays;

  /// No description provided for @schedOnce.
  ///
  /// In en, this message translates to:
  /// **'Once, on'**
  String get schedOnce;

  /// No description provided for @schedEnabled.
  ///
  /// In en, this message translates to:
  /// **'Use this schedule'**
  String get schedEnabled;

  /// No description provided for @schedAfterDone.
  ///
  /// In en, this message translates to:
  /// **'When the queue is done'**
  String get schedAfterDone;

  /// No description provided for @afterNothing.
  ///
  /// In en, this message translates to:
  /// **'Do nothing'**
  String get afterNothing;

  /// No description provided for @afterQuit.
  ///
  /// In en, this message translates to:
  /// **'Close Falcon'**
  String get afterQuit;

  /// No description provided for @afterSleep.
  ///
  /// In en, this message translates to:
  /// **'Sleep'**
  String get afterSleep;

  /// No description provided for @afterHibernate.
  ///
  /// In en, this message translates to:
  /// **'Hibernate'**
  String get afterHibernate;

  /// No description provided for @afterShutdown.
  ///
  /// In en, this message translates to:
  /// **'Shut down'**
  String get afterShutdown;

  /// No description provided for @schedSync.
  ///
  /// In en, this message translates to:
  /// **'Check finished files for changes'**
  String get schedSync;

  /// No description provided for @schedSyncSub.
  ///
  /// In en, this message translates to:
  /// **'Downloads again any file that changed on the server'**
  String get schedSyncSub;

  /// No description provided for @syncOff.
  ///
  /// In en, this message translates to:
  /// **'Off'**
  String get syncOff;

  /// No description provided for @syncM30.
  ///
  /// In en, this message translates to:
  /// **'Every 30 minutes'**
  String get syncM30;

  /// No description provided for @syncH1.
  ///
  /// In en, this message translates to:
  /// **'Every hour'**
  String get syncH1;

  /// No description provided for @syncH6.
  ///
  /// In en, this message translates to:
  /// **'Every 6 hours'**
  String get syncH6;

  /// No description provided for @syncD1.
  ///
  /// In en, this message translates to:
  /// **'Every day'**
  String get syncD1;

  /// No description provided for @startNow.
  ///
  /// In en, this message translates to:
  /// **'Start now'**
  String get startNow;

  /// No description provided for @stopNow.
  ///
  /// In en, this message translates to:
  /// **'Stop now'**
  String get stopNow;

  /// No description provided for @removeSchedule.
  ///
  /// In en, this message translates to:
  /// **'Remove schedule'**
  String get removeSchedule;

  /// No description provided for @dayMon.
  ///
  /// In en, this message translates to:
  /// **'Mon'**
  String get dayMon;

  /// No description provided for @dayTue.
  ///
  /// In en, this message translates to:
  /// **'Tue'**
  String get dayTue;

  /// No description provided for @dayWed.
  ///
  /// In en, this message translates to:
  /// **'Wed'**
  String get dayWed;

  /// No description provided for @dayThu.
  ///
  /// In en, this message translates to:
  /// **'Thu'**
  String get dayThu;

  /// No description provided for @dayFri.
  ///
  /// In en, this message translates to:
  /// **'Fri'**
  String get dayFri;

  /// No description provided for @daySat.
  ///
  /// In en, this message translates to:
  /// **'Sat'**
  String get daySat;

  /// No description provided for @daySun.
  ///
  /// In en, this message translates to:
  /// **'Sun'**
  String get daySun;

  /// No description provided for @whenDoneTitle.
  ///
  /// In en, this message translates to:
  /// **'Queue finished'**
  String get whenDoneTitle;

  /// No description provided for @whenDoneBody.
  ///
  /// In en, this message translates to:
  /// **'Falcon will {action} in {seconds} seconds.'**
  String whenDoneBody(String action, int seconds);

  /// No description provided for @actSleep.
  ///
  /// In en, this message translates to:
  /// **'put the computer to sleep'**
  String get actSleep;

  /// No description provided for @actHibernate.
  ///
  /// In en, this message translates to:
  /// **'hibernate the computer'**
  String get actHibernate;

  /// No description provided for @actShutdown.
  ///
  /// In en, this message translates to:
  /// **'shut down the computer'**
  String get actShutdown;

  /// No description provided for @actQuit.
  ///
  /// In en, this message translates to:
  /// **'close'**
  String get actQuit;

  /// No description provided for @doItNow.
  ///
  /// In en, this message translates to:
  /// **'Do it now'**
  String get doItNow;

  /// No description provided for @notifySchedStarted.
  ///
  /// In en, this message translates to:
  /// **'{queue} started on schedule'**
  String notifySchedStarted(String queue);

  /// No description provided for @notifySchedStopped.
  ///
  /// In en, this message translates to:
  /// **'{queue} stopped on schedule'**
  String notifySchedStopped(String queue);

  /// No description provided for @notifySynced.
  ///
  /// In en, this message translates to:
  /// **'{count} changed files are downloading again'**
  String notifySynced(int count);

  /// No description provided for @zipPreview.
  ///
  /// In en, this message translates to:
  /// **'Preview contents'**
  String get zipPreview;

  /// No description provided for @zipTitle.
  ///
  /// In en, this message translates to:
  /// **'Contents of {name}'**
  String zipTitle(String name);

  /// No description provided for @zipDownloadSelected.
  ///
  /// In en, this message translates to:
  /// **'Download selected'**
  String get zipDownloadSelected;

  /// No description provided for @zipSelected.
  ///
  /// In en, this message translates to:
  /// **'{count} files selected, {size}'**
  String zipSelected(int count, String size);

  /// No description provided for @zipSelectAll.
  ///
  /// In en, this message translates to:
  /// **'Select all'**
  String get zipSelectAll;

  /// No description provided for @zipProtected.
  ///
  /// In en, this message translates to:
  /// **'protected'**
  String get zipProtected;

  /// No description provided for @zipSaved.
  ///
  /// In en, this message translates to:
  /// **'Saved {count} files'**
  String zipSaved(int count);

  /// No description provided for @zipLoading.
  ///
  /// In en, this message translates to:
  /// **'Reading the list of files…'**
  String get zipLoading;

  /// No description provided for @grabberTitle.
  ///
  /// In en, this message translates to:
  /// **'Site grabber'**
  String get grabberTitle;

  /// No description provided for @grabberNew.
  ///
  /// In en, this message translates to:
  /// **'New project'**
  String get grabberNew;

  /// No description provided for @grabberEmpty.
  ///
  /// In en, this message translates to:
  /// **'No projects yet. A project collects the files a site links to, and can keep a copy of its pages for reading offline.'**
  String get grabberEmpty;

  /// No description provided for @grabberRun.
  ///
  /// In en, this message translates to:
  /// **'Run'**
  String get grabberRun;

  /// No description provided for @grabberStop.
  ///
  /// In en, this message translates to:
  /// **'Stop'**
  String get grabberStop;

  /// No description provided for @grabberEdit.
  ///
  /// In en, this message translates to:
  /// **'Edit'**
  String get grabberEdit;

  /// No description provided for @grabberRunning.
  ///
  /// In en, this message translates to:
  /// **'Reading pages: {pages} read, {files} files found'**
  String grabberRunning(int pages, int files);

  /// No description provided for @grabberDone.
  ///
  /// In en, this message translates to:
  /// **'Last run: {added} new files added ({pages} pages read)'**
  String grabberDone(int added, int pages);

  /// No description provided for @grabberFailed.
  ///
  /// In en, this message translates to:
  /// **'Stopped: {message}'**
  String grabberFailed(String message);

  /// No description provided for @grabberNever.
  ///
  /// In en, this message translates to:
  /// **'Not run yet'**
  String get grabberNever;

  /// No description provided for @grabberLastRun.
  ///
  /// In en, this message translates to:
  /// **'Last run {when}'**
  String grabberLastRun(String when);

  /// No description provided for @gName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get gName;

  /// No description provided for @gStart.
  ///
  /// In en, this message translates to:
  /// **'Start address'**
  String get gStart;

  /// No description provided for @gDepth.
  ///
  /// In en, this message translates to:
  /// **'Follow links'**
  String get gDepth;

  /// No description provided for @gDepthSub.
  ///
  /// In en, this message translates to:
  /// **'How many links away from the start page'**
  String get gDepthSub;

  /// No description provided for @gTypes.
  ///
  /// In en, this message translates to:
  /// **'File types'**
  String get gTypes;

  /// No description provided for @gTypesHint.
  ///
  /// In en, this message translates to:
  /// **'For example: pdf zip jpg'**
  String get gTypesHint;

  /// No description provided for @gSameSite.
  ///
  /// In en, this message translates to:
  /// **'Stay on this site'**
  String get gSameSite;

  /// No description provided for @gExclude.
  ///
  /// In en, this message translates to:
  /// **'Skip addresses containing'**
  String get gExclude;

  /// No description provided for @gMaxPages.
  ///
  /// In en, this message translates to:
  /// **'Most pages to read'**
  String get gMaxPages;

  /// No description provided for @gOffline.
  ///
  /// In en, this message translates to:
  /// **'Keep a copy of the pages for reading offline'**
  String get gOffline;

  /// No description provided for @gRepeat.
  ///
  /// In en, this message translates to:
  /// **'Run again'**
  String get gRepeat;

  /// No description provided for @repeatNever.
  ///
  /// In en, this message translates to:
  /// **'Never'**
  String get repeatNever;

  /// No description provided for @repeat6h.
  ///
  /// In en, this message translates to:
  /// **'Every 6 hours'**
  String get repeat6h;

  /// No description provided for @repeatDaily.
  ///
  /// In en, this message translates to:
  /// **'Every day'**
  String get repeatDaily;

  /// No description provided for @repeatWeekly.
  ///
  /// In en, this message translates to:
  /// **'Every week'**
  String get repeatWeekly;

  /// No description provided for @gRobotsNote.
  ///
  /// In en, this message translates to:
  /// **'Falcon follows each site\'s robots.txt, waits between pages, and doesn\'t run page scripts.'**
  String get gRobotsNote;

  /// No description provided for @setNetwork.
  ///
  /// In en, this message translates to:
  /// **'Network'**
  String get setNetwork;

  /// No description provided for @setNetworkSub.
  ///
  /// In en, this message translates to:
  /// **'Proxy and saved logins'**
  String get setNetworkSub;

  /// No description provided for @proxy.
  ///
  /// In en, this message translates to:
  /// **'Proxy'**
  String get proxy;

  /// No description provided for @proxyOff.
  ///
  /// In en, this message translates to:
  /// **'None'**
  String get proxyOff;

  /// No description provided for @proxySystem.
  ///
  /// In en, this message translates to:
  /// **'Windows settings'**
  String get proxySystem;

  /// No description provided for @proxyManual.
  ///
  /// In en, this message translates to:
  /// **'Manual'**
  String get proxyManual;

  /// No description provided for @proxySystemSub.
  ///
  /// In en, this message translates to:
  /// **'Uses Windows\' proxy settings, including setup scripts and automatic detection.'**
  String get proxySystemSub;

  /// No description provided for @proxyHttp.
  ///
  /// In en, this message translates to:
  /// **'HTTP proxy'**
  String get proxyHttp;

  /// No description provided for @proxyHttps.
  ///
  /// In en, this message translates to:
  /// **'HTTPS proxy'**
  String get proxyHttps;

  /// No description provided for @proxySocks.
  ///
  /// In en, this message translates to:
  /// **'SOCKS5 proxy'**
  String get proxySocks;

  /// No description provided for @proxyBypass.
  ///
  /// In en, this message translates to:
  /// **'Connect directly to'**
  String get proxyBypass;

  /// No description provided for @proxyHint.
  ///
  /// In en, this message translates to:
  /// **'host:port'**
  String get proxyHint;

  /// No description provided for @proxyCheck.
  ///
  /// In en, this message translates to:
  /// **'Check an address'**
  String get proxyCheck;

  /// No description provided for @proxyResult.
  ///
  /// In en, this message translates to:
  /// **'Falcon would use: {result}'**
  String proxyResult(String result);

  /// No description provided for @proxyDirect.
  ///
  /// In en, this message translates to:
  /// **'a direct connection'**
  String get proxyDirect;

  /// No description provided for @logins.
  ///
  /// In en, this message translates to:
  /// **'Saved logins'**
  String get logins;

  /// No description provided for @loginsSub.
  ///
  /// In en, this message translates to:
  /// **'Kept in Windows Credential Manager and used when a site asks Falcon to sign in. A login is sent only to the site you enter; write *.example.com to include its subdomains. Sites on your own network that use Windows sign-in work with your Windows account.'**
  String get loginsSub;

  /// No description provided for @loginAdd.
  ///
  /// In en, this message translates to:
  /// **'Add login'**
  String get loginAdd;

  /// No description provided for @loginSite.
  ///
  /// In en, this message translates to:
  /// **'Site'**
  String get loginSite;

  /// No description provided for @loginUser.
  ///
  /// In en, this message translates to:
  /// **'User name'**
  String get loginUser;

  /// No description provided for @loginPassword.
  ///
  /// In en, this message translates to:
  /// **'Password'**
  String get loginPassword;

  /// No description provided for @loginsEmpty.
  ///
  /// In en, this message translates to:
  /// **'No saved logins'**
  String get loginsEmpty;

  /// No description provided for @setSafety.
  ///
  /// In en, this message translates to:
  /// **'Safety'**
  String get setSafety;

  /// No description provided for @setSafetySub.
  ///
  /// In en, this message translates to:
  /// **'Virus scan when a download finishes'**
  String get setSafetySub;

  /// No description provided for @scanOn.
  ///
  /// In en, this message translates to:
  /// **'Scan finished downloads'**
  String get scanOn;

  /// No description provided for @scanOnSub.
  ///
  /// In en, this message translates to:
  /// **'A file the scanner flags is marked as failed.'**
  String get scanOnSub;

  /// No description provided for @scanWith.
  ///
  /// In en, this message translates to:
  /// **'Scanner'**
  String get scanWith;

  /// No description provided for @scanDefender.
  ///
  /// In en, this message translates to:
  /// **'Windows Security'**
  String get scanDefender;

  /// No description provided for @scanOther.
  ///
  /// In en, this message translates to:
  /// **'Other program'**
  String get scanOther;

  /// No description provided for @scanProgram.
  ///
  /// In en, this message translates to:
  /// **'Program'**
  String get scanProgram;

  /// No description provided for @scanArgs.
  ///
  /// In en, this message translates to:
  /// **'Arguments ({file} is the downloaded file)'**
  String scanArgs(Object file);

  /// No description provided for @scanNoDefender.
  ///
  /// In en, this message translates to:
  /// **'Windows Security\'s scanner wasn\'t found on this computer.'**
  String get scanNoDefender;

  /// No description provided for @setUpdates.
  ///
  /// In en, this message translates to:
  /// **'Updates'**
  String get setUpdates;

  /// No description provided for @setUpdatesSub.
  ///
  /// In en, this message translates to:
  /// **'New versions from GitHub'**
  String get setUpdatesSub;

  /// No description provided for @updVersion.
  ///
  /// In en, this message translates to:
  /// **'You have Falcon {version}'**
  String updVersion(String version);

  /// No description provided for @updToken.
  ///
  /// In en, this message translates to:
  /// **'GitHub access token'**
  String get updToken;

  /// No description provided for @updTokenSub.
  ///
  /// In en, this message translates to:
  /// **'While the project\'s repository is private, Falcon needs a GitHub token that can read it (fine-grained, read-only Contents). It\'s kept in Windows Credential Manager.'**
  String get updTokenSub;

  /// No description provided for @updTokenSaved.
  ///
  /// In en, this message translates to:
  /// **'A token is saved'**
  String get updTokenSaved;

  /// No description provided for @updTokenSave.
  ///
  /// In en, this message translates to:
  /// **'Save token'**
  String get updTokenSave;

  /// No description provided for @updTokenRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove token'**
  String get updTokenRemove;

  /// No description provided for @updAuto.
  ///
  /// In en, this message translates to:
  /// **'Check once a day'**
  String get updAuto;

  /// No description provided for @updCheck.
  ///
  /// In en, this message translates to:
  /// **'Check now'**
  String get updCheck;

  /// No description provided for @updChecking.
  ///
  /// In en, this message translates to:
  /// **'Checking…'**
  String get updChecking;

  /// No description provided for @updUpToDate.
  ///
  /// In en, this message translates to:
  /// **'Falcon is up to date'**
  String get updUpToDate;

  /// No description provided for @updAvailable.
  ///
  /// In en, this message translates to:
  /// **'Falcon {version} is available'**
  String updAvailable(String version);

  /// No description provided for @updInstall.
  ///
  /// In en, this message translates to:
  /// **'Install and restart'**
  String get updInstall;

  /// No description provided for @updInstalling.
  ///
  /// In en, this message translates to:
  /// **'Downloading the update…'**
  String get updInstalling;

  /// No description provided for @browserWaiting.
  ///
  /// In en, this message translates to:
  /// **'{n, plural, =1{1 more download from your browser} other{{n} more downloads from your browser}}'**
  String browserWaiting(int n);

  /// No description provided for @browserFull.
  ///
  /// In en, this message translates to:
  /// **'{n} downloads are already waiting in Falcon. New ones stay in your browser.'**
  String browserFull(int n);

  /// No description provided for @browserAgain.
  ///
  /// In en, this message translates to:
  /// **'You closed this download in Falcon a moment ago, so it stays in your browser.'**
  String get browserAgain;

  /// No description provided for @browserProblem.
  ///
  /// In en, this message translates to:
  /// **'Your browser can\'t reach Falcon: {reason}'**
  String browserProblem(String reason);

  /// No description provided for @notifyMore.
  ///
  /// In en, this message translates to:
  /// **'{n, plural, =1{1 more download finished or stopped} other{{n} more downloads finished or stopped}}'**
  String notifyMore(int n);

  /// No description provided for @updPage.
  ///
  /// In en, this message translates to:
  /// **'Open the download page'**
  String get updPage;

  /// No description provided for @updByHand.
  ///
  /// In en, this message translates to:
  /// **'Falcon can\'t check who made it, so install it by hand.'**
  String get updByHand;

  /// No description provided for @startSafe.
  ///
  /// In en, this message translates to:
  /// **'Falcon stopped unexpectedly the last two times it started. Everything is paused, and your browser keeps its downloads. Resume your downloads here, and turn the browser on again in Settings > Browser.'**
  String get startSafe;

  /// No description provided for @startRestored.
  ///
  /// In en, this message translates to:
  /// **'The list of downloads was damaged, so Falcon opened its latest copy (at most a few days old).'**
  String get startRestored;

  /// No description provided for @startSettingsProblem.
  ///
  /// In en, this message translates to:
  /// **'Falcon could not apply your network and safety settings, so no download starts: {error} Check Settings, then start Falcon again.'**
  String startSettingsProblem(String error);

  /// No description provided for @startEmpty.
  ///
  /// In en, this message translates to:
  /// **'The list of downloads was damaged and there was no copy of it, so it starts empty. Your downloaded files are still there.'**
  String get startEmpty;

  /// No description provided for @startFailed.
  ///
  /// In en, this message translates to:
  /// **'Falcon can\'t start'**
  String get startFailed;

  /// No description provided for @startFailedSub.
  ///
  /// In en, this message translates to:
  /// **'Close this window, restart the computer and try again. Your downloaded files aren\'t affected.'**
  String get startFailedSub;
}

class _SDelegate extends LocalizationsDelegate<S> {
  const _SDelegate();

  @override
  Future<S> load(Locale locale) {
    return SynchronousFuture<S>(lookupS(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['ar', 'en'].contains(locale.languageCode);

  @override
  bool shouldReload(_SDelegate old) => false;
}

S lookupS(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'ar':
      return SAr();
    case 'en':
      return SEn();
  }

  throw FlutterError(
    'S.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
