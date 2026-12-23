#!/usr/bin/env python3
"""said.py SCREEN: what a screen reader is told about each control the keyboard reaches.

Run beside the app, on the same session bus, once a screen reader is said to be on.
Fails when a control has no name."""
import sys
from gi.repository import Gio, GLib

SCREEN = sys.argv[1]
ACCESSIBLE = "org.a11y.atspi.Accessible"
FOCUSABLE, SHOWING = 11, 25   # places in AT-SPI's set of states
# Boxes that only hold others. A row in Settings may be one too: its switch or list has the name.
HOLDERS = {"generic", "list", "panel", "filler"} | ({"list item"} if SCREEN == "settings" else set())

session = Gio.bus_get_sync(Gio.BusType.SESSION)
address, = session.call_sync("org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress", None, None, 0, 5000).unpack()
flags = Gio.DBusConnectionFlags
bus = Gio.DBusConnection.new_for_address_sync(address, flags.AUTHENTICATION_CLIENT | flags.MESSAGE_BUS_CONNECTION)


def ask(at, interface, method, args=None):
    return bus.call_sync(*at, interface, method, args, None, 0, 5000).unpack()[0]


def told(at, what):
    return ask(at, "org.freedesktop.DBus.Properties", "Get", GLib.Variant("(ss)", (ACCESSIBLE, what)))


def reached(at):
    """The controls the keyboard reaches, from here down."""
    low, high = ask(at, ACCESSIBLE, "GetState")
    states = low | high << 32
    if states >> FOCUSABLE & 1 and states >> SHOWING & 1:
        yield ask(at, ACCESSIBLE, "GetRoleName"), told(at, "Name"), told(at, "Description")
    for child in ask(at, ACCESSIBLE, "GetChildren"):
        yield from reached(child)


found = list(reached(("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")))
# A control without a name is told by those before and after it.
near = [name or role for role, name, _ in [("start", "", "")] + found + [("end", "", "")]]
nameless = [f"{role} ({description}), between \"{near[i]}\" and \"{near[i + 2]}\"" for i, (role, name, description) in enumerate(found) if not name.strip() and role not in HOLDERS]
if "-v" in sys.argv:
    for role, name, description in found: print(f"  {role} | {name} | {description}")
print(f"{SCREEN}: {len(found)} controls, {len(nameless)} without a name")
for one in nameless: print("  no name:", one)
sys.exit(bool(nameless) or not found)
