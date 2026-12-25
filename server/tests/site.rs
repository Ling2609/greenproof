//! Drives the whole server through its HTTP interface, one throwaway database per test.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use greenproof::{App, Settings, backup, mail::Mail, record, web};
use http_body_util::BodyExt;
use image::{ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};
use std::{io::Cursor, sync::Arc};
use tower::ServiceExt;

struct Site {
    app: Arc<App>,
    web: Router,
    _dir: tempfile::TempDir,
}

struct Reply {
    status: StatusCode,
    cookie: Option<String>,
    bytes: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
    #[track_caller]
    fn ok(self) -> Value {
        assert_eq!(self.status, 200, "{}", String::from_utf8_lossy(&self.bytes));
        self.json()
    }
    #[track_caller]
    fn fails(self, status: u16, words: &str) {
        let said = String::from_utf8_lossy(&self.bytes).to_string();
        assert_eq!(self.status.as_u16(), status, "{said}");
        assert!(said.contains(words), "{said:?} should mention {words:?}");
    }
}

const PW: &str = "correct horse battery";

impl Site {
    fn new() -> Self {
        Self::with(Settings::default())
    }

    fn with(mut set: Settings) -> Self {
        let dir = tempfile::tempdir().unwrap();
        set.url = "http://green.example".into();
        set.behind_proxy = true;
        let app = App::open(dir.path().into(), set).unwrap();
        Site {
            web: web::router(app.clone()),
            app,
            _dir: dir,
        }
    }

    async fn raw(&self, req: Request<Body>) -> Reply {
        let r = self.web.clone().oneshot(req).await.unwrap();
        let cookie = r
            .headers()
            .get(header::SET_COOKIE)
            .map(|c| c.to_str().unwrap().split(';').next().unwrap().to_string());
        let status = r.status();
        Reply {
            status,
            cookie,
            bytes: r.into_body().collect().await.unwrap().to_bytes().to_vec(),
        }
    }

    async fn call(&self, who: &str, method: &str, path: &str, body: Value) -> Reply {
        self.raw(
            Request::builder()
                .method(method)
                .uri(format!("/api{path}"))
                .header("cookie", who)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
    }
    async fn get(&self, who: &str, path: &str) -> Reply {
        self.call(who, "GET", path, Value::Null).await
    }
    async fn post(&self, who: &str, path: &str, body: Value) -> Reply {
        self.call(who, "POST", path, body).await
    }

    async fn account(&self, name: &str) -> String {
        let r = self
            .post(
                "",
                "/signup",
                json!({"name": name, "email": format!("{name}@example.com"), "password": PW}),
            )
            .await;
        assert_eq!(r.status, 200);
        r.cookie.unwrap()
    }

    /// An organiser, a member, and the id of a drive open all year round.
    async fn club(&self) -> (String, String, i64) {
        let (org, mem) = (self.account("Nadia").await, self.account("Wei").await);
        self.post(&org, "/groups", json!({"name": "Kelab Hijau", "about": ""}))
            .await
            .ok();
        let g = self.get(&org, "/groups/kelab-hijau").await.ok();
        self.post(
            &mem,
            &format!("/join/{}", g["join_code"].as_str().unwrap()),
            json!({}),
        )
        .await
        .ok();
        let d = self.post(&org, "/groups/kelab-hijau/drives", drive()).await.ok();
        (org, mem, d["id"].as_i64().unwrap())
    }

    async fn send(&self, who: &str, drive: i64, fields: &[(&str, &str)], photo: &[u8]) -> Reply {
        let mut b = Vec::new();
        let base = [("amount", "5"), ("done_on", "2025-06-01"), ("note", "")];
        let kept = base.iter().filter(|(k, _)| !fields.iter().any(|f| f.0 == *k));
        for (k, v) in kept.chain(fields) {
            b.extend(format!("--X\r\ncontent-disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").bytes());
        }
        self.upload(who, drive, b, &[("photo", photo)]).await
    }

    async fn upload(&self, who: &str, drive: i64, mut b: Vec<u8>, photos: &[(&str, &[u8])]) -> Reply {
        for (name, photo) in photos {
            b.extend(
                format!("--X\r\ncontent-disposition: form-data; name=\"{name}\"; filename=\"a.jpg\"\r\n\r\n")
                    .bytes(),
            );
            b.extend(*photo);
            b.extend(b"\r\n");
        }
        b.extend(b"--X--\r\n");
        self.raw(
            Request::post(format!("/api/drives/{drive}/proofs"))
                .header("cookie", who)
                .header("content-type", "multipart/form-data; boundary=X")
                .body(Body::from(b))
                .unwrap(),
        )
        .await
    }

    async fn sent(&self, who: &str, drive: i64, photo: &[u8]) -> String {
        self.send(who, drive, &[], photo).await.ok()["code"]
            .as_str()
            .unwrap()
            .into()
    }
}

fn drive() -> Value {
    json!({"title": "Planting", "about": "", "unit": "trees", "goal": 100, "starts_on": "2025-01-01", "ends_on": "2025-12-31"})
}

fn picture(seed: u32) -> RgbImage {
    RgbImage::from_fn(640, 480, |x, y| {
        let v = ((x / 80 + 1) * (y / 60 + 3) * (seed * 37 + 11) % 251) as u8;
        Rgb([v, v / 2, 255 - v])
    })
}
fn encode(img: &RgbImage, f: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, f).unwrap();
    out.into_inner()
}
fn jpg(seed: u32) -> Vec<u8> {
    encode(&picture(seed), ImageFormat::Jpeg)
}

/// A JPEG with a capture date and a location, the way a phone writes them.
fn phone_jpg(seed: u32, date: &str) -> Vec<u8> {
    let mut t: Vec<u8> = b"MM\0*\0\0\0\x08".to_vec();
    let entry = |tag: u16, kind: u16, n: u32, v: u32| {
        [
            &tag.to_be_bytes()[..],
            &kind.to_be_bytes(),
            &n.to_be_bytes(),
            &v.to_be_bytes(),
        ]
        .concat()
    };
    // Main directory at 8 (2 entries, 30 bytes), Exif at 38, its date at 56, GPS at 76.
    t.extend([0, 2]);
    t.extend(entry(0x8769, 4, 1, 38));
    t.extend(entry(0x8825, 4, 1, 76));
    t.extend([0; 4]);
    t.extend([0, 1]);
    t.extend(entry(0x9003, 2, 20, 56));
    t.extend([0; 4]);
    t.extend(format!("{date} 09:30:00\0").bytes());
    t.extend([0, 1]);
    t.extend(entry(0x0012, 2, 17, 94));
    t.extend([0; 4]);
    t.extend(b"SECRET-LOCATION!\0");
    let plain = jpg(seed);
    let mut out = plain[..2].to_vec();
    out.extend([0xFF, 0xE1]);
    out.extend(((t.len() + 8) as u16).to_be_bytes());
    out.extend(b"Exif\0\0");
    out.extend(t);
    out.extend(&plain[2..]);
    out
}

