import QtQuick
import QtQuick.Layouts

Rectangle {
    id: root
    property string label: ""
    property string hex: "050505"
    property color surfaceColor: "#1A1E26"
    property color hoverColor: "#222732"
    property color borderColor: "#272D3A"
    property color accentColor: "#E85D75"
    property color textPrimary: "#F2F4F8"
    property color textSecondary: "#9AA4B2"
    signal clicked()

    implicitHeight: 46
    radius: 10
    color: ma.containsMouse ? root.hoverColor : root.surfaceColor
    border.width: 1
    border.color: ma.containsMouse ? root.accentColor : root.borderColor

    Behavior on color { ColorAnimation { duration: 120 } }
    Behavior on border.color { ColorAnimation { duration: 120 } }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        spacing: 10

        Rectangle {
            Layout.preferredWidth: 24
            Layout.preferredHeight: 24
            radius: 7
            color: "#" + (root.hex || "000000")
            border.width: 1.5
            border.color: "#44FFFFFF"
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            Text {
                text: root.label
                color: root.textPrimary
                font.pixelSize: 12
                font.weight: Font.Medium
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            Text {
                text: "#" + (root.hex || "000000").toUpperCase()
                color: root.textSecondary
                font.pixelSize: 10
                font.family: "monospace"
            }
        }
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
