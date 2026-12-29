part of 'settings_page.dart';

class _Network extends ConsumerStatefulWidget {
  const _Network();
  @override
  ConsumerState<_Network> createState() => _NetworkState();
}

class _NetworkState extends ConsumerState<_Network> {
  late final TextEditingController _http, _https, _socks, _bypass;
  final _check = TextEditingController(text: 'https://example.com/');
  String? _checkResult;
  List<LoginInfo> _logins = const [];

  AdvancedApi? get _adv => ref.read(advancedProvider);

  @override
  void initState() {
    super.initState();
    final s0 = ref.read(settingsProvider);
    _http = TextEditingController(text: s0.proxyHttp);
    _https = TextEditingController(text: s0.proxyHttps);
    _socks = TextEditingController(text: s0.proxySocks);
    _bypass = TextEditingController(text: s0.proxyBypass);
    _loadLogins();
  }

  Future<void> _loadLogins() async {
    final l = await _adv?.logins() ?? const <LoginInfo>[];
    if (mounted) setState(() => _logins = l);
  }

  @override
  void dispose() {
    for (final c in [_http, _https, _socks, _bypass, _check]) {
      c.dispose();
    }
    super.dispose();
  }

  void upd(AppSettings Function(AppSettings) f) => ref.read(settingsProvider.notifier).update(f);

  Future<void> _addLogin() async {
    final l = context.l;
    final site = TextEditingController();
    final user = TextEditingController();
    final pass = TextEditingController();
    String? err;
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, set) {
          final c = ctx.fc;
          return AlertDialog(
            title: Text(l.loginAdd, style: ui(16, c.text, weight: FontWeight.w600)),
            content: SizedBox(
              width: 380,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  fieldLabelText(ctx, l.loginSite),
                  TextField(key: const Key('login-site'), controller: site, autofocus: true, style: mono(13, c.text), decoration: const InputDecoration(hintText: 'files.example.com')),
                  fieldLabelText(ctx, l.loginUser),
                  TextField(key: const Key('login-user'), controller: user, style: ui(13.5, c.text)),
                  fieldLabelText(ctx, l.loginPassword),
                  TextField(key: const Key('login-pass'), controller: pass, obscureText: true, style: ui(13.5, c.text)),
                  if (err != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(err!, style: ui(12.5, c.danger))),
                ],
              ),
            ),
            actions: [
              FButton(label: l.cancel, onPressed: () => Navigator.pop(ctx)),
              FButton(
                key: const Key('login-save'),
                label: l.save,
                primary: true,
                onPressed: () async {
                  try {
                    await _adv!.saveLogin(site.text, user.text, pass.text);
                    if (ctx.mounted) Navigator.pop(ctx);
                  } catch (e) {
                    set(() => err = '$e');
                  }
                },
              ),
            ],
          );
        },
      ),
    );
    await _loadLogins();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    Widget field(TextEditingController ctl, Key key, void Function(String) set, {String? hint}) => SizedBox(
      width: 320,
      child: TextField(
        key: key,
        controller: ctl,
        style: mono(12.5, c.text),
        decoration: InputDecoration(hintText: hint),
        onSubmitted: set,
        onTapOutside: (_) => set(ctl.text),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setNetwork, l.setNetworkSub),
        _Row(
          title: l.proxy,
          subtitle: s.proxyMode == 'system' ? l.proxySystemSub : null,
          control: SegmentedButton<String>(
            key: const Key('set-proxy-mode'),
            segments: [
              ButtonSegment(value: 'none', label: Text(l.proxyOff)),
              ButtonSegment(value: 'system', label: Text(l.proxySystem)),
              ButtonSegment(value: 'manual', label: Text(l.proxyManual)),
            ],
            selected: {s.proxyMode},
            onSelectionChanged: (v) => upd((s) => s.copyWith(proxyMode: v.first)),
          ),
        ),
        if (s.proxyMode == 'manual') ...[
          _Row(title: l.proxyHttp, control: field(_http, const Key('set-proxy-http'), (v) => upd((s) => s.copyWith(proxyHttp: v.trim())), hint: l.proxyHint)),
          _Row(title: l.proxyHttps, control: field(_https, const Key('set-proxy-https'), (v) => upd((s) => s.copyWith(proxyHttps: v.trim())), hint: l.proxyHint)),
          _Row(title: l.proxySocks, control: field(_socks, const Key('set-proxy-socks'), (v) => upd((s) => s.copyWith(proxySocks: v.trim())), hint: 'socks5://host:port')),
          _Row(title: l.proxyBypass, control: field(_bypass, const Key('set-proxy-bypass'), (v) => upd((s) => s.copyWith(proxyBypass: v.trim())), hint: '*.corp; <local>')),
        ],
        _Row(
          title: l.proxyCheck,
          subtitle: _checkResult == null ? null : l.proxyResult(_checkResult == 'direct' ? l.proxyDirect : _checkResult!),
          control: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              SizedBox(width: 240, child: TextField(controller: _check, style: mono(12.5, c.text))),
              const SizedBox(width: 8),
              FButton(
                key: const Key('set-proxy-check'),
                compact: true,
                label: l.proxyCheck,
                onPressed: _adv == null
                    ? null
                    : () async {
                        final r = await _adv!.proxyFor(_check.text.trim());
                        if (mounted) setState(() => _checkResult = r);
                      },
              ),
            ],
          ),
        ),
        const SizedBox(height: 22),
        Row(
          children: [
            Expanded(child: Text(l.logins, style: ui(15, c.text, weight: FontWeight.w600))),
            FButton(key: const Key('login-add'), compact: true, icon: Icons.add_rounded, label: l.loginAdd, onPressed: _adv == null ? null : _addLogin),
          ],
        ),
        const SizedBox(height: 4),
        Text(l.loginsSub, style: ui(12.5, c.muted)),
        const SizedBox(height: 8),
        if (_logins.isEmpty) Padding(padding: const EdgeInsets.symmetric(vertical: 10), child: Text(l.loginsEmpty, style: ui(13, c.muted))),
        for (final lg in _logins)
          _Row(
            title: lg.host,
            subtitle: lg.user,
            control: IconButton(
              tooltip: l.delete,
              onPressed: () async {
                await _adv!.removeLogin(lg.host);
                await _loadLogins();
              },
              icon: Icon(Icons.delete_outline_rounded, size: 18, color: c.muted),
            ),
          ),
      ],
    );
  }
}

