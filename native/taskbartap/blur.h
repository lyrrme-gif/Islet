// Our own blur brush: shows what is behind the taskbar, blurred and tinted
#include <d2d1effects.h>                        // ids of Windows' built-in picture effects
#include <windows.graphics.effects.interop.h>   // how to describe an effect to Windows
#include <windows.foundation.h>                 // the box type that holds an effect's setting
#include <winrt/Windows.Graphics.Effects.h>     // the effect interfaces
#include <winrt/Windows.UI.Composition.h>       // the drawing engine under XAML
#include <winrt/Windows.UI.Xaml.Hosting.h>      // getting that engine from a XAML element

namespace wge = winrt::Windows::Graphics::Effects;   // short name
namespace wuc = winrt::Windows::UI::Composition;     // short name
namespace wf = winrt::Windows::Foundation;           // short name
namespace abi = ABI::Windows::Graphics::Effects;     // the low-level versions

// a description of one effect: which one, its settings, and what picture goes in
struct Effect : winrt::implements<Effect, wge::IGraphicsEffect, wge::IGraphicsEffectSource, abi::IGraphicsEffectD2D1Interop> {
    GUID id{};                                  // which built-in effect
    std::vector<wf::IInspectable> settings;     // its settings, in Windows' order
    wge::IGraphicsEffectSource input{nullptr};  // the picture it works on
    winrt::hstring name;                        // a name (required, not used by us)

    winrt::hstring Name() const { return name; }           // read the name
    void Name(winrt::hstring const& value) { name = value; }  // set the name

    HRESULT __stdcall GetEffectId(GUID* result) noexcept override { *result = id; return S_OK; }  // which effect
    HRESULT __stdcall GetNamedPropertyMapping(LPCWSTR, UINT*, abi::GRAPHICS_EFFECT_PROPERTY_MAPPING*) noexcept override { return E_INVALIDARG; }  // no animated settings
    HRESULT __stdcall GetPropertyCount(UINT* count) noexcept override { *count = static_cast<UINT>(settings.size()); return S_OK; }  // how many settings
    HRESULT __stdcall GetProperty(UINT index, ABI::Windows::Foundation::IPropertyValue** value) noexcept override {  // one setting
        if (index >= settings.size()) return E_BOUNDS;  // no such setting
        return static_cast<::IUnknown*>(winrt::get_abi(settings[index]))->QueryInterface(__uuidof(ABI::Windows::Foundation::IPropertyValue), reinterpret_cast<void**>(value));  // hand it over
    }  // end of GetProperty
    HRESULT __stdcall GetSource(UINT index, abi::IGraphicsEffectSource** source) noexcept override {  // the input picture
        if (index != 0) return E_BOUNDS;  // only one input
        return static_cast<::IUnknown*>(winrt::get_abi(input))->QueryInterface(__uuidof(abi::IGraphicsEffectSource), reinterpret_cast<void**>(source));  // hand it over
    }  // end of GetSource
    HRESULT __stdcall GetSourceCount(UINT* count) noexcept override { *count = 1; return S_OK; }  // one input
};  // end of Effect

// the brush XAML paints with: blur what is behind, then mix in a tint
struct Blur : winrt::Windows::UI::Xaml::Media::XamlCompositionBrushBaseT<Blur> {
    wuc::Compositor compositor;  // the drawing engine
    float amount;                // how blurry
    float mix;                   // how much tint, 0 to 1
    float red, green, blue;      // tint colour, 0 to 1

    Blur(wuc::Compositor const& c, float a, float m, float r, float g, float b) : compositor(c), amount(a), mix(m), red(r), green(g), blue(b) {}  // keep the numbers

    void OnConnected() {  // XAML starts using the brush
        if (CompositionBrush()) return;  // already built
        auto blur = winrt::make_self<Effect>();  // step 1: blur
        blur->id = CLSID_D2D1GaussianBlur;  // Windows' blur
        blur->input = wuc::CompositionEffectSourceParameter(L"backdrop");  // works on what is behind
        blur->settings = {wf::PropertyValue::CreateSingle(amount), wf::PropertyValue::CreateUInt32(1), wf::PropertyValue::CreateUInt32(1)};  // strength, balanced quality, sharp edges

        float keep = 1.0f - mix;  // how much of the picture stays
        winrt::com_array<float> table{keep, 0, 0, 0,  0, keep, 0, 0,  0, 0, keep, 0,  0, 0, 0, 1,  red * mix, green * mix, blue * mix, 0};  // the colour recipe
        auto tint = winrt::make_self<Effect>();  // step 2: tint
        tint->id = CLSID_D2D1ColorMatrix;  // Windows' colour mixer
        tint->input = blur.as<wge::IGraphicsEffectSource>();  // works on the blurred picture
        tint->settings = {wf::PropertyValue::CreateSingleArray(table), wf::PropertyValue::CreateUInt32(1), wf::PropertyValue::CreateBoolean(false)};  // recipe, normal alpha, no clamping

        auto brush = compositor.CreateEffectFactory(tint.as<wge::IGraphicsEffect>()).CreateBrush();  // build it
        brush.SetSourceParameter(L"backdrop", compositor.CreateBackdropBrush());  // connect "behind the taskbar"
        CompositionBrush(brush);  // XAML now paints with it
    }  // end of OnConnected

    void OnDisconnected() {  // XAML stopped using the brush
        if (auto brush = CompositionBrush()) { brush.Close(); CompositionBrush(nullptr); }  // free it
    }  // end of OnDisconnected
};  // end of Blur
