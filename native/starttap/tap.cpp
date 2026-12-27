// The Windows Start menu loads this DLL; it gives the menu Islet's Glass or Frost look and takes it off again
#include <windows.h>   // basic Windows types and functions
#include <unknwn.h>    // classic COM, must come before the winrt headers
#include <ocidl.h>     // IObjectWithSite: how Windows hands us its debugging object
#include <xamlom.h>    // the XAML diagnostics interfaces
#undef GetCurrentTime  // a Windows macro that breaks one of the headers below
#include <winrt/Windows.Foundation.h>        // basic WinRT types
#include <winrt/Windows.Foundation.Numerics.h>  // pairs of numbers (sizes)
#include <winrt/Windows.UI.h>                // colours
#include <winrt/Windows.UI.Core.h>           // run code on the menu's own thread
#include <winrt/Windows.UI.Xaml.h>           // screen elements
#include <winrt/Windows.UI.Xaml.Controls.h>  // Border, the menu's background
#include <winrt/Windows.UI.Xaml.Media.h>     // brushes
#include <atomic>   // a number two threads can share
#include <cstdio>   // reading the look file
#include <memory>   // shared pointers
#include <mutex>    // a lock for the list
#include <string>   // text
#include <thread>   // a second thread
#include <vector>   // a list

namespace wux = winrt::Windows::UI::Xaml;  // short name
#include "../taskbartap/blur.h"  // the same blur brush as the taskbar

namespace winrt {  // answer yes for both versions of the callback
template <> bool is_guid_of<IVisualTreeServiceCallback2>(guid const& id) noexcept {  // asked for one interface
    return id == guid_of<IVisualTreeServiceCallback2>() || id == guid_of<IVisualTreeServiceCallback>();  // new or old
}  // end of the check
}  // end of the addition

static constexpr GUID TAP_ID = {0x2b9e4c11, 0x7a0d, 0x4f63, {0x8c, 0x21, 0x1d, 0x9a, 0x44, 0xe0, 0x5b, 0x37}};  // our id number
static const wchar_t* LOOK_FILE = L"C:\\Users\\Public\\Islet\\start-look.txt";   // Islet writes the wanted look here
static const wchar_t* ALIVE_FILE = L"C:\\Users\\Public\\Islet\\start-alive.txt"; // we write our process number here

// true when we were loaded into the Windows search window instead of the Start menu
static bool InSearch() {
    wchar_t exe[MAX_PATH]{}; GetModuleFileNameW(nullptr, exe, MAX_PATH);  // the program we are in
    return wcsstr(exe, L"SearchHost") != nullptr;  // is it the search one?
}  // end of InSearch

// 0 = off, 1 = glass, 2 = frost. A file Islet has not touched for 4 seconds means Islet is closed.
static int Wanted() {
    WIN32_FILE_ATTRIBUTE_DATA info{};  // the file's details
    if (!GetFileAttributesExW(LOOK_FILE, GetFileExInfoStandard, &info)) return 0;  // no file
    FILETIME now{}; GetSystemTimeAsFileTime(&now);  // the time now
    auto ticks = [](FILETIME t) { return (static_cast<unsigned long long>(t.dwHighDateTime) << 32) | t.dwLowDateTime; };  // as one number
    if (ticks(now) > ticks(info.ftLastWriteTime) + 40000000ULL) return 0;  // older than 4 seconds
    FILE* file = nullptr; _wfopen_s(&file, LOOK_FILE, L"r");  // open it
    if (!file) return -1;  // busy this instant: keep what we have
    int look = fgetc(file) - '0'; fclose(file);  // one digit
    return look == 1 || look == 2 ? look : look == 0 ? 0 : -1;  // anything else: keep
}  // end of Wanted

// one element we change, and what it was before
struct Piece {
    winrt::weak_ref<wux::FrameworkElement> element;  // weak: does not keep it alive
    bool background = false;  // true = the menu's background, false = something to hide (or the folder box)
    bool folder = false;      // true = the box of an open folder
    bool icon = false;        // true = an app picture that we draw bigger
    winrt::Windows::Foundation::IInspectable corner{nullptr}, edge{nullptr};  // its corners and outline from before
    int look = 0;             // the look it has now
    winrt::Windows::Foundation::IInspectable old{nullptr};  // its own setting from before
    winrt::Windows::Foundation::IInspectable line{nullptr};  // and its own outline
};