class _Safety extends ConsumerStatefulWidget {
  const _Safety();
  @override
  ConsumerState<_Safety> createState() => _SafetyState();
}

class _SafetyState extends ConsumerState<_Safety> {
  late final TextEditingController _args;
  bool? _defender;

  @override
  void initState() {
    super.initState();
    _args = TextEditingController(text: ref.read(settingsProvider).scanArgs);
    ref.read(advancedProvider)?.defenderAvailable().then((v) {
      if (mounted) setState(() => _defender = v);
    });
  }

  @override
  void dispose() {
    _args.dispose();
    super.dispose();
  }

  void upd(AppSettings Function(AppSettings) f) => ref.read(settingsProvider.notifier).update(f);

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    final other = s.scanProgram.isNotEmpty;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setSafety, l.setSafetySub),
        _Row(
          title: l.scanOn,
          subtitle: l.scanOnSub,
          control: Switch(key: const Key('set-scan'), value: s.scanOn, onChanged: (v) => upd((s) => s.copyWith(scanOn: v))),
        ),
        _Row(
          title: l.scanWith,
          subtitle: !other && _defender == false ? l.scanNoDefender : (other ? s.scanProgram : null),
          control: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              SegmentedButton<bool>(
                segments: [ButtonSegment(value: false, label: Text(l.scanDefender)), ButtonSegment(value: true, label: Text(l.scanOther))],
                selected: {other},
                onSelectionChanged: (v) async {
                  if (!v.first) {
                    upd((s) => s.copyWith(scanProgram: ''));
                    return;
                  }
                  final f = await openFile(acceptedTypeGroups: const [XTypeGroup(label: 'exe', extensions: ['exe', 'bat', 'cmd'])]);
                  if (f != null) upd((s) => s.copyWith(scanProgram: f.path));
                },
              ),
            ],
          ),
        ),
        if (other)
          _Row(
            title: l.scanArgs('{file}'),
            control: SizedBox(
              width: 280,
              child: TextField(
                controller: _args,
                style: mono(12.5, c.text),
                onSubmitted: (v) => upd((s) => s.copyWith(scanArgs: v)),
                onTapOutside: (_) => upd((s) => s.copyWith(scanArgs: _args.text)),
              ),
            ),
          ),
      ],
    );
  }
}

