//! Taking pictures in (T-PC-04 to 06, 10 to 12, 45, 47).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::{Cleaner, PictureSeams};
use svapna_pictures::{Clean, Format, Refusal};

use crate::b::*;
use crate::cl::{SONNET, says};
use crate::h::{HELIUM, How, lock};
use crate::make::{Kind, Png, chunk, exif, jpeg, quarters, with_segments, zlib, zlib_bomb};
use crate::support::{Step, gate, say};
use crate::sweep::{lines, listen};

/// T-PC-04 (IN2): a message with six pictures is refused and nothing of it is stored; five of them go out.
#[tokio::test]
async fn t04_six_in_one_message() {
    listen();
    let mut b = B::start("b8t04", &on(SONNET)).await;
    let chat = b.chat().await;
    let mut pictures = Vec::new();
    for seed in 1..=6 {
        pictures.push(add(&mut b.c, &chat, &png(seed)).await);
    }
    let before = b.messages(&chat).len();
    let six = raw_send(&mut b.c, &chat, "six", &ids(&pictures)).await;
    refused(&six, "tooManyPictures");
    let six = raw_queue(&mut b.c, &chat, "six", &ids(&pictures)).await;
    refused(&six, "tooManyPictures");
    assert_eq!(b.messages(&chat).len(), before);
    b.push([says("Five.")]);
    b.sends(&chat, "five", &ids(&pictures[1..])).await;
    assert_eq!(b.to_claude(), whole(&pictures[1..], "five"));
    let left = id(&pictures[0]);
    done(&about(&mut b.c, "chat.dropPicture", &chat, &left).await);
    b.sweep(&[&chat], &[], &[]).await;
}

/// A PNG with a word in every hidden place.
fn talking(word: &str) -> Vec<u8> {
    let mut png = Png::of((64, 48), (6, 8), quarters(64, 48));
    let keyed = |text: &[u8]| [b"Comment\0".as_slice(), text].concat();
    let packed = [b"\0".as_slice(), &zlib(word.as_bytes(), 1)].concat();
    png.extra = [
        chunk(*b"tEXt", &keyed(word.as_bytes())),
        chunk(*b"zTXt", &keyed(&packed)),
        chunk(*b"eXIf", &exif(6, true, word)),
        chunk(*b"iCCP", &keyed(&packed)),
        chunk(*b"prVt", word.as_bytes()),
    ]
    .concat();
    png.late = chunk(*b"tEXt", &keyed(word.as_bytes()));
    png.behind = format!("PK\x03\x04{word}").into_bytes();
    png.file()
}

/// T-PC-05, 06 (IN2, IN5, PN2, PC-A2): what was hidden in two pictures reaches no file, log, event or request, and both providers get the stored bytes.
#[tokio::test]
async fn t06_what_is_stored_is_what_is_sent() {
    listen();
    let words = ["LEAKJPEGWORD", "LEAKPNGWORD"];
    let mut b = B::start("b8t06", &on(SONNET)).await;
    let chat = b.chat().await;
    b.push([says("Seen.")]);
    let files = [jpg(6, words[0]), talking(words[1])];
    assert!(files[1].windows(11).any(|at| at == words[1].as_bytes()));
    let pictures = b.says(&chat, "look", &files).await;
    let kinds: Vec<&Value> = pictures.iter().map(|picture| &picture["type"]).collect();
    assert_eq!(kinds, ["image/jpeg", "image/png"]);
    assert_eq!(
        (&pictures[0]["width"], &pictures[0]["height"]),
        (&json!(64), &json!(48))
    );
    assert_eq!(b.to_claude(), whole(&pictures, "look"));
    switch(&mut b.c, &chat, HELIUM).await;
    b.tt.push(say("Seen too."));
    b.sends(&chat, "and you?", &[]).await;
    let mut expected = whole(&pictures, "look");
    expected.push("and you?".to_owned());
    assert_eq!(b.to_gemini()[..expected.len()], expected);
    let body = &b.tt.model_requests()[0].body;
    assert_eq!(body["store"], json!(false));
    let paths: Vec<String> = b.tt.requests().iter().map(|r| r.path.clone()).collect();
    assert!(
        paths.iter().all(|path| !path.contains("files")),
        "{paths:?}"
    );
    b.sweep(&[&chat], &words, &[]).await;
}

