# Copyright (C) 2026 Dylan Jones
# SPDX-License-Identifier: GPL-3.0-only

"""SQL connection options shared by the master database and OneLibrary handlers."""

from ._rbox import ConnectionOptions, JournalMode, OpenMode, Synchronous

__all__ = ["ConnectionOptions", "JournalMode", "OpenMode", "Synchronous"]
