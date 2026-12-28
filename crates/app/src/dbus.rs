// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! D-Bus: the bus name io.github.m_umair_khan_dev.steward (one instance), the exported action
//! groups (org.gtk.Actions at /io/github/m_umair_khan_dev/steward and /io/github/m_umair_khan_dev/steward/window/1),
//! and, in e2e builds, the Test1 interface (DESIGN.md §10.2).

use std::cell::RefCell;
use std::collections::HashMap;

use gio::prelude::*;

use steward_core::{APP_ID, APP_OBJECT_PATH};

use crate::actions;
#[cfg(feature = "e2e")]
use crate::controller;

thread_local! {
    static CONNECTION: RefCell<Option<gio::DBusConnection>> = const { RefCell::new(None) };
    static PENDING_SHOTS: RefCell<HashMap<String, gio::DBusMethodInvocation>> = RefCell::new(HashMap::new());
    /// An assistant's plan waiting for the user (P13-T07): one at a time.
    static PENDING_PLAN: RefCell<Option<gio::DBusMethodInvocation>> = const { RefCell::new(None) };
}

/// Owns the bus name and exports everything. If another instance owns the
/// name, `on_taken` runs (the caller quits).
pub fn start(on_taken: impl Fn() + 'static) {
    let acquired = std::rc::Rc::new(std::cell::Cell::new(false));
    let acquired_flag = acquired.clone();
    gio::bus_own_name(
        gio::BusType::Session,
        APP_ID,
        gio::BusNameOwnerFlags::NONE,
        |connection, _| {
            let (app, win) = actions::groups();
            if let Err(error) = connection.export_action_group(APP_OBJECT_PATH, &app) {
                glib::g_warning!("steward", "could not export app actions: {error}");
            }
            if let Err(error) =
                connection.export_action_group(&format!("{APP_OBJECT_PATH}/window/1"), &win)
            {
                glib::g_warning!("steward", "could not export window actions: {error}");
            }
            // Activities search (P8-T04).
            crate::search_provider::register(&connection);
            // Plans from the assistant gate (P13-T07).
            register_assistants(&connection);
            // Pivot1, with Steward as the host (PV3).
            #[cfg(feature = "pivot")]
            crate::pivot::register(&connection);
            #[cfg(feature = "e2e")]
            register_test_interface(&connection);
            CONNECTION.with(|c| *c.borrow_mut() = Some(connection));
        },
        move |_, _| acquired_flag.set(true),
        move |_, _| {
            if !acquired.get() {
                eprintln!("steward: another Steward is already running");
                on_taken();
            }
        },
    );
}

/// `steward mcp` shows an assistant's plan here and waits for the answer.
fn register_assistants(connection: &gio::DBusConnection) {
    const XML: &str = r#"
<node>
  <interface name="io.github.m_umair_khan_dev.steward.Assistants1">
    <method name="Propose">
      <arg type="s" name="session" direction="in"/>
      <arg type="s" name="plan" direction="in"/>
      <arg type="s" name="answer" direction="out"/>
    </method>
  </interface>
</node>"#;
    let info = gio::DBusNodeInfo::for_xml(XML)
        .expect("valid introspection XML")
        .lookup_interface(steward_core::gate::PLAN_INTERFACE)
        .expect("interface in XML");
    let result = connection
        .register_object(&format!("{APP_OBJECT_PATH}/Assistants1"), &info)
        .method_call(|_, _, _, _, method, params, invocation| {
            if method != "Propose" {
                invocation.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", method);
                return;
            }
            let (session, plan): (String, String) = params.get().unwrap_or_default();
            if PENDING_PLAN.with(|p| p.borrow().is_some()) {
                invocation.return_value(Some(
                    &(serde_json::json!({ "approved": false, "refused": "another plan is waiting" })
                        .to_string(),)
                        .to_variant(),
                ));
                return;
            }
            PENDING_PLAN.with(|p| *p.borrow_mut() = Some(invocation));
            crate::controller::with(|c| c.assistant_plan(&session, &plan));
        })
        .build();
    if let Err(error) = result {
        glib::g_warning!("steward", "could not register Assistants1: {error}");
    }
}