#[tokio::test]
async fn a_proof_from_sending_to_public_page() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let photo = jpg(1);
    let code = s.sent(&mem, d, &photo).await;

    // Until it is approved, nobody else can see it or its photo.
    s.get("", &format!("/proofs/{code}"))
        .await
        .fails(404, "not found");
    s.get("", &format!("/proofs/{code}/photo/full"))
        .await
        .fails(404, "not found");
    let stranger = s.account("Zed").await;
    s.get(&stranger, &format!("/proofs/{code}"))
        .await
        .fails(404, "not found");
    s.post(&stranger, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .fails(404, "not found");
    s.post(&mem, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .fails(404, "not found");

    let q = s.get(&org, "/review").await.ok();
    assert_eq!(q.as_array().unwrap().len(), 1);
    assert_eq!(s.get(&org, "/me").await.ok()["groups"][0]["waiting"], 1);
    s.post(&org, &format!("/proofs/{code}/approve"), json!({"amount": 4}))
        .await
        .fails(400, "why you changed");
    s.post(
        &org,
        &format!("/proofs/{code}/approve"),
        json!({"amount": 4, "note": "One is dead"}),
    )
    .await
    .ok();
    s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .fails(409, "already approved");

    // The code works however it is typed.
    let p = s.get("", &format!("/proofs/{}", code.to_lowercase())).await.ok();
    assert_eq!(
        (&p["amount"], &p["name"], &p["status"]),
        (&json!(4.0), &json!("Wei"), &json!("approved"))
    );
    // The member sees what was changed and why. Visitors don't.
    assert_eq!((&p["claimed"], &p["review_note"]), (&Value::Null, &json!("")));
    for seen in [
        s.get(&mem, &format!("/proofs/{code}")).await.ok(),
        s.get(&mem, "/my/proofs").await.ok()[0].clone(),
    ] {
        assert_eq!(
            (&seen["claimed"], &seen["review_note"]),
            (&json!(5.0), &json!("One is dead"))
        );
    }
    assert_eq!(p["photo_sha"], greenproof::util::sha256(&photo));
    let copy = s.get("", &format!("/proofs/{code}/photo/full")).await;
    assert_eq!(p["copy_sha"], greenproof::util::sha256(&copy.bytes));

    // The record agrees with the page and names nobody.
    let r = s.get("", "/record").await.ok();
    let body: Value = serde_json::from_str(r["entries"][0]["body"].as_str().unwrap()).unwrap();
    assert_eq!(body["ref"], p["ref"]);
    assert_eq!(body["photo"], p["photo_sha"]);
    assert_eq!(body["person"], record::person(p["salt"].as_str().unwrap(), "Wei"));
    assert!(!r.to_string().contains("Wei") && !r.to_string().contains(&code));

    let g = s.get("", "/groups/kelab-hijau").await.ok();
    assert_eq!(g["drives"][0]["total"], 4.0);
    assert_eq!(
        g["wall"],
        json!([]),
        "not on the group's page unless its owner agreed"
    );
    assert!(g.get("members").is_none() && g.get("join_code").is_none());
    s.call(
        &mem,
        "PATCH",
        &format!("/proofs/{code}"),
        json!({"is_public": true}),
    )
    .await
    .ok();
    assert_eq!(
        s.get("", "/groups/kelab-hijau").await.ok()["wall"][0]["name"],
        "Wei"
    );
}

#[tokio::test]
async fn organisers_cannot_check_their_own() {
    let s = Site::new();
    let (org, _, d) = s.club().await;
    let code = s.sent(&org, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .fails(403, "another organiser");
    s.post(&org, &format!("/proofs/{code}/reject"), json!({"note": "nope"}))
        .await
        .fails(403, "another organiser");
    assert_eq!(s.get(&org, "/me").await.ok()["groups"][0]["waiting"], 0);
}

#[tokio::test]
async fn rejecting_and_revoking() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let a = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{a}/reject"), json!({"note": ""}))
        .await
        .fails(400, "reason");
    s.post(&org, &format!("/proofs/{a}/reject"), json!({"note": "Too dark"}))
        .await
        .ok();
    assert_eq!(s.get(&mem, "/my/proofs").await.ok()[0]["review_note"], "Too dark");
    assert_eq!(s.get("", "/record").await.ok()["entries"], json!([]));

    // A rejected photo can be sent again, then approved, then revoked.
    let b = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{b}/approve"), json!({}))
        .await
        .ok();
    s.post(
        &org,
        &format!("/proofs/{b}/revoke"),
        json!({"note": "Wrong drive"}),
    )
    .await
    .ok();
    assert_eq!(s.get("", &format!("/proofs/{b}")).await.ok()["status"], "revoked");
    assert_eq!(s.get("", &format!("/drives/{d}")).await.ok()["total"], 0.0);
    let entries = record::all(&s.app.db()).unwrap();
    assert_eq!(entries.len(), 2);
    record::check(&entries).unwrap();
}

#[tokio::test]
async fn photos_are_cleaned_and_compared() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let photo = phone_jpg(3, "2025:03:09");
    assert!(photo.windows(6).any(|w| w == b"SECRET"));
    let code = s.sent(&mem, d, &photo).await;
    for size in ["full", "thumb"] {
        let copy = s.get(&mem, &format!("/proofs/{code}/photo/{size}")).await.bytes;
        assert!(copy.len() > 500);
        assert!(!copy.windows(6).any(|w| w == b"SECRET") && !copy.windows(4).any(|w| w == b"Exif"));
    }
    s.send(&mem, d, &[], &photo)
        .await
        .fails(409, "already sent this photo");

    // The same picture again from someone else: once as is, once resized and recompressed.
    let friend = s.account("Priya").await;
    let join = s.get(&org, "/groups/kelab-hijau").await.ok()["join_code"]
        .as_str()
        .unwrap()
        .to_string();
    s.post(&friend, &format!("/join/{join}"), json!({})).await.ok();
    s.sent(&friend, d, &photo).await;
    let small = image::imageops::resize(&picture(3), 400, 300, image::imageops::FilterType::Triangle);
    s.sent(&friend, d, &encode(&small, ImageFormat::Png)).await;
    s.sent(&friend, d, &jpg(4)).await;

    let q = s.get(&org, "/review").await.ok();
    let kinds = |i: usize| -> Vec<&str> {
        q[i]["look_at"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["kind"].as_str().unwrap())
            .collect()
    };
    assert_eq!(kinds(0), ["date", "same", "alike"]);
    assert_eq!(q[0]["taken_on"], "2025-03-09");
    assert_eq!(kinds(2), ["alike", "alike"]);
    assert!(kinds(3).is_empty(), "a different picture is left alone");
}

#[tokio::test]
async fn bad_proofs_are_explained() {
    let s = Site::new();
    let (_, mem, d) = s.club().await;
    let j = jpg(1);
    s.send(&mem, d, &[], b"").await.fails(400, "Add a photo");
    s.send(&mem, d, &[], b"<svg onload=alert(1)>")
        .await
        .fails(400, "could not be read");
    for n in [200, j.len() / 2] {
        s.send(&mem, d, &[], &j[..n])
            .await
            .fails(400, "Part of that photo is missing");
    }
    s.send(&mem, d, &[], &encode(&RgbImage::new(50, 50), ImageFormat::Png))
        .await
        .fails(400, "too small");
    s.send(&mem, d, &[], &vec![0; 21 << 20]).await.fails(413, "20 MB");
    s.send(&mem, d, &[("amount", "-3")], &j)
        .await
        .fails(400, "more than 0");
    s.send(&mem, d, &[("amount", "NaN")], &j)
        .await
        .fails(400, "more than 0");
    s.send(&mem, d, &[("done_on", "2024-12-31")], &j)
        .await
        .fails(400, "runs from");
    s.send(&mem, d, &[("done_on", "2999-01-01")], &j)
        .await
        .fails(400, "hasn't happened");
    s.send(&mem, 999, &[], &j).await.fails(404, "Drive not found");
    let stranger = s.account("Zed").await;
    s.send(&stranger, d, &[], &j).await.fails(403, "Join this group");
    s.send("", d, &[], &j).await.fails(401, "Sign in");
    assert_eq!(
        std::fs::read_dir(&s.app.photos).unwrap().count(),
        0,
        "nothing is left on disk"
    );
}

