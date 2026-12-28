#include <flutter/dart_project.h>
#include <flutter/flutter_view_controller.h>
#include <windows.h>

#include <fstream>
#include <string>
#include <vector>

#include "flutter_window.h"
#include "utils.h"

// Set when Windows starts Falcon at sign-in with --minimized: stay in the tray.
bool g_start_hidden = false;

namespace {

// Leaves the arguments for the running Falcon in its inbox folder. The file is written under another
// name first, so Falcon never reads half of it.
bool LeaveInInbox(const std::vector<std::string>& args) {
  // the size it needs, whatever the length of the profile's path
  DWORD n = ::GetEnvironmentVariableW(L"LOCALAPPDATA", nullptr, 0);
  if (n == 0) return false;
  std::wstring base(n, L'\0');
  n = ::GetEnvironmentVariableW(L"LOCALAPPDATA", base.data(), n);
  if (n == 0 || n >= base.size()) return false;
  base.resize(n);
  std::wstring dir = base + L"\\Falcon";
  ::CreateDirectoryW(dir.c_str(), nullptr);
  dir += L"\\inbox";
  ::CreateDirectoryW(dir.c_str(), nullptr);
  std::wstring file = dir + L"\\" + std::to_wstring(::GetTickCount64()) + L"-" + std::to_wstring(::GetCurrentProcessId());
  std::wstring part = file + L".part";
  {
    std::ofstream out(part, std::ios::binary);
    // one per line: a line break inside an argument must not make two of it
    for (auto a : args) {
      for (char& c : a) {
        if (c == '\n' || c == '\r') c = ' ';
      }
      out << a << "\n";
    }
    out.close();
    if (!out) {
      ::DeleteFileW(part.c_str());
      return false;
    }
  }
  return ::MoveFileExW(part.c_str(), (file + L".txt").c_str(), MOVEFILE_REPLACE_EXISTING) != 0;
}

void HandOver(const std::vector<std::string>& args) {
  bool has_work = false, minimized = false;
  for (const auto& a : args) {
    if (a == "--minimized") {
      minimized = true;
    } else {
      has_work = true;
    }
  }
  HWND existing = ::FindWindowW(L"FLUTTER_RUNNER_WIN32_WINDOW", L"Falcon");
  if (existing != nullptr) {
    // let the running Falcon come to the front when it needs to
    DWORD pid = 0;
    ::GetWindowThreadProcessId(existing, &pid);
    if (pid != 0) ::AllowSetForegroundWindow(pid);
  }
  // Falcon shows what it needs for the arguments by itself
  if (has_work && LeaveInInbox(args)) return;
  // started at sign-in (or by the browser): stay in the tray
  if (minimized || existing == nullptr) return;
  // the "Async" calls only leave a message, so a hung window can't block this process
  ::ShowWindowAsync(existing, ::IsIconic(existing) ? SW_RESTORE : SW_SHOW);
  if (!::IsHungAppWindow(existing)) ::SetForegroundWindow(existing);
}

}  // namespace

int APIENTRY wWinMain(_In_ HINSTANCE instance, _In_opt_ HINSTANCE prev,
                      _In_ wchar_t *command_line, _In_ int show_command) {
  // Attach to console when present (e.g., 'flutter run') or create a
  // new console when running with a debugger.
  if (!::AttachConsole(ATTACH_PARENT_PROCESS) && ::IsDebuggerPresent()) {
    CreateAndAttachConsole();
  }

  // One Falcon at a time: a second start hands over what it was given and ends. It never waits for the
  // running Falcon: if that one hangs, second starts must not pile up behind it.
  HANDLE single = ::CreateMutexW(nullptr, TRUE, L"Local\\Falcon.SingleInstance");
  if (single != nullptr && ::GetLastError() == ERROR_ALREADY_EXISTS) {
    HandOver(GetCommandLineArguments());
    return EXIT_SUCCESS;
  }

  // Initialize COM, so that it is available for use in the library and/or
  // plugins.
  ::CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);

  flutter::DartProject project(L"data");

  std::vector<std::string> command_line_arguments =
      GetCommandLineArguments();
  for (const auto& a : command_line_arguments) {
    if (a == "--minimized") g_start_hidden = true;
  }

  project.set_dart_entrypoint_arguments(std::move(command_line_arguments));

  FlutterWindow window(project);
  Win32Window::Point origin(10, 10);
  Win32Window::Size size(1280, 800);
  if (!window.Create(L"Falcon", origin, size)) {
    return EXIT_FAILURE;
  }
  window.SetQuitOnClose(true);

  ::MSG msg;
  while (::GetMessage(&msg, nullptr, 0, 0)) {
    ::TranslateMessage(&msg);
    ::DispatchMessage(&msg);
  }

  ::CoUninitialize();
  return EXIT_SUCCESS;
}
