# How the installer window looks. release.sh passes the app with -D app=PATH.
app = defines["app"]
files = [app]
symlinks = {"Applications": "/Applications"}
background = "builtin-arrow"
format = "ULFO"
filesystem = "APFS"
window_rect = ((300, 260), (640, 360))
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
include_icon_view_settings = True
icon_size = 112
text_size = 13
label_pos = "bottom"
arrange_by = None
icon_locations = {"Lapbar.app": (140, 120), "Applications": (500, 120)}
