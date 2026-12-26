#include <flutter/dart_project.h>
#include <flutter/flutter_view_controller.h>
#include <windows.h>

#include <fstream>
#include <string>

#include "flutter_window.h"
#include "utils.h"

// Set when Windows starts Falcon at sign-in with --minimized: stay in the tray.
bool g_start_hidden = false;

int APIENTRY wWinMain(_In_ HINSTANCE instance, _In_opt_ HINSTANCE prev,
                      _In_ wchar_t *command_line, _In_ int show_command) {
  // Attach to console when present (e.g., 'flutter run') or create a
  // new console when running with a debugger.
  if (!::AttachConsole(ATTACH_PARENT_PROCESS) && ::IsDebuggerPresent()) {
    CreateAndAttachConsole();
  }

  // One Falcon at a time: a second start brings the running window forward.
  HANDLE single = ::CreateMutexW(nullptr, TRUE, L"Local\\Falcon.SingleInstance");
  if (single != nullptr && ::GetLastError() == ERROR_ALREADY_EXISTS) {
    // Hand any addresses on the command line to the running Falcon through its inbox folder.
    std::vector<std::string> args = GetCommandLineArguments();
    bool has_work = false;
    for (const auto& a : args) {
      if (a != "--minimized") has_work = true;
    }
    if (has_work) {
      wchar_t base[MAX_PATH];
      DWORD n = ::GetEnvironmentVariableW(L"LOCALAPPDATA", base, MAX_PATH);
      if (n > 0 && n < MAX_PATH) {
        std::wstring dir = std::wstring(base) + L"\\Falcon\\inbox";
        ::CreateDirectoryW((std::wstring(base) + L"\\Falcon").c_str(), nullptr);
        ::CreateDirectoryW(dir.c_str(), nullptr);
        std::wstring file = dir + L"\\" + std::to_wstring(::GetTickCount64()) + L"-" + std::to_wstring(::GetCurrentProcessId()) + L".txt";
        std::ofstream out(file, std::ios::binary);
        for (const auto& a : args) out << a << "\n";
      }
    }
    HWND existing = ::FindWindowW(L"FLUTTER_RUNNER_WIN32_WINDOW", L"Falcon");
    if (existing != nullptr) {
      ::ShowWindow(existing, SW_SHOW);
      if (::IsIconic(existing)) ::ShowWindow(existing, SW_RESTORE);
      ::SetForegroundWindow(existing);
    }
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