#[tokio::test]
async fn deleting_an_account_removes_the_person_and_keeps_the_record() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let a = s.sent(&mem, d, &jpg(1)).await;
    let b = s.sent(&mem, d, &jpg(2)).await;
    s.post(&org, &format!("/proofs/{a}/approve"), json!({}))
        .await
        .ok();
    s.post(&org, "/me/delete", json!({"password": PW}))
        .await
        .fails(409, "only organiser");
    s.post(&mem, "/me/delete", json!({"password": "wrong password"}))
        .await
        .fails(403, "not your current");
    s.post(&mem, "/me/delete", json!({"password": PW})).await.ok();

    assert!(s.get(&mem, "/me").await.ok().is_null());
    assert_eq!(std::fs::read_dir(&s.app.photos).unwrap().count(), 0);
    s.get(&org, &format!("/proofs/{b}")).await.fails(404, "not found");
    let p = s.get("", &format!("/proofs/{a}")).await.ok();
    assert_eq!(
        (&p["name"], &p["salt"], &p["has_photo"]),
        (&Value::Null, &Value::Null, &json!(false))
    );
    assert_eq!(s.get("", &format!("/drives/{d}")).await.ok()["total"], 5.0);
    record::check(&record::all(&s.app.db()).unwrap()).unwrap();
}

#[tokio::test]
async fn taking_one_proof_back() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let a = s.sent(&mem, d, &jpg(1)).await;
    let b = s.sent(&mem, d, &jpg(2)).await;
    s.post(&org, &format!("/proofs/{b}/approve"), json!({}))
        .await
        .ok();
    s.call(&org, "DELETE", &format!("/proofs/{a}"), Value::Null)
        .await
        .fails(404, "not found");
    for c in [&a, &b] {
        s.call(&mem, "DELETE", &format!("/proofs/{c}"), Value::Null)
            .await
            .ok();
        s.get("", &format!("/proofs/{c}/photo/full"))
            .await
            .fails(404, "not found");
    }
    s.get(&mem, &format!("/proofs/{a}")).await.fails(404, "not found");
    assert_eq!(s.get("", &format!("/proofs/{b}")).await.ok()["amount"], 5.0);
}

#[tokio::test]
async fn groups_stay_in_good_hands() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let g = s.get(&org, "/groups/kelab-hijau").await.ok();
    let id = |n: &str| {
        g["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == n)
            .unwrap()["id"]
            .to_string()
    };
    let path = |n: &str| format!("/groups/kelab-hijau/members/{}", id(n));

    for (m, p, b) in [
        (
            "PATCH",
            "/groups/kelab-hijau".to_string(),
            json!({"name": "Mine", "about": ""}),
        ),
        ("POST", "/groups/kelab-hijau/drives".into(), drive()),
        ("PATCH", format!("/drives/{d}"), drive()),
        ("POST", "/groups/kelab-hijau/join-code".into(), json!({})),
        ("GET", "/groups/kelab-hijau/export.csv".into(), json!({})),
        ("PATCH", path("Wei"), json!({"role": "organiser"})),
        ("DELETE", path("Nadia"), json!({})),
    ] {
        s.call(&mem, m, &p, b).await.fails(403, "Only organisers");
    }
    s.call(&org, "PATCH", &path("Nadia"), json!({"role": "member"}))
        .await
        .fails(409, "at least one organiser");
    s.post(&org, "/groups/kelab-hijau/leave", json!({}))
        .await
        .fails(409, "at least one organiser");
    s.call(&org, "PATCH", &path("Wei"), json!({"role": "organiser"}))
        .await
        .ok();
    s.post(&org, "/groups/kelab-hijau/leave", json!({})).await.ok();

    // The old invite stops working once it is replaced.
    let old = g["join_code"].as_str().unwrap();
    s.post(&mem, "/groups/kelab-hijau/join-code", json!({}))
        .await
        .ok();
    s.post(&org, &format!("/join/{old}"), json!({}))
        .await
        .fails(400, "no longer works");

    // What a drive counts is fixed once proofs are in.
    s.sent(&mem, d, &jpg(1)).await;
    let mut other = drive();
    other["unit"] = json!("kg");
    s.call(&mem, "PATCH", &format!("/drives/{d}"), other)
        .await
        .fails(409, "can't change");
    let csv = String::from_utf8(s.get(&mem, "/groups/kelab-hijau/export.csv").await.bytes).unwrap();
    assert!(csv.contains("\"Planting\",\"Wei\",5,\"trees\""), "{csv}");
}

#[tokio::test]
async fn signing_in_and_passwords() {
    let s = Site::new();
    let first = s.account("Wei").await;
    let try_in = |p: &'static str| s.post("", "/signin", json!({"email": " WEI@example.com", "password": p}));
    s.post(
        "",
        "/signup",
        json!({"name": "X", "email": "wei@example.com", "password": PW}),
    )
    .await
    .fails(409, "already an account");
    s.post(
        "",
        "/signup",
        json!({"name": "X", "email": "nope", "password": PW}),
    )
    .await
    .fails(400, "email");
    s.post(
        "",
        "/signup",
        json!({"name": "X", "email": "x@example.com", "password": "short"}),
    )
    .await
    .fails(400, "10 characters");

    let second = try_in(PW).await.cookie.unwrap();
    s.call(
        &second,
        "PATCH",
        "/me",
        json!({"password": "a brand new one", "current": "bad guess"}),
    )
    .await
    .fails(403, "current");
    s.call(
        &second,
        "PATCH",
        "/me",
        json!({"password": "a brand new one", "current": PW}),
    )
    .await
    .ok();
    assert!(
        s.get(&first, "/me").await.ok().is_null(),
        "other devices are signed out"
    );
    assert_eq!(s.get(&second, "/me").await.ok()["name"], "Wei");

    let t = greenproof::auth::make_reset(&s.app, "wei@example.com").unwrap();
    s.post("", "/reset", json!({"token": "guess", "password": PW}))
        .await
        .fails(400, "expired");
    let third = s
        .post("", "/reset", json!({"token": t, "password": PW}))
        .await
        .cookie
        .unwrap();
    s.post("", "/reset", json!({"token": t, "password": PW}))
        .await
        .fails(400, "expired");
    assert!(s.get(&second, "/me").await.ok().is_null());
    s.post(&third, "/signout", json!({})).await.ok();
    assert!(s.get(&third, "/me").await.ok().is_null());

    // Signing in properly never uses up the tries, only wrong passwords do.
    for _ in 0..12 {
        assert_eq!(try_in(PW).await.status, 200);
    }
    for _ in 0..10 {
        try_in("wrong password").await.fails(401, "do not match");
    }
    try_in(PW).await.fails(429, "Too many");
}

