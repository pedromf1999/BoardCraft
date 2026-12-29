//! The PDFs of a board, on whatever page they are.

use std::sync::Arc;

use crate::board::{Board, Item};
use crate::picture::{file_ending, is_pdf};

pub struct PdfFile {
    /// What its file is called.
    pub name: String,
    /// The whole file.
    pub bytes: Arc<[u8]>,
    /// The elements that show it. The same file can be there more than once.
    pub places: Vec<i64>,
}

/// Each file once, in the order of the pages.
pub fn on(board: &Board) -> Vec<PdfFile> {
    let mut files: Vec<PdfFile> = Vec::new();
    for page in &board.pages {
        for item in board.items.values().filter(|item| item.page == page.id) {
            let Some(bytes) = item.picture.as_ref().filter(|bytes| is_pdf(bytes)) else {
                continue;
            };
            let is_same =
                |file: &&mut PdfFile| Arc::ptr_eq(&file.bytes, bytes) || file.bytes == *bytes;
            match files.iter_mut().find(is_same) {
                Some(file) => file.places.push(item.id),
                None => files.push(PdfFile {
                    name: name_of(item, bytes),
                    bytes: bytes.clone(),
                    places: vec![item.id],
                }),
            }
        }
    }
    files
}

/// `plan.pdf` of a picture that boards keep as `0012-plan.pdf`.
fn name_of(item: &Item, bytes: &[u8]) -> String {
    let name = item.picture_name.as_str();
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let is_number = |text: &str| text.bytes().all(|letter| letter.is_ascii_digit());
    match name.split_once('-') {
        Some((number, rest)) if is_number(number) && !rest.is_empty() => rest.to_owned(),
        _ if !name.is_empty() => name.to_owned(),
        _ => format!("{:04}.{}", item.id, file_ending(bytes)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Page;

    #[test]
    fn every_pdf_is_there_once_in_the_order_of_the_pages() {
        let pages = [7, 3].map(|id| Page::new(id, "")).into();
        let mut board = Board::new(Default::default(), pages, 0);
        let pdf = |words: &str| Arc::from(format!("%PDF-1.7 {words}").into_bytes());
        let (plan, bill): (Arc<[u8]>, Arc<[u8]>) = (pdf("plan"), pdf("bill"));
        for (id, page, name, bytes) in [
            (1, 3, "0001-2024-bill.pdf", bill),
            (2, 7, "0002-plan.pdf", plan.clone()),
            (3, 7, "photo.png", Arc::from(&b"\x89PNG"[..])),
            // The same one again, read from another file.
            (4, 3, "copy.pdf", Arc::from(plan.to_vec())),
            (5, 7, "", pdf("nameless")),
        ] {
            let mut item = Item::new("pixmap");
            (item.id, item.page) = (id, page);
            item.picture = Some(bytes);
            item.picture_name = name.to_owned();
            board.items.insert(id, Arc::new(item));
        }
        let found: Vec<_> = on(&board)
            .into_iter()
            .map(|file| (file.name, file.places))
            .collect();
        let wanted = [
            ("plan.pdf", vec![2, 4]),
            ("0005.pdf", vec![5]),
            ("2024-bill.pdf", vec![1]),
        ];
        assert_eq!(found, wanted.map(|(name, at)| (name.to_owned(), at)));
    }
}