// the black fade on top of the blur: solid black at the top and glass at the bottom for Frost, a light shade for Glass
static wuc::CompositionBrush Shade(wuc::Compositor const& compositor, int look) {
    auto brush = compositor.CreateLinearGradientBrush();  // a fade
    brush.StartPoint({0, 0}); brush.EndPoint({0, 1});  // from top to bottom
    auto stop = [&](float at, uint8_t strength) { brush.ColorStops().Append(compositor.CreateColorGradientStop(at, {strength, 0, 0, 0})); };  // one step
    if (look == 2) { stop(0, 255); stop(0.55f, 250); stop(1, 40); }  // Frost
    else { stop(0, 90); stop(1, 90); }  // Glass
    return brush;  // ready
}  // end of Shade

// draw our background inside the menu's background element, with round corners
static void Draw(wux::FrameworkElement const& element, int look) {
    auto compositor = wux::Hosting::ElementCompositionPreview::GetElementVisual(element).Compositor();  // the drawing engine
    winrt::Windows::Foundation::Numerics::float2 size{static_cast<float>(element.ActualWidth()), static_cast<float>(element.ActualHeight())};  // its size
    auto root = compositor.CreateContainerVisual();  // holds both layers
    root.Size(size);  // as big as the element
    for (auto const& brush : {MakeBrush(compositor), Shade(compositor, look)}) {  // blur first, shade on top
        auto layer = compositor.CreateSpriteVisual();  // one layer
        layer.Size(size); layer.Brush(brush);  // full size, painted
        root.Children().InsertAtTop(layer);  // on top of the last
    }  // end of layers
    auto round = compositor.CreateRoundedRectangleGeometry();  // the shape to keep
    round.Size(size); round.CornerRadius({24, 24});  // Islet's round corners
    root.Clip(compositor.CreateGeometricClip(round));  // cut everything else
    wux::Hosting::ElementCompositionPreview::SetElementChildVisual(element, root);  // show it
}  // end of Draw

// put the wanted look on one element, or take it off (must run on the menu's thread)
static void Update(Piece& piece, int look) {
    auto element = piece.element.get();  // still there?
    if (!element) return;  // no
    if (piece.icon) {  // an app picture: draw it bigger around its own middle
        auto property = wux::UIElement::RenderTransformProperty();  // the zoom setting
        if (!look) {  // off
            if (!piece.look) return;  // never touched
            if (piece.old == wux::DependencyProperty::UnsetValue()) element.ClearValue(property);  // had none of its own
            else element.SetValue(property, piece.old);  // put it back
            piece.look = 0;  // done
            return;
        }  // end of off
        double width = element.ActualWidth();  // its size on screen
        if (width < 12 || width > 56) return;  // not shown yet, or not an icon
        if (!piece.look) piece.old = element.ReadLocalValue(property);  // remember it once
        float zoom = width >= 24 ? 1.35f : 1.15f;  // the small pictures inside a folder grow less, so they do not overlap
        wux::Media::ScaleTransform scale; scale.ScaleX(zoom); scale.ScaleY(zoom);  // same both ways
        scale.CenterX(width / 2); scale.CenterY(element.ActualHeight() / 2);  // grow from the middle
        element.RenderTransform(scale);  // use it
        piece.look = look;  // remember
        return;
    }  // end of icon
    auto border = element.try_as<wux::Controls::Border>();  // the background is a Border
    if (piece.folder) {  // an open folder: the dark rounded box of Islet's menu
        using B = wux::Controls::Border;  // short name
        if (!border || (!look && !piece.look)) return;  // nothing to do
        wux::DependencyProperty properties[] = {B::BackgroundProperty(), B::CornerRadiusProperty(), B::BorderThicknessProperty()};  // what we change
        winrt::Windows::Foundation::IInspectable* before[] = {&piece.old, &piece.corner, &piece.edge};  // where the old values go
        for (int i = 0; i < 3; i++) {  // each one
            if (!piece.look) *before[i] = element.ReadLocalValue(properties[i]);  // remember it once
            if (look) continue;  // setting comes below
            if (*before[i] == wux::DependencyProperty::UnsetValue()) element.ClearValue(properties[i]);  // had none of its own
            else element.SetValue(properties[i], *before[i]);  // put it back
        }  // end of each
        if (look) {  // on
            border.Background(wux::Media::SolidColorBrush(winrt::Windows::UI::Color{235, 20, 22, 30}));  // dark, a little see-through
            border.CornerRadius({20, 20, 20, 20});  // round
            border.BorderThickness({0, 0, 0, 0});  // no outline
        }  // end of on
        piece.look = look;  // remember
        return;
    }  // end of folder
    if (piece.background && !border) return;  // not what we expect
    auto property = piece.background ? wux::Controls::Border::BackgroundProperty() : wux::UIElement::VisibilityProperty();  // what we change
    if (!look) {  // off
        if (!piece.look) return;  // never touched
        if (piece.background) wux::Hosting::ElementCompositionPreview::SetElementChildVisual(element, nullptr);  // remove our layers
        if (piece.background) {  // the outline goes back too
            if (piece.line == wux::DependencyProperty::UnsetValue()) element.ClearValue(wux::Controls::Border::BorderBrushProperty());  // had none of its own
            else element.SetValue(wux::Controls::Border::BorderBrushProperty(), piece.line);  // put it back
        }
        if (piece.old == wux::DependencyProperty::UnsetValue()) element.ClearValue(property);  // had nothing of its own
        else element.SetValue(property, piece.old);  // put it back
        piece.look = 0;  // done
        return;
    }  // end of off
    if (!piece.look) piece.old = element.ReadLocalValue(property);  // remember it once
    if (!piece.look && piece.background) piece.line = element.ReadLocalValue(wux::Controls::Border::BorderBrushProperty());  // the outline too
    if (!piece.background) element.Visibility(wux::Visibility::Collapsed);  // hide: search bar, extra layer, shadow
    else if (element.ActualWidth() > 1) {  // on screen
        auto ours = wux::Hosting::ElementCompositionPreview::GetElementChildVisual(element);  // our layers, if drawn
        if (piece.look != look || !ours || ours.Size().x != static_cast<float>(element.ActualWidth()) || ours.Size().y != static_cast<float>(element.ActualHeight())) {  // new look or new size
            border.Background(wux::Media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));  // hide Windows' own paint
            border.BorderBrush(wux::Media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));  // no square-ish outline around the round corners
            Draw(element, look);  // ours instead
        }  // end of redraw
    } else return;  // not shown yet: try again later
    piece.look = look;  // remember
}  // end of Update

