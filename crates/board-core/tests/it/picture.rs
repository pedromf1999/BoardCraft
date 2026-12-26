use board_core::picture;

use crate::sample;

#[test]
fn a_picture_opens_at_the_size_it_is_seen() {
    let board = sample();
    let photo = board.item(2).unwrap();
    let file = photo.picture.as_ref().unwrap();
    let small = picture::open(file, 0, 3, false).unwrap();
    assert_eq!(small.full_size, [1600, 1000]);
    assert_eq!(small.levels[0].size, [200, 125]);
    assert_eq!(small.levels.last().unwrap().size, [1, 1]);
    for level in &small.levels {
        assert_eq!(
            level.pixels.len(),
            (level.size[0] * level.size[1] * 4) as usize
        );
    }
}

/// Colours that ignore the opacity leave a dark or bright rim around a cut
/// out picture.
#[test]
fn colours_are_multiplied_by_the_opacity() {
    let board = sample();
    let round = board.item(3).unwrap();
    let open = picture::open(round.picture.as_ref().unwrap(), 0, 0, false).unwrap();
    let mut clear = 0;
    for level in &open.levels {
        for pixel in level.pixels.as_chunks::<4>().0 {
            assert!(pixel[..3].iter().all(|part| *part <= pixel[3]));
            clear += usize::from(pixel[3] == 0);
        }
    }
    assert!(clear > 0, "the sample's round picture has clear corners");
}

#[test]
fn a_broken_file_is_an_error_and_not_a_crash() {
    let board = sample();
    let photo = board.item(2).unwrap();
    let file = photo.picture.as_ref().unwrap();
    for length in [0, 1, 10, 100] {
        assert!(picture::open(&file[..length], 0, 0, false).is_none());
    }
    // Cut off after its header, a picture may show the part that is there.
    let _ = picture::open(&file[..1000], 0, 0, false);
    assert!(picture::size_of(b"not a picture", 0).is_none());
}

/// A PDF with two empty pages, of 100 by 50 and 30 by 60 points.
fn small_pdf() -> Vec<u8> {
    pdf_of("100 50")
}

/// The same with a first page of another size.
fn pdf_of(first: &str) -> Vec<u8> {
    let first = format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {first}]>>");
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>",
        "<</Type/Pages/Kids[3 0 R 4 0 R]/Count 2>>",
        &first,
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 30 60]>>",
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut places = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        places.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", at + 1));
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 5\n0000000000 65535 f \n");
    for place in places {
        pdf.push_str(&format!("{place:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<</Size 5/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n"
    ));
    pdf.into_bytes()
}

#[test]
fn a_pdf_has_pages_with_two_units_for_each_point() {
    let pdf = small_pdf();
    assert_eq!(picture::page_count(&pdf), 2);
    assert_eq!(picture::size_of(&pdf, 0), Some([200, 100]));
    assert_eq!(picture::size_of(&pdf, 1), Some([60, 120]));
    assert_eq!(picture::size_of(&pdf, 2), None);
    let page = picture::open(&pdf, 1, 1, false).unwrap();
    assert_eq!(page.levels[0].size, [60, 120]);
    assert!(page.levels[0].pixels.iter().all(|part| *part == 255));
}

#[test]
fn a_broken_pdf_is_only_a_broken_picture() {
    let pdf = small_pdf();
    for length in (5..pdf.len()).step_by(7) {
        picture::open(&pdf[..length], 0, 0, false);
    }
}

#[test]
fn a_picture_to_look_at_is_small_and_has_only_what_shows() {
    let board = sample();
    let photo = board.item(2).unwrap().picture.clone().unwrap();
    let size = |crop, longest| {
        let file = picture::to_look_at(&photo, 0, crop, longest).unwrap();
        assert_eq!(picture::file_ending(&file), "jpg");
        picture::size_of(&file, 0).unwrap()
    };
    assert_eq!(size(None, 800), [800, 500]);
    assert_eq!(size(None, 9000), [1600, 1000]);
    assert_eq!(size(Some([100.0, 50.0, 300.0, 600.0]), 300), [150, 300]);
    // A crop that goes over the edge stops there.
    assert_eq!(size(Some([1500.0, 0.0, 900.0, 1000.0]), 9000), [100, 1000]);
    assert!(picture::to_look_at(b"no picture", 0, None, 800).is_none());
}

/// All of it at full size would take more than 6 GB.
#[test]
fn a_page_the_size_of_a_wall_is_drawn_as_large_as_it_is_wanted() {
    let pdf = pdf_of("20000 20000");
    let size = |crop, longest| {
        let file = picture::to_look_at(&pdf, 0, crop, longest).unwrap();
        picture::size_of(&file, 0).unwrap()
    };
    assert_eq!(size(None, 800), [800, 800]);
    assert_eq!(
        size(Some([1000.0, 1000.0, 8000.0, 4000.0]), 400),
        [400, 200]
    );
    let small = small_pdf();
    let file = picture::to_look_at(&small, 0, None, 9000).unwrap();
    assert_eq!(picture::size_of(&file, 0), Some([400, 200]));
}
