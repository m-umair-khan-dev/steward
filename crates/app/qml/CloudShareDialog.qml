// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic

// Share (plan §4.5): a link (anyone, or people in the organisation; view or
// edit; optional expiry and password where the account allows), or
// specific people by email.
Sheet {
    id: root
    property var info: ({ path: "", name: "" })
    property var cloud: ({ link: "" })
    property string audience: "anonymous"
    property string kind: "view"
    title: p.t("Share “") + (info.name || "") + p.t("”")
    cardWidth: 500
    onVisibleChanged: if (visible) { audience = "anonymous"; kind = "view"; emails.text = ""; expiry.text = ""; password.text = "" }

    component Field: TextField {
        width: parent.width
        color: Theme.ink
        background: Rectangle { radius: 9; color: Theme.pane; border.color: parent.activeFocus ? Theme.accent : Theme.controlEdge }
    }
    component Label_: Text { color: Theme.muted; font.pixelSize: Theme.px(12); font.weight: Font.DemiBold; topPadding: 2 }

    Column {
        width: parent.width
        spacing: 10
        Label_ { text: p.t("Who can use it") }
        Segmented {
            name: p.t("Who can use it")
            options: [{ id: "anonymous", label: p.t("Anyone with the link") }, { id: "organization", label: p.t("My organisation") },
                      { id: "people", label: p.t("Specific people") }]
            current: root.audience
            onPicked: id => root.audience = id
        }
        Label_ { text: p.t("They can") }
        Segmented {
            name: p.t("They can")
            options: [{ id: "view", label: p.t("View") }, { id: "edit", label: p.t("Edit") }]
            current: root.kind
            onPicked: id => root.kind = id
        }
        Column {
            visible: root.audience === "people"
            width: parent.width
            spacing: 8
            Label_ { text: p.t("Email addresses") }
            Field { id: emails; placeholderText: p.t("Separated by commas"); Accessible.name: p.t("Email addresses") }
            Field { id: note; placeholderText: p.t("A message (optional)"); Accessible.name: p.t("Message") }
        }
        Column {
            visible: root.audience !== "people"
            width: parent.width
            spacing: 8
            Label_ { text: p.t("Expires (optional, YYYY-MM-DD)") }
            Field { id: expiry; placeholderText: "2027-01-31"; Accessible.name: p.t("Expiry date")
                    validator: RegularExpressionValidator { regularExpression: /^$|^\d{4}-\d{2}-\d{2}$/ } }
            Label_ { text: p.t("Password (optional; not every account allows it)") }
            Field { id: password; echoMode: TextInput.Password; Accessible.name: p.t("Link password") }
        }
        Text { visible: (root.cloud.link || "") !== ""; width: parent.width; elide: Text.ElideMiddle
               text: root.cloud.link || ""; color: Theme.accentText; font.pixelSize: Theme.px(13) }
        Row {
            anchors.right: parent.right
            spacing: 8
            PillButton { text: p.t("Manage Access…"); onClicked: p.activate("win.cloud-access-ask", root.info.path) }
            PillButton {
                text: root.audience === "people" ? p.t("Share") : p.t("Copy Link")
                primary: true
                onClicked: {
                    if (root.audience === "people")
                        p.activate("win.cloud-invite", JSON.stringify({ path: root.info.path, emails: emails.text.split(","),
                                                                        role: root.kind === "edit" ? "write" : "read", message: note.text }))
                    else
                        p.activate("win.cloud-share-link", JSON.stringify({ path: root.info.path, kind: root.kind, scope: root.audience,
                                                                            expiry: expiry.text ? expiry.text + "T23:59:59Z" : "",
                                                                            password: password.text }))
                }
            }
        }
    }
}