/// The user's answer to the waiting plan (or a refusal).
pub fn plan_answer(answer: &serde_json::Value) {
    if let Some(invocation) = PENDING_PLAN.with(|p| p.borrow_mut().take()) {
        invocation.return_value(Some(&(answer.to_string(),).to_variant()));
    }
}

/// QML finished a screenshot requested through Test1.
pub fn screenshot_done(path: &str, ok: bool) {
    if let Some(invocation) = PENDING_SHOTS.with(|p| p.borrow_mut().remove(path)) {
        if ok {
            invocation.return_value(Some(&(true,).to_variant()));
        } else {
            invocation.return_dbus_error("org.freedesktop.DBus.Error.Failed", "screenshot failed");
        }
    }
}

#[cfg(feature = "e2e")]
fn register_test_interface(connection: &gio::DBusConnection) {
    const XML: &str = r#"
<node>
  <interface name="io.github.m_umair_khan_dev.steward.Test1">
    <method name="State"><arg type="s" name="json" direction="out"/></method>
    <method name="WaitIdle">
      <arg type="u" name="timeout_ms" direction="in"/><arg type="b" name="idle" direction="out"/>
    </method>
    <method name="Screenshot">
      <arg type="s" name="path" direction="in"/><arg type="b" name="ok" direction="out"/>
    </method>
    <method name="Select">
      <arg type="as" name="names" direction="in"/><arg type="b" name="ok" direction="out"/>
    </method>
  </interface>
</node>"#;
    let info = gio::DBusNodeInfo::for_xml(XML)
        .expect("valid introspection XML")
        .lookup_interface("io.github.m_umair_khan_dev.steward.Test1")
        .expect("interface in XML");
    let result = connection
        .register_object(&format!("{APP_OBJECT_PATH}/Test1"), &info)
        .method_call(|_, _, _, _, method, params, invocation| match method {
            "State" => {
                let state = controller::with(|c| c.test_state());
                let mut value = serde_json::json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "windows": 1,
                    "accels": actions::effective().into_iter().fold(serde_json::Map::new(), |mut map, entry| {
                        map.insert(entry.id, serde_json::json!(entry.keys));
                        map
                    }),
                });
                let window = state["window"].clone();
                let dialog = state["dialog"].as_str().unwrap_or("").to_string();
                value["active_window"] = serde_json::json!({
                    "title": "Steward",
                    "width": window["width"], "height": window["height"], "is_active": window["is_active"],
                    "dialog": if dialog.is_empty() { serde_json::Value::Null } else {
                        serde_json::json!({ "type": dialog, "application_name": "Steward", "version": env!("CARGO_PKG_VERSION") })
                    },
                });
                if let (serde_json::Value::Object(target), serde_json::Value::Object(extra)) = (&mut value, state) {
                    for (k, v) in extra {
                        target.entry(k).or_insert(v);
                    }
                }
                invocation.return_value(Some(&(value.to_string(),).to_variant()));
            }
            "WaitIdle" => {
                // Idle means: the operations queue is empty, the folder on
                // screen has loaded, and the main loop has nothing else to do.
                let timeout: u32 = params.child_get(0);
                let deadline = std::time::Instant::now()
                    + std::time::Duration::from_millis(u64::from(timeout));
                glib::timeout_add_local(std::time::Duration::from_millis(20), move || {
                    let busy = controller::with(|c| c.ops_busy());
                    if busy && std::time::Instant::now() < deadline {
                        return glib::ControlFlow::Continue;
                    }
                    let invocation = invocation.clone();
                    glib::idle_add_local_full(glib::Priority::LOW, move || {
                        invocation.clone().return_value(Some(&(!busy,).to_variant()));
                        glib::ControlFlow::Break
                    });
                    glib::ControlFlow::Break
                });
            }
            "Screenshot" => {
                let path: String = params.child_get(0);
                PENDING_SHOTS.with(|p| p.borrow_mut().insert(path.clone(), invocation));
                controller::with(|c| c.request_screenshot(&path));
            }
            "Select" => {
                let names: Vec<String> = params.child_get(0);
                controller::with(|c| c.select_names(&names));
                invocation.return_value(Some(&(true,).to_variant()));
            }
            _ => invocation.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", method),
        })
        .build();
    if let Err(error) = result {
        glib::g_warning!("steward", "could not register Test1: {error}");
    }
}
