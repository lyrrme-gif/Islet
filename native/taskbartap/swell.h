// The water edge: the top of a glass piece swells toward the cursor
#include <d2d1_1.h>                        // Direct2D: building free-form outlines
#include <windows.graphics.interop.h>      // handing a Direct2D outline to the drawing engine
#include <winrt/Windows.Graphics.h>        // the "this is an outline" interface

struct Water { float x = 0, power = 0; };  // where the swell is (along the bar) and how strong (0 to 1)

// a wrapper so the drawing engine can read our Direct2D outline
struct Outline : winrt::implements<Outline, winrt::Windows::Graphics::IGeometrySource2D, ABI::Windows::Graphics::IGeometrySource2DInterop> {
    winrt::com_ptr<ID2D1PathGeometry> path;  // the outline itself
    HRESULT __stdcall GetGeometry(ID2D1Geometry** result) noexcept override { path.as<ID2D1Geometry>().copy_to(result); return S_OK; }  // hand it over
    HRESULT __stdcall TryGetGeometryUsingFactory(ID2D1Factory*, ID2D1Geometry**) noexcept override { return E_NOTIMPL; }  // not needed
};  // end of Outline

// the factory that makes outlines (created once)
static ID2D1Factory* Shapes() {
    static winrt::com_ptr<ID2D1Factory> factory = [] {  // runs the first time only
        winrt::com_ptr<ID2D1Factory> made;  // empty
        winrt::check_hresult(D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, made.put()));  // create it
        return made;  // keep it
    }();  // end of first time
    return factory.get();  // give it
}  // end of Shapes

// a rounded rectangle of width w and height h, starting "rise" down, whose top edge can bulge up into that space
static wuc::CompositionPath Swollen(float w, float h, float rise, Water const& water, float left) {
    auto outline = winrt::make_self<Outline>();  // the wrapper
    winrt::check_hresult(Shapes()->CreatePathGeometry(outline->path.put()));  // an empty outline
    winrt::com_ptr<ID2D1GeometrySink> pen;  // the pen that draws it
    winrt::check_hresult(outline->path->Open(pen.put()));  // start drawing
    float r = (std::min)({16.0f, w / 2, h / 2}), top = rise, bottom = rise + h;  // corner size, top and bottom
    auto corner = [&](float x, float y) {  // a quarter circle to (x, y)
        pen->AddArc(D2D1::ArcSegment({x, y}, {r, r}, 0, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));  // draw it
    };  // end of corner
    pen->BeginFigure({r, top}, D2D1_FIGURE_BEGIN_FILLED);  // start after the top left corner
    if (water.power > 0.002f) {  // there is a swell to draw
        float centre = water.x - left;  // where it is on this piece
        for (float x = (std::max)(r + 3, centre - 150); x < (std::min)(w - r, centre + 150); x += 3) {  // walk along the top near the cursor
            float away = (x - centre) / 45;  // how far from the cursor
            float ends = (std::min)(1.0f, (std::min)(x - r, w - r - x) / 16);  // flatten near the corners
            pen->AddLine({x, top - rise * water.power * ends * std::exp(-away * away)});  // a smooth hill
        }  // end of walk
    }  // end of swell
    pen->AddLine({w - r, top});  // to the top right corner
    corner(w, top + r);  // round it
    pen->AddLine({w, bottom - r});  // down the right side
    corner(w - r, bottom);  // round it
    pen->AddLine({r, bottom});  // along the bottom
    corner(0, bottom - r);  // round it
    pen->AddLine({0, top + r});  // up the left side
    corner(r, top);  // round it
    pen->EndFigure(D2D1_FIGURE_END_CLOSED);  // close the shape
    winrt::check_hresult(pen->Close());  // finished
    return wuc::CompositionPath(outline.as<winrt::Windows::Graphics::IGeometrySource2D>());  // ready for the drawing engine
}  // end of Swollen
