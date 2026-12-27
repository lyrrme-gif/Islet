// The shape of our taskbar: rounded pieces with the blur inside (and a black top for Frost)
struct Box { float x, y, w, h; };  // one rounded piece: place and size

// are two lists of pieces the same? (then nothing has to be redrawn)
static bool Same(std::vector<Box> const& a, std::vector<Box> const& b) {
    if (a.size() != b.size()) return false;  // different count
    for (size_t i = 0; i < a.size(); i++)  // compare one by one
        if (fabsf(a[i].x - b[i].x) > 0.5f || fabsf(a[i].y - b[i].y) > 0.5f || fabsf(a[i].w - b[i].w) > 0.5f || fabsf(a[i].h - b[i].h) > 0.5f) return false;  // moved or resized
    return true;  // all the same
}  // end of Same

// draw the pieces into one container
static wuc::ContainerVisual Draw(wuc::Compositor const& c, std::vector<Box> const& boxes, int look) {
    auto root = c.CreateContainerVisual();  // holds everything
    auto brush = MakeBrush(c, look);  // the blur, shared by the pieces
    for (auto const& box : boxes) {  // each piece
        auto piece = c.CreateSpriteVisual();  // a painted rectangle
        piece.Offset({box.x, box.y, 0});  // where
        piece.Size({box.w, box.h});  // how big
        piece.Brush(brush);  // blur inside
        auto round = c.CreateRoundedRectangleGeometry();  // the rounded outline
        round.Size({box.w, box.h});  // same size
        round.CornerRadius({12, 12});  // how round
        piece.Clip(c.CreateGeometricClip(round));  // cut the corners (Windows smooths the edge)
        if (look == 2) {  // Frost: black at the top, fading away
            auto fade = c.CreateLinearGradientBrush();  // a colour that changes gradually
            fade.StartPoint({0, 0});  // from the top
            fade.EndPoint({0, 1});  // to the bottom
            fade.ColorStops().Append(c.CreateColorGradientStop(0.0f, {240, 0, 0, 0}));  // nearly solid black
            fade.ColorStops().Append(c.CreateColorGradientStop(0.8f, {0, 0, 0, 0}));  // gone near the bottom
            auto shade = c.CreateSpriteVisual();  // the layer for it
            shade.Size({box.w, box.h});  // covers the piece
            shade.Brush(fade);  // paint the fade
            piece.Children().InsertAtTop(shade);  // over the blur, under the icons
        }  // end of Frost
        auto edge = c.CreateRoundedRectangleGeometry();  // a thin border for a soft, clear edge
        edge.Offset({0.5f, 0.5f});  // half a dot inside
        edge.Size({box.w - 1, box.h - 1});  // so the line is not cut
        edge.CornerRadius({11.5f, 11.5f});  // follows the corners
        auto line = c.CreateSpriteShape(edge);  // the line itself
        line.StrokeBrush(c.CreateColorBrush({static_cast<uint8_t>(look == 1 ? 80 : 45), 255, 255, 255}));  // faint white
        line.StrokeThickness(1);  // one dot thick
        auto drawing = c.CreateShapeVisual();  // the layer for lines
        drawing.Size({box.w, box.h});  // covers the piece
        drawing.Shapes().Append(line);  // add the line
        piece.Children().InsertAtTop(drawing);  // on top
        root.Children().InsertAtTop(piece);  // add the piece
    }  // end of loop
    return root;  // done
}  // end of Draw
