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
#include <algorithm>  // smallest and biggest
#include <atomic>     // a flag two threads can share safely
#include <cmath>    // distance between numbers
#include <memory>   // shared pointers
#include <string>   // text
#include <thread>   // a second thread
#include <vector>   // a list

namespace wux = winrt::Windows::UI::Xaml;  // short name for the XAML part
#include "blur.h"  // our blur brush
#include "swell.h" // the water edge
#include "skin.h"  // the rounded pieces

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

// what Islet asks for, from its shared memory: look (0 = off, 1 = glass, 2 = frost) and the water edge (1 = on)
static void Wanted(int& look, bool& water) {  // read it now
    look = 0; water = false;  // the answer when Islet is closed
    HANDLE map = OpenFileMappingW(FILE_MAP_READ, FALSE, L"Local\\IsletTaskbarLook");  // open Islet's shared memory
    if (!map) return;  // not there = Islet is closed = off
    if (void* view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 2 * sizeof(int))) {  // look inside
        look = static_cast<int*>(view)[0];  // the first number
        water = static_cast<int*>(view)[1] != 0;  // the second number
        UnmapViewOfFile(view);  // stop looking
    }  // end of if
    CloseHandle(map);  // let go, so it disappears when Islet closes
}  // end of Wanted

// an ARGB colour (see-through amount, red, green, blue)
static winrt::Windows::UI::Color Colour(uint8_t a, uint8_t r, uint8_t g, uint8_t b) { return {a, r, g, b}; }

// one background rectangle of the taskbar, and what we did to it
struct Piece {
    winrt::weak_ref<wux::Shapes::Shape> shape;  // the rectangle (weak: does not keep it alive)
    winrt::Windows::Foundation::IInspectable old{nullptr};  // its own paint from before
    bool line = false;       // true = the thin top edge line
    int look = 0;            // the look it has now (0 = untouched)
    std::vector<Box> boxes;  // where the rounded pieces should be
    std::vector<Box> now;    // where they are drawn (they glide toward "boxes")
    std::vector<Water> water;  // the swell of each piece
    std::vector<Shown> shown;  // their parts, so they can be changed
    ULONGLONG last = 0;      // when it was last moved (milliseconds)
};

// what one tick knows: the wanted look and where the cursor is, measured from the taskbar's top left corner
struct Frame { int look; bool water; bool reach; float x, y; bool relayout; };

using Parts = std::vector<winrt::weak_ref<wux::FrameworkElement>>;  // a list of screen elements

// grow "left" and "right" to cover one element, measured from the background rectangle
static void Cover(wux::FrameworkElement const& part, wux::Shapes::Shape const& back, float& left, float& right) {
    if (part.Visibility() != wux::Visibility::Visible || part.ActualWidth() < 1) return;  // not on screen
    auto at = part.TransformToVisual(back).TransformPoint({0, 0});  // where its left edge is
    float x = at.X, end = x + static_cast<float>(part.ActualWidth());  // left and right edge
    if (x < -1 || end > back.ActualWidth() + 1) return;  // parked outside the screen
    left = (std::min)(left, x);  // widen to the left
    right = (std::max)(right, end);  // and to the right
}  // end of Cover

