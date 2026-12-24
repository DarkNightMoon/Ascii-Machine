mod common;
use glyph_assets::*;

fn store(tag: &str) -> AssetStore {
    let dir = common::temp_dir(tag);
    AssetStore::open(&dir).unwrap()
}

#[test]
fn import_dedupe_metadata_and_remove() {
    let s = store("assets-import");
    let png = common::sample_png(40, 20);
    let a = s
        .import_bytes(
            "one.png",
            AssetKind::Image,
            &png,
            100,
            serde_json::json!({}),
        )
        .unwrap();
    let b = s
        .import_bytes(
            "copy.png",
            AssetKind::Image,
            &png,
            200,
            serde_json::json!({}),
        )
        .unwrap();
    assert_eq!(a.id, b.id, "same bytes dedupe by hash");
    assert_eq!((a.width, a.height), (40, 20));
    assert_eq!(a.bytes, png.len() as u64);
    assert!(std::path::Path::new(&a.path).exists());
    assert!(s.remove(a.id).unwrap());
    assert!(!std::path::Path::new(&a.path).exists());
    assert!(!s.remove(a.id).unwrap());
}

#[test]
fn favorites_recents_collections_tags_and_search() {
    let s = store("assets-query");
    let a = s
        .import_bytes(
            "sunset.png",
            AssetKind::Image,
            &common::sample_png(16, 16),
            100,
            serde_json::json!({}),
        )
        .unwrap();
    let b = s
        .import_bytes(
            "moon.png",
            AssetKind::Image,
            &common::sample_png(24, 24),
            200,
            serde_json::json!({}),
        )
        .unwrap();
    let c = s
        .import_bytes(
            "clip.mp4",
            AssetKind::Video,
            b"fakevideo",
            300,
            serde_json::json!({"width": 640, "height": 360}),
        )
        .unwrap();
    assert_ne!(a.id, b.id);
    assert_ne!(b.id, c.id);
    s.set_favorite(a.id, true).unwrap();
    s.set_rating(b.id, 4).unwrap();
    s.set_tags(a.id, &["warm".into(), "film".into()]).unwrap();
    s.touch(b.id, 500).unwrap();
    s.touch(a.id, 400).unwrap();
    assert_eq!(
        s.query(&Filter {
            favorite_only: true,
            ..Default::default()
        })
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        s.query(&Filter {
            kind: Some(AssetKind::Video),
            ..Default::default()
        })
        .unwrap()[0]
            .name,
        "clip.mp4"
    );
    assert_eq!(
        s.query(&Filter {
            query: "sun".into(),
            ..Default::default()
        })
        .unwrap()[0]
            .id,
        a.id
    );
    assert_eq!(
        s.query(&Filter {
            tag: Some("warm".into()),
            ..Default::default()
        })
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        s.query(&Filter {
            min_rating: 3,
            ..Default::default()
        })
        .unwrap()[0]
            .id,
        b.id
    );
    assert_eq!(
        s.recents(1).unwrap()[0].id,
        b.id,
        "most recently used first"
    );
    let names: Vec<String> = s
        .query(&Filter {
            sort: Some(Sort::Name),
            ..Default::default()
        })
        .unwrap()
        .into_iter()
        .map(|x| x.name)
        .collect();
    assert_eq!(names, vec!["clip.mp4", "moon.png", "sunset.png"]);
    let cid = s.create_collection("Favourites", 400).unwrap();
    assert!(s.create_collection("Favourites", 400).is_err());
    s.add_to_collection(cid, a.id).unwrap();
    s.add_to_collection(cid, b.id).unwrap();
    s.add_to_collection(cid, a.id).unwrap();
    assert_eq!(s.collections().unwrap()[0].count, 2);
    assert_eq!(
        s.query(&Filter {
            collection: Some(cid),
            ..Default::default()
        })
        .unwrap()
        .len(),
        2
    );
    s.remove_from_collection(cid, a.id).unwrap();
    assert_eq!(s.collections().unwrap()[0].count, 1);
    assert_eq!(s.tags().unwrap().len(), 2);
    s.rename(b.id, "moonlight").unwrap();
    assert_eq!(s.get(b.id).unwrap().unwrap().name, "moonlight");
    s.set_rating(b.id, 9).unwrap();
    assert_eq!(s.get(b.id).unwrap().unwrap().rating, 5);
    assert!(s.delete_collection(cid).unwrap());
}

#[test]
fn thumbnails_stats_backup_and_prune() {
    let s = store("assets-misc");
    let png = common::sample_png(800, 400);
    let a = s
        .import_bytes(
            "wide.png",
            AssetKind::Image,
            &png,
            100,
            serde_json::json!({}),
        )
        .unwrap();
    let thumb = s
        .save_thumbnail(&a.hash, &common::sample_bitmap(800, 400))
        .unwrap();
    let t = glyph_media::decode_image_file(std::path::Path::new(&thumb)).unwrap();
    assert!(t.bitmap.width <= THUMB_MAX && t.bitmap.height <= THUMB_MAX);
    assert!(s.get(a.id).unwrap().unwrap().thumb.is_some());
    let stats = s.stats().unwrap();
    assert_eq!(stats["assets"], 1);
    let b = s
        .import_bytes(
            "old.png",
            AssetKind::Image,
            &common::sample_png(8, 8),
            100,
            serde_json::json!({}),
        )
        .unwrap();
    s.set_favorite(a.id, true).unwrap();
    assert_eq!(s.prune(10_000_000, 1000).unwrap(), 1);
    assert!(s.get(b.id).unwrap().is_none());
    assert!(s.get(a.id).unwrap().is_some());
    let backup = s.root.join("backup.db");
    s.backup(&backup).unwrap();
    assert!(backup.exists());
}