#[tokio::test]
async fn other_websites_cannot_act_for_you() {
    let s = Site::new();
    let who = s.account("Wei").await;
    for (k, v, want) in [
        ("sec-fetch-site", "cross-site", 403),
        ("sec-fetch-site", "same-site", 403),
        ("sec-fetch-site", "same-origin", 200),
        ("origin", "https://evil.example", 403),
        ("origin", "https://green.example", 200),
    ] {
        let r = s
            .raw(
                Request::post("/api/groups")
                    .header("cookie", &who)
                    .header("host", "green.example")
                    .header("content-type", "application/json")
                    .header(k, v)
                    .body(Body::from(r#"{"name":"Test","about":""}"#))
                    .unwrap(),
            )
            .await;
        assert_eq!(r.status.as_u16(), want, "{k}: {v}");
    }
}

#[tokio::test]
async fn the_record_cannot_be_edited_in_the_database() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let c = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{c}/approve"), json!({}))
        .await
        .ok();
    let db = s.app.db();
    assert!(db.execute("UPDATE record SET body = 'x'", []).is_err());
    assert!(db.execute("DELETE FROM record", []).is_err());
}

#[test]
fn sample_data_is_consistent() {
    let s = Site::new();
    greenproof::demo::fill(&s.app).unwrap();
    record::check(&record::all(&s.app.db()).unwrap()).unwrap();
    assert!(greenproof::demo::fill(&s.app).is_err(), "never added twice");
}

/// A small mail server that hands over each email it gets.
async fn mailbox() -> (Mail, tokio::sync::mpsc::UnboundedReceiver<String>) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let on = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mail = Mail::new(
        &format!("smtp://{}", on.local_addr().unwrap()),
        "GreenProof <hi@green.example>",
    )
    .unwrap();
    let (give, got) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let mut s = BufReader::new(on.accept().await.unwrap().0);
            let give = give.clone();
            tokio::spawn(async move {
                s.write_all(b"220 hi\r\n").await.unwrap();
                let (mut all, mut data) = (String::new(), false);
                loop {
                    let mut line = String::new();
                    if s.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    all += &line;
                    let say: &[u8] = match line.trim_end() {
                        "." if data => {
                            // Undo the line wrapping that emails use.
                            give.send(std::mem::take(&mut all).replace("=\r\n", "")).unwrap();
                            data = false;
                            b"250 ok\r\n"
                        }
                        _ if data => continue,
                        "DATA" => {
                            data = true;
                            b"354 go\r\n"
                        }
                        _ => b"250 ok\r\n",
                    };
                    if s.write_all(say).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    (mail, got)
}

#[tokio::test]
async fn forgotten_passwords_by_email() {
    let (mail, mut got) = mailbox().await;
    let s = Site::with(Settings {
        mail: Some(mail),
        ..Default::default()
    });
    s.account("Wei").await;
    // The answer never says whether there is an account.
    let unknown = s
        .post("", "/forgot", json!({"email": "nobody@example.com"}))
        .await
        .ok();
    assert_eq!(
        unknown,
        s.post("", "/forgot", json!({"email": "Wei@example.com"}))
            .await
            .ok()
    );
    let text = got.recv().await.unwrap();
    assert!(text.contains("RCPT TO:<wei@example.com>"), "{text}");
    let token = text.split("http://green.example/reset#").nth(1).unwrap()[..64].to_string();
    s.post("", "/reset", json!({"token": token, "password": "something new"}))
        .await
        .ok();
    s.post(
        "",
        "/signin",
        json!({"email": "wei@example.com", "password": "something new"}),
    )
    .await
    .ok();
    for _ in 0..2 {
        s.post("", "/forgot", json!({"email": "wei@example.com"}))
            .await
            .ok();
    }
    s.post("", "/forgot", json!({"email": "wei@example.com"}))
        .await
        .fails(429, "Too many");

    let plain = Site::new();
    plain
        .post("", "/forgot", json!({"email": "wei@example.com"}))
        .await
        .fails(400, "doesn't send email");
}

#[tokio::test]
async fn invite_only_sites() {
    let s = Site::with(Settings {
        invite_only: true,
        ..Default::default()
    });
    let (owner, new) = (
        s.account("Nadia").await,
        |invite: Value| json!({"name": "Wei", "email": "wei@example.com", "password": PW, "invite": invite}),
    );
    s.post(&owner, "/groups", json!({"name": "Kelab", "about": ""}))
        .await
        .ok();
    s.post("", "/signup", new(json!("")))
        .await
        .fails(403, "invite link");
    s.post("", "/signup", new(json!("WRONGCODE1")))
        .await
        .fails(403, "invite link");
    let code = s.get(&owner, "/groups/kelab").await.ok()["join_code"].clone();
    let wei = s.post("", "/signup", new(code)).await.cookie.unwrap();
    s.post(&wei, "/groups", json!({"name": "Mine", "about": ""}))
        .await
        .fails(403, "only organisers");
    s.post(&owner, "/groups", json!({"name": "Second", "about": ""}))
        .await
        .ok();
}

#[tokio::test]
async fn deleting_drives_and_groups() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let spare = s.post(&org, "/groups/kelab-hijau/drives", drive()).await.ok()["id"]
        .as_i64()
        .unwrap();
    s.sent(&mem, spare, &jpg(2)).await;
    let c = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{c}/approve"), json!({}))
        .await
        .ok();

    s.call(&mem, "DELETE", &format!("/drives/{spare}"), json!({}))
        .await
        .fails(403, "Only organisers");
    s.call(&org, "DELETE", &format!("/drives/{d}"), json!({}))
        .await
        .fails(409, "can't be deleted");
    s.call(&org, "DELETE", &format!("/drives/{spare}"), json!({}))
        .await
        .ok();
    assert_eq!(
        std::fs::read_dir(&s.app.photos).unwrap().count(),
        2,
        "only the approved photo is left"
    );

    let g = "/groups/kelab-hijau";
    s.call(&mem, "DELETE", g, json!({"name": "Kelab Hijau"}))
        .await
        .fails(403, "Only organisers");
    s.call(&org, "DELETE", g, json!({"name": "kelab"}))
        .await
        .fails(400, "exactly");
    s.call(&org, "DELETE", g, json!({"name": "Kelab Hijau"}))
        .await
        .ok();
    s.get(&org, g).await.fails(404, "not found");
    s.get("", &format!("/proofs/{c}")).await.fails(404, "not found");
    assert_eq!(std::fs::read_dir(&s.app.photos).unwrap().count(), 0);
    let kept = record::all(&s.app.db()).unwrap();
    assert_eq!(kept.len(), 1);
    record::check(&kept).unwrap();
}

#[tokio::test]
async fn a_backup_can_be_restored() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let gone = s.sent(&mem, d, &jpg(1)).await;
    let kept = s.sent(&mem, d, &jpg(2)).await;
    s.post(&org, &format!("/proofs/{kept}/approve"), json!({}))
        .await
        .ok();
    let to = tempfile::tempdir().unwrap();
    backup::run(&s.app, to.path()).unwrap();
    s.call(&mem, "DELETE", &format!("/proofs/{gone}"), json!({}))
        .await
        .ok();
    backup::run(&s.app, to.path()).unwrap();

    let photos = std::fs::read_dir(to.path().join("photos")).unwrap().count();
    assert_eq!(photos, 2, "photos people deleted leave the backup too");
    let app = App::open(to.path().into(), Settings::default()).unwrap();
    let restored = Site {
        web: web::router(app.clone()),
        app,
        _dir: to,
    };
    assert_eq!(
        restored.get("", &format!("/proofs/{kept}")).await.ok()["name"],
        "Wei"
    );
    assert_eq!(
        restored
            .get("", &format!("/proofs/{kept}/photo/full"))
            .await
            .status,
        200
    );
}

#[tokio::test]
async fn stays_quick_with_thousands_of_proofs() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let code = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .ok();
    {
        let mut db = s.app.db();
        let tx = db.transaction().unwrap();
        for i in 0..5000 {
            let c = format!("TEST{i:08}");
            let waiting = i >= 4900;
            tx.execute(
                "INSERT INTO proofs (code, drive_id, user_id, person_name, person_salt, amount, note, done_on, is_public,
                   photo_sha, copy_sha, look, status, sent_at, reviewed_at)
                 VALUES (?1, ?2, 2, 'Wei', 's', 1, '', '2025-06-01', 1, ?1, ?1, ?3, ?4, '2025-06-01T00:00:00Z', '2025-06-01T00:00:00Z')",
                rusqlite::params![c, d, &greenproof::util::sha256(c.as_bytes())[..16], if waiting { "pending" } else { "approved" }],
            )
            .unwrap();
            if !waiting {
                record::append(&tx, "approve", &c, json!({"amount": 1.0, "unit": "trees"})).unwrap();
            }
        }
        tx.commit().unwrap();
    }
    for path in [
        "/me",
        "/review",
        "/my/proofs",
        "/groups/kelab-hijau",
        &format!("/proofs/{code}"),
        &format!("/proofs/{code}/record"),
        "/record",
    ] {
        let t = std::time::Instant::now();
        let r = s.get(&org, path).await;
        assert_eq!(r.status, 200);
        println!("{path}: {:?}, {} KB", t.elapsed(), r.bytes.len() / 1024);
        assert!(t.elapsed().as_millis() < 1500, "{path} took {:?}", t.elapsed());
    }
    let near = s.get("", &format!("/proofs/{code}/record")).await.ok();
    assert_eq!(
        (near["entries"].as_array().unwrap().len(), &near["total"]),
        (201, &json!(4901))
    );
}

