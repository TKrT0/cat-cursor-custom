import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    id: root
    property string label: ""
    property real from: 0
    property real to: 100
    property real value: 50
    property real stepSize: 1
    property string suffix: "%"
    property int decimals: 0
    property color accentColor: "#E85D75"
    property color trackColor: "#272D3A"
    property color textPrimary: "#F2F4F8"
    property color textSecondary: "#9AA4B2"
    property color badgeBg: "#222732"
    signal movedValue(real newValue)

    spacing: 6
    Layout.fillWidth: true

    RowLayout {
        Layout.fillWidth: true
        Text {
            text: root.label
            color: root.textPrimary
            font.pixelSize: 13
            font.weight: Font.Medium
            Layout.fillWidth: true
            elide: Text.ElideRight
        }
        Rectangle {
            radius: 6
            color: root.badgeBg
            implicitWidth: valTxt.implicitWidth + 12
            implicitHeight: 22
            Text {
                id: valTxt
                anchors.centerIn: parent
                text: (root.decimals > 0 ? root.value.toFixed(root.decimals) : Math.round(root.value)) + root.suffix
                color: root.textSecondary
                font.pixelSize: 11
                font.weight: Font.DemiBold
                font.family: "monospace"
            }
        }
    }

    Slider {
        id: slider
        Layout.fillWidth: true
        implicitHeight: 22
        from: root.from
        to: root.to
        stepSize: root.stepSize
        onMoved: root.movedValue(value)

        Binding {
            target: slider
            property: "value"
            value: root.value
            when: !slider.pressed
        }

        background: Rectangle {
            x: slider.leftPadding
            y: slider.topPadding + slider.availableHeight / 2 - height / 2
            width: slider.availableWidth
            height: 6
            radius: 3
            color: root.trackColor

            Rectangle {
                width: slider.visualPosition * parent.width
                height: parent.height
                radius: 3
                color: root.accentColor
            }
        }

        handle: Rectangle {
            x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width)
            y: slider.topPadding + slider.availableHeight / 2 - height / 2
            width: slider.pressed ? 18 : 16
            height: slider.pressed ? 18 : 16
            radius: width / 2
            color: "#FFFFFF"
            border.width: 2.5
            border.color: root.accentColor

            Behavior on width { NumberAnimation { duration: 100 } }
            Behavior on height { NumberAnimation { duration: 100 } }
        }
    }
}
