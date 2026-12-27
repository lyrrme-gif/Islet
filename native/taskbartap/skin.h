// The shape of our taskbar: rounded pieces of glass, with a black top for Frost
struct Box { float x, y, w, h; };  // one rounded piece: place and size

// are two lists of pieces the same? (then nothing has to change)
static bool Same(std::vector<Box> const& a, std::vector<Box> const& b) {
    if (a.size() != b.size()) return false;  // different count
    for (size_t i = 0; i < a.size(); i++)  // compare one by one
        if (fabsf(a[i].x - b[i].x) > 0.5f || fabsf(a[i].y - b[i].y) > 0.5f || fabsf(a[i].w - b[i].w) > 0.5f || fabsf(a[i].h - b[i].h) > 0.5f) return false;  // moved or resized
    return true;  // all the same
}  // end of Same

// the parts of one drawn piece that change when it moves, grows or swells
struct Shown {
    wuc::SpriteVisual glass{nullptr};               // the glass itself
    wuc::SpriteVisual shade{nullptr};               // Frost's black fade (empty for Glass)
    wuc::CompositionPathGeometry outline{nullptr};  // the rounded outline
};

// move, resize and swell one piece. The painted area starts above the piece, to leave room for the swell.
static void Place(Shown const& shown, Box const& box, Water const& water) {
    float rise = box.y;  // the free room between the piece and the top of the bar
    shown.glass.Offset({box.x - SIDE, box.y - rise, 0});  // where
    shown.glass.Size({box.w + 2 * SIDE, box.h + rise});  // how big
    shown.outline.Path(Swollen(box.w, box.h, rise, water, box.x));  // the outline follows
    if (shown.shade) shown.shade.Size({box.w + 2 * SIDE, box.h + rise});  // and the black fade
}  // end of Place

// draw the pieces into one container and remember them in "list"
static wuc::ContainerVisual Draw(wuc::Compositor const& c, std::vector<Box> const& boxes, std::vector<Water> const& water, int look, std::vector<Shown>& list) {
    auto root = c.CreateContainerVisual();  // holds everything
    auto brush = MakeBrush(c);  // the glass, shared by the pieces
    list.clear();  // forget old pieces
    for (size_t i = 0; i < boxes.size(); i++) {  // each piece
        Shown shown;  // its parts
        shown.glass = c.CreateSpriteVisual();  // a painted rectangle
        shown.glass.Brush(brush);  // glass inside
        shown.outline = c.CreatePathGeometry();  // the outline, filled in by Place
        shown.glass.Clip(c.CreateGeometricClip(shown.outline));  // cut to it (Windows smooths the edge)
        if (look == 2) {  // Frost: black at the top, fading into the glass
            auto fade = c.CreateLinearGradientBrush();  // a colour that changes gradually
            fade.StartPoint({0, 0});  // from the top
            fade.EndPoint({0, 1});  // to the bottom
            fade.ColorStops().Append(c.CreateColorGradientStop(0.0f, {245, 0, 0, 0}));  // nearly solid black
            fade.ColorStops().Append(c.CreateColorGradientStop(0.42f, {170, 0, 0, 0}));  // softer
            fade.ColorStops().Append(c.CreateColorGradientStop(0.87f, {0, 0, 0, 0}));  // clear glass near the bottom
            shown.shade = c.CreateSpriteVisual();  // the layer for it
            shown.shade.Brush(fade);  // paint the fade
            shown.glass.Children().InsertAtTop(shown.shade);  // over the glass, under the icons
        }  // end of Frost
        Place(shown, boxes[i], water[i]);  // first place
        root.Children().InsertAtTop(shown.glass);  // add the piece
        list.push_back(shown);  // remember it
    }  // end of loop
    return root;  // done
}  // end of Draw
