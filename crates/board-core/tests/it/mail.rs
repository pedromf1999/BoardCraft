use board_core::board::Color;
use board_core::mail::{Kept, is_email_link, kept, link_note, note, read};

const MAIL: &str = "From: =?utf-8?q?Ana_Concei=C3=A7=C3=A3o?= <ana@example.com>\r\n\
    Subject: =?utf-8?B?UmV1bmnDo28=?= amanha\r\n\
    Date: Mon, 21 Dec 2026 10:20:00 +0000\r\n\
    Content-Type: multipart/mixed; boundary=\"xx\"\r\n\r\n\
    --xx\r\nContent-Type: text/plain; charset=utf-8\r\n\
    Content-Transfer-Encoding: quoted-printable\r\n\r\n\
    Ol=C3=A1, a tampa =\r\nest=C3=A1 pronta.\r\n\
    --xx\r\nContent-Type: application/pdf; name=\"tampa.pdf\"\r\n\
    Content-Disposition: attachment; filename=\"tampa.pdf\"\r\n\r\nabc\r\n--xx--\r\n";

#[test]
fn an_email_is_read_with_its_accents_and_attachments() {
    let mail = read(MAIL.as_bytes());
    assert_eq!(mail.subject, "Reunião amanha");
    assert!(mail.from.contains("Ana Conceição"), "{}", mail.from);
    assert_eq!(mail.words, "Olá, a tampa está pronta.");
    assert_eq!(mail.attachments, ["tampa.pdf"]);
}

#[test]
fn its_note_keeps_the_whole_file() {
    let note = note(MAIL.as_bytes(), "x.eml", Color::BLACK);
    assert_eq!(note.text("title"), "Reunião amanha");
    let Some(Kept::File { name, bytes }) = kept(&note) else {
        panic!("the file is kept")
    };
    assert_eq!((name.as_str(), &bytes[..]), ("x.eml", MAIL.as_bytes()));
}

#[test]
fn broken_emails_do_no_harm() {
    for length in 0..MAIL.len() {
        read(&MAIL.as_bytes()[..length]);
        read(&MAIL.as_bytes()[length..]);
    }
    read(b"\xff\xfe\n\n=?utf-8?q?=?= =?x?b?!!?=");
}

#[test]
fn a_link_to_an_email_in_outlook_is_known() {
    for link in [
        "https://outlook.office365.com/owa/?ItemID=AA%2Fb&exvsurl=1&viewmodel=ReadMessageItem",
        "https://outlook.office.com/mail/inbox/id/AAQkADAwATM3",
        "https://outlook.live.com/mail/0/id/AQQkADAw",
        "https://outlook.office.com/mail/deeplink/read/AAMk",
        " https://Outlook.cloud.microsoft/mail/id/AAQk\n",
    ] {
        assert!(is_email_link(link), "{link}");
    }
    for other in [
        "https://outlook.office.com/mail/",
        "https://outlook.office.com",
        "https://outlook.office.com/calendar/item/AAMk?ItemID=AA",
        "https://outlook.office.com.example.com/mail/id/AA",
        "https://example.com/?next=https://outlook.office.com/mail/id/AA",
        "http://outlook.office.com/mail/id/AA",
        "https://outlook.office.com/mail/id/AA and more",
        "Tampa",
        "",
    ] {
        assert!(!is_email_link(other), "{other}");
    }
}

#[test]
fn a_link_to_an_email_becomes_a_note_that_opens_it() {
    let link = "https://outlook.office.com/mail/inbox/id/AAQk";
    let note = link_note(link, "Tampa", Color::BLACK);
    assert_eq!(note.text("title"), "Tampa");
    assert_eq!(kept(&note), Some(Kept::Link(link.to_owned())));
    // The envelope is in the title, so there always is one.
    assert_eq!(link_note(link, " ", Color::BLACK).text("title"), "Email");
}
