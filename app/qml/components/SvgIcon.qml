import QtQuick

Item {
    id: root
    property string name: ""
    property color color: "#F2F4F8"
    property real size: 16
    property real strokeWidth: 1.75

    implicitWidth: size
    implicitHeight: size

    function svgPath(n) {
        switch (n) {
        case "minimize":
            return '<line x1="5" y1="12" x2="19" y2="12"/>'
        case "maximize":
            return '<rect x="5" y="5" width="14" height="14" rx="2"/>'
        case "restore":
            return '<rect x="7" y="7" width="12" height="12" rx="1.8"/><path d="M5 15V6.8A1.8 1.8 0 0 1 6.8 5H15"/>'
        case "close":
            return '<line x1="6" y1="6" x2="18" y2="18"/><line x1="18" y1="6" x2="6" y2="18"/>'
        case "sun":
            return '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/>'
        case "moon":
            return '<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>'
        case "yarn":
            return '<circle cx="11" cy="12" r="7.5"/><path d="M5.5 8.5c3 1.5 8 1.5 11 0M5 13c3.5 1.5 8.5 1.5 12-.5M8 5.5c1 4.5 1 9 0 13M14.5 18.5c2 2 4.5 1 6-.5"/>'
        case "power":
            return '<path d="M12 3v8"/><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/>'
        case "sparkle":
            return '<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z"/><path d="M19 3v3M20.5 4.5h-3M5 17v3M6.5 18.5h-3"/>'
        case "bolt":
            return '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>'
        case "copy":
            return '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>'
        case "trash":
            return '<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6M14 11v6M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>'
        case "palette":
            return '<circle cx="12" cy="12" r="9"/><circle cx="8.5" cy="10" r="1.1"/><circle cx="12" cy="7.5" r="1.1"/><circle cx="15.5" cy="10" r="1.1"/><path d="M14.5 15.5a2 2 0 0 1-2 2"/>'
        case "sliders":
            return '<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>'
        case "cursor":
            return '<path d="M4 3l7.2 17 2.6-6.2L20 11.2 4 3z"/>'
        case "volume":
            return '<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.5 8.5a5 5 0 0 1 0 7M19 5a9.5 9.5 0 0 1 0 14"/>'
        case "window":
            return '<rect x="3" y="4" width="18" height="16" rx="2.5"/><line x1="3" y1="9" x2="21" y2="9"/><circle cx="6.5" cy="6.5" r="0.7"/><circle cx="9.5" cy="6.5" r="0.7"/>'
        case "search":
            return '<circle cx="11" cy="11" r="7"/><line x1="20" y1="20" x2="16" y2="16"/>'
        case "globe":
            return '<circle cx="12" cy="12" r="9"/><line x1="3" y1="12" x2="21" y2="12"/><path d="M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>'
        case "image":
            return '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.5"/><polyline points="21 15 16 10 5 20"/>'
        case "chevron":
            return '<polyline points="6 9 12 15 18 9"/>'
        case "dice":
            return '<rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8.5" cy="8.5" r="1.1"/><circle cx="15.5" cy="8.5" r="1.1"/><circle cx="12" cy="12" r="1.1"/><circle cx="8.5" cy="15.5" r="1.1"/><circle cx="15.5" cy="15.5" r="1.1"/>'
        default:
            return '<circle cx="12" cy="12" r="6"/>'
        }
    }

    Image {
        anchors.fill: parent
        smooth: true
        mipmap: true
        sourceSize.width: Math.ceil(root.size * 2)
        sourceSize.height: Math.ceil(root.size * 2)
        source: {
            var c = root.color.toString().replace("#", "%23")
            var body = root.svgPath(root.name)
            return "data:image/svg+xml;utf8,"
                + "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' "
                + "stroke='" + c + "' stroke-width='" + root.strokeWidth + "' "
                + "stroke-linecap='round' stroke-linejoin='round'>"
                + body + "</svg>"
        }
    }
}
