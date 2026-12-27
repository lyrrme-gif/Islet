// The water edge: the top of a glass piece swells toward the cursor
#include <d2d1_1.h>                        // Direct2D: building free-form outlines
#include <windows.graphics.interop.h>      // handing a Direct2D outline to the drawing engine
#include <winrt/Windows.Graphics.h>        // the "this is an outline" interface

struct Water { float x = 0, y = 0, power = 0; };  // where the cursor pulls from (bar coordinates) and how strongly (0 to 1)
static constexpr float SIDE = 10;  // free room at each end of a piece for its swell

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

// one point of the outline: where it is, and which way is "outward" there
struct Dot { float x, y, nx, ny; };

// walk once around a rounded rectangle (w by h, corner size r), a point every couple of pixels
static std::vector<Dot> Around(float w, float h, float r) {
    std::vector<Dot> dots;  // the answer
    auto side = [&](float x, float y, float dx, float dy, float length, float nx, float ny) {  // a straight side
        int steps = (std::max)(1, static_cast<int>(length / 2));  // one point every 2 pixels
        for (int i = 0; i < steps; i++) dots.push_back({x + dx * length * i / steps, y + dy * length * i / steps, nx, ny});  // add them
    };  // end of side
    auto corner = [&](float cx, float cy, float from) {  // a quarter circle around (cx, cy), starting at angle "from"
        for (int i = 0; i < 12; i++) {  // twelve points
            float angle = from + 1.5707963f * i / 12;  // the angle of this one
            dots.push_back({cx + r * std::cos(angle), cy + r * std::sin(angle), std::cos(angle), std::sin(angle)});  // add it
        }  // end of points
    };  // end of corner
    side(r, 0, 1, 0, w - 2 * r, 0, -1);      // top, left to right
    corner(w - r, r, -1.5707963f);           // top right corner
    side(w, r, 0, 1, h - 2 * r, 1, 0);       // right end, downward
    corner(w - r, h - r, 0);                 // bottom right corner
    side(w - r, h, -1, 0, w - 2 * r, 0, 1);  // bottom, right to left
    corner(r, h - r, 1.5707963f);            // bottom left corner
    side(0, h - r, 0, -1, h - 2 * r, -1, 0); // left end, upward
    corner(r, r, 3.1415927f);                // top left corner
    return dots;  // the whole way round
}  // end of Around

// the outline of a piece, pushed outward like water where the cursor is near. "left" and "top" = where the piece is on the bar.
static wuc::CompositionPath Swollen(float w, float h, float rise, Water const& water, float left, float radius = 16.0f, float side = SIDE, float strength = 9, float spread = 30) {
    auto outline = winrt::make_self<Outline>();  // the wrapper
    winrt::check_hresult(Shapes()->CreatePathGeometry(outline->path.put()));  // an empty outline
    winrt::com_ptr<ID2D1GeometrySink> pen;  // the pen that draws it
    winrt::check_hresult(outline->path->Open(pen.put()));  // start drawing
    auto dots = Around(w, h, (std::min)({radius, w / 2, h / 2}));  // the calm outline
    float cx = water.x - left, cy = water.y - rise;  // the cursor, measured from the piece
    auto gap = [&](Dot const& d) { return (d.x - cx) * (d.x - cx) + (d.y - cy) * (d.y - cy); };  // distance to it, squared
    float closest = 1e12f;  // the smallest distance found
    for (auto const& d : dots) closest = (std::min)(closest, gap(d));  // look at every point
    bool first = true;  // the first point starts the shape
    for (auto const& d : dots) {  // each point
        float near1 = std::exp(-(gap(d) - closest) / (spread * spread));  // 1 at the closest point, fading smoothly around it
        float up = (std::max)(0.0f, -d.ny);  // how much this point belongs to the top
        float push = water.power * near1 * (strength * (1 - up) + (std::min)(rise, strength - 2) * up);  // how far outward (on top: only the free room)
        float dip = 0;  // the top does not sink: the glass stays taller than the icons
        D2D1_POINT_2F point{side + d.x + d.nx * push, rise + d.y + d.ny * push + dip};  // the new place
        if (first) pen->BeginFigure(point, D2D1_FIGURE_BEGIN_FILLED);  // start there
        else pen->AddLine(point);  // or draw to it
        first = false;  // started
    }  // end of points
    pen->EndFigure(D2D1_FIGURE_END_CLOSED);  // close the shape
    winrt::check_hresult(pen->Close());  // finished
    return wuc::CompositionPath(outline.as<winrt::Windows::Graphics::IGeometrySource2D>());  // ready for the drawing engine
}  // end of Swollen