// work out where the rounded pieces go
static std::vector<Box> Layout(wux::Shapes::Shape const& back, Parts const& apps, Parts const& trays) {
    float width = static_cast<float>(back.ActualWidth()), height = static_cast<float>(back.ActualHeight());  // size of the bar
    if (width < 1 || height < 1) return {};  // not shown yet
    if (width < 600) return {{0, 0, width, height}};  // a small pop-up background: one piece
    float top = height >= 56 ? 10.0f : 2.0f;  // the room for the water: more on a taller taskbar
    float deep = height - top - 1;  // how tall the glass is
    std::vector<Box> boxes;  // the answer
    for (auto const* list : {&apps, &trays}) {  // first the apps, then the tray
        float left = width, right = 0;  // nothing found yet
        for (auto const& weak : *list) {  // each known element
            auto part = weak.get();  // still alive?
            if (!part || part.XamlRoot() != back.XamlRoot()) continue;  // gone, or on another screen
            if (list == &trays) { Cover(part, back, left, right); continue; }  // the tray is one block
            int count = wux::Media::VisualTreeHelper::GetChildrenCount(part);  // the app buttons
            for (int i = 0; i < count; i++)  // each button
                if (auto child = wux::Media::VisualTreeHelper::GetChild(part, i).try_as<wux::FrameworkElement>()) Cover(child, back, left, right);  // cover it
        }  // end of elements
        if (right > left) {  // something was found
            float x = (std::max)(4.0f, left - 14), end = (std::min)(width - 4, right + 14);  // a little space around
            boxes.push_back({x, top, end - x, deep});  // one floating piece, with room above for the water edge
        }  // end of if
    }  // end of lists
    if (boxes.empty()) boxes.push_back({8, top, width - 16, deep});  // nothing found: one long rounded bar
    return boxes;  // done
}  // end of Layout

// give each app button some room on both sides, or give Windows' own spacing back
static void Space(Parts const& apps, bool wide) {
    for (auto const& weak : apps) {  // each row of app buttons
        auto row = weak.get();  // still alive?
        if (!row) continue;  // no
        int count = wux::Media::VisualTreeHelper::GetChildrenCount(row);  // how many buttons
        for (int i = 0; i < count; i++)  // each button
            if (auto button = wux::Media::VisualTreeHelper::GetChild(row, i).try_as<wux::FrameworkElement>()) {  // as an element
                if (!wide) button.ClearValue(wux::FrameworkElement::MarginProperty());  // back to normal
                else if (button.Margin().Left != 3) button.Margin({3, 0, 3, 0});  // a little air left and right
            }  // end of button
    }  // end of rows
}  // end of Space

// move "value" a part of the way to "goal"; says whether it changed
static bool Ease(float& value, float goal, float part, float close) {
    if (value == goal) return false;  // already there
    value = std::fabs(goal - value) < close ? goal : value + (goal - value) * part;  // step, or finish
    return true;  // it changed
}  // end of Ease

