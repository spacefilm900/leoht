//! Thumbnail requests: parsing, sharing one backend question, and "gone" for old views.

use std::sync::{Arc, Mutex};

use leoht_backend::{Command, Want};

use super::{Reply, Request, Thumbs, parse};

fn req(path: &str, generation: u64) -> Request {
    Request {
        path: path.to_owned(),
        edge: 256,
        generation,
        want: Want::Visible,
    }
}

/// A responder that records what it was told.
fn recorder() -> (Arc<Mutex<Vec<Reply>>>, impl Fn() -> super::Respond) {
    let got = Arc::new(Mutex::new(Vec::new()));
    let make = {
        let got = Arc::clone(&got);
        move || -> super::Respond {
            let got = Arc::clone(&got);
            Box::new(move |r| got.lock().unwrap().push(r))
        }
    };
    (got, make)
}

#[test]
fn a_url_names_the_photo_size_and_view() {
    let r = parse("/Croatia%2F2%3A9%2FIMG%201.jpg", Some("e=512&g=7&w=p")).unwrap();
    assert_eq!(r.path, "Croatia/2:9/IMG 1.jpg");
    assert_eq!((r.edge, r.generation, r.want), (512, 7, Want::Prefetch));
    assert!(parse("/a.jpg", Some("e=256")).is_none(), "no generation");
    assert!(
        parse("/a.jpg", Some("e=99999&g=1")).is_none(),
        "absurd size"
    );
    assert!(parse("/", Some("e=256&g=1")).is_none(), "no photo");
}

#[test]
fn two_requests_for_one_photo_share_one_question() {
    let thumbs = Thumbs::default();
    let (got, respond) = recorder();
    let first = thumbs.ask(req("a.jpg", 1), respond());
    assert!(matches!(first, Some(Command::Thumbnails { ref paths, .. }) if paths == &["a.jpg"]));
    assert!(thumbs.ask(req("a.jpg", 1), respond()).is_none());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("t.jpg");
    std::fs::write(&file, b"jpeg bytes").unwrap();
    thumbs.ready("a.jpg", file.to_str().unwrap());
    let got = got.lock().unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0],
        Reply::Image {
            bytes: b"jpeg bytes".to_vec(),
            mime: "image/jpeg"
        }
    );
    assert_eq!(thumbs.waiting(), 0);
    assert_eq!(thumbs.latencies_us().len(), 2);
}

#[test]
fn leaving_a_view_answers_its_requests_gone_and_asks_again_for_the_new_one() {
    let thumbs = Thumbs::default();
    let (got, respond) = recorder();
    thumbs.ask(req("old.jpg", 1), respond());
    thumbs.ask(req("both.jpg", 1), respond());
    thumbs.ask(req("both.jpg", 2), respond());
    let again = thumbs.cancel_older_than(2);
    assert_eq!(got.lock().unwrap().as_slice(), [Reply::Gone, Reply::Gone]);
    // The backend dropped the generation-1 question for both.jpg, so it is asked again.
    assert!(
        matches!(&again[..], [Command::Thumbnails { paths, generation: 2, .. }] if paths == &["both.jpg"])
    );
    // Late requests from the old view are answered at once.
    thumbs.ask(req("x.jpg", 1), respond());
    assert_eq!(got.lock().unwrap().len(), 3);
    assert_eq!(thumbs.waiting(), 1);
}

#[test]
fn a_photo_that_cannot_be_drawn_gets_words_and_an_unreadable_file_a_bad_answer() {
    let thumbs = Thumbs::default();
    let (got, respond) = recorder();
    thumbs.ask(req("a.heic", 1), respond());
    thumbs.placeholder("a.heic", "Can't show this kind of photo".to_owned());
    thumbs.ask(req("b.jpg", 1), respond());
    thumbs.ready("b.jpg", "/no/such/thumbnail.jpg");
    let got = got.lock().unwrap();
    assert_eq!(
        got[0],
        Reply::Placeholder("Can't show this kind of photo".to_owned())
    );
    assert_eq!(got[1], Reply::Bad);
}
