// Copyright (C) 2026 Dylan Jones
// SPDX-License-Identifier: GPL-3.0-only

//! Track lookup tolerates both stored separator conventions without rewriting rows.

use diesel::prelude::*;
use rbox_core::PathExt;
use rbox_db::{Model, ModelInsert};
use rbox_masterdb::schema::djmdContent;
use rbox_masterdb::{AgentRegistry, DjmdContent, MasterDb, NewDjmdContent};
use rbox_testing::data::{create_temp_dir, setup_master_db_path};

#[rstest::rstest]
#[case(6)]
#[case(7)]
fn looks_up_both_stored_path_formats(#[case] version: usize) -> anyhow::Result<()> {
    let fixture = setup_master_db_path(version);
    let db = MasterDb::new(fixture.path())?;
    let mut conn = db.pool.get()?;
    let row = DjmdContent::all(&mut conn)?.remove(0);

    for unix in [
        "C:/Music/日本語_100%.mp3",
        "/Music/Artist/track.mp3",
        "//server/share/Music/track.mp3",
        "relative/./album/../track.mp3",
    ] {
        let windows = unix.replace('/', "\\");
        let mixed_input = unix.replacen('/', "\\", 1);
        for stored in [unix, windows.as_str()] {
            // Simulate another tool writing directly to a temporary database copy.
            diesel::update(djmdContent::table.find(&row.id))
                .set(djmdContent::folder_path.eq(stored))
                .execute(&mut conn)?;
            for input in [unix, windows.as_str(), mixed_input.as_str()] {
                let found = DjmdContent::find_by_path(&mut conn, input)?.unwrap();
                assert_eq!(found.id, row.id);
                assert_eq!(found.folder_path.as_deref(), Some(stored));
                assert!(DjmdContent::path_exists(&mut conn, input)?);
                assert_eq!(db.get_content_by_path(input)?.unwrap().id, row.id);
                assert_eq!(
                    DjmdContent::find_by_path_with_relations(&mut conn, input)?
                        .unwrap()
                        .content
                        .id,
                    row.id
                );
                assert_eq!(
                    db.get_track_by_path(input)?.unwrap().id.as_ref(),
                    Some(&row.id)
                );
            }
            if unix.contains('%') {
                let different = unix.replace('_', "X").replace('%', "Y");
                assert!(DjmdContent::find_by_path(&mut conn, &different)?.is_none());
                assert!(!DjmdContent::path_exists(&mut conn, &different)?);
            }
            assert_eq!(
                DjmdContent::find(&mut conn, &row.id)?
                    .unwrap()
                    .folder_path
                    .as_deref(),
                Some(stored)
            );
        }
    }
    // Stored paths are not normalized; missing paths still return None/false.
    for missing in ["relative/track.mp3", r"C:\missing\track.mp3"] {
        assert!(DjmdContent::find_by_path(&mut conn, missing)?.is_none());
        assert!(!DjmdContent::path_exists(&mut conn, missing)?);
        assert!(db.get_content_by_path(missing)?.is_none());
        assert!(db.get_track_by_path(missing)?.is_none());
    }
    Ok(())
}

#[rstest::rstest]
#[case(6)]
#[case(7)]
fn looks_up_unnormalized_input(#[case] version: usize) -> anyhow::Result<()> {
    let fixture = setup_master_db_path(version);
    let db = MasterDb::new(fixture.path())?;
    let mut conn = db.pool.get()?;
    let mut rows = DjmdContent::all(&mut conn)?;
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let clean = "/Users/dj/Music/track.mp3";
    diesel::update(djmdContent::table.find(&rows[0].id))
        .set(djmdContent::folder_path.eq(clean))
        .execute(&mut conn)?;

    for input in [
        "//Users/dj/Music/track.mp3",
        "/Users/dj//Music/track.mp3",
        "/Users/dj/./x/../Music/track.mp3",
        r"\\Users\dj\Music\track.mp3",
    ] {
        assert_eq!(
            DjmdContent::find_by_path(&mut conn, input)?.unwrap().id,
            rows[0].id
        );
        assert!(DjmdContent::path_exists(&mut conn, input)?);
    }

    // Exact stored match wins.
    let doubled = "//Users/dj/Music/track.mp3";
    diesel::update(djmdContent::table.find(&rows[1].id))
        .set(djmdContent::folder_path.eq(doubled))
        .execute(&mut conn)?;
    assert_eq!(
        DjmdContent::find_by_path(&mut conn, doubled)?.unwrap().id,
        rows[1].id
    );
    assert_eq!(
        DjmdContent::find_by_path(&mut conn, clean)?.unwrap().id,
        rows[0].id
    );
    Ok(())
}

#[rstest::rstest]
#[case(6)]
#[case(7)]
fn prefers_unix_when_both_forms_exist(#[case] version: usize) -> anyhow::Result<()> {
    let fixture = setup_master_db_path(version);
    let db = MasterDb::new(fixture.path())?;
    let mut conn = db.pool.get()?;
    let mut rows = DjmdContent::all(&mut conn)?;
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let unix = "C:/lookup-duplicates/track.mp3";
    let windows = unix.replace('/', "\\");
    for (row, path) in [(&rows[0], windows.as_str()), (&rows[1], unix)] {
        diesel::update(djmdContent::table.find(&row.id))
            .set(djmdContent::folder_path.eq(path))
            .execute(&mut conn)?;
    }
    for input in [unix, windows.as_str()] {
        assert_eq!(
            DjmdContent::find_by_path(&mut conn, input)?.unwrap().id,
            rows[1].id
        );
        assert_eq!(
            db.get_track_by_path(input)?.unwrap().id.as_ref(),
            Some(&rows[1].id)
        );
    }
    // If the preferred form itself is duplicated, choose the lowest ID.
    diesel::update(djmdContent::table.find(&rows[0].id))
        .set(djmdContent::folder_path.eq(unix))
        .execute(&mut conn)?;
    assert_eq!(
        DjmdContent::find_by_path(&mut conn, unix)?.unwrap().id,
        rows[0].id
    );
    Ok(())
}

#[rstest::rstest]
#[case(6)]
#[case(7)]
fn import_rejects_existing_windows_path_without_changing_rows(
    #[case] version: usize,
) -> anyhow::Result<()> {
    let fixture = setup_master_db_path(version);
    let db = MasterDb::new(fixture.path())?;
    let mut conn = db.pool.get()?;
    let files = create_temp_dir();
    let audio = files.path().join("existing.mp3");
    std::fs::write(&audio, b"fixture")?;
    let unix = audio.normalize_unix_string().unwrap();
    let windows = unix.replace('/', "\\");
    let rows = DjmdContent::all(&mut conn)?;
    diesel::update(djmdContent::table.find(&rows[0].id))
        .set(djmdContent::folder_path.eq(&windows))
        .execute(&mut conn)?;
    let usn = AgentRegistry::local_usn(&mut conn)?;
    let error = NewDjmdContent::new(&unix).insert(&mut conn).unwrap_err();
    assert!(error.to_string().contains("Path is not unique"));
    assert_eq!(AgentRegistry::local_usn(&mut conn)?, usn);
    assert_eq!(DjmdContent::all(&mut conn)?.len(), rows.len());
    assert_eq!(
        DjmdContent::find(&mut conn, &rows[0].id)?
            .unwrap()
            .folder_path,
        Some(windows)
    );
    Ok(())
}
