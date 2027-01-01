import os

app_path = defines.get("app", "dist/Cat Cursor.app")
bg_path = defines.get("background", "dist/macos-assets/dmg-background.tiff")
vol_icon = defines.get("volicon", "dist/macos-assets/VolumeIcon.icns")

format = "UDZO"
compression_level = 9
files = [app_path]
symlinks = {"Applications": "/Applications"}
icon = vol_icon
background = bg_path
window_rect = ((200, 140), (680, 440))
default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
icon_size = 96
text_size = 12
icon_locations = {
    os.path.basename(app_path): (185, 226),
    "Applications": (495, 226),
}
hide_extensions = [os.path.basename(app_path)]
