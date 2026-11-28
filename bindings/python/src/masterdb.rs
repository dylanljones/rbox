// Copyright (C) 2026 Dylan Jones
// SPDX-License-Identifier: GPL-3.0-only

//! Python bindings for the master database handler and resolved track access.

use chrono::{DateTime, Utc};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyType};
use rbox::core::models::Track;
use rbox::masterdb::enums::PlaylistType;
use rbox::masterdb::{models::*, MasterDb};

use super::connection::PyConnectionOptions;
use super::errors::MasterDbError;
use super::locate::PyLibraryLocation;
use super::options::PyRekordboxOptions;
use super::traits::IntoPy;

#[inline]
fn db_error<E: ToString>(e: E) -> PyErr {
    PyErr::new::<MasterDbError, _>(e.to_string())
}

#[derive(Clone)]
#[pyclass(
    from_py_object,
    name = "DjmdPlaylistTreeNode",
    unsendable,
    get_all,
    set_all
)]
pub struct PyDjmdPlaylistTreeNode {
    pub id: String,
    pub uuid: String,
    pub rb_data_status: i32,
    pub rb_local_data_status: i32,
    pub rb_local_deleted: i32,
    pub rb_local_synced: i32,
    pub usn: Option<i32>,
    pub rb_local_usn: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub seq: i32,
    pub name: String,
    pub image_path: Option<String>,
    pub attribute: PlaylistType,
    pub parent_id: String,
    pub smart_list: Option<String>,
    pub children: Vec<PyDjmdPlaylistTreeNode>,
}

impl IntoPy<PyDjmdPlaylistTreeNode> for DjmdPlaylistTreeNode {
    fn into_py(self, py: Python) -> PyResult<PyDjmdPlaylistTreeNode> {
        let children = self
            .children
            .into_iter()
            .map(|c| c.borrow().clone().into_py(py).unwrap())
            .collect();
        let model = PyDjmdPlaylistTreeNode {
            id: self.id,
            uuid: self.uuid,
            rb_data_status: self.rb_data_status,
            rb_local_data_status: self.rb_local_data_status,
            rb_local_deleted: self.rb_local_deleted,
            rb_local_synced: self.rb_local_synced,
            usn: self.usn,
            rb_local_usn: self.rb_local_usn,
            created_at: self.created_at.clone(),
            updated_at: self.updated_at.clone(),
            seq: self.seq,
            name: self.name,
            image_path: self.image_path,
            attribute: self.attribute,
            parent_id: self.parent_id,
            smart_list: self.smart_list,
            children,
        };
        Ok(model)
    }
}

#[pyclass(unsendable)]
pub struct PyMasterDb {
    db: Option<MasterDb>,
}

impl PyMasterDb {
    fn db(&self) -> PyResult<&MasterDb> {
        self.db
            .as_ref()
            .ok_or_else(|| db_error("MasterDb is closed"))
    }

    fn db_mut(&mut self) -> PyResult<&mut MasterDb> {
        self.db
            .as_mut()
            .ok_or_else(|| db_error("MasterDb is closed"))
    }
}

#[pymethods]
impl PyMasterDb {
    /// Open a Rekordbox database specified by path.
    #[new]
    pub fn new(path: &str) -> PyResult<Self> {
        let db = MasterDb::new(path).map_err(db_error)?;
        Ok(PyMasterDb { db: Some(db) })
    }

    /// Open the Rekordbox database specified by the `RekordboxOptions`.
    #[classmethod]
    pub fn from_options(_cls: &Bound<'_, PyType>, options: PyRekordboxOptions) -> PyResult<Self> {
        let db = MasterDb::from_options(&options.inner).map_err(db_error)?;
        Ok(PyMasterDb { db: Some(db) })
    }

    /// Open a selected library without repeating discovery.
    #[classmethod]
    pub fn from_location(_cls: &Bound<'_, PyType>, location: PyLibraryLocation) -> PyResult<Self> {
        Ok(Self {
            db: Some(MasterDb::from_location(&location.into()).map_err(db_error)?),
        })
    }

    /// Open the default Rekordbox `master.db` database.
    #[classmethod]
    fn open(_cls: &Bound<'_, PyType>) -> PyResult<Self> {
        let db = MasterDb::open().map_err(db_error)?;
        Ok(PyMasterDb { db: Some(db) })
    }

    /// Open an existing master database with explicit SQL connection options.
    /// Options apply to every pooled connection; an omitted key uses the handler default.
    #[classmethod]
    pub fn new_with_open_options(
        _cls: &Bound<'_, PyType>,
        path: &str,
        open_options: PyRef<'_, PyConnectionOptions>,
    ) -> PyResult<Self> {
        let open_options = (&*open_options).into();
        Ok(Self {
            db: Some(MasterDb::new_with_open_options(path, &open_options).map_err(db_error)?),
        })
    }

    /// Open library paths from RekordboxOptions with explicit SQL connection options.
    /// Options apply to every pooled connection; an omitted key uses the handler default.
    #[classmethod]
    pub fn from_options_with_open_options(
        _cls: &Bound<'_, PyType>,
        options: PyRekordboxOptions,
        open_options: PyRef<'_, PyConnectionOptions>,
    ) -> PyResult<Self> {
        let open_options = (&*open_options).into();
        Ok(Self {
            db: Some(
                MasterDb::from_options_with_open_options(&options.inner, &open_options)
                    .map_err(db_error)?,
            ),
        })
    }

    /// Open a selected library with SQL connection options, without rediscovery.
    /// Options apply to every pooled connection; an omitted key uses the handler default.
    #[classmethod]
    pub fn from_location_with_open_options(
        _cls: &Bound<'_, PyType>,
        location: PyLibraryLocation,
        open_options: PyRef<'_, PyConnectionOptions>,
    ) -> PyResult<Self> {
        let open_options = (&*open_options).into();
        Ok(Self {
            db: Some(
                MasterDb::from_location_with_open_options(&location.into(), &open_options)
                    .map_err(db_error)?,
            ),
        })
    }