#[tokio::test]
async fn emails_about_proof_only_after_opting_in() {
    let (mail, mut got) = mailbox().await;
    let s = Site::with(Settings {
        mail: Some(mail),
        ..Default::default()
    });
    let (org, mem, d) = s.club().await;
    let code = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .ok();

    for who in [&org, &mem] {
        s.post(who, "/me/notify", json!({"on": true})).await.ok();
        assert_eq!(
            s.get(who, "/me").await.ok()["notify"],
            false,
            "not until the link is opened"
        );
        let text = got.recv().await.unwrap();
        assert!(
            text.contains("Turn on GreenProof emails"),
            "and nothing was sent before this: {text}"
        );
        let token = text.split("/confirm#").nth(1).unwrap()[..64].to_string();
        s.post("", "/confirm", json!({"token": token})).await.ok();
        s.post("", "/confirm", json!({"token": token}))
            .await
            .fails(400, "expired");
        assert_eq!(s.get(who, "/me").await.ok()["notify"], true);
    }

    // Organisers hear about the first of a pile, then nothing until it is cleared.
    let a = s.sent(&mem, d, &jpg(2)).await;
    let text = got.recv().await.unwrap();
    assert!(
        text.contains("nadia@example.com") && text.contains("/review"),
        "{text}"
    );
    let b = s.sent(&mem, d, &jpg(3)).await;
    s.post(
        &org,
        &format!("/proofs/{a}/approve"),
        json!({"amount": 3, "note": "Two fell over"}),
    )
    .await
    .ok();
    let text = got.recv().await.unwrap();
    assert!(
        text.contains("You sent 5") && text.contains("Two fell over"),
        "{text}"
    );
    assert!(
        text.contains("RCPT TO:<wei@example.com>") && text.contains(&format!("/p/{a}")),
        "{text}"
    );
    s.post(&org, &format!("/proofs/{b}/reject"), json!({"note": "Too dark"}))
        .await
        .ok();
    let text = got.recv().await.unwrap();
    assert!(
        text.contains("Too dark") && text.contains("5 trees for Planting"),
        "{text}"
    );

    s.post(&mem, "/me/notify", json!({"on": false})).await.ok();
    let c = s.sent(&mem, d, &jpg(4)).await;
    assert!(got.recv().await.unwrap().contains("Proof is waiting"));
    s.post(&org, &format!("/proofs/{c}/approve"), json!({}))
        .await
        .ok();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(got.try_recv().is_err(), "nothing after turning them off");
}

#[tokio::test]
async fn old_databases_are_upgraded() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("greenproof.db");
    let c = greenproof::db::open(&path).unwrap();
    c.execute_batch(
        "INSERT INTO users (name, email, password, created_at) VALUES ('Wei', 'w@example.com', 'x', 'y');
         DROP TABLE team; DROP INDEX proofs_by_key; ALTER TABLE proofs DROP COLUMN send_key; ALTER TABLE proofs DROP COLUMN next_code; ALTER TABLE proofs DROP COLUMN claimed; ALTER TABLE proofs DROP COLUMN before_sha; ALTER TABLE proofs DROP COLUMN before_copy; ALTER TABLE proofs DROP COLUMN before_look; DROP TABLE confirms; ALTER TABLE users DROP COLUMN notify; PRAGMA user_version = 1;",
    )
    .unwrap();
    drop(c);
    let c = greenproof::db::open(&path).unwrap();
    let kept: (String, bool) = c
        .query_row("SELECT name, notify FROM users", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(kept, ("Wei".into(), false));
}