struct Tap : winrt::implements<Tap, IObjectWithSite, IVisualTreeServiceCallback2, winrt::non_agile> {  // Windows creates this inside the menu
    winrt::com_ptr<IXamlDiagnostics> diagnostics;  // number to real element
    winrt::com_ptr<IVisualTreeService3> tree;      // tells us which elements exist
    std::mutex lock;                               // guards the list
    std::vector<std::shared_ptr<Piece>> pieces;    // the elements we change
    InstanceHandle modal = 0, modalRoot = 0;       // the folder pop-up and its first grid
    std::atomic<int> current{0};                   // the look in use now

    HRESULT __stdcall SetSite(IUnknown* site) noexcept override {  // Windows gives us its debugging object
        if (!site) return S_OK;  // nothing given
        site->QueryInterface(__uuidof(IXamlDiagnostics), diagnostics.put_void());  // first tool
        site->QueryInterface(__uuidof(IVisualTreeService3), tree.put_void());      // second tool
        if (!diagnostics || !tree) return E_FAIL;  // cannot work
        winrt::com_ptr<Tap> self; self.copy_from(this);  // stay alive
        std::thread([self] { self->Run(); }).detach();  // work on the side
        return S_OK;  // fine
    }  // end of SetSite
    HRESULT __stdcall GetSite(REFIID id, void** result) noexcept override { return diagnostics->QueryInterface(id, result); }  // hand it back

    void Run() {  // follow what Islet asks
        FILE* file = nullptr; _wfopen_s(&file, InSearch() ? L"C:\\Users\\Public\\Islet\\search-alive.txt" : ALIVE_FILE, L"w");  // say "I am loaded"
        if (file) { fwprintf(file, L"%lu", GetCurrentProcessId()); fclose(file); }  // in which process
        tree->AdviseVisualTreeChange(this);  // report every element
        int look = 0;  // the look in use (also kept in "current")
        for (;;) {  // forever
            int wanted = Wanted();  // ask again
            if (wanted >= 0) current = look = wanted;  // a clear answer
            {  // hold the lock for this round
                std::lock_guard<std::mutex> guard(lock);
                std::erase_if(pieces, [](auto const& piece) { return !piece->element.get(); });  // forget closed things
                for (auto const& piece : pieces) {  // each element
                    auto element = piece->element.get();  // still there?
                    if (!element) continue;  // no
                    element.Dispatcher().RunAsync(winrt::Windows::UI::Core::CoreDispatcherPriority::Low, [piece, look] {  // on its thread
                        try { Update(*piece, look); } catch (winrt::hresult_error const&) {}  // never let an error reach the menu
                    });  // end of the job
                }  // end of loop
            }  // end of lock
            Sleep(300);  // about three times a second
        }  // end of forever
    }  // end of Run

