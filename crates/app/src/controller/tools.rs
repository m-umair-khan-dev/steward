// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool pages (Phase 5): Free Up Space, Installed and About This
//! Computer. One at a time covers the folder view, like a workspace page;
//! going to a folder or a workspace closes it.

use serde_json::{Value, json};

use super::{Controller, dirty};

#[derive(Default, Debug)]
pub struct ToolsState {
    /// "clean", "installed", "about", "agents", "markdown", "bookmarks",
    /// "recent", "starred", "archive", "tagged", or "" when no tool page is open.
    pub page: String,
}

pub const PAGES: [&str; 10] = [
    "clean",
    "installed",
    "about",
    "agents",
    "markdown",
    "bookmarks",
    "recent",
    "starred",
    "archive",
    "tagged",
];

impl Controller {
    /// Opens a tool page as a new step: what was ahead in Forward is
    /// dropped, as going to a folder drops it.
    pub fn open_tool(&mut self, page: &str) {
        if self.show_tool(page) {
            self.forward.clear();
            crate::actions::set_enabled("forward", false);
        }
    }

    /// Opens a tool page, as a step of its own or from history. False if
    /// the page can't be shown.
    pub(super) fn show_tool(&mut self, page: &str) -> bool {
        if !PAGES.contains(&page) || (page == "markdown" && self.md_name().is_empty()) {
            return false;
        }
        self.workspace.open = None;
        self.close_search();
        self.tools.page = page.to_string();
        crate::actions::set_enabled("back", true);
        self.mark(dirty::TOOLS | dirty::SIDEBAR | dirty::WORKSPACE | dirty::NAV);
        match page {
            "clean" => self.clean_opened(),
            "installed" => self.installed_opened(),
            "agents" => self.agents_opened(),
            "markdown" => {}
            "bookmarks" => self.bookmarks_opened(),
            "recent" | "starred" | "archive" | "tagged" => {}
            _ => self.about_opened(),
        }
        true
    }

    pub fn close_tool(&mut self) {
        if !self.tools.page.is_empty() {
            self.tools.page.clear();
            crate::actions::set_enabled("back", !self.back.is_empty());
            self.mark(dirty::TOOLS | dirty::SIDEBAR | dirty::NAV);
        }
    }

    pub fn tools_json(&self) -> Value {
        let page = self.tools.page.as_str();
        json!({
            "page": page,
            "clean": if page == "clean" { self.clean_json() } else { Value::Null },
            "installed": if page == "installed" { self.installed_json() } else { Value::Null },
            "about": if page == "about" { self.about_json() } else { Value::Null },
            "agents": if page == "agents" { self.agents_json() } else { Value::Null },
            "markdown": if page == "markdown" { self.markdown_json() } else { Value::Null },
            "bookmarks": if page == "bookmarks" { self.bookmarks_json() } else { Value::Null },
            "files": if matches!(page, "recent" | "starred" | "tagged") {
                self.files_page_json(page)
            } else {
                Value::Null
            },
            "archive": if page == "archive" { self.archive_json() } else { Value::Null },
            // The Shelf is its own window (P8-T01), published with the pages.
            "shelf": self.shelf_json(),
        })
    }
}
