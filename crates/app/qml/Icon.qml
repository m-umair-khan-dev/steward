import QtQuick

// One of our own line icons (qml/icons), recoloured. With QtQuick.Effects
// (Qt 6.5+) the GPU tints it; on Qt 6.4 the SVG itself is recoloured
// (p.svgicon), which looks the same.
Item {
    id: root
    property string name: "folder"
    property color color: Theme.ink
    property int size: 18
    readonly property real raster: Math.max(2, Screen.devicePixelRatio)

    implicitWidth: size
    implicitHeight: size

    Image {
        id: image
        anchors.fill: parent
        source: !root.name ? "" : (Theme.effects ? "qrc:/icons/" + root.name + ".svg" : p.svgicon(root.name, root.color.toString()))
        // Drawn at the screen's pixel ratio, at least twice the size (P11-T22),
        // so line icons stay crisp on very high-DPI screens too.
        sourceSize: Qt.size(Math.ceil(root.size * root.raster), Math.ceil(root.size * root.raster))
        visible: !Theme.effects
        smooth: true
    }
    Loader {
        anchors.fill: parent
        active: Theme.effects
        source: "qrc:/fx/Tint.qml"
        onLoaded: {
            item.source = image
            item.colorizationColor = Qt.binding(() => root.color)
        }
    }
}
