// Copyright (C) 2026 Dylan Jones
// SPDX-License-Identifier: GPL-3.0-only

//! JavaScript SQL connection options shared by the database handlers.

use std::time::Duration;

use napi::{Error, Result};
use napi_derive::napi;
use rbox::db::{ConnectionOptions, JournalMode, OpenMode, Synchronous};

/// SQL connection settings. Omitted or undefined fields use Rust defaults.
/// Handlers copy these settings and supply their standard key when key is omitted.
#[napi(object, js_name = "ConnectionOptions")]
pub struct JsConnectionOptions {
    /// Access mode; defaults to ReadWrite, which requires an existing file.
    pub open_mode: Option<OpenMode>,
    /// SQLCipher passphrase. Omit to use the handler's standard database key.
    pub key: Option<String>,
    /// Lock timeout in whole milliseconds, from 0 to 2147483647; defaults to 5000.
    pub busy_timeout_ms: Option<f64>,
    /// Enforce foreign-key constraints; defaults to true.
    pub foreign_keys: Option<bool>,
    /// Journal policy; defaults to Preserve. ReadOnly requires Preserve.
    pub journal_mode: Option<JournalMode>,
    /// Write synchronization policy; defaults to Extra.
    pub synchronous: Option<Synchronous>,
    /// Request full filesystem synchronization where supported.
    pub fullfsync: Option<bool>,
    /// Permit dirty reads where supported; defaults to false.
    pub read_uncommitted: Option<bool>,
}

impl TryFrom<JsConnectionOptions> for ConnectionOptions {
    type Error = Error;

    fn try_from(options: JsConnectionOptions) -> Result<Self> {
        let defaults = ConnectionOptions::default();

        let busy_timeout = match options.busy_timeout_ms {
            Some(value) => {
                // napi's integer conversions can truncate or wrap JS numbers.
                // Validate before converting so invalid timeouts never open a file.
                if !value.is_finite()
                    || value.fract() != 0.0
                    || !(0.0..=i32::MAX as f64).contains(&value)
                {
                    return Err(Error::from_reason(
                        "busyTimeoutMs must be a whole number from 0 to 2147483647",
                    ));
                }
                Duration::from_millis(value as u64)
            }
            None => defaults.busy_timeout,
        };

        Ok(Self {
            open_mode: options.open_mode.unwrap_or(defaults.open_mode),
            key: options.key,
            busy_timeout,
            foreign_keys: options.foreign_keys.unwrap_or(defaults.foreign_keys),
            journal_mode: options.journal_mode.unwrap_or(defaults.journal_mode),
            synchronous: options.synchronous.unwrap_or(defaults.synchronous),
            fullfsync: options.fullfsync.unwrap_or(defaults.fullfsync),
            read_uncommitted: options
                .read_uncommitted
                .unwrap_or(defaults.read_uncommitted),
        })
    }
}
