// Copyright (C) 2026 Dylan Jones
// SPDX-License-Identifier: GPL-3.0-only

//! Python SQL connection options shared by the database handlers.

use std::time::Duration;

use pyo3::prelude::*;
use rbox::db::{ConnectionOptions, JournalMode, OpenMode, Synchronous};

/// SQL connection settings. Handlers copy these options when opening a database.
#[derive(Clone)]
#[pyclass(name = "ConnectionOptions", from_py_object, get_all, set_all)]
pub struct PyConnectionOptions {
    /// Access mode; defaults to ReadWrite, which requires an existing file.
    pub open_mode: OpenMode,
    /// SQLCipher passphrase. None selects the handler's standard database key.
    pub key: Option<String>,
    /// Lock timeout in whole milliseconds; defaults to 5000. Maximum: 2147483647.
    pub busy_timeout_ms: u64,
    /// Enforce foreign-key constraints; defaults to True.
    pub foreign_keys: bool,
    /// Journal policy; defaults to Preserve. ReadOnly requires Preserve.
    pub journal_mode: JournalMode,
    /// Write synchronization policy; defaults to Extra.
    pub synchronous: Synchronous,
    /// Request full filesystem synchronization where supported.
    pub fullfsync: bool,
    /// Permit dirty reads where supported; defaults to False.
    pub read_uncommitted: bool,
}

impl From<ConnectionOptions> for PyConnectionOptions {
    fn from(options: ConnectionOptions) -> Self {
        Self {
            open_mode: options.open_mode,
            key: options.key,
            busy_timeout_ms: options.busy_timeout.as_millis() as u64,
            foreign_keys: options.foreign_keys,
            journal_mode: options.journal_mode,
            synchronous: options.synchronous,
            fullfsync: options.fullfsync,
            read_uncommitted: options.read_uncommitted,
        }
    }
}

impl From<&PyConnectionOptions> for ConnectionOptions {
    fn from(options: &PyConnectionOptions) -> Self {
        Self {
            open_mode: options.open_mode,
            key: options.key.clone(),
            busy_timeout: Duration::from_millis(options.busy_timeout_ms),
            foreign_keys: options.foreign_keys,
            journal_mode: options.journal_mode,
            synchronous: options.synchronous,
            fullfsync: options.fullfsync,
            read_uncommitted: options.read_uncommitted,
        }
    }
}

#[pymethods]
impl PyConnectionOptions {
    /// Construct options with Rust defaults for omitted settings.
    /// Invalid combinations are reported by the handler when opening a database.
    #[new]
    #[pyo3(signature = (*, open_mode=None, key=None, busy_timeout_ms=None, foreign_keys=None,
        journal_mode=None, synchronous=None, fullfsync=None, read_uncommitted=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        open_mode: Option<OpenMode>,
        key: Option<String>,
        busy_timeout_ms: Option<u64>,
        foreign_keys: Option<bool>,
        journal_mode: Option<JournalMode>,
        synchronous: Option<Synchronous>,
        fullfsync: Option<bool>,
        read_uncommitted: Option<bool>,
    ) -> Self {
        let defaults = Self::from(ConnectionOptions::default());
        Self {
            open_mode: open_mode.unwrap_or(defaults.open_mode),
            key,
            busy_timeout_ms: busy_timeout_ms.unwrap_or(defaults.busy_timeout_ms),
            foreign_keys: foreign_keys.unwrap_or(defaults.foreign_keys),
            journal_mode: journal_mode.unwrap_or(defaults.journal_mode),
            synchronous: synchronous.unwrap_or(defaults.synchronous),
            fullfsync: fullfsync.unwrap_or(defaults.fullfsync),
            read_uncommitted: read_uncommitted.unwrap_or(defaults.read_uncommitted),
        }
    }

    /// Options for creating an export with ReadWriteCreate and Delete journaling.
    #[staticmethod]
    fn for_export() -> Self {
        Self::from(ConnectionOptions::for_export())
    }

    /// Display settings with the SQLCipher passphrase redacted.
    fn __repr__(&self) -> String {
        format!("{:?}", ConnectionOptions::from(self))
    }
}
