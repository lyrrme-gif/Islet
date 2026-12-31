// The exact dots of a close-up, ported from detailRect of app/screen-sample.js (MIT).
// The other half of that file (shrinking pictures to 1440 dots) is in skyframes.rs.
// Not used by the engine yet.

/// A rectangle in whole dots: left, top, width, height.
#[derive(Debug, PartialEq)]
pub struct Dots {
    pub x: u32,      // left edge
    pub y: u32,      // top edge
    pub width: u32,  // how wide
    pub height: u32, // how tall
}

/// `x y w h` are thousandths of the picture. Both edges stay inside what was asked.
/// Gives the dots to cut out and the thousandths they really cover.
pub fn detail_rect(width: u32, height: u32, (x, y, w, h): (f64, f64, f64, f64)) -> Result<(Dots, (f64, f64, f64, f64)), &'static str> {
    let (width, height) = (f64::from(width), f64::from(height)); // count in fractions
    let left = (width * x / 1000.0).ceil(); // first whole dot inside
    let top = (height * y / 1000.0).ceil();
    let wide = (width * (x + w) / 1000.0).floor() - left; // up to the last whole dot inside
    let tall = (height * (y + h) / 1000.0).floor() - top;
    let fits = wide > 0.0 && tall > 0.0 && left >= 0.0 && top >= 0.0 && left + wide <= width && top + tall <= height;
    if !fits {
        return Err("Invalid region"); // also catches numbers that are not numbers
    }
    let dots = Dots { x: left as u32, y: top as u32, width: wide as u32, height: tall as u32 };
    let covered = (left * 1000.0 / width, top * 1000.0 / height, wide * 1000.0 / width, tall * 1000.0 / height);
    Ok((dots, covered))
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn stays_inside_what_was_asked() {
        let (dots, covered) = detail_rect(1920, 1080, (100.0, 100.0, 500.0, 500.0)).unwrap();
        assert_eq!(dots, Dots { x: 192, y: 108, width: 960, height: 540 });
        assert_eq!(covered, (100.0, 100.0, 500.0, 500.0));
        assert!(detail_rect(1920, 1080, (900.0, 0.0, 200.0, 100.0)).is_err()); // past the right edge
        assert!(detail_rect(10, 10, (0.0, 0.0, 50.0, 50.0)).is_err()); // smaller than one dot
        assert!(detail_rect(10, 10, (f64::NAN, 0.0, 500.0, 500.0)).is_err());
    }
}
