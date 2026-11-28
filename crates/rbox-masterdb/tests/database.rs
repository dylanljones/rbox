// Copyright (C) 2026 Dylan Jones
// SPDX-License-Identifier: GPL-3.0-only

//! Handler connection options, errors, and shared-reference API coverage.

use diesel::connection::SimpleConnection;
use diesel::RunQueryDsl;
use rbox_core::{locate::LocationSource, LibraryLocation, PathExt, RekordboxOptions};
use rbox_db::{ConnectionOptions, OpenMode};
use rbox_masterdb::{establish_connection, Error, MasterDb};
use rbox_testing::data::{setup_master_db_dir_path, setup_master_db_path};
use std::time::Duration;

#[test]
fn new_opens_an_encrypted_database_with_handler_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("master.db");
    {
        let mut conn = establish_connection(&path, &ConnectionOptions::for_export()).unwrap();
        conn.batch_execute("CREATE TABLE constructor_test(id INTEGER)")
            .unwrap();
    }
    let db = MasterDb::new(&path).unwrap();
    db.pool
        .get()
        .unwrap()
        .batch_execute("INSERT INTO constructor_test VALUES (1)")
        .unwrap();
}

#[test]
fn from_options_uses_the_supplied_database_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("custom.db");
    {
        let mut conn = establish_connection(&path, &ConnectionOptions::for_export()).unwrap();
        conn.batch_execute("CREATE TABLE constructor_test(id INTEGER)")
            .unwrap();
    }
    let options = RekordboxOptions {
        db_path: path,
        analysis_root: dir.path().join("analysis"),
        settings_root: dir.path().join("settings"),
    };
    let db = MasterDb::from_options(&options).unwrap();
    db.pool
        .get()
        .unwrap()
        .batch_execute("INSERT INTO constructor_test VALUES (1)")
        .unwrap();
}

#[test]
fn missing_databases_return_typed_errors_without_creating_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.db");
    assert!(matches!(MasterDb::new(&path),
        Err(Error::Core(rbox_core::error::Error::FileNotFound(missing))) if missing == path));
    let options = RekordboxOptions {
        db_path: path.clone(),
        analysis_root: dir.path().join("analysis"),
        settings_root: dir.path().join("settings"),
    };
    assert!(matches!(
        MasterDb::from_options(&options),
        Err(Error::Database(rbox_db::error::Error::Connection(_)))
    ));
    assert!(!path.exists());
}

#[rstest::rstest]
#[case(6)]
#[case(7)]
fn constructors_apply_open_options_to_every_connection(
    #[case] version: usize,
) -> anyhow::Result<()> {
    let fixture = setup_master_db_dir_path(version);
    let root = fixture.path().join("rekordbox");
    std::fs::create_dir(root.join("share"))?;
    let options = RekordboxOptions {
        db_path: root.join("master.db"),
        analysis_root: root.join("share"),
        settings_root: root.clone(),
    };
    let location = LibraryLocation {
        db_path: options.db_path.clone(),
        analysis_root: options.analysis_root.clone(),
        settings_root: options.settings_root.clone(),
        source: LocationSource::Settings,
        available: false,
    };
    let open_options = ConnectionOptions {
        open_mode: OpenMode::ReadOnly,
        busy_timeout: Duration::from_millis(1234),
        foreign_keys: false,
        ..Default::default()
    };
    #[derive(diesel::QueryableByName)]
    struct Settings {
        #[diesel(sql_type = diesel::sql_types::Integer)]
        timeout: i32,
        #[diesel(sql_type = diesel::sql_types::Integer)]
        foreign_keys: i32,
        #[diesel(sql_type = diesel::sql_types::Integer)]
        query_only: i32,
    }
    for constructor in 0..3 {
        let db = match constructor {
            0 => MasterDb::new_with_open_options(&options.db_path, &open_options)?,
            1 => MasterDb::from_options_with_open_options(&options, &open_options)?,
            _ => MasterDb::from_location_with_open_options(&location, &open_options)?,
        };
        assert!(!db.get_contents()?.is_empty());
        assert_eq!(
            db.share_directory(),
            Some(options.analysis_root.normalize())
        );
        assert_eq!(
            db.playlist_xml_path(),
            Some(root.join("masterPlaylists6.xml").normalize())
        );
        // Hold the handles simultaneously to check each connection in the pool.
        let mut connections = Vec::new();
        for _ in 0..db.pool.max_size() {
            let mut conn = db.pool.get()?;
            let settings = diesel::sql_query(
                "SELECT timeout, foreign_keys, query_only FROM \
                 pragma_busy_timeout(), pragma_foreign_keys(), pragma_query_only()",
            )
            .get_result::<Settings>(&mut conn)?;
            assert_eq!(settings.timeout, 1234);
            assert_eq!(settings.foreign_keys, 0);
            assert_eq!(settings.query_only, 1);
            assert!(conn
                .batch_execute("CREATE TABLE read_only_probe(id INTEGER)")
                .is_err());
            connections.push(conn);
        }
    }
    assert!(open_options.key.is_none());
    Ok(())
}

