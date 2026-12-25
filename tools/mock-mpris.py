#!/usr/bin/env python3
"""A pretend media player on the session bus (org.mpris.MediaPlayer2.neri_mock): one track, Playing, for the music-path test.
Usage: mock-mpris.py [TITLE] [ARTIST]  (runs until killed; DBUS_SESSION_BUS_ADDRESS picks the bus, so it never reaches the live one by accident)"""
import sys, dbus, dbus.service, dbus.mainloop.glib
from gi.repository import GLib

TITLE = sys.argv[1] if len(sys.argv) > 1 else "Midnight City"
ARTIST = sys.argv[2] if len(sys.argv) > 2 else "M83"
P = "org.mpris.MediaPlayer2.Player"


class Player(dbus.service.Object):
    def __init__(self, bus):
        super().__init__(bus, "/org/mpris/MediaPlayer2")

    def props(self):
        return {
            "PlaybackStatus": "Playing", "CanPlay": True, "CanPause": True, "CanGoNext": True, "CanGoPrevious": True, "CanSeek": False, "CanControl": True,
            "Rate": 1.0, "Volume": 1.0, "Position": dbus.Int64(96_000_000),
            "Metadata": dbus.Dictionary({
                "mpris:trackid": dbus.ObjectPath("/neri/mock/1"), "mpris:length": dbus.Int64(243_000_000),
                "xesam:title": TITLE, "xesam:artist": dbus.Array([ARTIST], signature="s"), "xesam:album": "Hurry Up, We're Dreaming"}, signature="sv"),
        }

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, iface, name):
        return self.props().get(name, "")

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, iface):
        return self.props() if iface == P else {"Identity": "neri mock", "CanQuit": False, "CanRaise": False, "HasTrackList": False}

    @dbus.service.method(P)
    def PlayPause(self):
        pass

    @dbus.service.method(P)
    def Next(self):
        pass


dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
name = dbus.service.BusName("org.mpris.MediaPlayer2.neri_mock", bus)
Player(bus)
GLib.MainLoop().run()
