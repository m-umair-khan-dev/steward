import QtQuick

// Tabs (P11-T35): shown from two tabs on. Click a tab to switch, its ×
// (or a middle click) to close it, + for a new tab on this folder.
Rectangle {
    id: root
    property var tabs: []
    readonly property bool shown: tabs.length > 1
    visible: shown
    height: shown ? 40 : 0
    color: Theme.pane
    Accessible.role: Accessible.PageTabList
    Accessible.name: p.t("Tabs")

    Row {
        id: strip
        x: 16
        anchors.verticalCenter: parent.verticalCenter
        spacing: 4
        readonly property real each: Math.min(220, (root.width - 32 - addButton.width - 8) / Math.max(1, root.tabs.length) - 4)
        Repeater {
            model: root.tabs
            delegate: Rectangle {
                id: tab
                required property var modelData
                required property int index
                width: strip.each
                height: 32
                radius: 9
                color: modelData.active ? Theme.alpha(Theme.accent, 0.16) : (tabHover.hovered ? Theme.hover : Theme.track)
                Accessible.role: Accessible.PageTab
                Accessible.name: modelData.title
                Accessible.selected: !!modelData.active
                Accessible.onPressAction: p.activate("win.tab-select", String(index))
                Text {
                    x: 12
                    width: parent.width - 12 - closeButton.width - 6
                    anchors.verticalCenter: parent.verticalCenter
                    text: tab.modelData.title
                    elide: Text.ElideMiddle
                    color: Theme.ink
                    font.pixelSize: 13
                    font.weight: tab.modelData.active ? Font.DemiBold : Font.Normal
                }
                HoverHandler { id: tabHover }
                TapHandler { onTapped: p.activate("win.tab-select", String(tab.index)) }
                TapHandler { acceptedButtons: Qt.MiddleButton; onTapped: p.activate("win.tab-close", String(tab.index)) }
                IconButton {
                    id: closeButton
                    anchors.right: parent.right; anchors.rightMargin: 4
                    anchors.verticalCenter: parent.verticalCenter
                    width: 24; height: 24; iconSize: 12; flat: true; icon: "close"
                    label: p.t("Close tab ") + tab.modelData.title
                    onClicked: p.activate("win.tab-close", String(tab.index))
                }
            }
        }
        IconButton {
            id: addButton
            width: 32; height: 32; iconSize: 14; flat: true; icon: "plus"; label: p.t("New tab")
            onClicked: p.activate("win.new-tab", "")
        }
    }
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
}