#[tokio::test]
async fn a_photo_from_before_the_work() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let fields = || {
        b"--X\r\ncontent-disposition: form-data; name=\"amount\"\r\n\r\n5\r\n\
          --X\r\ncontent-disposition: form-data; name=\"done_on\"\r\n\r\n2025-06-01\r\n"
            .to_vec()
    };
    let (after, before) = (jpg(1), phone_jpg(2, "2025:06:01"));
    s.upload(&mem, d, fields(), &[("photo", &after), ("before", &after)])
        .await
        .fails(400, "same file");
    s.upload(
        &mem,
        d,
        fields(),
        &[("photo", &after), ("before", b"not a photo")],
    )
    .await
    .fails(400, "could not be read");
    s.upload(&mem, d, fields(), &[("before", &before)])
        .await
        .fails(400, "Add a photo");
    let big = vec![0; (20 << 20) + 1];
    s.upload(&mem, d, fields(), &[("photo", &after), ("before", &big)])
        .await
        .fails(413, "over 20 MB");

    let sent = s
        .upload(&mem, d, fields(), &[("photo", &after), ("before", &before)])
        .await
        .ok();
    let code = sent["code"].as_str().unwrap().to_string();
    let pic = format!("/proofs/{code}/photo/before");
    s.get("", &pic).await.fails(404, "not found");
    let q = s.get(&org, "/review").await.ok();
    assert_eq!(
        (&q[0]["has_before"], &q[0]["look_at"]),
        (&json!(true), &json!([]))
    );
    s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .ok();

    // Everyone gets the cleaned copy, and the record holds the hashes of both files.
    let shown = s.get("", &pic).await;
    assert_eq!(shown.status, 200);
    assert!(!shown.bytes.windows(15).any(|w| w == b"SECRET-LOCATION"));
    let p = s.get("", &format!("/proofs/{code}")).await.ok();
    let r = s.get("", &format!("/proofs/{code}/record")).await.ok();
    let facts: Value = serde_json::from_str(r["about"][0]["body"].as_str().unwrap()).unwrap();
    assert_eq!(facts["before"], json!(greenproof::util::sha256(&before)));
    assert_eq!(
        facts["before_copy"],
        json!(greenproof::util::sha256(&shown.bytes))
    );
    assert_eq!(
        (&p["before_sha"], &p["before_copy"]),
        (&facts["before"], &facts["before_copy"])
    );

    // Deleting the proof's photo deletes both.
    s.call(&mem, "DELETE", &format!("/proofs/{code}"), Value::Null)
        .await
        .ok();
    s.get("", &pic).await.fails(404, "not found");
    assert_eq!(std::fs::read_dir(&s.app.photos).unwrap().count(), 0);

    // Nearly the same picture twice doesn't show that anything changed.
    let again = encode(&picture(3), ImageFormat::Png);
    s.upload(&mem, d, fields(), &[("photo", &jpg(3)), ("before", &again)])
        .await
        .ok();
    let q = s.get(&org, "/review").await.ok();
    assert_eq!(q[0]["look_at"], json!([{ "kind": "unchanged" }]));
}

#[tokio::test]
async fn organisers_see_who_did_how_much() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let mut codes = Vec::new();
    for n in 1..=3 {
        let c = s.sent(&mem, d, &jpg(n)).await;
        s.post(&org, &format!("/proofs/{c}/approve"), json!({}))
            .await
            .ok();
        codes.push(c);
    }
    s.sent(&mem, d, &jpg(4)).await;
    let path = format!("/drives/{d}");
    assert_eq!(
        s.get(&org, &path).await.ok()["by_person"],
        json!([{ "name": "Wei", "amount": 15.0, "proofs": 3, "email": "wei@example.com" }])
    );
    for who in [mem.as_str(), ""] {
        assert_eq!(s.get(who, &path).await.ok()["by_person"], Value::Null);
    }
    // Taking a name off one proof takes that proof out of the person's line.
    s.call(&mem, "DELETE", &format!("/proofs/{}", codes[0]), Value::Null)
        .await
        .ok();
    assert_eq!(
        s.get(&org, &path).await.ok()["by_person"],
        json!([{ "name": "Wei", "amount": 10.0, "proofs": 2, "email": "wei@example.com" }, { "name": null, "amount": 5.0, "proofs": 1, "email": null }])
    );
}

#[tokio::test]
async fn a_whole_club_can_sign_up_from_one_network() {
    let s = Site::new();
    for n in 0..60 {
        s.account(&format!("person{n}")).await;
    }
}

#[tokio::test]
async fn a_team_shares_one_proof() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let g = s.get(&org, "/groups/kelab-hijau").await.ok();
    let join = format!("/join/{}", g["join_code"].as_str().unwrap());
    let (priya, hafiz) = (s.account("Priya").await, s.account("Hafiz").await);
    let code = s.sent(&mem, d, &jpg(1)).await;
    let (page, team) = (format!("/proofs/{code}"), format!("/proofs/{code}/team"));

    // Only members of the group can add themselves, and only themselves.
    s.post("", &team, json!({})).await.fails(401, "Sign in");
    s.post(&priya, &team, json!({}))
        .await
        .fails(403, "Join Kelab Hijau");
    s.get(&priya, &page).await.fails(404, "not found");
    for who in [&priya, &hafiz] {
        s.post(who, &join, json!({})).await.ok();
        assert_eq!(s.get(who, &team).await.ok()["on_it"], false);
        s.post(who, &team, json!({})).await.ok();
        s.post(who, &team, json!({})).await.ok();
    }
    s.post(&mem, &team, json!({})).await.fails(400, "already on it");
    let ids = |p: &Value| -> Vec<i64> {
        let list = p["team"].as_array().unwrap();
        list.iter().map(|t| t["id"].as_i64().unwrap()).collect()
    };
    let p = s.get(&priya, &page).await.ok();
    assert_eq!(p["team"].as_array().unwrap().len(), 2, "adding twice counts once");
    let (first, second) = (ids(&p)[0], ids(&p)[1]);

    // A teammate can't take off someone else, but the sender can until it's checked.
    s.call(&priya, "DELETE", &format!("{team}/{second}"), Value::Null)
        .await
        .fails(404, "not found");
    s.call(&mem, "DELETE", &format!("{team}/{second}"), Value::Null)
        .await
        .ok();
    s.post(&hafiz, &team, json!({})).await.ok();

    // An organiser who was there can't approve it.
    let g = s.get(&org, "/groups/kelab-hijau").await.ok();
    let priya_id = g["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Priya")
        .unwrap()["id"]
        .clone();
    s.call(
        &org,
        "PATCH",
        &format!("/groups/kelab-hijau/members/{priya_id}"),
        json!({"role": "organiser"}),
    )
    .await
    .ok();
    s.post(&priya, &format!("{page}/approve"), json!({}))
        .await
        .fails(403, "your own proof");
    assert_eq!(s.get(&priya, "/review").await.ok()[0]["yours"], true);
    assert_eq!(s.get(&priya, "/me").await.ok()["groups"][0]["waiting"], 0);
    let q = s.get(&org, "/review").await.ok();
    let named: Vec<_> = q[0]["team"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!((&q[0]["yours"], named), (&json!(false), vec!["Priya", "Hafiz"]));
    // Approving covers only the people who were on the organiser's screen.
    for seen in [
        json!({}),
        json!({ "team": [first] }),
        json!({ "team": [first, second] }),
    ] {
        s.post(&org, &format!("{page}/approve"), seen)
            .await
            .fails(409, "changed while you were looking");
    }
    s.post(&org, &format!("{page}/approve"), json!({ "team": ids(&q[0]) }))
        .await
        .ok();
    s.post(&org, &team, json!({}))
        .await
        .fails(409, "already been checked");

    // The record has a hash for each of them, that the page can be checked against.
    let p = s.get("", &page).await.ok();
    let r = s.get("", &format!("{page}/record")).await.ok();
    let facts: Value = serde_json::from_str(r["about"][0]["body"].as_str().unwrap()).unwrap();
    for i in 0..2 {
        let t = &p["team"][i];
        let hash = record::person(t["salt"].as_str().unwrap(), t["name"].as_str().unwrap());
        assert_eq!(facts["team"][i], json!(hash));
    }
    let mine = s.get(&hafiz, "/my/proofs").await.ok();
    assert_eq!(
        (
            &mine[0]["sender"],
            &mine[0]["sent_by"],
            &mine[0]["name"],
            &mine[0]["people"]
        ),
        (&json!(false), &json!("Wei"), &json!("Hafiz"), &json!(3))
    );

    // It counts once, for three people, in equal shares.
    let drive = s.get(&org, &format!("/drives/{d}")).await.ok();
    assert_eq!((&drive["total"], &drive["people"]), (&json!(5.0), &json!(3)));
    let shares = drive["by_person"].as_array().unwrap();
    assert_eq!(shares.len(), 3);
    assert!(
        shares
            .iter()
            .all(|x| (x["amount"].as_f64().unwrap() - 5.0 / 3.0).abs() < 1e-9)
    );
    let csv = s.get(&org, "/groups/kelab-hijau/export.csv").await.bytes;
    assert!(String::from_utf8(csv).unwrap().contains("\"Priya; Hafiz\""));

    // Now only they can take their own name off. The place stays, to match the record.
    s.call(&mem, "DELETE", &format!("{team}/{first}"), Value::Null)
        .await
        .fails(409, "Only they");
    s.call(&priya, "DELETE", &format!("{team}/{first}"), Value::Null)
        .await
        .ok();
    s.post(&hafiz, "/me/delete", json!({"password": PW})).await.ok();
    let p = s.get("", &page).await.ok();
    assert_eq!(p["team"].as_array().unwrap().len(), 2);
    assert!(
        p["team"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["name"].is_null() && t["salt"].is_null())
    );
    assert_eq!(s.get(&priya, "/my/proofs").await.ok(), json!([]));
}