    /// Discover and open the default master database with explicit SQL connection options.
    /// Options apply to every pooled connection; an omitted key uses the handler default.
    #[classmethod]
    pub fn open_with_open_options(
        _cls: &Bound<'_, PyType>,
        open_options: PyRef<'_, PyConnectionOptions>,
    ) -> PyResult<Self> {
        let open_options = (&*open_options).into();
        Ok(Self {
            db: Some(MasterDb::open_with_open_options(&open_options).map_err(db_error)?),
        })
    }

    /// Close this handler and release its database connection pool immediately.
    /// Calling close again is harmless. Subsequent operations raise an error.
    pub fn close(&mut self) {
        drop(self.db.take());
    }

    /// Sets the unsafe writes flag for the database.
    pub fn set_unsafe_writes(&mut self, unsafe_writes: bool) -> PyResult<()> {
        self.db_mut()?.set_unsafe_writes(unsafe_writes);
        Ok(())
    }

    /// Returns the path to the configured share directory.
    pub fn share_directory(&self) -> PyResult<Option<String>> {
        Ok(self
            .db()?
            .share_directory()
            .map(|p| p.to_string_lossy().to_string()))
    }

    /// Returns the path to the configured playlist XML file.
    pub fn playlist_xml_path(&self) -> PyResult<Option<String>> {
        Ok(self
            .db()?
            .playlist_xml_path()
            .map(|p| p.to_string_lossy().to_string()))
    }

    // -- AgentRegistry ----------------------------------------------------------------------------