#[rstest::rstest]
#[case(6)]
#[case(7)]
fn operations_accept_shared_handler_and_model_references(
    #[case] version: usize,
) -> anyhow::Result<()> {
    let fixture = setup_master_db_path(version);
    let mut owner = MasterDb::new(fixture.path())?;
    owner.set_unsafe_writes(true);
    let db: &MasterDb = &owner;
    assert!(!db.get_contents()?.is_empty());

    let mut album = db.create_album("Shared album".into(), None, None, None)?;
    album.name = "Updated shared album".into();
    assert_eq!(db.update_album(&album)?.name, album.name);
    assert_eq!(db.get_album_by_id(&album.id)?.unwrap().name, album.name);

    let mut artist = db.create_artist("Shared artist".into())?;
    artist.name = "Updated shared artist".into();
    assert_eq!(db.update_artist(&artist)?.name, artist.name);
    assert_eq!(db.get_artist_by_id(&artist.id)?.unwrap().name, artist.name);

    let mut genre = db.create_genre("Shared genre".into())?;
    genre.name = "Updated shared genre".into();
    assert_eq!(db.update_genre(&genre)?.name, genre.name);
    assert_eq!(db.get_genre_by_id(&genre.id)?.unwrap().name, genre.name);

    let mut key = db.create_key("Shared key".into())?;
    key.name = "Updated shared key".into();
    assert_eq!(db.update_key(&key)?.name, key.name);
    assert_eq!(db.get_key_by_id(&key.id)?.unwrap().name, key.name);

    let mut label = db.create_label("Shared label".into())?;
    label.name = "Updated shared label".into();
    assert_eq!(db.update_label(&label)?.name, label.name);
    assert_eq!(db.get_label_by_id(&label.id)?.unwrap().name, label.name);

    db.delete_album(&album.id)?;
    db.delete_artist(&artist.id)?;
    db.delete_genre(&genre.id)?;
    db.delete_key(&key.id)?;
    db.delete_label(&label.id)?;
    assert!(db.get_album_by_id(&album.id)?.is_none());
    assert!(db.get_artist_by_id(&artist.id)?.is_none());
    assert!(db.get_genre_by_id(&genre.id)?.is_none());
    assert!(db.get_key_by_id(&key.id)?.is_none());
    assert!(db.get_label_by_id(&label.id)?.is_none());
    Ok(())
}

#[test]
fn open_options_preserve_custom_keys_and_report_invalid_settings() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("custom.db");
    let mut options = ConnectionOptions {
        key: Some("custom constructor test key".into()),
        ..ConnectionOptions::for_export()
    };
    establish_connection(&path, &options)?
        .batch_execute("CREATE TABLE constructor_test(id INTEGER)")?;
    options.open_mode = OpenMode::ReadWrite;
    let db = MasterDb::new_with_open_options(&path, &options)?;
    db.pool
        .get()?
        .batch_execute("INSERT INTO constructor_test VALUES (1)")?;
    assert_eq!(options.key.as_deref(), Some("custom constructor test key"));

    options.open_mode = OpenMode::ReadOnly;
    // DELETE journaling from for_export is incompatible with read-only access.
    assert!(matches!(
        MasterDb::new_with_open_options(&path, &options),
        Err(Error::Database(rbox_db::error::Error::InvalidOptions(_)))
    ));
    Ok(())
}
