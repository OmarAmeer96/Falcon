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
