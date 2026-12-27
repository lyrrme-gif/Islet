// The shape of our taskbar: rounded pieces of glass, with a black top for Frost
struct Box { float x, y, w, h; };  // one rounded piece: place and size

// are two lists of pieces the same? (then nothing has to change)
static bool Same(std::vector<Box> const& a, std::vector<Box> const& b) {
    if (a.size() != b.size()) return false;  // different count
    for (size_t i = 0; i < a.size(); i++)  // compare one by one
        if (fabsf(a[i].x - b[i].x) > 0.5f || fabsf(a[i].y - b[i].y) > 0.5f || fabsf(a[i].w - b[i].w) > 0.5f || fabsf(a[i].h - b[i].h) > 0.5f) return false;  // moved or resized
    return true;  // all the same
}  // end of Same

// the parts of one drawn piece that change when it moves or grows
struct Shown {
    wuc::SpriteVisual glass{nullptr};                     // the glass itself
    wuc::SpriteVisual shade{nullptr};                     // Frost's black fade (empty for Glass)
    wuc::CompositionRoundedRectangleGeometry round{nullptr};  // the rounded outline
};

// move and resize one piece
static void Place(Shown const& shown, Box const& box) {
    shown.glass.Offset({box.x, box.y, 0});  // where
    shown.glass.Size({box.w, box.h});  // how big
    shown.round.Size({box.w, box.h});  // the outline follows
    if (shown.shade) shown.shade.Size({box.w, box.h});  // and the black fade
}  // end of Place

// make every later change of place or size glide for a quarter of a second
static void Glide(wuc::Compositor const& c, Shown const& shown) {
    auto move = c.CreateVector3KeyFrameAnimation();  // for the place
    move.InsertExpressionKeyFrame(1.0f, L"this.FinalValue");  // end at the new value
    move.Duration(std::chrono::milliseconds(250));  // how long
    move.Target(L"Offset");  // what it animates
    auto grow = c.CreateVector2KeyFrameAnimation();  // for the size
    grow.InsertExpressionKeyFrame(1.0f, L"this.FinalValue");  // end at the new value
    grow.Duration(std::chrono::milliseconds(250));  // how long
    grow.Target(L"Size");  // what it animates
    auto both = c.CreateImplicitAnimationCollection();  // "do this whenever it changes"
    both.Insert(L"Offset", move);  // for place
    both.Insert(L"Size", grow);  // for size
    shown.glass.ImplicitAnimations(both);  // the glass glides
    auto size = c.CreateImplicitAnimationCollection();  // size only, for the other two
    size.Insert(L"Size", grow);  // add it
    shown.round.ImplicitAnimations(size);  // the outline glides
    if (shown.shade) shown.shade.ImplicitAnimations(size);  // the fade glides
}  // end of Glide

// draw the pieces into one container and remember them in "list"
static wuc::ContainerVisual Draw(wuc::Compositor const& c, std::vector<Box> const& boxes, int look, std::vector<Shown>& list) {
    auto root = c.CreateContainerVisual();  // holds everything
    auto brush = MakeBrush(c);  // the glass, shared by the pieces
    list.clear();  // forget old pieces
    for (auto const& box : boxes) {  // each piece
        Shown shown;  // its parts
        shown.glass = c.CreateSpriteVisual();  // a painted rectangle
        shown.glass.Brush(brush);  // glass inside
        shown.round = c.CreateRoundedRectangleGeometry();  // the rounded outline
        shown.round.CornerRadius({14, 14});  // how round
        shown.glass.Clip(c.CreateGeometricClip(shown.round));  // cut the corners (Windows smooths the edge)
        if (look == 2) {  // Frost: black at the top, fading into the glass
            auto fade = c.CreateLinearGradientBrush();  // a colour that changes gradually
            fade.StartPoint({0, 0});  // from the top
            fade.EndPoint({0, 1});  // to the bottom
            fade.ColorStops().Append(c.CreateColorGradientStop(0.0f, {245, 0, 0, 0}));  // nearly solid black
            fade.ColorStops().Append(c.CreateColorGradientStop(0.35f, {170, 0, 0, 0}));  // softer
            fade.ColorStops().Append(c.CreateColorGradientStop(0.85f, {0, 0, 0, 0}));  // clear glass near the bottom
            shown.shade = c.CreateSpriteVisual();  // the layer for it
            shown.shade.Brush(fade);  // paint the fade
            shown.glass.Children().InsertAtTop(shown.shade);  // over the glass, under the icons
        }  // end of Frost
        Place(shown, box);  // first place, no animation yet
        Glide(c, shown);  // from now on changes glide
        root.Children().InsertAtTop(shown.glass);  // add the piece
        list.push_back(shown);  // remember it
    }  // end of loop
    return root;  // done
}  // end of Draw