    HRESULT __stdcall OnVisualTreeChange(ParentChildRelation relation, VisualElement element, VisualMutationType change) noexcept override {  // one element
        if (change != Add) return S_OK;  // only new ones
        if (!element.Name) element.Name = const_cast<BSTR>(L"");  // no name: treat as empty
        bool icon = element.Type && wcscmp(element.Type, L"Windows.UI.Xaml.Controls.Image") == 0;  // an app picture
        if (element.Type && wcscmp(element.Type, L"StartMenu.FolderModal") == 0) modal = element.Handle;  // the folder pop-up
        if (modal && relation.Parent == modal && wcscmp(element.Name, L"Root") == 0) modalRoot = element.Handle;  // its grid
        bool folder = modalRoot && relation.Parent == modalRoot && !*element.Name && element.Type && wcscmp(element.Type, L"Windows.UI.Xaml.Controls.Border") == 0;  // its box
        bool background = wcscmp(element.Name, L"AcrylicBorder") == 0;  // the background
        bool hide = wcscmp(element.Name, L"AcrylicOverlay") == 0 || wcscmp(element.Name, L"StartDropShadow") == 0 || wcscmp(element.Name, L"DisplayName") == 0 || wcscmp(element.Name, L"FolderLabels") == 0;  // extra layer, shadow, app names, folder title
        if (InSearch()) {  // the search window has its own names, and only its background changes
            background = wcscmp(element.Name, L"AppBorder") == 0;  // its background
            hide = wcscmp(element.Name, L"LayerBorder") == 0 || wcscmp(element.Name, L"AccentAppBorder") == 0 || wcscmp(element.Name, L"AccentLayerBorder") == 0 || wcscmp(element.Name, L"dropshadow") == 0;  // layers on top and the shadow
            folder = icon = false;  // nothing else
        }  // end of search
        if (!background && !hide && !folder && !icon) return S_OK;  // nothing we care about
        try {  // never let an error reach the menu
            winrt::Windows::Foundation::IInspectable object;  // the real element
            winrt::check_hresult(diagnostics->GetIInspectableFromHandle(element.Handle, reinterpret_cast<::IInspectable**>(winrt::put_abi(object))));  // number to element
            if (auto part = object.try_as<wux::FrameworkElement>()) {  // as an element
                std::lock_guard<std::mutex> guard(lock);  // hold the lock
                auto piece = std::make_shared<Piece>(Piece{winrt::make_weak(part), background});  // remember it
                piece->folder = folder;  // which kind
                piece->icon = icon;  // or a picture
                pieces.push_back(piece);  // in the list
                part.Dispatcher().RunAsync(winrt::Windows::UI::Core::CoreDispatcherPriority::High, [piece, look = current.load()] {  // at once, so nothing flashes
                    try { Update(*piece, look); } catch (winrt::hresult_error const&) {}  // never let an error reach the menu
                });  // end of the job
            }  // end of element
        } catch (winrt::hresult_error const&) {}  // skip it
        return S_OK;  // fine
    }  // end of OnVisualTreeChange
    HRESULT __stdcall OnElementStateChanged(InstanceHandle, VisualElementState, LPCWSTR) noexcept override { return S_OK; }  // not needed
};  // end of Tap

struct Factory : winrt::implements<Factory, IClassFactory, winrt::non_agile> {  // Windows asks this to make a Tap
    HRESULT __stdcall CreateInstance(IUnknown* outer, REFIID id, void** result) noexcept override {  // make one
        if (outer) return CLASS_E_NOAGGREGATION;  // not supported
        return winrt::make<Tap>().as(id, result);  // hand it over
    }  // end
    HRESULT __stdcall LockServer(BOOL) noexcept override { return S_OK; }  // not needed
};  // end of Factory

#pragma comment(linker, "/export:DllGetClassObject,PRIVATE")  // visible to Windows
#pragma comment(linker, "/export:DllCanUnloadNow,PRIVATE")    // and this one
STDAPI DllGetClassObject(REFCLSID wanted, REFIID id, void** result) {  // Windows asks for our factory
    if (wanted != TAP_ID) return CLASS_E_CLASSNOTAVAILABLE;  // not us
    return winrt::make<Factory>().as(id, result);  // give it
}  // end
STDAPI DllCanUnloadNow() { return S_FALSE; }  // stay until the menu restarts
