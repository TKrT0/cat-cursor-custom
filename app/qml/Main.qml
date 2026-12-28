import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import CatCursor.Stage 1.0
import "components"

ApplicationWindow {
    id: root
    visible: false
    width: 1060
    height: 750
    minimumWidth: 880
    minimumHeight: 620
    title: "Cat Cursor"
    flags: Qt.Window | Qt.FramelessWindowHint
    color: "transparent"

    readonly property bool isMaximized: visibility === Window.Maximized
    property int activeTab: 0
    property int galleryFilter: 0 // 0=All, 1=Classic, 2=Heroes
    property string searchQuery: ""

    // Reactive localization helper (re-evaluates whenever langRevision changes)
    function t(key, fallback) {
        const _rev = studio.langRevision
        return studio.trText(key, fallback)
    }

    // Centralized semantic design tokens (Obsidian Atelier Dark & Warm Studio Light)
    QtObject {
        id: theme
        readonly property bool dark: studio.darkMode
        readonly property bool red: studio.redLook

        readonly property color bgWindow:      dark ? "#0F1115" : "#F3F1EC"
        readonly property color bgTitlebar:    dark ? "#12151B" : "#EAE6DE"
        readonly property color bgSidebar:     dark ? "#14171E" : "#EFECE5"
        readonly property color bgCard:        dark ? "#191D26" : "#FFFFFF"
        readonly property color bgCardSubtle:  dark ? "#1E232E" : "#F7F5F0"
        readonly property color bgHover:       dark ? "#242A36" : "#EAE6DE"
        readonly property color bgStage:       dark ? "#131720" : "#FAF8F4"
        readonly property color border:        dark ? "#262C39" : "#DCD6CA"
        readonly property color borderStrong:  dark ? "#343C4E" : "#C9C1B3"

        readonly property color textPrimary:   dark ? "#F2F4F8" : "#18181B"
        readonly property color textSecondary: dark ? "#9AA4B2" : "#57534E"
        readonly property color textMuted:     dark ? "#768193" : "#78716C"

        readonly property color accent:        red  ? (dark ? "#E85D75" : "#C23A54")
                                                    : (dark ? "#E5B437" : "#B8860B")
        readonly property color accentHover:   red  ? (dark ? "#F06E84" : "#A92D45")
                                                    : (dark ? "#F0C34B" : "#9E7208")
        readonly property color accentSoft:    red  ? (dark ? "#2D1A21" : "#FCEBEF")
                                                    : (dark ? "#2B2415" : "#FBF4DF")

        readonly property color success:       dark ? "#3DD68C" : "#16804A"
        readonly property color warning:       dark ? "#F0B429" : "#B45309"
        readonly property color danger:        dark ? "#F05252" : "#DC2626"
    }

    readonly property var filteredStyles: {
        const list = studio.styleList
        const q = root.searchQuery.trim().toLowerCase()
        const out = []
        for (let i = 0; i < list.length; ++i) {
            const it = list[i]
            if (root.galleryFilter === 1 && it.isHero) continue
            if (root.galleryFilter === 2 && !it.isHero) continue
            if (q.length > 0 && it.name.toLowerCase().indexOf(q) === -1 && it.id.toLowerCase().indexOf(q) === -1) continue
            out.push(it)
        }
        return out
    }

    readonly property var animalOptions: [
        { label: t("animal.cat", "Cat"), value: "cat" },
        { label: t("animal.fox", "Fox"), value: "fox" },
        { label: t("animal.bunny", "Bunny"), value: "bunny" },
        { label: t("animal.bear", "Bear"), value: "bear" },
        { label: t("animal.dog", "Dog"), value: "dog" },
        { label: t("animal.picture", "Picture / emoji"), value: "picture" }
    ]

    readonly property var patternOptions: [
        { label: t("pattern.solid", "Solid"), value: 0 },
        { label: t("pattern.tabby", "Tabby stripes"), value: 1 },
        { label: t("pattern.tuxedo", "Tuxedo"), value: 2 },
        { label: t("pattern.patches", "Patches"), value: 3 },
        { label: t("pattern.points", "Dark points"), value: 4 },
        { label: t("pattern.spots", "Spots"), value: 5 },
        { label: t("pattern.suit", "Hero suit and mask"), value: 6 },
        { label: t("pattern.hood", "Hero suit and hood"), value: 7 }
    ]

    readonly property var accessoryOptions: [
        { label: t("wear.none", "None"), value: "none" },
        { label: t("wear.collar", "Collar and bell"), value: "collar" },
        { label: t("wear.bow", "Bow"), value: "bow" },
        { label: t("wear.santa", "Santa hat"), value: "santa" },
        { label: t("wear.cape", "Cape"), value: "cape" }
    ]

    readonly property var powerOptions: [
        { label: t("power.none", "None"), value: "none" },
        { label: t("power.lightning", "Lightning"), value: "lightning" },
        { label: t("power.fire", "Fire"), value: "fire" },
        { label: t("power.ice", "Ice"), value: "ice" },
        { label: t("power.quake", "Earthquake"), value: "quake" },
        { label: t("power.shadow", "Shadow"), value: "shadow" },
        { label: t("power.stars", "Stardust"), value: "stars" }
    ]

    readonly property var toyOptions: [
        { label: t("toy.none", "Nothing"), value: 0 },
        { label: t("toy.any", "Surprise me"), value: 1 },
        { label: t("toy.yarn", "Yarn ball"), value: 2 },
        { label: t("toy.mouse", "Wind-up mouse"), value: 3 },
        { label: t("toy.feather", "Feather"), value: 4 },
        { label: t("toy.fish", "Plush fish"), value: 5 }
    ]

    function findIndexByValue(arr, val) {
        for (let i = 0; i < arr.length; ++i) {
            if (arr[i].value === val) return i
        }
        return 0
    }

    onClosing: function(close) {
        studio.saveAll()
        root.hide()
        close.accepted = false
    }

    // ---- Main Frameless CSD Shell ----
    Rectangle {
        id: shell
        anchors.fill: parent
        radius: root.isMaximized ? 0 : 12
        color: theme.bgWindow
        border.width: root.isMaximized ? 0 : 1
        border.color: theme.border
        clip: true

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            // =================================================================
            // CUSTOM CLIENT-SIDE TITLE BAR (Overrides KDE SSD window bar)
            // =================================================================
            Rectangle {
                id: titleBar
                Layout.fillWidth: true
                Layout.preferredHeight: 48
                color: theme.bgTitlebar

                // Native Wayland/X11 drag-to-move & double-click maximize
                MouseArea {
                    anchors.fill: parent
                    onPressed: root.startSystemMove()
                    onDoubleClicked: {
                        if (root.isMaximized) root.showNormal()
                        else root.showMaximized()
                    }
                }

                // Bottom hairline separator
                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: theme.border
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 10
                    spacing: 10

                    // App brand mark
                    Image {
                        source: "image://avatar/" + studio.selectedId + "?v=" + studio.avatarRevision
                        sourceSize.width: 48
                        sourceSize.height: 48
                        Layout.preferredWidth: 24
                        Layout.preferredHeight: 24
                        smooth: true
                    }

                    Text {
                        text: "Cat Cursor"
                        color: theme.textPrimary
                        font.pixelSize: 14
                        font.weight: Font.Bold
                    }

                    // Live KWin status badge
                    Rectangle {
                        radius: 10
                        color: {
                            if (!studio.kwinLoaded) return theme.bgCardSubtle
                            if (studio.kwinOutdated) return Qt.rgba(0.94, 0.71, 0.16, 0.16)
                            return studio.enabled ? Qt.rgba(0.24, 0.84, 0.55, 0.14) : theme.bgCardSubtle
                        }
                        border.width: 1
                        border.color: {
                            if (!studio.kwinLoaded) return theme.border
                            if (studio.kwinOutdated) return theme.warning
                            return studio.enabled ? theme.success : theme.border
                        }
                        implicitWidth: statusRow.implicitWidth + 16
                        implicitHeight: 22

                        RowLayout {
                            id: statusRow
                            anchors.centerIn: parent
                            spacing: 6
                            Rectangle {
                                Layout.preferredWidth: 7
                                Layout.preferredHeight: 7
                                radius: 4
                                color: {
                                    if (!studio.kwinLoaded) return theme.textMuted
                                    if (studio.kwinOutdated) return theme.warning
                                    return studio.enabled ? theme.success : theme.textMuted
                                }
                            }
                            Text {
                                text: {
                                    if (!studio.kwinLoaded) return "KWin offline"
                                    if (studio.kwinOutdated) return "Reload needed"
                                    return studio.enabled ? t("state.on", "On") : t("state.off", "Off")
                                }
                                color: theme.textPrimary
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    // Throw Yarn quick action
                    Rectangle {
                        radius: 8
                        color: yarnMa.containsMouse ? theme.bgHover : theme.bgCard
                        border.width: 1
                        border.color: yarnMa.containsMouse ? theme.accent : theme.border
                        implicitWidth: yarnRow.implicitWidth + 18
                        implicitHeight: 30
                        Behavior on color { ColorAnimation { duration: 110 } }

                        RowLayout {
                            id: yarnRow
                            anchors.centerIn: parent
                            spacing: 6
                            SvgIcon { name: "yarn"; size: 14; color: theme.accent }
                            Text {
                                text: t("menu.yarnThrow", "Throw a ball of yarn")
                                color: theme.textPrimary
                                font.pixelSize: 12
                                font.weight: Font.Medium
                            }
                        }
                        MouseArea {
                            id: yarnMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: studio.toggleYarn()
                        }
                    }

                    // Accent look swatch toggle (Yarn Rose / Gold)
                    Rectangle {
                        Layout.preferredWidth: 30
                        Layout.preferredHeight: 30
                        radius: 8
                        color: lookMa.containsMouse ? theme.bgHover : theme.bgCard
                        border.width: 1
                        border.color: theme.border
                        Rectangle {
                            anchors.centerIn: parent
                            width: 12
                            height: 12
                            radius: 6
                            color: theme.accent
                        }
                        MouseArea {
                            id: lookMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: studio.redLook = !studio.redLook
                        }
                        ToolTip.visible: lookMa.containsMouse
                        ToolTip.text: t("look.title", "Accent colour")
                    }

                    // Dark / Light Studio theme toggle
                    TitleBarButton {
                        iconName: studio.darkMode ? "sun" : "moon"
                        iconColor: theme.textSecondary
                        iconHoverColor: theme.textPrimary
                        hoverBg: theme.bgHover
                        onClicked: studio.darkMode = !studio.darkMode
                    }

                    // Language selector
                    StudioCombo {
                        id: langCombo
                        Layout.preferredWidth: 118
                        implicitHeight: 30
                        bgColor: theme.bgCard
                        bgHoverColor: theme.bgHover
                        popupBgColor: theme.bgCard
                        borderColor: theme.border
                        accentColor: theme.accent
                        textPrimary: theme.textPrimary
                        textSecondary: theme.textSecondary
                        model: studio.languageOptions
                        textRole: "name"
                        boundIndex: {
                            const opts = studio.languageOptions
                            for (let i = 0; i < opts.length; ++i) {
                                if (opts[i].id === studio.language) return i
                            }
                            return 0
                        }
                        onActivated: function(idx) {
                            if (idx >= 0 && idx < studio.languageOptions.length) {
                                studio.language = studio.languageOptions[idx].id
                            }
                        }
                    }

                    // Divider before window controls
                    Rectangle {
                        Layout.preferredWidth: 1
                        Layout.preferredHeight: 18
                        color: theme.border
                        Layout.leftMargin: 2
                        Layout.rightMargin: 2
                    }

                    // Custom CSD Window Controls (Minimize, Maximize/Restore, Close-to-tray)
                    TitleBarButton {
                        iconName: "minimize"
                        iconColor: theme.textSecondary
                        iconHoverColor: theme.textPrimary
                        hoverBg: theme.bgHover
                        onClicked: root.showMinimized()
                    }
                    TitleBarButton {
                        iconName: root.isMaximized ? "restore" : "maximize"
                        iconColor: theme.textSecondary
                        iconHoverColor: theme.textPrimary
                        hoverBg: theme.bgHover
                        onClicked: {
                            if (root.isMaximized) root.showNormal()
                            else root.showMaximized()
                        }
                    }
                    TitleBarButton {
                        iconName: "close"
                        iconColor: theme.textSecondary
                        iconHoverColor: "#FFFFFF"
                        hoverBg: theme.bgHover
                        isDanger: true
                        onClicked: {
                            studio.saveAll()
                            root.hide()
                        }
                    }
                }
            }

            // =================================================================
            // MAIN BODY SPLIT (Left Character Gallery + Right Inspector)
            // =================================================================
            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 0

                // ---- LEFT SIDEBAR: CHARACTER GALLERY ----
                Rectangle {
                    Layout.preferredWidth: 278
                    Layout.fillHeight: true
                    color: theme.bgSidebar

                    // Right border hairline
                    Rectangle {
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.right: parent.right
                        width: 1
                        color: theme.border
                    }

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 10

                        // Search box
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 34
                            radius: 9
                            color: theme.bgCard
                            border.width: 1
                            border.color: searchInput.activeFocus ? theme.accent : theme.border

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 8
                                spacing: 7
                                SvgIcon { name: "search"; size: 14; color: theme.textMuted }
                                TextInput {
                                    id: searchInput
                                    Layout.fillWidth: true
                                    color: theme.textPrimary
                                    font.pixelSize: 13
                                    clip: true
                                    selectByMouse: true
                                    onTextChanged: root.searchQuery = text
                                    Text {
                                        anchors.fill: parent
                                        verticalAlignment: Text.AlignVCenter
                                        text: t("gallery.title", "Styles") + "…"
                                        color: theme.textMuted
                                        font.pixelSize: 13
                                        visible: searchInput.text.length === 0
                                    }
                                }
                            }
                        }

                        // Filter pills (All / Classic / Heroes)
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 32
                            radius: 9
                            color: theme.bgCardSubtle
                            border.width: 1
                            border.color: theme.border

                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: 3
                                spacing: 3
                                Repeater {
                                    model: [
                                        { label: "All", idx: 0 },
                                        { label: "Classic", idx: 1 },
                                        { label: "Heroes", idx: 2 }
                                    ]
                                    delegate: Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        radius: 6
                                        color: root.galleryFilter === modelData.idx ? theme.bgCard : "transparent"
                                        border.width: root.galleryFilter === modelData.idx ? 1 : 0
                                        border.color: theme.border
                                        Text {
                                            anchors.centerIn: parent
                                            text: modelData.label
                                            color: root.galleryFilter === modelData.idx ? theme.textPrimary : theme.textSecondary
                                            font.pixelSize: 12
                                            font.weight: root.galleryFilter === modelData.idx ? Font.DemiBold : Font.Medium
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.galleryFilter = modelData.idx
                                        }
                                    }
                                }
                            }
                        }

                        // Character ListView
                        ListView {
                            id: galleryList
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: 4
                            model: root.filteredStyles
                            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                            delegate: Rectangle {
                                readonly property bool selected: modelData.id === studio.selectedId
                                width: galleryList.width - 4
                                height: 46
                                radius: 10
                                color: selected ? theme.accentSoft : (rowMa.containsMouse ? theme.bgHover : "transparent")
                                border.width: 1
                                border.color: selected ? theme.accent : "transparent"

                                Behavior on color { ColorAnimation { duration: 110 } }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 10
                                    spacing: 10

                                    // Active pill indicator
                                    Rectangle {
                                        Layout.preferredWidth: 3
                                        Layout.preferredHeight: selected ? 20 : 0
                                        radius: 2
                                        color: theme.accent
                                        Behavior on Layout.preferredHeight { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
                                    }

                                    Image {
                                        source: "image://avatar/" + modelData.id + "?v=" + studio.avatarRevision
                                        sourceSize.width: 56
                                        sourceSize.height: 56
                                        Layout.preferredWidth: 28
                                        Layout.preferredHeight: 28
                                        smooth: true
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 1
                                        Text {
                                            text: modelData.name
                                            color: selected ? theme.textPrimary : theme.textPrimary
                                            font.pixelSize: 13
                                            font.weight: selected ? Font.DemiBold : Font.Medium
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                        Text {
                                            text: modelData.isCustom ? "Custom" : (modelData.isHero ? "Hero" : modelData.animal)
                                            color: theme.textMuted
                                            font.pixelSize: 10
                                            font.capitalization: Font.Capitalize
                                        }
                                    }

                                    SvgIcon {
                                        visible: modelData.isHero
                                        name: "bolt"
                                        size: 14
                                        color: modelData.accent
                                    }

                                    SvgIcon {
                                        visible: modelData.isCustom
                                        name: "sparkle"
                                        size: 13
                                        color: theme.accent
                                    }
                                }

                                MouseArea {
                                    id: rowMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.selectStyle(modelData.id)
                                }
                            }
                        }

                        // Gallery tools: Surprise / Copy / Delete
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 32
                                radius: 8
                                color: surMa.containsMouse ? theme.bgHover : theme.bgCard
                                border.width: 1
                                border.color: theme.border
                                RowLayout {
                                    anchors.centerIn: parent
                                    spacing: 5
                                    SvgIcon { name: "dice"; size: 13; color: theme.accent }
                                    Text {
                                        text: t("gallery.surprise", "Surprise me")
                                        color: theme.textPrimary
                                        font.pixelSize: 12
                                        font.weight: Font.Medium
                                    }
                                }
                                MouseArea {
                                    id: surMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.surpriseMe()
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 34
                                Layout.preferredHeight: 32
                                radius: 8
                                color: dupMa.containsMouse ? theme.bgHover : theme.bgCard
                                border.width: 1
                                border.color: theme.border
                                SvgIcon { anchors.centerIn: parent; name: "copy"; size: 14; color: theme.textSecondary }
                                MouseArea {
                                    id: dupMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.duplicateCurrent()
                                }
                                ToolTip.visible: dupMa.containsMouse
                                ToolTip.text: t("gallery.copy", "Copy this style")
                            }

                            Rectangle {
                                Layout.preferredWidth: 34
                                Layout.preferredHeight: 32
                                radius: 8
                                opacity: studio.isCurrentBuiltin ? 0.35 : 1.0
                                color: (!studio.isCurrentBuiltin && delMa.containsMouse) ? Qt.rgba(0.94, 0.32, 0.32, 0.18) : theme.bgCard
                                border.width: 1
                                border.color: (!studio.isCurrentBuiltin && delMa.containsMouse) ? theme.danger : theme.border
                                SvgIcon {
                                    anchors.centerIn: parent
                                    name: "trash"
                                    size: 14
                                    color: (!studio.isCurrentBuiltin && delMa.containsMouse) ? theme.danger : theme.textSecondary
                                }
                                MouseArea {
                                    id: delMa
                                    anchors.fill: parent
                                    enabled: !studio.isCurrentBuiltin
                                    hoverEnabled: true
                                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                    onClicked: studio.deleteCurrent()
                                }
                                ToolTip.visible: delMa.containsMouse && !studio.isCurrentBuiltin
                                ToolTip.text: t("gallery.delete", "Delete")
                            }
                        }

                        // Primary Master Toggle CTA Card
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 62
                            radius: 11
                            color: studio.enabled ? (pwrMa.containsMouse ? theme.accentHover : theme.accent)
                                                  : (pwrMa.containsMouse ? theme.bgHover : theme.bgCard)
                            border.width: studio.enabled ? 0 : 1
                            border.color: theme.borderStrong

                            Behavior on color { ColorAnimation { duration: 140 } }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 14
                                anchors.rightMargin: 14
                                spacing: 10

                                Rectangle {
                                    Layout.preferredWidth: 34
                                    Layout.preferredHeight: 34
                                    radius: 9
                                    color: studio.enabled ? Qt.rgba(1, 1, 1, 0.18) : theme.bgCardSubtle
                                    SvgIcon {
                                        anchors.centerIn: parent
                                        name: "power"
                                        size: 17
                                        strokeWidth: 2.0
                                        color: studio.enabled ? "#FFFFFF" : theme.textPrimary
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1
                                    Text {
                                        text: studio.enabled ? t("menu.off", "Turn off") : t("menu.on", "Turn on")
                                        color: studio.enabled ? "#FFFFFF" : theme.textPrimary
                                        font.pixelSize: 14
                                        font.weight: Font.Bold
                                    }
                                    Text {
                                        text: "Ctrl + Alt + Shift + C"
                                        color: studio.enabled ? Qt.rgba(1, 1, 1, 0.78) : theme.textMuted
                                        font.pixelSize: 11
                                        font.family: "monospace"
                                    }
                                }
                            }

                            MouseArea {
                                id: pwrMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: studio.toggleEnabled()
                            }
                        }
                    }
                }

                // ---- RIGHT WORKSPACE: LIVE GPU STAGE + INSPECTOR ----
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.margins: 16
                    spacing: 12

                    // HERO LIVE GPU CHARACTER STAGE
                    Rectangle {
                        id: stageCard
                        Layout.fillWidth: true
                        Layout.preferredHeight: 248
                        radius: 14
                        color: theme.bgStage
                        border.width: 1
                        border.color: theme.border
                        clip: true

                        // Subtle studio horizon glow
                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: -40
                            width: 380
                            height: 140
                            radius: 70
                            color: theme.accent
                            opacity: theme.dark ? 0.09 : 0.06
                        }

                        CatStageItem {
                            id: stage
                            anchors.fill: parent
                            anchors.bottomMargin: 34
                            styleJson: studio.currentStyleJson
                            saysText: studio.currentSaysText
                            toyId: studio.toyId
                            redLook: studio.redLook
                            darkMode: studio.darkMode
                            onStageInteracted: function(actId, animalId) {
                                studio.playStageSound(actId, animalId)
                            }
                        }

                        // Top-left character identity tag
                        ColumnLayout {
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.margins: 14
                            spacing: 2
                            Text {
                                text: studio.currentDisplayName
                                color: theme.textPrimary
                                font.pixelSize: 16
                                font.weight: Font.Bold
                            }
                            Text {
                                text: studio.isCurrentBuiltin
                                      ? t("edit.copyNote", "Change anything to start your own copy.")
                                      : "Custom style"
                                color: theme.textMuted
                                font.pixelSize: 11
                            }
                        }

                        // Top-right interaction hint pill
                        Rectangle {
                            anchors.top: parent.top
                            anchors.right: parent.right
                            anchors.margins: 12
                            radius: 8
                            color: theme.bgCard
                            border.width: 1
                            border.color: theme.border
                            opacity: 0.9
                            implicitWidth: hintTxt.implicitWidth + 16
                            implicitHeight: 24
                            Text {
                                id: hintTxt
                                anchors.centerIn: parent
                                text: t("stage.turn", "Drag to turn") + " · Click · Scroll"
                                color: theme.textSecondary
                                font.pixelSize: 11
                            }
                        }

                        // Bottom Action Demo Chip Strip
                        Row {
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 10
                            spacing: 6

                            Repeater {
                                model: [
                                    { label: t("move.walk", "Walk"), id: 1, sfx: false },
                                    { label: t("move.run", "Run"), id: 2, sfx: false },
                                    { label: t("move.sit", "Sit"), id: 3, sfx: false },
                                    { label: t("move.sleep", "Sleep"), id: 5, sfx: false },
                                    { label: t("move.purr", "Purr"), id: 12, sfx: true },
                                    { label: t("move.fall", "Fall"), id: 11, sfx: true },
                                    { label: t("move.meow", "Talk"), id: 14, sfx: true },
                                    { label: t("move.play", "Play"), id: 16, sfx: false }
                                ]
                                delegate: Rectangle {
                                    height: 26
                                    width: chipTxt.implicitWidth + 18
                                    radius: 13
                                    color: chipMa.pressed ? theme.accent : (chipMa.containsMouse ? theme.bgHover : theme.bgCard)
                                    border.width: 1
                                    border.color: chipMa.containsMouse ? theme.accent : theme.border
                                    Behavior on color { ColorAnimation { duration: 100 } }

                                    Text {
                                        id: chipTxt
                                        anchors.centerIn: parent
                                        text: modelData.label
                                        color: chipMa.pressed ? "#FFFFFF" : theme.textPrimary
                                        font.pixelSize: 11
                                        font.weight: Font.Medium
                                    }
                                    MouseArea {
                                        id: chipMa
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            stage.playAct(modelData.id)
                                            if (modelData.sfx) {
                                                const a = studio.currentStyleMap.animal || "cat"
                                                const aid = a === "fox" ? 1 : a === "bunny" ? 2 : a === "bear" ? 3 : a === "dog" ? 4 : a === "picture" ? 5 : 0
                                                studio.playStageSound(modelData.id, aid)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // SEGMENTED SECTION NAVIGATION
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40
                        radius: 11
                        color: theme.bgSidebar
                        border.width: 1
                        border.color: theme.border

                        RowLayout {
                            anchors.fill: parent
                            anchors.margins: 4
                            spacing: 4

                            Repeater {
                                model: [
                                    { label: t("tab.style", "Style"), icon: "palette", idx: 0 },
                                    { label: t("edit.shape", "Shape") + " & " + t("edit.power", "Power"), icon: "sliders", idx: 1 },
                                    { label: t("tab.cursor", "Cursor") + " & " + t("cursor.sounds", "Sounds"), icon: "cursor", idx: 2 }
                                ]
                                delegate: Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 8
                                    color: root.activeTab === modelData.idx ? theme.bgCard : (tabMa.containsMouse ? theme.bgHover : "transparent")
                                    border.width: root.activeTab === modelData.idx ? 1 : 0
                                    border.color: theme.border
                                    Behavior on color { ColorAnimation { duration: 120 } }

                                    RowLayout {
                                        anchors.centerIn: parent
                                        spacing: 7
                                        SvgIcon {
                                            name: modelData.icon
                                            size: 14
                                            color: root.activeTab === modelData.idx ? theme.accent : theme.textSecondary
                                        }
                                        Text {
                                            text: modelData.label
                                            color: root.activeTab === modelData.idx ? theme.textPrimary : theme.textSecondary
                                            font.pixelSize: 13
                                            font.weight: root.activeTab === modelData.idx ? Font.DemiBold : Font.Medium
                                        }
                                    }

                                    MouseArea {
                                        id: tabMa
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.activeTab = modelData.idx
                                    }
                                }
                            }
                        }
                    }

                    // SCROLLABLE INSPECTOR STACK
                    StackLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        currentIndex: root.activeTab

                        // =====================================================
                        // TAB 0: APPEARANCE & COLORS
                        // =====================================================
                        ScrollView {
                            id: tab0Scroll
                            clip: true
                            contentWidth: availableWidth
                            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                            ColumnLayout {
                                width: tab0Scroll.availableWidth
                                spacing: 12

                                // Identity & Species card
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: idCol.implicitHeight + 28
                                    radius: 12
                                    color: theme.bgCard
                                    border.width: 1
                                    border.color: theme.border

                                    GridLayout {
                                        id: idCol
                                        anchors.fill: parent
                                        anchors.margins: 14
                                        columns: 2
                                        columnSpacing: 14
                                        rowSpacing: 10

                                        // Name
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 5
                                            Text { text: t("edit.name", "Name"); color: theme.textSecondary; font.pixelSize: 12; font.weight: Font.Medium }
                                            Rectangle {
                                                Layout.fillWidth: true
                                                Layout.preferredHeight: 34
                                                radius: 8
                                                color: theme.bgCardSubtle
                                                border.width: 1
                                                border.color: nameField.activeFocus ? theme.accent : theme.border
                                                TextInput {
                                                    id: nameField
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 10
                                                    anchors.rightMargin: 10
                                                    verticalAlignment: Text.AlignVCenter
                                                    color: theme.textPrimary
                                                    font.pixelSize: 13
                                                    selectByMouse: true
                                                    onEditingFinished: {
                                                        if (text.trim().length > 0 && text.trim() !== studio.currentStyleMap.name) {
                                                            studio.setStyleField("name", text.trim())
                                                        }
                                                    }
                                                    Binding {
                                                        target: nameField
                                                        property: "text"
                                                        value: studio.currentStyleMap.name || ""
                                                        when: !nameField.activeFocus
                                                    }
                                                }
                                            }
                                        }

                                        // Species
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 5
                                            Text { text: t("edit.character", "Character"); color: theme.textSecondary; font.pixelSize: 12; font.weight: Font.Medium }
                                            StudioCombo {
                                                Layout.fillWidth: true
                                                bgColor: theme.bgCardSubtle
                                                bgHoverColor: theme.bgHover
                                                popupBgColor: theme.bgCard
                                                borderColor: theme.border
                                                accentColor: theme.accent
                                                textPrimary: theme.textPrimary
                                                textSecondary: theme.textSecondary
                                                model: root.animalOptions
                                                textRole: "label"
                                                boundIndex: root.findIndexByValue(root.animalOptions, studio.currentStyleMap.animal || "cat")
                                                onActivated: function(idx) {
                                                    studio.setStyleField("animal", root.animalOptions[idx].value)
                                                }
                                            }
                                        }

                                        // Pattern
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 5
                                            Text { text: t("edit.pattern", "Pattern"); color: theme.textSecondary; font.pixelSize: 12; font.weight: Font.Medium }
                                            StudioCombo {
                                                Layout.fillWidth: true
                                                bgColor: theme.bgCardSubtle
                                                bgHoverColor: theme.bgHover
                                                popupBgColor: theme.bgCard
                                                borderColor: theme.border
                                                accentColor: theme.accent
                                                textPrimary: theme.textPrimary
                                                textSecondary: theme.textSecondary
                                                model: root.patternOptions
                                                textRole: "label"
                                                boundIndex: root.findIndexByValue(root.patternOptions, studio.currentStyleMap.pattern || 0)
                                                onActivated: function(idx) {
                                                    studio.setStyleField("pattern", root.patternOptions[idx].value)
                                                }
                                            }
                                        }

                                        // Voice bubble word
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 5
                                            Text { text: t("edit.says", "Says"); color: theme.textSecondary; font.pixelSize: 12; font.weight: Font.Medium }
                                            Rectangle {
                                                Layout.fillWidth: true
                                                Layout.preferredHeight: 34
                                                radius: 8
                                                color: theme.bgCardSubtle
                                                border.width: 1
                                                border.color: wordField.activeFocus ? theme.accent : theme.border
                                                TextInput {
                                                    id: wordField
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 10
                                                    anchors.rightMargin: 10
                                                    verticalAlignment: Text.AlignVCenter
                                                    color: theme.textPrimary
                                                    font.pixelSize: 13
                                                    selectByMouse: true
                                                    onEditingFinished: studio.setStyleField("word", text)
                                                    Binding {
                                                        target: wordField
                                                        property: "text"
                                                        value: studio.currentStyleMap.word || "MEOW!"
                                                        when: !wordField.activeFocus
                                                    }
                                                }
                                            }
                                        }

                                        // Nose switch + Custom Picture row
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10
                                            Text {
                                                text: t("edit.nose", "Nose")
                                                color: theme.textPrimary
                                                font.pixelSize: 13
                                                font.weight: Font.Medium
                                                Layout.fillWidth: true
                                            }
                                            StudioSwitch {
                                                checked: !!studio.currentStyleMap.nose
                                                accentColor: theme.accent
                                                trackOffColor: theme.borderStrong
                                                onToggled: function(v) { studio.setStyleField("nose", v) }
                                            }
                                        }

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Rectangle {
                                                Layout.preferredWidth: 48
                                                Layout.preferredHeight: 32
                                                radius: 8
                                                color: theme.bgCardSubtle
                                                border.width: 1
                                                border.color: emojiField.activeFocus ? theme.accent : theme.border
                                                TextInput {
                                                    id: emojiField
                                                    anchors.fill: parent
                                                    horizontalAlignment: Text.AlignHCenter
                                                    verticalAlignment: Text.AlignVCenter
                                                    color: theme.textPrimary
                                                    font.pixelSize: 16
                                                    maximumLength: 8
                                                    onTextEdited: {
                                                        if (text.length > 0) studio.setStyleField("emoji", text)
                                                    }
                                                    Binding {
                                                        target: emojiField
                                                        property: "text"
                                                        value: studio.currentStyleMap.emoji || "🐸"
                                                        when: !emojiField.activeFocus
                                                    }
                                                }
                                            }
                                            Rectangle {
                                                Layout.fillWidth: true
                                                Layout.preferredHeight: 32
                                                radius: 8
                                                color: imgMa.containsMouse ? theme.bgHover : theme.bgCardSubtle
                                                border.width: 1
                                                border.color: theme.border
                                                RowLayout {
                                                    anchors.centerIn: parent
                                                    spacing: 6
                                                    SvgIcon { name: "image"; size: 13; color: theme.textSecondary }
                                                    Text {
                                                        text: t("edit.ownPicture", "Use my own picture…")
                                                        color: theme.textPrimary
                                                        font.pixelSize: 12
                                                        font.weight: Font.Medium
                                                        elide: Text.ElideRight
                                                    }
                                                }
                                                MouseArea {
                                                    id: imgMa
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: studio.chooseCustomImage()
                                                }
                                            }
                                            Rectangle {
                                                Layout.preferredWidth: 32
                                                Layout.preferredHeight: 32
                                                radius: 8
                                                visible: (studio.currentStyleMap.imageFile || "").length > 0
                                                color: clrMa.containsMouse ? theme.bgHover : theme.bgCardSubtle
                                                border.width: 1
                                                border.color: theme.border
                                                SvgIcon { anchors.centerIn: parent; name: "close"; size: 12; color: theme.textSecondary }
                                                MouseArea {
                                                    id: clrMa
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: studio.clearCustomImage()
                                                }
                                            }
                                        }
                                    }
                                }

                                // Color Palette Swatches Card
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: swCol.implicitHeight + 28
                                    radius: 12
                                    color: theme.bgCard
                                    border.width: 1
                                    border.color: theme.border

                                    ColumnLayout {
                                        id: swCol
                                        anchors.fill: parent
                                        anchors.margins: 14
                                        spacing: 10

                                        Text {
                                            text: t("edit.coat", "Coat") + " & " + t("edit.face", "Face")
                                            color: theme.textSecondary
                                            font.pixelSize: 12
                                            font.weight: Font.DemiBold
                                        }

                                        GridLayout {
                                            Layout.fillWidth: true
                                            columns: 4
                                            columnSpacing: 8
                                            rowSpacing: 8

                                            Repeater {
                                                model: [
                                                    { label: t("edit.mainColour", "Main colour"), key: "fur" },
                                                    { label: t("edit.secondColour", "Second colour"), key: "fur2" },
                                                    { label: t("edit.eyes", "Eyes"), key: "eye" },
                                                    { label: t("edit.pupils", "Pupils"), key: "pupil" },
                                                    { label: t("edit.edgeColour", "Edge colour"), key: "outline" },
                                                    { label: t("edit.insideEars", "Inside of ears"), key: "inner" },
                                                    { label: t("edit.powerColour", "Power colour"), key: "accent" },
                                                    { label: t("edit.itsColour", "Accessory"), key: "accessoryColor" }
                                                ]
                                                delegate: ColorSwatch {
                                                    Layout.fillWidth: true
                                                    label: modelData.label
                                                    hex: studio.currentStyleMap[modelData.key] || "000000"
                                                    surfaceColor: theme.bgCardSubtle
                                                    hoverColor: theme.bgHover
                                                    borderColor: theme.border
                                                    accentColor: theme.accent
                                                    textPrimary: theme.textPrimary
                                                    textSecondary: theme.textSecondary
                                                    onClicked: studio.pickColor(modelData.key)
                                                }
                                            }
                                        }
                                    }
                                }

                                Item { Layout.preferredHeight: 8 }
                            }
                        }

                        // =====================================================
                        // TAB 1: PROPORTIONS & HERO POWERS
                        // =====================================================
                        ScrollView {
                            id: tab1Scroll
                            clip: true
                            contentWidth: availableWidth
                            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                            ColumnLayout {
                                width: tab1Scroll.availableWidth
                                spacing: 12

                                // Proportions Sliders Card
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: propGrid.implicitHeight + 28
                                    radius: 12
                                    color: theme.bgCard
                                    border.width: 1
                                    border.color: theme.border

                                    GridLayout {
                                        id: propGrid
                                        anchors.fill: parent
                                        anchors.margins: 14
                                        columns: 2
                                        columnSpacing: 18
                                        rowSpacing: 12

                                        StudioSlider {
                                            label: t("edit.body", "Body")
                                            from: 75; to: 135; value: Math.round((studio.currentStyleMap.chub || 1.0) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("chub", v / 100.0) }
                                        }
                                        StudioSlider {
                                            label: t("edit.head", "Head")
                                            from: 80; to: 130; value: Math.round((studio.currentStyleMap.head || 1.0) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("head", v / 100.0) }
                                        }
                                        StudioSlider {
                                            label: t("edit.ears", "Ears")
                                            from: 60; to: 145; value: Math.round((studio.currentStyleMap.ears || 1.0) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("ears", v / 100.0) }
                                        }
                                        StudioSlider {
                                            label: t("edit.tail", "Tail")
                                            from: 50; to: 140; value: Math.round((studio.currentStyleMap.tail || 1.0) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("tail", v / 100.0) }
                                        }
                                        StudioSlider {
                                            label: t("edit.fluff", "Tail fluff")
                                            from: 80; to: 280; value: Math.round((studio.currentStyleMap.fluff || 1.0) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("fluff", v / 100.0) }
                                        }
                                        StudioSlider {
                                            label: t("edit.eyeSize", "Eye size")
                                            from: 65; to: 135; value: Math.round((studio.currentStyleMap.eyeSize || 1.0) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("eyeSize", v / 100.0) }
                                        }
                                        StudioSlider {
                                            label: t("edit.pupilSize", "Pupil size")
                                            from: 40; to: 95; value: Math.round((studio.currentStyleMap.pupilSize || 0.68) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("pupilSize", v / 100.0) }
                                        }
                                        StudioSlider {
                                            label: t("edit.edgeWidth", "Edge width")
                                            from: 0; to: 180; value: Math.round((studio.currentStyleMap.outlineWidth !== undefined ? studio.currentStyleMap.outlineWidth : 1.0) * 100)
                                            accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                            onMovedValue: function(v) { studio.setStyleField("outlineWidth", v / 100.0) }
                                        }
                                    }
                                }

                                // Accessories & Hero Power Card
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: heroGrid.implicitHeight + 28
                                    radius: 12
                                    color: theme.bgCard
                                    border.width: 1
                                    border.color: theme.border

                                    GridLayout {
                                        id: heroGrid
                                        anchors.fill: parent
                                        anchors.margins: 14
                                        columns: 2
                                        columnSpacing: 16
                                        rowSpacing: 8

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 5
                                            Text { text: t("edit.wearing", "Wearing"); color: theme.textSecondary; font.pixelSize: 12; font.weight: Font.Medium }
                                            StudioCombo {
                                                Layout.fillWidth: true
                                                bgColor: theme.bgCardSubtle
                                                bgHoverColor: theme.bgHover
                                                popupBgColor: theme.bgCard
                                                borderColor: theme.border
                                                accentColor: theme.accent
                                                textPrimary: theme.textPrimary
                                                textSecondary: theme.textSecondary
                                                model: root.accessoryOptions
                                                textRole: "label"
                                                boundIndex: root.findIndexByValue(root.accessoryOptions, studio.currentStyleMap.accessory || "none")
                                                onActivated: function(idx) {
                                                    studio.setStyleField("accessory", root.accessoryOptions[idx].value)
                                                }
                                            }
                                        }

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 5
                                            Text { text: t("edit.power", "Power"); color: theme.textSecondary; font.pixelSize: 12; font.weight: Font.Medium }
                                            StudioCombo {
                                                Layout.fillWidth: true
                                                bgColor: theme.bgCardSubtle
                                                bgHoverColor: theme.bgHover
                                                popupBgColor: theme.bgCard
                                                borderColor: theme.border
                                                accentColor: theme.accent
                                                textPrimary: theme.textPrimary
                                                textSecondary: theme.textSecondary
                                                model: root.powerOptions
                                                textRole: "label"
                                                boundIndex: root.findIndexByValue(root.powerOptions, studio.currentStyleMap.hero || "none")
                                                onActivated: function(idx) {
                                                    studio.setStyleField("hero", root.powerOptions[idx].value)
                                                }
                                            }
                                        }
                                    }
                                }

                                Item { Layout.preferredHeight: 8 }
                            }
                        }

                        // =====================================================
                        // TAB 2: CURSOR, MOUSE BEHAVIOR, WINDOWS & AUDIO
                        // =====================================================
                        ScrollView {
                            id: tab2Scroll
                            clip: true
                            contentWidth: availableWidth
                            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                            ColumnLayout {
                                width: tab2Scroll.availableWidth
                                spacing: 12

                                // Size, Opacity & Pointer Visibility Mode Card
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: curCol.implicitHeight + 28
                                    radius: 12
                                    color: theme.bgCard
                                    border.width: 1
                                    border.color: theme.border

                                    ColumnLayout {
                                        id: curCol
                                        anchors.fill: parent
                                        anchors.margins: 14
                                        spacing: 12

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 16
                                            StudioSlider {
                                                label: t("cursor.size", "Size")
                                                from: 30; to: 180; value: studio.cursorSize
                                                accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                                onMovedValue: function(v) { studio.cursorSize = v }
                                            }
                                            StudioSlider {
                                                label: t("cursor.opacity", "Opacity")
                                                from: 20; to: 100; value: Math.round(studio.cursorOpacity * 100)
                                                accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                                onMovedValue: function(v) { studio.cursorOpacity = v / 100.0 }
                                            }
                                        }

                                        Text {
                                            text: t("cursor.hideArrow", "System pointer visibility")
                                            color: theme.textSecondary
                                            font.pixelSize: 12
                                            font.weight: Font.Medium
                                        }

                                        // 3-mode pointer cards
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8
                                            Repeater {
                                                model: [
                                                    { mode: 1, title: "Smart (Recommended)", desc: "Hides arrow; shows resize, text & hand cursors" },
                                                    { mode: 2, title: "Always replace", desc: "Always hides system pointer; shows click dot" },
                                                    { mode: 0, title: "Keep system cursor", desc: "Companion follows alongside normal cursor" }
                                                ]
                                                delegate: Rectangle {
                                                    readonly property bool active: studio.hidePointerMode === modelData.mode
                                                    Layout.fillWidth: true
                                                    implicitHeight: 58
                                                    radius: 10
                                                    color: active ? theme.accentSoft : (pmMa.containsMouse ? theme.bgHover : theme.bgCardSubtle)
                                                    border.width: 1
                                                    border.color: active ? theme.accent : theme.border
                                                    Behavior on color { ColorAnimation { duration: 110 } }

                                                    ColumnLayout {
                                                        anchors.fill: parent
                                                        anchors.margins: 9
                                                        spacing: 2
                                                        Text {
                                                            text: modelData.title
                                                            color: active ? theme.accent : theme.textPrimary
                                                            font.pixelSize: 12
                                                            font.weight: Font.DemiBold
                                                            elide: Text.ElideRight
                                                            Layout.fillWidth: true
                                                        }
                                                        Text {
                                                            text: modelData.desc
                                                            color: theme.textSecondary
                                                            font.pixelSize: 10
                                                            wrapMode: Text.WordWrap
                                                            Layout.fillWidth: true
                                                        }
                                                    }
                                                    MouseArea {
                                                        id: pmMa
                                                        anchors.fill: parent
                                                        hoverEnabled: true
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: studio.hidePointerMode = modelData.mode
                                                    }
                                                }
                                            }
                                        }

                                        // Behavior toggles grid
                                        GridLayout {
                                            Layout.fillWidth: true
                                            columns: 2
                                            columnSpacing: 18
                                            rowSpacing: 10

                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: t("cursor.dot", "Show a dot where you click"); color: theme.textPrimary; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight }
                                                StudioSwitch { checked: studio.showDot; accentColor: theme.accent; trackOffColor: theme.borderStrong; onToggled: function(v) { studio.showDot = v } }
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: t("cursor.typing", "Step aside while I type"); color: theme.textPrimary; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight }
                                                StudioSwitch { checked: studio.hideTyping; accentColor: theme.accent; trackOffColor: theme.borderStrong; onToggled: function(v) { studio.hideTyping = v } }
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: t("cursor.naps", "Nap when I'm away"); color: theme.textPrimary; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight }
                                                StudioSwitch { checked: studio.allowSleep; accentColor: theme.accent; trackOffColor: theme.borderStrong; onToggled: function(v) { studio.allowSleep = v } }
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: "Window reactions (max / min / drag / launch)"; color: theme.textPrimary; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight }
                                                StudioSwitch { checked: studio.windowReactions; accentColor: theme.accent; trackOffColor: theme.borderStrong; onToggled: function(v) { studio.windowReactions = v } }
                                            }
                                        }
                                    }
                                }

                                // Idle Toy & Audio Card
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: audCol.implicitHeight + 28
                                    radius: 12
                                    color: theme.bgCard
                                    border.width: 1
                                    border.color: theme.border

                                    ColumnLayout {
                                        id: audCol
                                        anchors.fill: parent
                                        anchors.margins: 14
                                        spacing: 12

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 14

                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 5
                                                Text { text: t("toy.title", "When you are away, it plays with"); color: theme.textSecondary; font.pixelSize: 12; font.weight: Font.Medium }
                                                StudioCombo {
                                                    Layout.fillWidth: true
                                                    bgColor: theme.bgCardSubtle
                                                    bgHoverColor: theme.bgHover
                                                    popupBgColor: theme.bgCard
                                                    borderColor: theme.border
                                                    accentColor: theme.accent
                                                    textPrimary: theme.textPrimary
                                                    textSecondary: theme.textSecondary
                                                    model: root.toyOptions
                                                    textRole: "label"
                                                    boundIndex: root.findIndexByValue(root.toyOptions, studio.toyId)
                                                    onActivated: function(idx) {
                                                        studio.toyId = root.toyOptions[idx].value
                                                    }
                                                }
                                            }

                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 6
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    SvgIcon { name: "volume"; size: 14; color: theme.accent }
                                                    Text { text: t("cursor.sounds", "Sound effects"); color: theme.textPrimary; font.pixelSize: 13; font.weight: Font.Medium; Layout.fillWidth: true }
                                                    StudioSwitch { checked: studio.soundsEnabled; accentColor: theme.accent; trackOffColor: theme.borderStrong; onToggled: function(v) { studio.soundsEnabled = v } }
                                                }
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 8
                                                    StudioSlider {
                                                        label: t("cursor.volume", "Volume")
                                                        from: 0; to: 100; value: Math.round(studio.soundVolume * 100)
                                                        accentColor: theme.accent; trackColor: theme.border; textPrimary: theme.textPrimary; textSecondary: theme.textSecondary; badgeBg: theme.bgCardSubtle
                                                        onMovedValue: function(v) { studio.soundVolume = v / 100.0 }
                                                    }
                                                    Rectangle {
                                                        Layout.preferredHeight: 30
                                                        Layout.preferredWidth: meowTxt.implicitWidth + 20
                                                        radius: 8
                                                        Layout.alignment: Qt.AlignBottom
                                                        color: meowMa.containsMouse ? theme.bgHover : theme.bgCardSubtle
                                                        border.width: 1
                                                        border.color: meowMa.containsMouse ? theme.accent : theme.border
                                                        Text {
                                                            id: meowTxt
                                                            anchors.centerIn: parent
                                                            text: studio.currentSaysText
                                                            color: theme.textPrimary
                                                            font.pixelSize: 11
                                                            font.weight: Font.Bold
                                                        }
                                                        MouseArea {
                                                            id: meowMa
                                                            anchors.fill: parent
                                                            hoverEnabled: true
                                                            cursorShape: Qt.PointingHandCursor
                                                            onClicked: {
                                                                stage.playAct(14)
                                                                studio.triggerMeow()
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                // KWin Diagnostics & Attribution Card
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: diagCol.implicitHeight + 24
                                    radius: 12
                                    color: theme.bgCardSubtle
                                    border.width: 1
                                    border.color: theme.border

                                    ColumnLayout {
                                        id: diagCol
                                        anchors.fill: parent
                                        anchors.margins: 12
                                        spacing: 4

                                        RowLayout {
                                            Layout.fillWidth: true
                                            SvgIcon { name: "window"; size: 13; color: theme.textSecondary }
                                            Text {
                                                text: studio.kwinLoaded
                                                      ? (studio.kwinOutdated
                                                         ? "Older KWin effect in memory — run ./build.sh --install to reload"
                                                         : ("KWin Effect: " + studio.kwinDebug))
                                                      : "KWin effect not loaded — install with ./build.sh --install"
                                                color: studio.kwinOutdated ? theme.warning : theme.textSecondary
                                                font.pixelSize: 11
                                                font.family: "monospace"
                                                elide: Text.ElideRight
                                                Layout.fillWidth: true
                                            }
                                        }
                                        Text {
                                            text: "KDE Plasma 6 Wayland port inspired by brocketdesign/cat-cursor · Rust core + KWin GLSL + Qt Quick"
                                            color: theme.textMuted
                                            font.pixelSize: 11
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                    }
                                }

                                Item { Layout.preferredHeight: 8 }
                            }
                        }
                    }
                }
            }
        }
    }

    // =========================================================================
    // 8-DIRECTION NATIVE WAYLAND/X11 CSD RESIZE HANDLES
    // =========================================================================
    readonly property int edgeSize: 6
    readonly property int cornerSize: 12

    // Left edge
    MouseArea {
        enabled: !root.isMaximized
        anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom
        anchors.topMargin: root.cornerSize; anchors.bottomMargin: root.cornerSize
        width: root.edgeSize; cursorShape: Qt.SizeHorCursor
        onPressed: root.startSystemResize(Qt.LeftEdge)
    }
    // Right edge
    MouseArea {
        enabled: !root.isMaximized
        anchors.right: parent.right; anchors.top: parent.top; anchors.bottom: parent.bottom
        anchors.topMargin: root.cornerSize; anchors.bottomMargin: root.cornerSize
        width: root.edgeSize; cursorShape: Qt.SizeHorCursor
        onPressed: root.startSystemResize(Qt.RightEdge)
    }
    // Top edge
    MouseArea {
        enabled: !root.isMaximized
        anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right
        anchors.leftMargin: root.cornerSize; anchors.rightMargin: root.cornerSize
        height: root.edgeSize; cursorShape: Qt.SizeVerCursor
        onPressed: root.startSystemResize(Qt.TopEdge)
    }
    // Bottom edge
    MouseArea {
        enabled: !root.isMaximized
        anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right
        anchors.leftMargin: root.cornerSize; anchors.rightMargin: root.cornerSize
        height: root.edgeSize; cursorShape: Qt.SizeVerCursor
        onPressed: root.startSystemResize(Qt.BottomEdge)
    }
    // Top-left corner
    MouseArea {
        enabled: !root.isMaximized
        anchors.left: parent.left; anchors.top: parent.top
        width: root.cornerSize; height: root.cornerSize; cursorShape: Qt.SizeFDiagCursor
        onPressed: root.startSystemResize(Qt.LeftEdge | Qt.TopEdge)
    }
    // Top-right corner
    MouseArea {
        enabled: !root.isMaximized
        anchors.right: parent.right; anchors.top: parent.top
        width: root.cornerSize; height: root.cornerSize; cursorShape: Qt.SizeBDiagCursor
        onPressed: root.startSystemResize(Qt.RightEdge | Qt.TopEdge)
    }
    // Bottom-left corner
    MouseArea {
        enabled: !root.isMaximized
        anchors.left: parent.left; anchors.bottom: parent.bottom
        width: root.cornerSize; height: root.cornerSize; cursorShape: Qt.SizeBDiagCursor
        onPressed: root.startSystemResize(Qt.LeftEdge | Qt.BottomEdge)
    }
    // Bottom-right corner
    MouseArea {
        enabled: !root.isMaximized
        anchors.right: parent.right; anchors.bottom: parent.bottom
        width: root.cornerSize; height: root.cornerSize; cursorShape: Qt.SizeFDiagCursor
        onPressed: root.startSystemResize(Qt.RightEdge | Qt.BottomEdge)
    }
}
