// Test helper: asks Windows to load our DLL into the program that owns the taskbar (Explorer)
#include <windows.h>  // basic Windows types and functions
#include <ocidl.h>    // needed by the header below
#include <xamlom.h>   // InitializeXamlDiagnosticsEx: the official "attach to XAML" call
#include <cstdio>     // printing

static constexpr GUID TAP_ID = {0x6f1d7a52, 0x3c1e, 0x4b8a, {0x9a, 0x11, 0x5e, 0x2b, 0x7c, 0x40, 0xd8, 0x21}};  // same id as in tap.cpp

int wmain(int count, wchar_t** args) {  // start: args[1] is the full path of the DLL
    if (count < 2) return 2;  // no path given
    HWND bar = FindWindowW(L"Shell_TrayWnd", nullptr);  // find the taskbar window
    DWORD pid = 0;  // the number of the program that owns it
    GetWindowThreadProcessId(bar, &pid);  // ask Windows for it
    if (!pid) return 3;  // no taskbar found
    HMODULE xaml = LoadLibraryExW(L"Windows.UI.Xaml.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);  // the Windows XAML library
    auto attach = reinterpret_cast<decltype(&InitializeXamlDiagnosticsEx)>(GetProcAddress(xaml, "InitializeXamlDiagnosticsEx"));  // find the call in it
    if (!attach) return 4;  // not there
    HRESULT result = HRESULT_FROM_WIN32(ERROR_NOT_FOUND);  // start as "that name is taken"
    for (int i = 1; i <= 100 && result == HRESULT_FROM_WIN32(ERROR_NOT_FOUND); i++) {  // try connection names one by one
        wchar_t name[64];  // room for the name
        swprintf_s(name, L"VisualDiagConnection%d", i);  // Windows expects names like this
        result = attach(name, pid, nullptr, args[1], TAP_ID, nullptr);  // try to load our DLL
    }  // end of loop
    wprintf(L"attach result 0x%08lX\n", result);  // show what happened (0 = it worked)
    return FAILED(result);  // 0 when it worked
}  // end