// bring one rectangle up to date (must run on the taskbar's own thread). Says whether it is still moving.
static bool Update(Piece& piece, Frame const& frame, Parts const& apps, Parts const& trays) {
    try {  // never let an error reach Explorer
        auto shape = piece.shape.get();  // still there?
        if (!shape) return false;  // no
        auto property = wux::Shapes::Shape::FillProperty();  // the "what am I filled with" setting
        int look = frame.look;  // the wanted look
        if (look != 1 && look != 2) {  // off
            if (!piece.look) return false;  // never touched
            Space(apps, false);  // the buttons sit as before
            wux::Hosting::ElementCompositionPreview::SetElementChildVisual(shape, nullptr);  // remove our pieces
            if (piece.old == wux::DependencyProperty::UnsetValue()) shape.ClearValue(property);  // had no paint of its own
            else shape.SetValue(property, piece.old);  // had one: set it again
            piece.look = 0; piece.boxes.clear(); piece.now.clear(); piece.water.clear(); piece.shown.clear();  // forget
            return false;  // done
        }  // end of off
        bool fresh = piece.look != look;  // a new look?
        if (fresh || frame.relayout) {  // time to measure the bar again
            Space(apps, true);  // room between the buttons (new apps too)
            auto boxes = piece.line ? std::vector<Box>{} : Layout(shape, apps, trays);  // where the pieces go (the line has none)
            if (fresh || !Same(boxes, piece.boxes)) shape.Fill(wux::Media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));  // hide Windows' own paint
            fresh = fresh || boxes.size() != piece.boxes.size();  // a different number of pieces
            piece.boxes = boxes;  // the new goal
        }  // end of measuring
        piece.look = look;  // remember it
        if (piece.line) return false;  // the edge line is only hidden
        ULONGLONG time = GetTickCount64();  // now
        float passed = static_cast<float>((std::min)(time - piece.last, ULONGLONG{50}));  // since the last step, at most 50 ms
        piece.last = time;  // remember it
        if (fresh) {  // draw again from nothing
            piece.now = piece.boxes;  // no gliding for new pieces
            piece.water.assign(piece.boxes.size(), Water{});  // calm
            auto compositor = wux::Hosting::ElementCompositionPreview::GetElementVisual(shape).Compositor();  // the drawing engine
            wux::Hosting::ElementCompositionPreview::SetElementChildVisual(shape, Draw(compositor, piece.now, piece.water, look, piece.shown));  // show them
            for (auto const& box : piece.now) Log(L"piece x=" + std::to_wstring((int)box.x) + L" w=" + std::to_wstring((int)box.w));  // note them
        }  // end of drawing
        float part = 1 - std::exp(-passed / 70);  // how far to step: the same speed at any frame rate
        bool moving = false;  // anything still on its way?
        for (size_t i = 0; i < piece.now.size(); i++) {  // each piece
            Box& at = piece.now[i];  // where it is
            Box const& goal = piece.boxes[i];  // where it should be
            Water& water = piece.water[i];  // its swell
            bool changed = Ease(at.x, goal.x, part, 0.3f);  // glide the place
            changed = Ease(at.y, goal.y, part, 0.3f) || changed;  // and the height
            changed = Ease(at.w, goal.w, part, 0.3f) || changed;  // and the width
            changed = Ease(at.h, goal.h, part, 0.3f) || changed;  // and the depth
            float want = 0;  // how strong the water should be
            if (frame.water && frame.reach) {  // the cursor is around the bar
                float dx = (std::max)({at.x - frame.x, frame.x - (at.x + at.w), 0.0f});  // how far beside the piece
                float dy = (std::max)({at.y - frame.y, frame.y - (at.y + at.h), 0.0f});  // how far above or below it
                want = (std::max)(0.0f, 1 - std::sqrt(dx * dx + dy * dy) / 45);  // stronger the closer it gets
            }  // end of strength
            if (want > 0) {  // the water follows the cursor
                if (water.power == 0) { water.x = frame.x; water.y = frame.y; }  // a new swell starts right there
                changed = Ease(water.x, frame.x, part, 0.5f) || changed;  // along
                changed = Ease(water.y, frame.y, part, 0.5f) || changed;  // and up or down
            }  // end of following
            changed = Ease(water.power, want, part, 0.01f) || changed;  // it rises and sinks softly
            if (changed) { Place(piece.shown[i], at, water); moving = true; }  // redraw this piece
        }  // end of pieces
        return moving;  // tell the caller
    } catch (winrt::hresult_error const& error) {  // something failed
        Log(L"paint error " + std::wstring(error.message()));  // note what
        return false;  // stop moving
    }  // end of try
}  // end of Update

// the object Windows creates inside Explorer
struct Tap : winrt::implements<Tap, IObjectWithSite, IVisualTreeServiceCallback2, winrt::non_agile> {
    winrt::com_ptr<IXamlDiagnostics> diagnostics;  // turns an element's number into the real element
    winrt::com_ptr<IVisualTreeService3> tree;      // tells us which elements exist
    std::mutex lock;                               // guards the lists below
    std::vector<std::shared_ptr<Piece>> pieces;    // every background we found
    Parts apps, trays;                             // the app button row and the tray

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

    std::atomic<bool> moving{false};  // true while a piece is still gliding or swelling

