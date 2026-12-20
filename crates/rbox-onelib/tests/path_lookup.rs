// Copyright (C) 2026 Dylan Jones
// SPDX-License-Identifier: GPL-3.0-only

//! Track lookup tolerates both stored separator conventions without rewriting rows.

use diesel::prelude::*;
use rbox_db::{ConnectionOptions, Model};
use rbox_onelib::schema::content;
use rbox_onelib::{establish_connection, Content, OneLibrary};
use rbox_testing::data::setup_one_library_path;

#[test]
fn looks_up_both_stored_path_formats() -> anyhow::Result<()> {
    let fixture = setup_one_library_path();
    let db = OneLibrary::from_path(fixture.path())?;
    let mut conn = establish_connection(fixture.path(), &ConnectionOptions::default())?;
    let row = Content::all(&mut conn)?.remove(0);
    for unix in [
        "/Contents/日本語_100%.mp3",
        "C:/Music/Artist/track.mp3",
        "//server/share/Music/track.mp3",
        "relative/./album/../track.mp3",
    ] {
        let windows = unix.replace('/', "\\");
        let mixed_input = unix.replacen('/', "\\", 1);
        for stored in [unix, windows.as_str()] {
            // Simulate another tool writing directly to a temporary database copy.
            diesel::update(content::table.find(row.id))
                .set(content::path.eq(stored))
                .execute(&mut conn)?;
            for input in [unix, windows.as_str(), mixed_input.as_str()] {
                let found = Content::find_by_path(&mut conn, input)?.unwrap();
                assert_eq!(found.id, row.id);
                assert_eq!(found.path, stored);
                assert!(Content::path_exists(&mut conn, input)?);
                assert_eq!(
                    db.get_track_by_path(input)?.unwrap().id,
                    Some(row.id.to_string())
                );
            }
            if unix.contains('%') {
                let different = unix.replace('_', "X").replace('%', "Y");
                assert!(Content::find_by_path(&mut conn, &different)?.is_none());
                assert!(!Content::path_exists(&mut conn, &different)?);
            }
            assert_eq!(Content::find(&mut conn, &row.id)?.unwrap().path, stored);
        }
    }
    for missing in ["relative/track.mp3", r"\missing\track.mp3"] {
        assert!(Content::find_by_path(&mut conn, missing)?.is_none());
        assert!(!Content::path_exists(&mut conn, missing)?);
        assert!(db.get_track_by_path(missing)?.is_none());
    }
    Ok(())
}

#[test]
fn looks_up_unnormalized_input() -> anyhow::Result<()> {
    let fixture = setup_one_library_path();
    let mut conn = establish_connection(fixture.path(), &ConnectionOptions::default())?;
    let mut rows = Content::all(&mut conn)?;
    rows.sort_by_key(|row| row.id);
    let clean = "/Contents/Artist/track.mp3";
    diesel::update(content::table.find(rows[0].id))
        .set(content::path.eq(clean))
        .execute(&mut conn)?;

    for input in [
        "//Contents/Artist/track.mp3",
        "/Contents//Artist/track.mp3",
        "/Contents/./x/../Artist/track.mp3",
    ] {
        assert_eq!(
            Content::find_by_path(&mut conn, input)?.unwrap().id,
            rows[0].id
        );
        assert!(Content::path_exists(&mut conn, input)?);
    }

    // Exact stored match wins.
    let doubled = "//Contents/Artist/track.mp3";
    diesel::update(content::table.find(rows[1].id))
        .set(content::path.eq(doubled))
        .execute(&mut conn)?;
    assert_eq!(
        Content::find_by_path(&mut conn, doubled)?.unwrap().id,
        rows[1].id
    );
    assert_eq!(
        Content::find_by_path(&mut conn, clean)?.unwrap().id,
        rows[0].id
    );
    Ok(())
}

#[test]
fn prefers_unix_when_both_forms_exist() -> anyhow::Result<()> {
    let fixture = setup_one_library_path();
    let db = OneLibrary::from_path(fixture.path())?;
    let mut conn = establish_connection(fixture.path(), &ConnectionOptions::default())?;
    let mut rows = Content::all(&mut conn)?;
    rows.sort_by_key(|row| row.id);
    let unix = "/Contents/lookup-duplicates/track.mp3";
    let windows = unix.replace('/', "\\");
    for (row, path) in [(&rows[0], windows.as_str()), (&rows[1], unix)] {
        diesel::update(content::table.find(row.id))
            .set(content::path.eq(path))
            .execute(&mut conn)?;
    }
    for input in [unix, windows.as_str()] {
        assert_eq!(
            Content::find_by_path(&mut conn, input)?.unwrap().id,
            rows[1].id
        );
        assert_eq!(
            db.get_track_by_path(input)?.unwrap().id,
            Some(rows[1].id.to_string())
        );
    }
    // If the preferred form itself is duplicated, choose the lowest ID.
    diesel::update(content::table.find(rows[0].id))
        .set(content::path.eq(unix))
        .execute(&mut conn)?;
    assert_eq!(
        Content::find_by_path(&mut conn, unix)?.unwrap().id,
        rows[0].id
    );
    Ok(())
}