#[tokio::test]
async fn sending_again_keeps_the_team() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let g = s.get(&org, "/groups/kelab-hijau").await.ok();
    let priya = s.account("Priya").await;
    s.post(
        &priya,
        &format!("/join/{}", g["join_code"].as_str().unwrap()),
        json!({}),
    )
    .await
    .ok();
    let old = s.sent(&mem, d, &jpg(1)).await;
    s.post(&priya, &format!("/proofs/{old}/team"), json!({}))
        .await
        .ok();
    s.post(
        &org,
        &format!("/proofs/{old}/reject"),
        json!({"note": "Too dark"}),
    )
    .await
    .ok();

    let team = |p: Value| p["team"].as_array().unwrap().len();
    let new = s.send(&mem, d, &[("again", &old)], &jpg(2)).await.ok();
    let new = new["code"].as_str().unwrap();
    assert_eq!(team(s.get(&mem, &format!("/proofs/{new}")).await.ok()), 1);
    // Someone else's proof is no source of names.
    let other = s.send(&org, d, &[("again", &old)], &jpg(3)).await.ok();
    assert_eq!(
        team(
            s.get(&org, &format!("/proofs/{}", other["code"].as_str().unwrap()))
                .await
                .ok()
        ),
        0
    );
}

#[tokio::test]
async fn shared_links_have_a_preview() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let code = s.sent(&mem, d, &jpg(1)).await;
    let html = |path: &str| greenproof::preview::tags(&s.app, path).unwrap_or_default();
    // Waiting proof gives nothing away, and neither does a wrong link.
    for path in [
        format!("p/{code}"),
        format!("p/{code}/team"),
        "p/nothing".into(),
        "d/x".into(),
        String::new(),
    ] {
        assert!(!html(&path).contains("og:title"), "{path}");
    }
    s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .ok();
    let page = html(&format!("p/{code}"));
    assert!(page.contains(r#"og:title" content="5 trees by Wei""#), "{page}");
    assert!(page.contains(&format!("http://green.example/api/proofs/{code}/photo/thumb")));
    assert!(html(&format!("d/{d}")).contains("5 trees so far, with Kelab Hijau"));

    s.call(
        &org,
        "PATCH",
        "/groups/kelab-hijau",
        json!({"name": "\"><script>x</script>", "about": ""}),
    )
    .await
    .ok();
    let page = html("g/kelab-hijau");
    assert!(
        page.contains("&quot;&gt;&lt;script&gt;") && !page.contains("<script>x"),
        "{page}"
    );

    s.call(&mem, "DELETE", &format!("/proofs/{code}"), Value::Null)
        .await
        .ok();
    let page = html(&format!("p/{code}"));
    assert!(!page.contains("Wei") && !page.contains("og:image"));
}

/// Everything below was found by people trying the site in different roles.
#[tokio::test]
async fn a_rejected_proof_is_replaced_once() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let g = s.get(&org, "/groups/kelab-hijau").await.ok();
    let join = format!("/join/{}", g["join_code"].as_str().unwrap());
    let (priya, gone) = (s.account("Priya").await, s.account("Gone").await);
    let old = s.sent(&mem, d, &jpg(1)).await;
    for who in [&priya, &gone] {
        s.post(who, &join, json!({})).await.ok();
        s.post(who, &format!("/proofs/{old}/team"), json!({})).await.ok();
    }
    let salt = s.get(&mem, &format!("/proofs/{old}")).await.ok()["team"][0]["salt"].clone();
    s.post(
        &org,
        &format!("/proofs/{old}/reject"),
        json!({"note": "Too dark"}),
    )
    .await
    .ok();
    s.post(&gone, "/groups/kelab-hijau/leave", json!({})).await.ok();

    let new = s.send(&mem, d, &[("again", &old)], &jpg(2)).await.ok()["code"].clone();
    let p = s
        .get(&mem, &format!("/proofs/{}", new.as_str().unwrap()))
        .await
        .ok();
    assert_eq!(
        p["team"].as_array().unwrap().len(),
        1,
        "someone who left stays off"
    );
    assert_eq!(p["team"][0]["name"], "Priya");
    assert_ne!(
        p["team"][0]["salt"], salt,
        "one page never gives away a name on another"
    );
    s.send(&mem, d, &[("again", &old)], &jpg(3))
        .await
        .fails(409, "already sent this proof again");
    let mine = s.get(&mem, "/my/proofs").await.ok();
    assert_eq!(mine[1]["next"], new);
    // If the replacement is deleted, it can be replaced again.
    s.call(
        &mem,
        "DELETE",
        &format!("/proofs/{}", new.as_str().unwrap()),
        Value::Null,
    )
    .await
    .ok();
    s.send(&mem, d, &[("again", &old)], &jpg(3)).await.ok();
}

#[tokio::test]
async fn sending_twice_with_one_key_saves_once() {
    let s = Site::new();
    let (_, mem, d) = s.club().await;
    let key = [("key", "0123456789abcdef")];
    let first = s.send(&mem, d, &key, &jpg(1)).await.ok();
    assert_eq!(s.send(&mem, d, &key, &jpg(1)).await.ok(), first);
    assert_eq!(s.get(&mem, "/my/proofs").await.ok().as_array().unwrap().len(), 1);
    // The same photo with something else typed is refused out loud, not dropped.
    s.send(
        &mem,
        d,
        &[("key", "another-key-00000"), ("amount", "30")],
        &jpg(1),
    )
    .await
    .fails(409, "already sent this photo");
}