    void Run() {  // the helper's whole life inside Explorer
        CreateMutexW(nullptr, FALSE, L"Local\\IsletTaskbarTapAlive");  // a flag: "already loaded", so Islet does not load it twice
        HRESULT hr = tree->AdviseVisualTreeChange(this);  // report every element, now and later
        Log(L"watching, result " + std::to_wstring(hr));  // note whether it worked
        ULONGLONG measured = 0;  // when the bar was last measured
        bool was = false;  // was the cursor close on the last tick?
        for (;;) {  // forever
            Frame frame{};  // what this tick knows
            Wanted(frame.look, frame.water);  // what does Islet want?
            POINT cursor{};  // the cursor, in screen pixels
            RECT bar{};  // the taskbar, in screen pixels
            HWND window = FindWindowW(L"Shell_TrayWnd", nullptr);  // the main taskbar
            if (frame.look && frame.water && window && GetCursorPos(&cursor) && GetWindowRect(window, &bar)) {  // water is wanted
                float scale = GetDpiForWindow(window) / 96.0f;  // Windows display scaling
                frame.x = (cursor.x - bar.left) / scale;  // along the bar
                frame.y = (cursor.y - bar.top) / scale;  // below its top (negative = above)
                frame.reach = cursor.x >= bar.left && cursor.x < bar.right && cursor.y <= bar.bottom && frame.y > -50;  // close enough to matter
            }  // end of cursor
            frame.relayout = GetTickCount64() - measured >= 250;  // follow apps opening and closing, four times a second
            if (frame.relayout) measured = GetTickCount64();  // remember it
            bool busy = moving.exchange(false) || frame.reach || was;  // anything to animate?
            was = frame.reach;  // for next time
            if (frame.relayout || busy) {  // there is work
                std::lock_guard<std::mutex> guard(lock);  // hold the lock for this round
                for (auto const& piece : pieces) {  // each background
                    auto shape = piece->shape.get();  // still there?
                    if (!shape) continue;  // no
                    winrt::com_ptr<Tap> self; self.copy_from(this);  // keep ourselves alive for the job
                    shape.Dispatcher().RunAsync(winrt::Windows::UI::Core::CoreDispatcherPriority::Low, [self, piece, frame] {  // on its thread
                        std::lock_guard<std::mutex> inner(self->lock);  // the lists must not change meanwhile
                        if (Update(*piece, frame, self->apps, self->trays)) self->moving = true;  // bring it up to date
                    });  // end of the job
                }  // end of loop
            }  // end of work
            Sleep(busy ? 16 : 50);  // 60 times a second while something moves, else 20
        }  // end of forever
    }  // end of Run

    HRESULT __stdcall OnVisualTreeChange(ParentChildRelation, VisualElement element, VisualMutationType change) noexcept override {  // one element appeared or left
        if (change != Add || !element.Name) return S_OK;  // only new, named elements
        bool line = wcscmp(element.Name, L"BackgroundStroke") == 0;  // the edge line?
        bool back = wcscmp(element.Name, L"BackgroundFill") == 0;  // the background?
        bool row = wcscmp(element.Name, L"TaskbarFrameRepeater") == 0;  // the row of app buttons?
        bool tray = wcscmp(element.Name, L"SystemTrayFrameGrid") == 0;  // the tray?
        if (!line && !back && !row && !tray) return S_OK;  // nothing we care about
        try {  // never let an error reach Explorer
            winrt::Windows::Foundation::IInspectable object;  // the real element goes here
            winrt::check_hresult(diagnostics->GetIInspectableFromHandle(element.Handle, reinterpret_cast<::IInspectable**>(winrt::put_abi(object))));  // number to element
            std::lock_guard<std::mutex> guard(lock);  // hold the lock
            if (row || tray) {  // remember where apps and tray are
                if (auto part = object.try_as<wux::FrameworkElement>()) (row ? apps : trays).push_back(winrt::make_weak(part));  // add it
            } else if (auto shape = object.try_as<wux::Shapes::Shape>()) {  // a rectangle to paint
                pieces.push_back(std::make_shared<Piece>(Piece{winrt::make_weak(shape), shape.ReadLocalValue(wux::Shapes::Shape::FillProperty()), line}));  // add it
            }  // end of choice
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