/// T-PC-10 (IN4, IN7, PC-A3): five hostile files while another chat streams; the daemon refuses or takes each, goes on, and the other chat misses nothing.
#[tokio::test]
async fn t10_hostile_files_beside_a_stream() {
    listen();
    let mut b = B::start("b8t10", &on(HELIUM)).await;
    let (chat, other) = (b.chat().await, b.chat().await);
    let held = gate();
    let pieces = ["one ", "two ", "three"].map(crate::support::text);
    let mut reply = crate::support::turn(&pieces, "STOP");
    let last = reply.steps.len() - 1;
    reply = reply.with_step(last, Step::Gate(Arc::clone(&held)));
    b.tt.push(reply);
    done(&send(&mut b.c, &other, "stream", &[]).await);

    let whole_png = png(1);
    let mut lying = Png::of((40, 30), (2, 8), quarters(40, 30));
    (lying.width, lying.height) = (30_000, 30_000);
    let mut bomb = Png::of((40, 30), (2, 8), quarters(40, 30));
    bomb.extra = chunk(*b"zTXt", &[b"k\0\0".as_slice(), &zlib_bomb(4)].concat());
    let scans = jpeg((64, 48), Kind::Progressive(101), quarters(64, 48));
    let large = jpeg((8_192, 2_075), Kind::Progressive(2), |_, _| {
        [90, 120, 30, 255]
    });
    let rows = [
        (&whole_png[..whole_png.len() / 2], Some("pictureUnreadable")),
        (&lying.file(), Some("pictureTooManyPixels")),
        (&bomb.file(), None),
        (&scans, Some("pictureUnreadable")),
        (&large, None),
        (b"%PDF-1.7 of no use", Some("notAPicture")),
    ];
    let mut taken = Vec::new();
    for (at, (file, why)) in rows.into_iter().enumerate() {
        let answer = raw_add(&mut b.c, &chat, file, false).await;
        match why {
            Some(why) => assert_eq!(crate::support::reason(&answer), Some(why), "row {at}"),
            None => taken.push(answer["result"]["picture"].clone()),
        }
    }
    assert!(taken.iter().all(Value::is_object), "{taken:?}");
    held.add_permits(1);
    b.ends(&other).await;
    let said = b.messages(&other);
    let said: String = said
        .iter()
        .filter(|record| record["type"] == "partEnd")
        .filter_map(|record| record["text"].as_str())
        .collect();
    assert_eq!(said, "one two three");
    b.tt.push(say("Both."));
    b.sends(&chat, "look", &ids(&taken)).await;
    b.sweep(&[&chat, &other], &[], &[]).await;
}

/// The cleaner is this, with this much time.
fn cleaned_by(clean: Cleaner, limit: Option<Duration>) -> How {
    let mut how = on(SONNET);
    how.pictures = PictureSeams {
        clean: Some(clean),
        limit,
        models: READERS,
    };
    how
}

/// What a made-up library gives back: the file as it is.
fn passed(file: &[u8]) -> Clean {
    Clean {
        format: Format::Png,
        width: 40,
        height: 30,
        bytes: file.to_vec(),
    }
}

/// T-PC-11 (IN7): two windows add five each at the same moment; never two are worked on at once, and each window gets its own, in order.
#[tokio::test]
async fn t11_one_at_a_time() {
    listen();
    let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (seen, at_once) = (Arc::clone(&now), Arc::clone(&most));
    let cleaner: Cleaner = Arc::new(move |file| {
        let others = seen.fetch_add(1, Ordering::SeqCst);
        at_once.fetch_max(others + 1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(40));
        seen.fetch_sub(1, Ordering::SeqCst);
        Ok(passed(file))
    });
    let mut b = B::start("b8t11", &cleaned_by(cleaner, None)).await;
    let chat = b.chat().await;
    let adds = |from: u64, mut c: crate::support::Client| {
        let chat = chat.clone();
        async move {
            let mut pictures = Vec::new();
            for seed in from..from + 5 {
                pictures.push(add(&mut c, &chat, &png(seed)).await);
            }
            (c, pictures)
        }
    };
    let (one, two) = (b.client().await, b.client().await);
    let (one, two) = tokio::join!(adds(1, one), adds(11, two));
    assert_eq!(most.load(Ordering::SeqCst), 1);
    for (from, (_, pictures)) in [(1, &one), (11, &two)] {
        let hashes: Vec<&Value> = pictures.iter().map(|picture| &picture["sha256"]).collect();
        let expected: Vec<String> = (from..from + 5).map(|seed| sha(&png(seed))).collect();
        assert_eq!(hashes, expected.iter().collect::<Vec<_>>());
        assert!(numbers(pictures).is_sorted());
    }
    let all: Vec<u64> = [numbers(&one.1), numbers(&two.1)].concat();
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), all.len(), "two share a number: {all:?}");
    drop((one, two));
    b.holds(&chat, &[]).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-11 (IN7): a picture over its time is refused, the next one waits until the library has stopped, and a fault in it costs that picture alone.
