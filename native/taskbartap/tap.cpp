// Explorer loads this DLL and it paints the taskbar background Glass or Frost, as Islet asks
#include <windows.h>   // basic Windows types and functions
#include <unknwn.h>    // classic COM, must come before the winrt headers
#include <ocidl.h>     // IObjectWithSite: how Windows hands us its debugging object
#include <xamlom.h>    // the XAML diagnostics interfaces (look at another program's screen elements)
#undef GetCurrentTime  // a Windows macro that breaks one of the headers below
#include <winrt/Windows.Foundation.h>      // basic WinRT types
#include <winrt/Windows.UI.h>              // colours
#include <winrt/Windows.UI.Core.h>         // the dispatcher: run code on the taskbar's own thread
#include <winrt/Windows.UI.Xaml.h>         // the kind of screen elements the taskbar is made of
#include <winrt/Windows.UI.Xaml.Media.h>   // brushes (what a shape is painted with)
#include <winrt/Windows.UI.Xaml.Shapes.h>  // the Rectangle that is the taskbar background
#include <cstdio>   // writing the log file
#include <mutex>    // a lock, so two threads do not change the list at once
#include <string>   // text
#include <thread>   // a second thread
#include <vector>   // a list

namespace wux = winrt::Windows::UI::Xaml;  // short name for the XAML part

// let "do you support this interface?" answer yes for both versions of the callback
namespace winrt {  // add to the winrt library
template <> bool is_guid_of<IVisualTreeServiceCallback2>(guid const& id) noexcept {  // asked for one interface id
    return id == guid_of<IVisualTreeServiceCallback2>() || id == guid_of<IVisualTreeServiceCallback>();  // new or old one
}  // end of the check
}  // end of the addition

// our own id number, so Windows knows which object to create from this DLL
static constexpr GUID TAP_ID = {0x6f1d7a52, 0x3c1e, 0x4b8a, {0x9a, 0x11, 0x5e, 0x2b, 0x7c, 0x40, 0xd8, 0x21}};

// add one line to %TEMP%\islet-taskbar-tap.log
static void Log(const std::wstring& text) {  // the text to write
    wchar_t dir[MAX_PATH];  // room for the temp folder path
    GetTempPathW(MAX_PATH, dir);  // ask Windows for the temp folder
    FILE* file = nullptr;  // the file, not open yet
    _wfopen_s(&file, (std::wstring(dir) + L"islet-taskbar-tap.log").c_str(), L"a");  // open for adding at the end
    if (file) {  // only if it opened
        fwprintf(file, L"%s\n", text.c_str());  // write the line
        fclose(file);  // close it
    }  // end of if
}  // end of Log

// which look Islet asks for: 0 = off, 1 = glass, 2 = frost. Islet keeps the number in shared memory.
static int WantedLook() {  // read it now
    HANDLE map = OpenFileMappingW(FILE_MAP_READ, FALSE, L"Local\\IsletTaskbarLook");  // open Islet's shared memory
    if (!map) return 0;  // not there = Islet is closed = off
    int look = 0;  // the answer
    if (void* view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, sizeof(int))) {  // look inside
        look = *static_cast<int*>(view);  // copy the number
        UnmapViewOfFile(view);  // stop looking
    }  // end of if
    CloseHandle(map);  // let go, so it disappears when Islet closes
    return look;  // give the number back
}  // end of WantedLook

// an ARGB colour (see-through amount, red, green, blue)
static winrt::Windows::UI::Color Colour(uint8_t a, uint8_t r, uint8_t g, uint8_t b) { return {a, r, g, b}; }

// one taskbar piece we know about, with what it looked like before
struct Piece {
    winrt::weak_ref<wux::Shapes::Shape> shape;  // the rectangle (weak: does not keep it alive)
    winrt::Windows::Foundation::IInspectable old{nullptr};  // its own paint from before
    bool line = false;  // true = the thin top edge line, false = the background
};

// paint one piece with a look (must run on the taskbar's own thread)
static void Paint(wux::Shapes::Shape const& shape, Piece const& piece, int look) {  // shape, what we know, wanted look
    try {  // never let an error reach Explorer
        auto property = wux::Shapes::Shape::FillProperty();  // the "what am I filled with" setting
        if (look != 1 && look != 2) {  // off: put the old paint back
            if (piece.old == wux::DependencyProperty::UnsetValue()) shape.ClearValue(property);  // had none of its own
            else shape.SetValue(property, piece.old);  // had one: set it again
        } else if (piece.line) {  // the thin edge line
            shape.Fill(wux::Media::SolidColorBrush(Colour(look == 1 ? 96 : 64, 255, 255, 255)));  // faint white
        } else {  // the background
            wux::Media::AcrylicBrush brush;  // Windows' own frosted-glass paint
            brush.BackgroundSource(wux::Media::AcrylicBackgroundSource::HostBackdrop);  // blur what is behind the taskbar
            brush.TintColor(look == 1 ? Colour(255, 255, 255, 255) : Colour(255, 221, 230, 240));  // white, or icy white
            brush.TintOpacity(look == 1 ? 0.03 : 0.25);  // how strong the colour is
            brush.TintLuminosityOpacity(look == 1 ? 0.08 : 0.5);  // how milky it is
            brush.FallbackColor(Colour(230, 32, 32, 32));  // used when Windows turns effects off
            shape.Fill(brush);  // paint it
        }  // end of choice
    } catch (winrt::hresult_error const& error) {  // something failed
        Log(L"paint error " + std::wstring(error.message()));  // note what
    }  // end of try
}  // end of Paint

