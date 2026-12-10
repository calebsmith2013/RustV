"""Private SDK message bus, StatusNotifierItem and single-application tray host."""
import os
import select
import subprocess
import threading
from xml.etree import ElementTree as ET

from PyQt6 import QtCore
from jeepney import HeaderFields, MessageType, new_error, new_method_return
from jeepney.bus_messages import message_bus
from jeepney.io.blocking import open_dbus_connection


class TrayBus(QtCore.QObject):
    toggle = QtCore.pyqtSignal()
    item_interface = "org.kde.StatusNotifierItem"
    watcher_interface = "org.kde.StatusNotifierWatcher"
    properties_interface = "org.freedesktop.DBus.Properties"

    def __init__(self, spec, title, virtual):
        super().__init__()
        self.spec = spec
        self.address = "unix:path=" + ("/work/session/bus.sock" if virtual else "/work/bus.sock")
        self.items = [spec["service"] + "/StatusNotifierItem"]
        self.props = {
            "Category": ("s", "ApplicationStatus"), "Id": ("s", spec["id"]),
            "Title": ("s", title), "Status": ("s", "Active"), "WindowId": ("u", 0),
            "IconName": ("s", spec["id"]), "IconThemePath": ("s", "/work/icons"),
            "OverlayIconName": ("s", ""), "AttentionIconName": ("s", ""),
            "AttentionMovieName": ("s", ""), "ItemIsMenu": ("b", False),
            "ToolTip": ("(sa(iiay)ss)", (spec["id"], [], title, spec["description"])),
        }
        self.watcher_props = {
            "RegisteredStatusNotifierItems": ("as", self.items),
            "IsStatusNotifierHostRegistered": ("b", True),
            "ProtocolVersion": ("i", 0),
        }
        config = ET.Element("busconfig")
        ET.SubElement(config, "type").text = "session"
        ET.SubElement(config, "listen").text = self.address
        ET.SubElement(config, "auth").text = "EXTERNAL"
        policy = ET.SubElement(config, "policy", context="default")
        for attrs in ({"user": "*"}, {"own": "*"}, {"send_destination": "*"}, {"receive_sender": "*"}):
            ET.SubElement(policy, "allow", attrs)
        ET.ElementTree(config).write("/work/session-bus.conf")
        self.daemon = subprocess.Popen(
            ["/usr/bin/dbus-daemon", "--config-file=/work/session-bus.conf",
             "--nofork", "--print-address=1"],
            stdout=subprocess.PIPE, stdin=subprocess.DEVNULL,
        )
        self.connection = None
        try:
            if not select.select([self.daemon.stdout], [], [], 5)[0] or not self.daemon.stdout.readline().strip():
                raise RuntimeError("SDK session bus did not start")
            if virtual:
                os.chmod("/work/session/bus.sock", 0o600)
            self.connection = open_dbus_connection(self.address)
            for name in (spec["service"], self.watcher_interface):
                response = self.connection.send_and_get_reply(message_bus.RequestName(name, 4), timeout=2)
                if response.body != (1,):
                    raise RuntimeError("could not register desktop tray service")
            self.running = True
            self.thread = threading.Thread(target=self.serve, daemon=True)
            self.thread.start()
        except BaseException:
            self.stop()
            raise

    def stop(self):
        self.running = False
        self.daemon.terminate()
        self.daemon.wait()
        if self.connection:
            self.connection.close()

    def serve(self):
        while self.running:
            try:
                message = self.connection.receive(timeout=.3)
                if message.header.message_type != MessageType.method_call:
                    continue
                reply = self.reply(message)
                self.connection.send(reply)
            except TimeoutError:
                continue
            except (EOFError, OSError):
                break

    def reply(self, msg):
        fields = msg.header.fields
        path, interface, method = (fields.get(k) for k in (HeaderFields.path, HeaderFields.interface, HeaderFields.member))
        is_item = path == "/StatusNotifierItem"
        if not is_item and path != "/StatusNotifierWatcher":
            return new_error(msg, "org.freedesktop.DBus.Error.UnknownObject")
        expected = self.item_interface if is_item else self.watcher_interface
        props = self.props if is_item else self.watcher_props
        methods = ({"Activate": "ii", "SecondaryActivate": "ii", "ContextMenu": "ii", "Scroll": "is"}
                   if is_item else {"RegisterStatusNotifierItem": "s", "RegisterStatusNotifierHost": "s"})
        if interface == "org.freedesktop.DBus.Introspectable" and method == "Introspect":
            node = ET.Element("node")
            face = ET.SubElement(node, "interface", name=expected)
            for name, signature in methods.items():
                proc = ET.SubElement(face, "method", name=name)
                for arg in signature:
                    ET.SubElement(proc, "arg", type=arg, direction="in")
            for name, (sig, _) in props.items():
                ET.SubElement(face, "property", name=name, type=sig, access="read")
            return new_method_return(msg, "s", (ET.tostring(node, encoding="unicode"),))
        if interface == self.properties_interface:
            if not msg.body or msg.body[0] != expected:
                return new_error(msg, "org.freedesktop.DBus.Error.UnknownInterface")
            if method == "GetAll" and len(msg.body) == 1:
                return new_method_return(msg, "a{sv}", (props,))
            if method == "Get" and fields.get(HeaderFields.signature) == "ss" and msg.body[1] in props:
                return new_method_return(msg, "v", (props[msg.body[1]],))
            return new_error(msg, "org.freedesktop.DBus.Error.InvalidArgs")
        if interface == expected and method in methods:
            if fields.get(HeaderFields.signature) != methods[method]:
                return new_error(msg, "org.freedesktop.DBus.Error.InvalidArgs")
            if is_item and method != "Scroll":
                self.toggle.emit()
            elif method == "RegisterStatusNotifierItem":
                item = msg.body[0]
                if item.startswith("/"):
                    item = fields[HeaderFields.sender] + item
                else:
                    item += "/StatusNotifierItem"
                if item not in self.items:
                    self.items.append(item)
            return new_method_return(msg)
        return new_error(msg, "org.freedesktop.DBus.Error.UnknownMethod")
