// Test helper: asks Windows to load our DLL into the Start menu (args[2] = its process number)
#include <windows.h>  // basic Windows types and functions
#include <ocidl.h>    // needed by the header below
#include <xamlom.h>   // InitializeXamlDiagnosticsEx: the official "attach to XAML" call
#include <cstdio>     // printing

static constexpr GUID TAP_ID = {0x2b9e4c11, 0x7a0d, 0x4f63, {0x8c, 0x21, 0x1d, 0x9a, 0x44, 0xe0, 0x5b, 0x37}};  // same id as in tap.cpp

int wmain(int count, wchar_t** args) {  // start: args[1] is the full path of the DLL
    if (count < 2) return 2;  // no path given
    if (count < 3) return 2;  // no process number given
    DWORD pid = wcstoul(args[2], nullptr, 10);  // the number of the Start menu program
    
    if (!pid) return 3;  // no number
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