class _Updates extends ConsumerStatefulWidget {
  const _Updates();
  @override
  ConsumerState<_Updates> createState() => _UpdatesState();
}

class _UpdatesState extends ConsumerState<_Updates> {
  final _token = TextEditingController();
  bool _hasToken = false;
  bool _busy = false;
  String? _msg;
  UpdateInfo? _found;

  AdvancedApi? get _adv => ref.read(advancedProvider);

  @override
  void initState() {
    super.initState();
    _adv?.hasUpdateToken().then((v) {
      if (mounted) setState(() => _hasToken = v);
    });
  }

  @override
  void dispose() {
    _token.dispose();
    super.dispose();
  }

  Future<void> _check() async {
    final l = context.l;
    setState(() {
      _busy = true;
      _msg = l.updChecking;
      _found = null;
    });
    try {
      final u = await _adv!.checkUpdate(appVersion);
      if (!mounted) return;
      setState(() {
        _found = u;
        _msg = u == null
            ? l.updUpToDate
            : u.installable
            ? l.updAvailable(u.version)
            : '${l.updAvailable(u.version)}. ${l.updByHand}';
      });
    } catch (e) {
      if (mounted) setState(() => _msg = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _openPage() async {
    try {
      await ref.read(engineProvider).openPage(_found!.page);
    } catch (e) {
      if (mounted) setState(() => _msg = '$e');
    }
  }

  Future<void> _install() async {
    final l = context.l;
    setState(() {
      _busy = true;
      _msg = l.updInstalling;
    });
    try {
      await _adv!.installUpdate(_found!, appVersion);
      await installUpdateHook?.call();
    } catch (e) {
      if (mounted) setState(() => _msg = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setUpdates, l.setUpdatesSub),
        _Row(
          title: l.updVersion(appVersion),
          subtitle: _msg,
          control: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (_found != null) ...[
                if (_found!.installable)
                  FButton(key: const Key('upd-install'), primary: true, label: l.updInstall, onPressed: _busy ? null : _install)
                else
                  FButton(key: const Key('upd-page'), primary: true, label: l.updPage, onPressed: _openPage),
                const SizedBox(width: 8),
              ],
              FButton(key: const Key('upd-check'), label: l.updCheck, onPressed: _busy || _adv == null ? null : _check),
            ],
          ),
        ),
        _Row(
          title: l.updAuto,
          control: Switch(key: const Key('upd-auto'), value: s.autoUpdate, onChanged: (v) => ref.read(settingsProvider.notifier).update((s) => s.copyWith(autoUpdate: v))),
        ),
        _Row(
          title: l.updToken,
          subtitle: _hasToken ? '${l.updTokenSaved}. ${l.updTokenSub}' : l.updTokenSub,
          control: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              SizedBox(width: 220, child: TextField(key: const Key('upd-token'), controller: _token, obscureText: true, style: mono(12.5, c.text), decoration: const InputDecoration(hintText: 'github_pat_…'))),
              const SizedBox(width: 8),
              FButton(
                key: const Key('upd-token-save'),
                compact: true,
                label: l.updTokenSave,
                onPressed: _adv == null
                    ? null
                    : () async {
                        await _adv!.setUpdateToken(_token.text);
                        _token.clear();
                        final has = await _adv!.hasUpdateToken();
                        if (mounted) setState(() => _hasToken = has);
                      },
              ),
              if (_hasToken)
                IconButton(
                  tooltip: l.updTokenRemove,
                  onPressed: () async {
                    await _adv!.setUpdateToken('');
                    if (mounted) setState(() => _hasToken = false);
                  },
                  icon: Icon(Icons.delete_outline_rounded, size: 18, color: c.muted),
                ),
            ],
          ),
        ),
      ],
    );
  }
}

/// Set by the desktop side: closes Falcon after the update installer has started.
Future<void> Function()? installUpdateHook;

Widget fieldLabelText(BuildContext context, String t) {
  final c = context.fc;
  return Padding(padding: const EdgeInsets.only(bottom: 6, top: 12), child: Text(t, style: ui(12.5, c.muted)));
}
