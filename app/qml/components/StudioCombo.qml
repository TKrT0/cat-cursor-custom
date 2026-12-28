import QtQuick
import QtQuick.Controls

ComboBox {
    id: root
    property color bgColor: "#1A1E26"
    property color bgHoverColor: "#222732"
    property color popupBgColor: "#181C24"
    property color borderColor: "#272D3A"
    property color accentColor: "#E85D75"
    property color textPrimary: "#F2F4F8"
    property color textSecondary: "#9AA4B2"
    property int boundIndex: 0

    Binding {
        target: root
        property: "currentIndex"
        value: root.boundIndex
        when: !root.popup.visible
    }

    implicitHeight: 34
    font.pixelSize: 13

    background: Rectangle {
        radius: 8
        color: root.hovered || root.popup.visible ? root.bgHoverColor : root.bgColor
        border.width: 1
        border.color: root.popup.visible || root.activeFocus ? root.accentColor : root.borderColor
        Behavior on border.color { ColorAnimation { duration: 120 } }
    }

    contentItem: Text {
        leftPadding: 10
        rightPadding: 28
        text: root.displayText
        font: root.font
        color: root.textPrimary
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }

    indicator: SvgIcon {
        x: root.width - width - 10
        y: (root.height - height) / 2
        name: "chevron"
        size: 14
        color: root.textSecondary
    }

    delegate: ItemDelegate {
        width: root.width
        height: 32
        highlighted: root.highlightedIndex === index
        contentItem: Text {
            text: root.textRole ? (typeof modelData === "object" ? modelData[root.textRole] : model[root.textRole]) : modelData
            color: highlighted ? "#FFFFFF" : root.textPrimary
            font.pixelSize: 13
            font.weight: highlighted ? Font.DemiBold : Font.Normal
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            leftPadding: 6
        }
        background: Rectangle {
            radius: 6
            anchors.fill: parent
            anchors.margins: 2
            color: highlighted ? root.accentColor : "transparent"
        }
    }

    popup: Popup {
        y: root.height + 4
        width: root.width
        implicitHeight: Math.min(contentItem.implicitHeight + 8, 280)
        padding: 4

        background: Rectangle {
            radius: 10
            color: root.popupBgColor
            border.width: 1
            border.color: root.borderColor
        }

        contentItem: ListView {
            clip: true
            implicitHeight: contentHeight
            model: root.popup.visible ? root.delegateModel : null
            currentIndex: root.highlightedIndex
            ScrollIndicator.vertical: ScrollIndicator {}
        }
    }
}