    /// Retrieves all entries from the [`AgentRegistry`] table in the database.
    pub fn get_agent_registries(&self) -> PyResult<Vec<AgentRegistry>> {
        let models = self.db()?.get_agent_registries().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves an `agentRegistry` entry by its unique identifier.
    pub fn get_agent_registry_by_id(&self, id: &str) -> PyResult<Option<AgentRegistry>> {
        let model = self.db()?.get_agent_registry_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves the local update sequence number (USN) from the `agentRegistry` table.
    pub fn get_local_usn(&self) -> PyResult<i32> {
        let result = self.db()?.get_local_usn().map_err(db_error)?;
        Ok(result)
    }

    // -- CloudAgentRegistry -----------------------------------------------------------------------

    /// Retrieves all entries from the `cloudAgentRegistry` table in the database.
    pub fn get_cloud_agent_registries(&self) -> PyResult<Vec<CloudAgentRegistry>> {
        let models = self.db()?.get_cloud_agent_registries().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `cloudAgentRegistry` entry by its unique identifier.
    pub fn get_cloud_agent_registry_by_id(&self, id: &str) -> PyResult<Option<CloudAgentRegistry>> {
        let model = self
            .db()?
            .get_cloud_agent_registry_by_id(id)
            .map_err(db_error)?;
        Ok(model)
    }

    // -- ContentActiveCensor ----------------------------------------------------------------------

    /// Retrieves all entries from the `contentActiveCensor` table in the database.
    pub fn get_content_active_censors(&self) -> PyResult<Vec<ContentActiveCensor>> {
        let models = self.db()?.get_content_active_censors().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `contentActiveCensor` entry by its unique identifier.
    pub fn get_content_active_censor_by_id(
        &self,
        id: &str,
    ) -> PyResult<Option<ContentActiveCensor>> {
        let model = self
            .db()?
            .get_content_active_censor_by_id(id)
            .map_err(db_error)?;
        Ok(model)
    }

    // -- ContentCue -------------------------------------------------------------------------------

    /// Retrieves all entries from the `contentCue` table in the database.
    pub fn get_content_cues(&self) -> PyResult<Vec<ContentCue>> {
        let models = self.db()?.get_content_cues().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `contentCue` entry by its unique identifier.
    pub fn get_content_cue_by_id(&self, id: &str) -> PyResult<Option<ContentCue>> {
        let model = self.db()?.get_content_cue_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- ContentFile ------------------------------------------------------------------------------

    /// Retrieves all entries from the `contentFile` table in the database.
    pub fn get_content_files(&self) -> PyResult<Vec<ContentFile>> {
        let models = self.db()?.get_content_files().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `contentFile` entry by its unique identifier.
    pub fn get_content_file_by_id(&self, id: &str) -> PyResult<Option<ContentFile>> {
        let model = self.db()?.get_content_file_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- ActiveCensor -----------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdActiveCensor` table in the database.
    pub fn get_active_censors(&self) -> PyResult<Vec<DjmdActiveCensor>> {
        let models = self.db()?.get_active_censors().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdActiveCensor` entry by its unique identifier.
    pub fn get_active_censor_by_id(&self, id: &str) -> PyResult<Option<DjmdActiveCensor>> {
        let model = self.db()?.get_active_censor_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- Album ------------------------------------------------------------------------------------

    /// Load a detached album snapshot with all supported direct relationships.
    /// Related rows are shallow snapshots; changes require explicit model updates.
    pub fn get_album_with_relations(&self, id: &str) -> PyResult<Option<DjmdAlbumView>> {
        self.db()?.get_album_with_relations(id).map_err(db_error)
    }

    /// Load all albums with direct relationships using batched queries.
    /// Missing relationship targets remain absent; query errors propagate.
    pub fn get_albums_with_relations(&self) -> PyResult<Vec<DjmdAlbumView>> {
        self.db()?.get_albums_with_relations().map_err(db_error)
    }

    /// Retrieves all entries from the `djmdAlbum` table in the database.
    pub fn get_albums(&self) -> PyResult<Vec<DjmdAlbum>> {
        let models = self.db()?.get_albums().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdAlbum` entry by its unique identifier.
    pub fn get_album_by_id(&self, id: &str) -> PyResult<Option<DjmdAlbum>> {
        let model = self.db()?.get_album_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves a `djmdAlbum` entry by its name.
    pub fn get_album_by_name(&self, name: &str) -> PyResult<Option<DjmdAlbum>> {
        let model = self.db()?.get_album_by_name(name).map_err(db_error)?;
        Ok(model)
    }

    /// Inserts a new album into the `djmdAlbum` table in the database.
    pub fn insert_album(&self, album: NewDjmdAlbum) -> PyResult<DjmdAlbum> {
        let model = self.db()?.insert_album(album).map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new album and inserts it into the `djmdAlbum` table in the database.
    #[pyo3(signature = (name, artist_id=None, image_path=None, compilation=None))]
    pub fn create_album(
        &self,
        name: &str,
        artist_id: Option<&str>,
        image_path: Option<&str>,
        compilation: Option<i32>,
    ) -> PyResult<DjmdAlbum> {
        // Convert to str if it's Some
        let artist_id = artist_id.map(|s| s.to_string());
        let image_path = image_path.map(|s| s.to_string());
        let model = self
            .db()?
            .create_album(name.to_string(), artist_id, image_path, compilation)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Updates an existing `djmdAlbum` entry in the database.
    pub fn update_album(&self, item: PyRef<'_, DjmdAlbum>) -> PyResult<DjmdAlbum> {
        let model = self.db()?.update_album(&item).map_err(db_error)?;
        Ok(model)
    }

    /// Deletes an album entry from the `djmdAlbum` table in the database.
    pub fn delete_album(&self, id: &str) -> PyResult<()> {
        self.db()?.delete_album(id).map_err(db_error)?;
        Ok(())
    }

    // -- Artist -----------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdArtist` table in the database.
    pub fn get_artists(&self) -> PyResult<Vec<DjmdArtist>> {
        let models = self.db()?.get_artists().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdArtist` entry by its unique identifier.
    pub fn get_artist_by_id(&self, id: &str) -> PyResult<Option<DjmdArtist>> {
        let model = self.db()?.get_artist_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves a `djmdArtist` entry by its name.
    pub fn get_artist_by_name(&self, name: &str) -> PyResult<Option<DjmdArtist>> {
        let model = self.db()?.get_artist_by_name(name).map_err(db_error)?;
        Ok(model)
    }

    /// Inserts a new artist into the `djmdArtist` table in the database.
    pub fn insert_artist(&self, artist: NewDjmdArtist) -> PyResult<DjmdArtist> {
        let model = self.db()?.insert_artist(artist).map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new artist and inserts it into the `djmdArtist` table in the database.
    pub fn create_artist(&self, name: &str) -> PyResult<DjmdArtist> {
        let model = self
            .db()?
            .create_artist(name.to_string())
            .map_err(db_error)?;
        Ok(model)
    }

    /// Updates an existing `djmdArtist` entry in the database.
    pub fn update_artist(&self, item: PyRef<'_, DjmdArtist>) -> PyResult<DjmdArtist> {
        let model = self.db()?.update_artist(&item).map_err(db_error)?;
        Ok(model)
    }

    /// Deletes an artist entry from the `djmdArtist` table in the database.
    pub fn delete_artist(&self, id: &str) -> PyResult<()> {
        self.db()?.delete_artist(id).map_err(db_error)?;
        Ok(())
    }

    // -- Category ---------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdCategory` table in the database.
    pub fn get_categories(&self) -> PyResult<Vec<DjmdCategory>> {
        let models = self.db()?.get_categories().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdCategory` entry by its unique identifier.
    pub fn get_category_by_id(&self, id: &str) -> PyResult<Option<DjmdCategory>> {
        let model = self.db()?.get_category_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- Color ------------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdColor` table in the database.
    pub fn get_colors(&self) -> PyResult<Vec<DjmdColor>> {
        let models = self.db()?.get_colors().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdColor` entry by its unique identifier.
    pub fn get_color_by_id(&self, id: &str) -> PyResult<Option<DjmdColor>> {
        let model = self.db()?.get_color_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- Content ----------------------------------------------------------------------------------

    /// Load detached tracks with resolved names; BPM is unscaled and length is seconds.
    pub fn get_tracks(&self) -> PyResult<Vec<Track>> {
        self.db()?.get_tracks().map_err(db_error)
    }

    /// Load a resolved track by ID, or None when absent.
    pub fn get_track_by_id(&self, id: &str) -> PyResult<Option<Track>> {
        self.db()?.get_track_by_id(id).map_err(db_error)
    }

    /// Load matching tracks; missing IDs are omitted and duplicates collapsed.
    pub fn get_tracks_by_ids(&self, ids: Vec<String>) -> PyResult<Vec<Track>> {
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.db()?.get_tracks_by_ids(&ids).map_err(db_error)
    }

    /// Load a resolved track by file path, matching Unix and Windows stored forms.
    pub fn get_track_by_path(&self, path: &str) -> PyResult<Option<Track>> {
        self.db()?.get_track_by_path(path).map_err(db_error)
    }

    /// Load a detached content snapshot with all supported direct relationships.
    /// Related rows are shallow snapshots; changes require explicit model updates.
    pub fn get_content_with_relations(&self, id: &str) -> PyResult<Option<DjmdContentView>> {
        self.db()?.get_content_with_relations(id).map_err(db_error)
    }

    /// Load all contents with direct relationships using batched queries.
    /// Missing relationship targets remain absent; query errors propagate.
    pub fn get_contents_with_relations(&self) -> PyResult<Vec<DjmdContentView>> {
        self.db()?.get_contents_with_relations().map_err(db_error)
    }

    /// Retrieves all entries from the `djmdContent` table in the database.
    pub fn get_contents(&self) -> PyResult<Vec<DjmdContent>> {
        let models = self.db()?.get_contents().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdContent` entry by its unique identifier.
    pub fn get_content_by_id(&self, id: &str) -> PyResult<Option<DjmdContent>> {
        let model = self.db()?.get_content_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves a `djmdContent` entry by its unique identifier.
    pub fn get_contents_by_ids(&self, ids: Vec<String>) -> PyResult<Vec<DjmdContent>> {
        let ids: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
        let models = self.db()?.get_contents_by_ids(&ids).map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdContent` entry by its folder path.
    pub fn get_content_by_path(&self, path: &str) -> PyResult<Option<DjmdContent>> {
        let model = self.db()?.get_content_by_path(path).map_err(db_error)?;
        Ok(model)
    }

    /// Returns the path to the directory containing the ANLZxxxx.xxx files for a given content ID.
    pub fn get_content_anlz_dir(&self, id: &str) -> PyResult<Option<String>> {
        let path = self.db()?.get_content_anlz_dir(id).map_err(db_error)?;
        if path.is_none() {
            return Ok(None);
        }
        Ok(Some(
            path.unwrap().as_os_str().to_str().unwrap().to_string(),
        ))
    }

    /// Returns a struct containing the paths to ANLZxxxx.DAT, ANLZxxxx.EXT, and ANLZxxxx.EX2 files.
    pub fn get_content_anlz_paths(&self, py: Python, id: &str) -> PyResult<Py<PyDict>> {
        let paths = self.db()?.get_content_anlz_paths(id).map_err(db_error)?;
        if let Some(paths) = paths {
            let result = PyDict::new(py);
            result.set_item("DAT", paths.dat)?;
            if let Some(ext) = paths.ext {
                result.set_item("EXT", ext)?;
            }
            if let Some(ex2) = paths.ex2 {
                result.set_item("EX2", ex2)?;
            }
            Ok(result.into())
        } else {
            Ok(PyDict::new(py).into())
        }
    }

    /// Creates a new content entry and inserts it into the `djmdContent` table.
    pub fn create_content(&self, path: &str) -> PyResult<DjmdContent> {
        let model = self.db()?.create_content(path).map_err(db_error)?;
        Ok(model)
    }

    /// Inserts a configured content model into the `djmdContent` table.
    pub fn add_content(&self, content: NewDjmdContent) -> PyResult<DjmdContent> {
        self.db()?.add_content(content).map_err(db_error)
    }

    /// Updates an existing `djmdContent` entry in the database.
    pub fn update_content(&self, item: PyRef<'_, DjmdContent>) -> PyResult<()> {
        self.db()?.update_content(&item).map_err(db_error)?;
        Ok(())
    }

    /// Update the content album field.
    pub fn update_content_album(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?
            .update_content_album(id, name)
            .map_err(db_error)?;
        Ok(())
    }

    /// Update the content artist name.
    pub fn update_content_artist(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?
            .update_content_artist(id, name)
            .map_err(db_error)?;
        Ok(())
    }

    /// Update the content remixer name.
    pub fn update_content_remixer(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?
            .update_content_remixer(id, name)
            .map_err(db_error)?;
        Ok(())
    }

    /// Update the content original artist name.
    pub fn update_content_original_artist(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?
            .update_content_original_artist(id, name)
            .map_err(db_error)?;
        Ok(())
    }

    /// Update the content composer name.
    pub fn update_content_composer(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?
            .update_content_composer(id, name)
            .map_err(db_error)?;
        Ok(())
    }

    /// Update the content genre name.
    pub fn update_content_genre(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?
            .update_content_genre(id, name)
            .map_err(db_error)?;
        Ok(())
    }

    /// Update the content label name.
    pub fn update_content_label(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?
            .update_content_label(id, name)
            .map_err(db_error)?;
        Ok(())
    }

    /// Update the content key name.
    pub fn update_content_key(&self, id: &str, name: &str) -> PyResult<()> {
        self.db()?.update_content_key(id, name).map_err(db_error)?;
        Ok(())
    }

    /// Updates the file path and filename of a content entry in the database.
    pub fn update_content_path(&self, content_id: &str, path: &str) -> PyResult<usize> {
        let result = self
            .db()?
            .update_content_path(content_id, path)
            .map_err(db_error)?;
        Ok(result)
    }

    // -- Cue --------------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdCue` table.
    pub fn get_cues(&self) -> PyResult<Vec<DjmdCue>> {
        let models = self.db()?.get_cues().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdCue` entry by its unique identifier.
    pub fn get_cue_by_id(&self, id: &str) -> PyResult<Option<DjmdCue>> {
        let model = self.db()?.get_cue_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- Device -----------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdDevice` table.
    pub fn get_devices(&self) -> PyResult<Vec<DjmdDevice>> {
        let models = self.db()?.get_devices().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdDevice` entry by its unique identifier.
    pub fn get_device_by_id(&self, id: &str) -> PyResult<Option<DjmdDevice>> {
        let model = self.db()?.get_device_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- Genre ------------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdGenre` table in the database.
    pub fn get_genres(&self) -> PyResult<Vec<DjmdGenre>> {
        let models = self.db()?.get_genres().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdGenre` entry by its unique identifier.
    pub fn get_genre_by_id(&self, id: &str) -> PyResult<Option<DjmdGenre>> {
        let model = self.db()?.get_genre_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves a `djmdGenre` entry by its name.
    pub fn get_genre_by_name(&self, name: &str) -> PyResult<Option<DjmdGenre>> {
        let model = self.db()?.get_genre_by_name(name).map_err(db_error)?;
        Ok(model)
    }

    /// Inserts a new genre into the `djmdGenre` table in the database.
    pub fn insert_genre(&self, genre: NewDjmdGenre) -> PyResult<DjmdGenre> {
        let model = self.db()?.insert_genre(genre).map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new genre and inserts it into the `djmdGenre` table in the database.
    pub fn create_genre(&self, name: &str) -> PyResult<DjmdGenre> {
        let model = self
            .db()?
            .create_genre(name.to_string())
            .map_err(db_error)?;
        Ok(model)
    }

    /// Updates an existing `djmdGenre` entry in the database.
    pub fn update_genre(&self, item: PyRef<'_, DjmdGenre>) -> PyResult<DjmdGenre> {
        let model = self.db()?.update_genre(&item).map_err(db_error)?;
        Ok(model)
    }

    /// Deletes a genre entry from the `djmdGenre` table in the database.
    pub fn delete_genre(&self, id: &str) -> PyResult<()> {
        self.db()?.delete_genre(id).map_err(db_error)?;
        Ok(())
    }

    // -- History ----------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdHistory` table in the database.
    pub fn get_histories(&self) -> PyResult<Vec<DjmdHistory>> {
        let models = self.db()?.get_histories().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdHistory` entry by its unique identifier.
    pub fn get_history_by_id(&self, id: &str) -> PyResult<Option<DjmdHistory>> {
        let model = self.db()?.get_history_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves all song history entries for a given history ID, ordered by track number.
    pub fn get_history_songs(&self, id: &str) -> PyResult<Vec<DjmdSongHistory>> {
        let models = self.db()?.get_history_songs(id).map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all content entries referenced by the song history for a given history ID.
    pub fn get_history_contents(&self, id: &str) -> PyResult<Vec<DjmdContent>> {
        let models = self.db()?.get_history_contents(id).map_err(db_error)?;
        Ok(models)
    }

    // -- HotCueBanklist ---------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdHotCueBanklist` table in the database.
    pub fn get_hot_cue_banklists(&self) -> PyResult<Vec<DjmdHotCueBanklist>> {
        let models = self.db()?.get_hot_cue_banklists().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdHotCueBanklist` entry by its unique identifier.
    pub fn get_hot_cue_banklist_by_id(&self, id: &str) -> PyResult<Option<DjmdHotCueBanklist>> {
        let model = self
            .db()?
            .get_hot_cue_banklist_by_id(id)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves all child `djmdHotCueBanklist` entries for a given parent ID, ordered by sequence.
    pub fn get_hot_cue_banklist_children(
        &self,
        parent_id: &str,
    ) -> PyResult<Vec<DjmdHotCueBanklist>> {
        let models = self
            .db()?
            .get_hot_cue_banklist_children(parent_id)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all `djmdSongHotCueBanklist` entries for a given hot cue banklist ID, ordered by track number.
    pub fn get_hot_cue_banklist_songs(&self, id: &str) -> PyResult<Vec<DjmdSongHotCueBanklist>> {
        let models = self
            .db()?
            .get_hot_cue_banklist_songs(id)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all `djmdContent` entries referenced by the song hot cue banklist for a given hot cue banklist ID.
    pub fn get_hot_cue_banklist_contents(&self, id: &str) -> PyResult<Vec<DjmdContent>> {
        let models = self
            .db()?
            .get_hot_cue_banklist_contents(id)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all `hotCueBanklistCue` entries for a given hot cue banklist ID.
    pub fn get_hot_cue_banklist_cues(&self, id: &str) -> PyResult<Vec<HotCueBanklistCue>> {
        let models = self.db()?.get_hot_cue_banklist_cues(id).map_err(db_error)?;
        Ok(models)
    }

    // -- Key --------------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdKey` table in the database.
    pub fn get_keys(&self) -> PyResult<Vec<DjmdKey>> {
        let models = self.db()?.get_keys().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdKey` entry by its unique identifier.
    pub fn get_key_by_id(&self, id: &str) -> PyResult<Option<DjmdKey>> {
        let model = self.db()?.get_key_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves a `djmdKey` entry by its scale name.
    pub fn get_key_by_name(&self, name: &str) -> PyResult<Option<DjmdKey>> {
        let model = self.db()?.get_key_by_name(name).map_err(db_error)?;
        Ok(model)
    }

    /// Inserts a new key into the `djmdKey` table in the database.
    pub fn insert_key(&self, key: NewDjmdKey) -> PyResult<DjmdKey> {
        let model = self.db()?.insert_key(key).map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new key and inserts it into the `djmdKey` table in the database.
    pub fn create_key(&self, name: &str) -> PyResult<DjmdKey> {
        let model = self.db()?.create_key(name.to_string()).map_err(db_error)?;
        Ok(model)
    }

    /// Updates an existing `djmdKey` entry in the database.
    pub fn update_key(&self, item: PyRef<'_, DjmdKey>) -> PyResult<DjmdKey> {
        let model = self.db()?.update_key(&item).map_err(db_error)?;
        Ok(model)
    }

    /// Deletes a key entry from the `djmdKey` table in the database.
    pub fn delete_key(&self, id: &str) -> PyResult<()> {
        self.db()?.delete_key(id).map_err(db_error)?;
        Ok(())
    }

    // -- Label ------------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdLabel` table in the database.
    pub fn get_labels(&self) -> PyResult<Vec<DjmdLabel>> {
        let models = self.db()?.get_labels().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdLabel` entry by its unique identifier.
    pub fn get_label_by_id(&self, id: &str) -> PyResult<Option<DjmdLabel>> {
        let model = self.db()?.get_label_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves a `djmdLabel` entry by its name.
    pub fn get_label_by_name(&self, name: &str) -> PyResult<Option<DjmdLabel>> {
        let model = self.db()?.get_label_by_name(name).map_err(db_error)?;
        Ok(model)
    }

    /// Inserts a new label into the `djmdLabel` table in the database.
    pub fn insert_label(&self, label: NewDjmdLabel) -> PyResult<DjmdLabel> {
        let model = self.db()?.insert_label(label).map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new label and inserts it into the `djmdLabel` table in the database.
    pub fn create_label(&self, name: &str) -> PyResult<DjmdLabel> {
        let model = self
            .db()?
            .create_label(name.to_string())
            .map_err(db_error)?;
        Ok(model)
    }

    /// Updates an existing `djmdLabel` entry in the database.
    pub fn update_label(&self, item: PyRef<'_, DjmdLabel>) -> PyResult<DjmdLabel> {
        let model = self.db()?.update_label(&item).map_err(db_error)?;
        Ok(model)
    }

    /// Deletes a label entry from the `djmdLabel` table in the database.
    pub fn delete_label(&self, id: &str) -> PyResult<()> {
        self.db()?.delete_label(id).map_err(db_error)?;
        Ok(())
    }

    // -- MenuItems --------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdMenuItems` table in the database.
    pub fn get_menu_items(&self) -> PyResult<Vec<DjmdMenuItems>> {
        let models = self.db()?.get_menu_items().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdMenuItems` entry by its unique identifier.
    pub fn get_menu_item_by_id(&self, id: &str) -> PyResult<Option<DjmdMenuItems>> {
        let model = self.db()?.get_menu_item_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- MixerParam -------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdMixerParam` table in the database.
    pub fn get_mixer_params(&self) -> PyResult<Vec<DjmdMixerParam>> {
        let models = self.db()?.get_mixer_params().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdMixerParam` entry by its unique identifier.
    pub fn get_mixer_param_by_id(&self, id: &str) -> PyResult<Option<DjmdMixerParam>> {
        let model = self.db()?.get_mixer_param_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- MyTag ------------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdMyTag` table in the database.
    pub fn get_my_tags(&self) -> PyResult<Vec<DjmdMyTag>> {
        let models = self.db()?.get_my_tags().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all child `djmdMyTag` entries for a given parent ID, ordered by sequence.
    pub fn get_my_tag_children(&self, parent_id: &str) -> PyResult<Vec<DjmdMyTag>> {
        let models = self
            .db()?
            .get_my_tag_children(parent_id)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdMyTag` entry by its unique identifier.
    pub fn get_my_tag_by_id(&self, id: &str) -> PyResult<Option<DjmdMyTag>> {
        let model = self.db()?.get_my_tag_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves all `djmdSongMyTag` entries for a given tag ID, ordered by track number.
    pub fn get_my_tag_songs(&self, id: &str) -> PyResult<Vec<DjmdSongMyTag>> {
        let models = self.db()?.get_my_tag_songs(id).map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all `djmdContent` entries referenced by the songs for a given tag ID.
    pub fn get_my_tag_contents(&self, id: &str) -> PyResult<Vec<DjmdContent>> {
        let models = self.db()?.get_my_tag_contents(id).map_err(db_error)?;
        Ok(models)
    }

    // -- Playlist ---------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdPlaylist` table in the database.
    pub fn get_playlists(&self) -> PyResult<Vec<DjmdPlaylist>> {
        let models = self.db()?.get_playlists().map_err(db_error)?;
        Ok(models)
    }

    /// Returns a sorted tree of playlists as tree nodes.
    pub fn get_playlist_tree(&self, py: Python) -> PyResult<Vec<PyDjmdPlaylistTreeNode>> {
        let models = self.db()?.get_playlist_tree().map_err(db_error)?;
        let items = models
            .into_iter()
            .map(|m| m.borrow().clone().into_py(py).unwrap())
            .collect();
        Ok(items)
    }

    /// Retrieves all child `djmdPlaylist` entries for a given parent ID, ordered by sequence.
    pub fn get_playlist_children(&self, parent_id: &str) -> PyResult<Vec<DjmdPlaylist>> {
        let models = self
            .db()?
            .get_playlist_children(parent_id)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdPlaylist` entry by its unique identifier.
    pub fn get_playlist_by_id(&self, id: &str) -> PyResult<Option<DjmdPlaylist>> {
        let model = self.db()?.get_playlist_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves a `djmdPlaylist` entry by its hierarchical path.
    pub fn get_playlist_by_path(
        &self,
        path: Vec<Bound<'_, PyString>>,
    ) -> PyResult<Option<DjmdPlaylist>> {
        let rpath: Vec<String> = path.iter().map(|item| item.to_string()).collect();
        let rpath_str: Vec<&str> = rpath.iter().map(|item| item.as_str()).collect();
        let model = self
            .db()?
            .get_playlist_by_path(rpath_str)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves all `djmdSongPlaylist` entries for a given playlist ID, ordered by track number.
    pub fn get_playlist_songs(&self, id: &str) -> PyResult<Vec<DjmdSongPlaylist>> {
        let models = self.db()?.get_playlist_songs(id).map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all `djmdContent` entries referenced by the songs for a given playlist ID.
    pub fn get_playlist_contents(&self, id: &str) -> PyResult<Vec<DjmdContent>> {
        let models = self.db()?.get_playlist_contents(id).map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdSongPlaylist` entry by its unique identifier.
    pub fn get_playlist_song_by_id(&self, id: &str) -> PyResult<Option<DjmdSongPlaylist>> {
        let model = self.db()?.get_playlist_song_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Inserts a new playlist into the `djmdPlaylist` table in the database.
    pub fn insert_playlist(&self, playlist: NewDjmdPlaylist) -> PyResult<DjmdPlaylist> {
        let model = self.db()?.insert_playlist(playlist).map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new playlist and inserts it into the `djmdPlaylist` table in the database.
    #[pyo3(signature = (name, attribute, parent_id=None, seq=None, image_path=None, smart_list=None))]
    pub fn create_playlist_node(
        &self,
        name: &str,
        attribute: i32,
        parent_id: Option<&str>,
        seq: Option<i32>,
        image_path: Option<&str>,
        smart_list: Option<&str>,
    ) -> PyResult<DjmdPlaylist> {
        // Convert to str if it's Some
        let parent_id = parent_id.map(|s| s.to_string());
        let image_path = image_path.map(|s| s.to_string());
        let smart_list = smart_list.map(|s| s.to_string());
        let attr = PlaylistType::try_from(attribute).map_err(db_error)?;
        let model = self
            .db()?
            .create_playlist_node(
                name.to_string(),
                attr,
                parent_id,
                seq,
                image_path,
                smart_list,
            )
            .map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new regular playlist in the `djmdPlaylist` table.
    #[pyo3(signature = (name, parent_id=None, seq=None, image_path=None, smart_list=None))]
    pub fn create_playlist(
        &self,
        name: &str,
        parent_id: Option<&str>,
        seq: Option<i32>,
        image_path: Option<&str>,
        smart_list: Option<&str>,
    ) -> PyResult<DjmdPlaylist> {
        let parent_id = parent_id.map(|s| s.to_string());
        let image_path = image_path.map(|s| s.to_string());
        let smart_list = smart_list.map(|s| s.to_string());
        let model = self
            .db()?
            .create_playlist(name.to_string(), parent_id, seq, image_path, smart_list)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new playlist folder in the `djmdPlaylist` table.
    #[pyo3(signature = (name, parent_id=None, seq=None))]
    pub fn create_playlist_folder(
        &self,
        name: &str,
        parent_id: Option<&str>,
        seq: Option<i32>,
    ) -> PyResult<DjmdPlaylist> {
        let parent_id = parent_id.map(|s| s.to_string());
        let model = self
            .db()?
            .create_playlist_folder(name.to_string(), parent_id, seq)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Renames an existing playlist.
    pub fn rename_playlist(&self, id: &str, name: &str) -> PyResult<DjmdPlaylist> {
        let model = self
            .db()?
            .rename_playlist(&id.to_string(), name.to_string())
            .map_err(db_error)?;
        Ok(model)
    }

    /// Moves a playlist to a new parent folder or changes its sequence within the same parent.
    #[pyo3(signature = (id, seq=None, parent_id=None))]
    pub fn move_playlist(
        &self,
        id: &str,
        seq: Option<i32>,
        parent_id: Option<&str>,
    ) -> PyResult<DjmdPlaylist> {
        // Convert to str if it's Some
        let parent_id = parent_id.map(|s| s.to_string());
        let model = self
            .db()?
            .move_playlist(&id.to_string(), seq, parent_id)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Moves multiple playlists to a new parent folder or changes its sequence within the same parent.
    #[pyo3(signature = (ids, parent_id, start_seq=None))]
    pub fn move_playlists(
        &self,
        ids: Vec<String>,
        parent_id: &str,
        start_seq: Option<i32>,
    ) -> PyResult<Vec<DjmdPlaylist>> {
        let ids: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
        let models = self
            .db()?
            .move_playlists(ids, parent_id, start_seq)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Deletes a playlist entry from the `djmdPlaylist` table in the database.
    pub fn delete_playlist(&self, id: &str) -> PyResult<()> {
        self.db()?.delete_playlist(id).map_err(db_error)?;
        Ok(())
    }

    /// Inserts a new `djmdSongPlaylist` song into a playlist.
    pub fn insert_playlist_song(&self, item: NewDjmdSongPlaylist) -> PyResult<DjmdSongPlaylist> {
        let model = self.db()?.insert_playlist_song(item).map_err(db_error)?;
        Ok(model)
    }

    /// Creates a new playlist song and inserts it into the `djmdSongPlaylist` table.
    #[pyo3(signature = (playlist_id, content_id, seq=None))]
    pub fn create_playlist_song(
        &self,
        playlist_id: &str,
        content_id: &str,
        seq: Option<i32>,
    ) -> PyResult<DjmdSongPlaylist> {
        let model = self
            .db()?
            .create_playlist_song(&playlist_id.to_string(), &content_id.to_string(), seq)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Moves a song within a playlist to a new sequence position.
    pub fn move_playlist_song(&self, id: &str, seq: i32) -> PyResult<DjmdSongPlaylist> {
        let model = self
            .db()?
            .move_playlist_song(&id.to_string(), seq)
            .map_err(db_error)?;
        Ok(model)
    }

    /// Moves multiple songs within a playlist to a new sequence position.
    pub fn move_playlist_songs(
        &self,
        ids: Vec<String>,
        start_seq: i32,
    ) -> PyResult<Vec<DjmdSongPlaylist>> {
        let ids: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
        let models = self
            .db()?
            .move_playlist_songs(ids, start_seq)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Deletes a song entry from a playlist.
    pub fn delete_playlist_song(&self, id: &str) -> PyResult<()> {
        self.db()?.delete_playlist_song(id).map_err(db_error)?;
        Ok(())
    }

    /// Deletes multiple songs from a playlist.
    pub fn delete_playlist_songs(&self, ids: Vec<String>) -> PyResult<usize> {
        let ids: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
        let result = self.db()?.delete_playlist_songs(ids).map_err(db_error)?;
        Ok(result)
    }

    // -- Property ---------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdProperty` table in the database.
    pub fn get_properties(&self) -> PyResult<Vec<DjmdProperty>> {
        let models = self.db()?.get_properties().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdProperty` entry by its unique identifier.
    pub fn get_property_by_id(&self, id: &str) -> PyResult<Option<DjmdProperty>> {
        let model = self.db()?.get_property_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- CloudProperty ----------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdCloudProperty` table in the database.
    pub fn get_cloud_properties(&self) -> PyResult<Vec<DjmdCloudProperty>> {
        let models = self.db()?.get_cloud_properties().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdCloudProperty` entry by its unique identifier.
    pub fn get_cloud_property_by_id(&self, id: &str) -> PyResult<Option<DjmdCloudProperty>> {
        let model = self.db()?.get_cloud_property_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- RecommendLike ----------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdRecommendLike` table in the database.
    pub fn get_recommend_likes(&self) -> PyResult<Vec<DjmdRecommendLike>> {
        let models = self.db()?.get_recommend_likes().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdRecommendLike` entry by its unique identifier.
    pub fn get_recommend_like_by_id(&self, id: &str) -> PyResult<Option<DjmdRecommendLike>> {
        let model = self.db()?.get_recommend_like_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- RelatedTracks ----------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdRelatedTracks` table in the database.
    pub fn get_related_tracks(&self) -> PyResult<Vec<DjmdRelatedTracks>> {
        let models = self.db()?.get_related_tracks().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all child `djmdRelatedTracks` entries for a given parent ID, ordered by sequence.
    pub fn get_related_tracks_children(&self, parent_id: &str) -> PyResult<Vec<DjmdRelatedTracks>> {
        let models = self
            .db()?
            .get_related_tracks_children(parent_id)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdRelatedTracks` entry by its unique identifier.
    pub fn get_related_tracks_by_id(&self, id: &str) -> PyResult<Option<DjmdRelatedTracks>> {
        let model = self.db()?.get_related_tracks_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves all `djmdSongRelatedTracks` entries for a given related tracks ID, ordered by track number.
    pub fn get_related_tracks_songs(&self, id: &str) -> PyResult<Vec<DjmdSongRelatedTracks>> {
        let models = self.db()?.get_related_tracks_songs(id).map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all `djmdContent` entries referenced by the songs for a given related tracks ID.
    pub fn get_related_tracks_contents(&self, id: &str) -> PyResult<Vec<DjmdContent>> {
        let models = self
            .db()?
            .get_related_tracks_contents(id)
            .map_err(db_error)?;
        Ok(models)
    }

    // -- Sampler ----------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdSampler` table in the database.
    pub fn get_samplers(&self) -> PyResult<Vec<DjmdSampler>> {
        let models = self.db()?.get_samplers().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all child `djmdSampler` entries for a given parent ID, ordered by sequence.
    pub fn get_sampler_children(&self, parent_id: &str) -> PyResult<Vec<DjmdSampler>> {
        let models = self
            .db()?
            .get_sampler_children(parent_id)
            .map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdSampler` entry by its unique identifier.
    pub fn get_sampler_by_id(&self, id: &str) -> PyResult<Option<DjmdSampler>> {
        let model = self.db()?.get_sampler_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    /// Retrieves all `djmdSongSampler` entries for a given sampler ID, ordered by track number.
    pub fn get_sampler_songs(&self, id: &str) -> PyResult<Vec<DjmdSongSampler>> {
        let models = self.db()?.get_sampler_songs(id).map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves all `djmdContent` entries referenced by the songs for a given sampler ID.
    pub fn get_sampler_contents(&self, id: &str) -> PyResult<Vec<DjmdContent>> {
        let models = self.db()?.get_sampler_contents(id).map_err(db_error)?;
        Ok(models)
    }

    // -- SongTagList ------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdSongTagList` table in the database.
    pub fn get_song_tag_lists(&self) -> PyResult<Vec<DjmdSongTagList>> {
        let models = self.db()?.get_song_tag_lists().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdSongTagList` entry by its unique identifier.
    pub fn get_song_tag_list_by_id(&self, id: &str) -> PyResult<Option<DjmdSongTagList>> {
        let model = self.db()?.get_song_tag_list_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- Sort -------------------------------------------------------------------------------------

    /// Retrieves all entries from the `djmdSort` table in the database, ordered by sequence.
    pub fn get_sorts(&self) -> PyResult<Vec<DjmdSort>> {
        let models = self.db()?.get_sorts().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `djmdSort` entry by its unique identifier.
    pub fn get_sort_by_id(&self, id: &str) -> PyResult<Option<DjmdSort>> {
        let model = self.db()?.get_sort_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- ImageFile --------------------------------------------------------------------------------

    /// Retrieves all entries from the `imageFile` table in the database.
    pub fn get_image_files(&self) -> PyResult<Vec<ImageFile>> {
        let models = self.db()?.get_image_files().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves an `imageFile` entry by its unique identifier.
    pub fn get_image_file_by_id(&self, id: &str) -> PyResult<Option<ImageFile>> {
        let model = self.db()?.get_image_file_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- SettingFile ------------------------------------------------------------------------------

    /// Retrieves all entries from the `settingFile` table in the database.
    pub fn get_setting_files(&self) -> PyResult<Vec<SettingFile>> {
        let models = self.db()?.get_setting_files().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `settingFile` entry by its unique identifier.
    pub fn get_setting_file_by_id(&self, id: &str) -> PyResult<Option<SettingFile>> {
        let model = self.db()?.get_setting_file_by_id(id).map_err(db_error)?;
        Ok(model)
    }

    // -- UuidIDMap --------------------------------------------------------------------------------

    /// Retrieves all entries from the `uuidIDMap` table in the database.
    pub fn get_uuid_id_maps(&self) -> PyResult<Vec<UuidIDMap>> {
        let models = self.db()?.get_uuid_id_maps().map_err(db_error)?;
        Ok(models)
    }

    /// Retrieves a `uuidIDMap` entry by its unique identifier.
    pub fn get_uuid_id_map_by_id(&self, id: &str) -> PyResult<Option<UuidIDMap>> {
        let model = self.db()?.get_uuid_id_map_by_id(id).map_err(db_error)?;
        Ok(model)
    }
}