#[tokio::test]
async fn a_photo_cannot_be_used_twice_unnoticed() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let other = s.account("Priya").await;
    let g = s.get(&org, "/groups/kelab-hijau").await.ok();
    s.post(
        &other,
        &format!("/join/{}", g["join_code"].as_str().unwrap()),
        json!({}),
    )
    .await
    .ok();
    let approve = async |code: &str| {
        s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
            .await
            .ok()
    };
    let first = |q: &Value| q[0]["look_at"][0]["kind"].clone();

    // After its owner deleted it.
    let a = s.sent(&mem, d, &jpg(1)).await;
    approve(&a).await;
    s.call(&mem, "DELETE", &format!("/proofs/{a}"), Value::Null)
        .await
        .ok();
    let b = s.sent(&other, d, &jpg(1)).await;
    assert_eq!(first(&s.get(&org, "/review").await.ok()), "same");
    s.post(&org, &format!("/proofs/{b}/reject"), json!({"note": "Not yours"}))
        .await
        .ok();

    // After its approval was withdrawn.
    let a = s.sent(&mem, d, &jpg(2)).await;
    approve(&a).await;
    s.post(&org, &format!("/proofs/{a}/revoke"), json!({"note": "Not real"}))
        .await
        .ok();
    s.sent(&mem, d, &jpg(2)).await;
    assert_eq!(first(&s.get(&org, "/review").await.ok()), "same");
}

#[tokio::test]
async fn deleting_a_proof_that_was_just_approved_asks_again() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let code = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .ok();
    let path = |seen: &str| format!("/proofs/{code}?seen={seen}");
    s.call(&mem, "DELETE", &path("pending"), Value::Null)
        .await
        .fails(409, "while you had it open");
    assert_eq!(s.get("", &format!("/proofs/{code}")).await.ok()["name"], "Wei");
    s.call(&mem, "DELETE", &path("approved"), Value::Null).await.ok();
}

#[tokio::test]
async fn organisers_can_find_everything_they_checked() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let (a, b) = (s.sent(&mem, d, &jpg(1)).await, s.sent(&mem, d, &jpg(2)).await);
    s.post(&org, &format!("/proofs/{a}/reject"), json!({"note": "Too dark"}))
        .await
        .ok();
    let page = format!("/drives/{d}");
    assert_eq!(s.get(&org, &page).await.ok()["can_delete"], true);
    s.post(
        &org,
        &format!("/proofs/{b}/approve"),
        json!({"amount": 4, "note": "I count 4"}),
    )
    .await
    .ok();
    let p = s.get(&org, &page).await.ok();
    assert_eq!(
        (p["checked"].as_array().unwrap().len(), &p["can_delete"]),
        (2, &json!(false))
    );
    assert!(s.get(&mem, &page).await.ok()["checked"].is_null());

    // What was first claimed stays private after a withdrawal too.
    s.post(&org, &format!("/proofs/{b}/revoke"), json!({"note": "Not real"}))
        .await
        .ok();
    let p = s.get("", &format!("/proofs/{b}")).await.ok();
    assert_eq!(
        (&p["claimed"], &p["review_note"]),
        (&Value::Null, &json!("Not real"))
    );
}

#[tokio::test]
async fn taking_down_a_proof_from_the_command_line() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let (a, b) = (s.sent(&mem, d, &jpg(1)).await, s.sent(&mem, d, &jpg(2)).await);
    s.post(&org, &format!("/proofs/{a}/approve"), json!({}))
        .await
        .ok();
    for code in [&a, &b] {
        greenproof::proofs::take_down(&s.app, code).unwrap();
    }
    assert!(s.get("", &format!("/proofs/{a}")).await.ok()["name"].is_null());
    assert_eq!(
        s.get(&org, "/review").await.ok(),
        json!([]),
        "nothing is left to approve"
    );
}

#[tokio::test]
async fn deleted_people_leave_the_database_file() {
    let s = Site::new();
    let (org, _, _) = s.club().await;
    let who = s.account("Zebediah").await;
    let g = s.get(&org, "/groups/kelab-hijau").await.ok();
    s.post(
        &who,
        &format!("/join/{}", g["join_code"].as_str().unwrap()),
        json!({}),
    )
    .await
    .ok();
    s.post(&who, "/me/delete", json!({"password": PW})).await.ok();
    for f in ["greenproof.db", "greenproof.db-wal"] {
        let raw = std::fs::read(s._dir.path().join(f)).unwrap();
        assert!(
            !raw.windows(8).any(|w| w.eq_ignore_ascii_case(b"zebediah")),
            "{f}"
        );
    }
}

#[tokio::test]
async fn nobody_is_left_in_charge_of_nothing() {
    let s = Site::new();
    let who = s.account("Solo").await;
    for name in ["Empty", "Kept"] {
        s.post(&who, "/groups", json!({"name": name, "about": ""}))
            .await
            .ok();
    }
    let d = s.post(&who, "/groups/kept/drives", drive()).await.ok()["id"]
        .as_i64()
        .unwrap();
    let kept = s.get(&who, "/groups/kept").await.ok();
    let join = format!("/join/{}", kept["join_code"].as_str().unwrap());
    let other = s.account("Other").await;
    s.post(&other, &join, json!({})).await.ok();
    let code = s.sent(&other, d, &jpg(1)).await;
    s.post(&who, &format!("/proofs/{code}/approve"), json!({}))
        .await
        .ok();
    s.post(&other, "/groups/kept/leave", json!({})).await.ok();
    s.post(&who, "/me/delete", json!({"password": PW})).await.ok();
    s.get("", "/groups/empty").await.fails(404, "not found");
    s.get("", "/groups/kept").await.ok();
    s.get("", &join).await.fails(400, "no longer works");
}

#[tokio::test]
async fn the_last_organiser_who_can_check_stays_off_the_team() {
    let s = Site::new();
    let (org, mem, d) = s.club().await;
    let code = s.sent(&mem, d, &jpg(1)).await;
    s.post(&org, &format!("/proofs/{code}/team"), json!({}))
        .await
        .fails(409, "only organiser left");
}

#[tokio::test]
async fn odd_requests_get_plain_answers() {
    let s = Site::new();
    for email in ["a<b@c.com>", "a,b@c.com", "\"x\"<b@c.com>", "a@b@c.com"] {
        s.post(
            "",
            "/signup",
            json!({"name": "X", "email": email, "password": PW}),
        )
        .await
        .fails(400, "email address");
    }
    let r = s.get("", "/drives/abc").await;
    assert_eq!((r.status.as_u16(), r.json()["error"].is_string()), (400, true));

    // Wrong passwords from one IPv6 network count together.
    s.account("Wei").await;
    for n in 0..11 {
        let r = s
            .raw(
                Request::post("/api/signin")
                    .header("content-type", "application/json")
                    .header("x-forwarded-for", format!("2001:db8:1:2::{n}"))
                    .body(Body::from(
                        json!({"email": "wei@example.com", "password": "wrong password"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await;
        assert_eq!(r.status, if n < 10 { 401 } else { 429 }, "{n}");
    }

    let first = Site::with(Settings {
        invite_only: true,
        ..Default::default()
    });
    let up = |n: u8| {
        let body = json!({"name": "X", "email": format!("x{n}@example.com"), "password": PW});
        first.post("", "/signup", body)
    };
    let got = tokio::join!(up(1), up(2), up(3), up(4));
    let ok = [got.0, got.1, got.2, got.3]
        .iter()
        .filter(|r| r.status == 200)
        .count();
    assert_eq!(ok, 1, "only the first account needs no invite");
}
