import QtQuick

Item {
    id: root
    property bool checked: false
    property color accentColor: "#E85D75"
    property color trackOffColor: "#272D3A"
    property color thumbColor: "#FFFFFF"
    signal toggled(bool checked)

    implicitWidth: 42
    implicitHeight: 24
    opacity: enabled ? 1.0 : 0.45

    Rectangle {
        id: track
        anchors.fill: parent
        radius: height / 2
        color: root.checked ? root.accentColor : root.trackOffColor
        border.width: root.activeFocus ? 2 : 0
        border.color: root.accentColor

        Behavior on color {
            ColorAnimation { duration: 150; easing.type: Easing.OutCubic }
        }

        Rectangle {
            id: thumb
            width: 18
            height: 18
            radius: 9
            y: 3
            x: root.checked ? (parent.width - width - 3) : 3
            color: root.thumbColor

            Behavior on x {
                NumberAnimation { duration: 150; easing.type: Easing.OutCubic }
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        enabled: root.enabled
        cursorShape: Qt.PointingHandCursor
        onClicked: root.toggled(!root.checked)
    }

    Keys.onSpacePressed: if (enabled) root.toggled(!root.checked)
    Keys.onReturnPressed: if (enabled) root.toggled(!root.checked)
}