#[tokio::test]
async fn t11_slow_and_broken() {
    listen();
    let busy = Arc::new(AtomicUsize::new(0));
    let (seen, overlaps) = (Arc::clone(&busy), Arc::new(AtomicUsize::new(0)));
    let two = Arc::clone(&overlaps);
    let cleaner: Cleaner = Arc::new(move |file| {
        two.fetch_add(seen.fetch_add(1, Ordering::SeqCst), Ordering::SeqCst);
        if file.ends_with(b"slow") {
            std::thread::sleep(Duration::from_millis(1_500));
        }
        seen.fetch_sub(1, Ordering::SeqCst);
        assert!(!file.ends_with(b"broken"), "a fault of the library");
        Ok(passed(file))
    });
    let mut b = B::start("b8t11b", &cleaned_by(cleaner, Some(SECOND))).await;
    let chat = b.chat().await;
    let with = |end: &[u8]| [&png(1), end].concat();
    refused(
        &raw_add(&mut b.c, &chat, &with(b"slow"), false).await,
        "pictureTooSlow",
    );
    let next = add(&mut b.c, &chat, &png(2)).await;
    assert_eq!(overlaps.load(Ordering::SeqCst), 0, "two at once");
    refused(
        &raw_add(&mut b.c, &chat, &with(b"broken"), false).await,
        "pictureUnreadable",
    );
    let last = add(&mut b.c, &chat, &png(3)).await;
    b.push([says("Two.")]);
    b.sends(&chat, "look", &ids(&[next, last])).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-11 (IN7): once the library never stops, every further picture is refused with the reason that says so, chats go on, and a new start takes pictures again.
#[tokio::test]
async fn t11_it_never_stops() {
    listen();
    let (holds, held) = std::sync::mpsc::channel::<()>();
    let held = Mutex::new(held);
    let cleaner: Cleaner = Arc::new(move |_| {
        let _ = lock(&held).recv();
        Err(Refusal::Unreadable)
    });
    let limit = Some(Duration::from_millis(300));
    let mut b = B::start("b8t11c", &cleaned_by(cleaner, limit)).await;
    let chat = b.chat().await;
    let first = raw_add(&mut b.c, &chat, &png(1), false).await;
    refused(&first, "pictureTooSlow");
    for seed in 2..=3 {
        let next = raw_add(&mut b.c, &chat, &png(seed), false).await;
        refused(&next, "picturesOff");
    }
    b.push([says("Still here.")]);
    b.sends(&chat, "are you there?", &[]).await;
    let mut b = b.restart(&on(SONNET)).await;
    let picture = add(&mut b.c, &chat, &png(4)).await;
    drop(holds);
    done(&about(&mut b.c, "chat.dropPicture", &chat, &id(&picture)).await);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-12 (IN8): numbers have gaps and no doubles, stay after sending and a restart, and are the same in the box, the record and the request.
#[tokio::test]
async fn t12_steady_numbers() {
    listen();
    let mut b = B::start("b8t12", &on(SONNET)).await;
    let chat = b.chat().await;
    let first = add(&mut b.c, &chat, &png(1)).await;
    done(&about(&mut b.c, "chat.dropPicture", &chat, &id(&first)).await);
    b.push([says("Two."), says("One more.")]);
    let sent = b.says(&chat, "look", &[png(2), png(3)]).await;
    assert_eq!(numbers(&sent), [2, 3]);
    assert_eq!(b.to_claude(), whole(&sent, "look"));
    let mut b = b.restart(&on(SONNET)).await;
    let bytes = about(&mut b.c, "chat.picture", &chat, &id(&sent[0])).await;
    let copy = add(&mut b.c, &chat, &decoded(&bytes["result"]["data"])).await;
    let mut other = b.client().await;
    let others = add(&mut other, &chat, &png(4)).await;
    let all = numbers(&[
        sent[0].clone(),
        sent[1].clone(),
        copy.clone(),
        others.clone(),
    ]);
    assert_eq!(all, [2, 3, 4, 5]);
    assert_eq!(copy["sha256"], sent[0]["sha256"]);
    b.sends(&chat, "again", &ids(std::slice::from_ref(&copy)))
        .await;
    let stored: Vec<Value> = b
        .users(&chat)
        .iter()
        .map(|user| user["pictures"].clone())
        .collect();
    assert_eq!(stored, [json!(sent), json!([copy])]);
    drop(other);
    b.holds(&chat, &[sent, vec![copy]].concat()).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-45 (PN4, ST2): a chat without a picture gets no folder, no field in a record, the queue, an event or an answer, and its requests hold no line of ours.
#[tokio::test]
async fn t45_nothing_changes_without_one() {
    listen();
    let mut b = B::start("b8t45", &on(HELIUM)).await;
    let chat = b.chat().await;
    let held = gate();
    let reply = say("First.").with_step(0, Step::Gate(Arc::clone(&held)));
    b.tt.push_all([reply, say("Second.")]);
    done(&raw_send(&mut b.c, &chat, "hello", &[]).await);
    b.asked(1).await;
    queue(&mut b.c, &chat, "and this", &[]).await;
    let file = b.chat_dir(&chat).join("queue.json");
    let queued = std::fs::read_to_string(&file).expect("the queue");
    assert!(!queued.contains("ictures"), "{queued}");
    held.add_permits(1);
    b.ends(&chat).await;
    crate::h::until("the second answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;
    assert!(!b.dir(&chat).exists(), "an empty folder");
    let stored = std::fs::read_to_string(b.chat_dir(&chat).join("messages.jsonl"));
    assert!(!stored.expect("the records").contains("ictures"));
    for request in b.tt.model_requests() {
        let request = request.body.to_string();
        assert!(!request.contains("added by the user]"));
        assert!(!request.contains("inlineData"));
    }
    let got = b.c.call("chat.get", json!({ "chatId": chat })).await;
    assert!(!got.to_string().contains("\"pictures\""), "{got}");
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-47 (WA1, IN4, IN5): only bytes that this daemon cleaned itself are taken as they are, with "again" or without, until it starts anew; "again" is no way around the cleaning.
#[tokio::test]
async fn t47_again_is_no_way_around() {
    listen();
    let word = "LEAKAGAINWORD";
    let how = on(SONNET);
    let mut b = B::start("b8t47", &how).await;
    let chat = b.chat().await;
    let photo = jpg(1, word);
    let taken = raw_add(&mut b.c, &chat, &photo, true).await;
    let cleaned = taken["result"]["picture"].clone();
    assert_ne!(cleaned["sha256"], sha(&photo), "it was cleaned");
    let stored = std::fs::read(b.file(&chat, &cleaned)).expect("its file");

    let mut lying = Png::of((40, 30), (2, 8), quarters(40, 30));
    (lying.width, lying.height) = (30_000, 30_000);
    let large = raw_add(&mut b.c, &chat, &lying.file(), true).await;
    refused(&large, "pictureTooManyPixels");
    refused(
        &raw_add(&mut b.c, &chat, b"just text", true).await,
        "notAPicture",
    );

    let again = raw_add(&mut b.c, &chat, &stored, true).await["result"]["picture"].clone();
    let about_it = |p: &Value| ["type", "width", "height", "bytes", "sha256"].map(|f| p[f].clone());
    assert_eq!(about_it(&again), about_it(&cleaned), "taken as it is");
    let full = add(&mut b.c, &chat, &detailed_jpg(1)).await;
    let full_bytes = std::fs::read(b.file(&chat, &full)).expect("its file");
    for is_again in [false, true] {
        let same = raw_add(&mut b.c, &chat, &full_bytes, is_again).await;
        let same = same["result"]["picture"].clone();
        assert_eq!(about_it(&same), about_it(&full), "again: {is_again}");
        assert_eq!(
            std::fs::read(b.file(&chat, &same)).expect("its file"),
            full_bytes
        );
    }
    let segment = [(0xE1, [b"Exif\0\0".as_slice(), word.as_bytes()].concat())];
    let file = with_segments(&stored, &segment);
    let mut spoiled = json!(null);
    for is_again in [false, true] {
        let taken = raw_add(&mut b.c, &chat, &file, is_again).await;
        spoiled = taken["result"]["picture"].clone();
        let bytes = std::fs::read(b.file(&chat, &spoiled)).expect("its file");
        assert!(!bytes.windows(word.len()).any(|at| at == word.as_bytes()));
    }
    assert!(!lines().contains(word));

    b.push([says("Three.")]);
    b.sends(&chat, "look", &ids(&[cleaned, again, spoiled]))
        .await;
    let mut b = b.restart(&how).await;
    for is_again in [false, true] {
        let anew = raw_add(&mut b.c, &chat, &full_bytes, is_again).await;
        let anew = anew["result"]["picture"].clone();
        assert_ne!(
            anew["sha256"], full["sha256"],
            "after a start, again: {is_again}"
        );
        done(&about(&mut b.c, "chat.dropPicture", &chat, &id(&anew)).await);
    }
    b.sweep(&[&chat], &[word], &[]).await;
}
