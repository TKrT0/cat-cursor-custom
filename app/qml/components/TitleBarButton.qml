import QtQuick

Rectangle {
    id: root
    property string iconName: "close"
    property color iconColor: "#9AA4B2"
    property color iconHoverColor: "#F2F4F8"
    property color hoverBg: "#222732"
    property bool isDanger: false
    property string tip: ""
    signal clicked()

    implicitWidth: 30
    implicitHeight: 30
    radius: 8
    color: {
        if (ma.pressed) return isDanger ? "#C93535" : Qt.darker(hoverBg, 1.12)
        if (ma.containsMouse) return isDanger ? "#E04444" : hoverBg
        return "transparent"
    }

    Behavior on color { ColorAnimation { duration: 110 } }

    SvgIcon {
        anchors.centerIn: parent
        name: root.iconName
        size: 14
        strokeWidth: 1.8
        color: ma.containsMouse ? (root.isDanger ? "#FFFFFF" : root.iconHoverColor) : root.iconColor
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
