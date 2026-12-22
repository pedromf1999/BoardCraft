use board_core::board::Color;
use board_core::scene::Scene;
use board_core::svg;

use crate::{EvenLetters, sample};

#[test]
fn a_turned_element_turns_the_same_way_in_a_drawing() {
    let mut board = sample();
    board.items.retain(|id, _| *id == 4);
    // Turned and flipped would look the same either way.
    let item = board.items.get_mut(&4).unwrap();
    std::sync::Arc::make_mut(item).flip = 1.0;
    let scene = Scene::new(&board, board.pages[0].id, &mut EvenLetters);
    let to_board = scene.nodes[0].to_board;
    let svg = svg::write(&scene, Color::BLACK);
    let start = svg.find("matrix(").unwrap() + 7;
    let end = start + svg[start..].find(')').unwrap();
    let numbers: Vec<f64> = svg[start..end]
        .split(' ')
        .map(|number| number.parse().unwrap())
        .collect();
    // An SVG matrix is x' = a x + c y, y' = b x + d y.
    let zoom = numbers[0] / to_board.a;
    for (number, ours) in numbers
        .iter()
        .zip([to_board.a, to_board.b, to_board.c, to_board.d])
    {
        assert!((number - ours * zoom).abs() < 1e-3, "{number} {ours}");
    }
    assert!(to_board.b != 0.0 && to_board.b != to_board.c);
}

#[test]
fn everything_on_the_page_is_in_the_drawing() {
    let board = sample();
    let scene = Scene::new(&board, board.pages[0].id, &mut EvenLetters);
    let svg = svg::write(&scene, Color::BLACK);
    for words in ["Outer group", "A photograph, stored as JPEG", "1 completed"] {
        assert!(svg.contains(words), "{words}");
    }
    assert_eq!(svg.matches("<image").count(), 5);
    assert_eq!(svg.matches("<g").count(), svg.matches("</g>").count());
}