// the object Windows creates inside Explorer
struct Tap : winrt::implements<Tap, IObjectWithSite, IVisualTreeServiceCallback2, winrt::non_agile> {
    winrt::com_ptr<IXamlDiagnostics> diagnostics;  // turns an element's number into the real element
    winrt::com_ptr<IVisualTreeService3> tree;      // tells us which elements exist
    std::mutex lock;                               // guards the list below
    std::vector<Piece> pieces;                     // every taskbar piece we found

    HRESULT __stdcall SetSite(IUnknown* site) noexcept override {  // Windows gives us its debugging object
        if (!site) return S_OK;  // nothing given: nothing to do
        site->QueryInterface(__uuidof(IXamlDiagnostics), diagnostics.put_void());  // get the first tool
        site->QueryInterface(__uuidof(IVisualTreeService3), tree.put_void());      // get the second tool
        if (!diagnostics || !tree) return E_FAIL;  // without both we cannot work
        winrt::com_ptr<Tap> self;  // a reference to ourselves
        self.copy_from(this);      // keeps us alive while the thread runs
        std::thread([self] { self->Run(); }).detach();  // watching must start on another thread
        return S_OK;  // all good
    }  // end of SetSite

    HRESULT __stdcall GetSite(REFIID id, void** result) noexcept override {  // hand the tool back when asked
        return diagnostics->QueryInterface(id, result);  // forward the question
    }  // end of GetSite

    void Run() {  // the helper's whole life inside Explorer
        CreateMutexW(nullptr, FALSE, L"Local\\IsletTaskbarTapAlive");  // a flag: "already loaded", so Islet does not load it twice
        HRESULT hr = tree->AdviseVisualTreeChange(this);  // report every element, now and later
        Log(L"watching, result " + std::to_wstring(hr));  // note whether it worked
        int shown = WantedLook();  // the look new pieces already got
        for (;;) {  // forever
            Sleep(500);  // twice a second (costs next to nothing)
            int look = WantedLook();  // what does Islet want?
            if (look == shown) continue;  // no change
            shown = look;  // remember it
            Repaint(look);  // change every piece
        }  // end of loop
    }  // end of Run

    void Repaint(int look) {  // give every piece the new look
        std::lock_guard<std::mutex> guard(lock);  // hold the lock until the function ends
        for (auto& piece : pieces) {  // go through the list
            auto shape = piece.shape.get();  // is the rectangle still there?
            if (!shape) continue;  // no: skip it
            Piece copy = piece;  // a copy for the other thread
            shape.Dispatcher().RunAsync(winrt::Windows::UI::Core::CoreDispatcherPriority::Normal, [shape, copy, look] { Paint(shape, copy, look); });  // on its thread
        }  // end of loop
        Log(L"look " + std::to_wstring(look));  // note it
    }  // end of Repaint

    HRESULT __stdcall OnVisualTreeChange(ParentChildRelation, VisualElement element, VisualMutationType change) noexcept override {  // one element appeared or left
        if (change != Add || !element.Name) return S_OK;  // only new, named elements
        bool line = wcscmp(element.Name, L"BackgroundStroke") == 0;  // the edge line?
        if (!line && wcscmp(element.Name, L"BackgroundFill") != 0) return S_OK;  // neither line nor background
        try {  // never let an error reach Explorer
            winrt::Windows::Foundation::IInspectable object;  // the real element goes here
            winrt::check_hresult(diagnostics->GetIInspectableFromHandle(element.Handle, reinterpret_cast<::IInspectable**>(winrt::put_abi(object))));  // number to element
            auto shape = object.try_as<wux::Shapes::Shape>();  // is it a shape that can be painted?
            if (!shape) return S_OK;  // no: leave it
            Piece piece{winrt::make_weak(shape), shape.ReadLocalValue(wux::Shapes::Shape::FillProperty()), line};  // remember it
            {  // only while adding to the list
                std::lock_guard<std::mutex> guard(lock);  // hold the lock
                pieces.push_back(piece);  // add it
            }  // lock released
            int look = WantedLook();  // what does Islet want?
            if (look) Paint(shape, piece, look);  // paint the new piece straight away
        } catch (winrt::hresult_error const& error) {  // something failed
            Log(L"error " + std::wstring(error.message()));  // note what
        }  // end of try
        return S_OK;  // tell Windows all is fine
    }  // end of OnVisualTreeChange

    HRESULT __stdcall OnElementStateChanged(InstanceHandle, VisualElementState, LPCWSTR) noexcept override {  // required, not needed
        return S_OK;  // ignore
    }  // end
};  // end of Tap

// the small "factory" Windows asks to make a Tap
struct Factory : winrt::implements<Factory, IClassFactory, winrt::non_agile> {
    HRESULT __stdcall CreateInstance(IUnknown* outer, REFIID id, void** result) noexcept override {  // make one
        if (outer) return CLASS_E_NOAGGREGATION;  // we cannot be part of another object
        return winrt::make<Tap>().as(id, result);  // create it and hand it over
    }  // end of CreateInstance
    HRESULT __stdcall LockServer(BOOL) noexcept override { return S_OK; }  // required, not needed
};  // end of Factory

#pragma comment(linker, "/export:DllGetClassObject,PRIVATE")  // make the function below visible to Windows
#pragma comment(linker, "/export:DllCanUnloadNow,PRIVATE")    // and this one

STDAPI DllGetClassObject(REFCLSID wanted, REFIID id, void** result) {  // Windows asks for our factory
    if (wanted != TAP_ID) return CLASS_E_CLASSNOTAVAILABLE;  // not our id number
    return winrt::make<Factory>().as(id, result);  // give the factory
}  // end

STDAPI DllCanUnloadNow() { return S_FALSE; }  // stay loaded until Explorer restarts (safe)
