"""Render an SDK desktop form. Actions travel as JSON on the session pipes."""

import base64
import json
import os
import select
import subprocess
import sys
from PyQt6 import QtCore, QtGui, QtWidgets


def emit(message):
    print(json.dumps(message), flush=True)


class Window(QtWidgets.QWidget):
    def __init__(self, spec):
        super().__init__()
        self.spec = spec
        self.has_tray = "tray" in spec
        self.jobs = 0
        self.sheet = None
        self.setWindowTitle(spec["title"])
        self.resize(1040, 720)
        root = QtWidgets.QVBoxLayout(self)
        form = QtWidgets.QFormLayout()
        root.addLayout(form)
        self.fields = {}
        self.picker = None
        for key, label, value, *kind in spec["fields"]:
            edit = QtWidgets.QLineEdit(value)
            self.fields[key] = edit
            if kind == ["directory"]:
                row = QtWidgets.QHBoxLayout()
                row.addWidget(edit)
                browse = QtWidgets.QPushButton("Browse…")
                browse.clicked.connect(
                    lambda _, key=key: self.browse(key, self.fields[key].text() or ".")
                )
                row.addWidget(browse)
                form.addRow(label, row)
            else:
                form.addRow(label, edit)
        options = QtWidgets.QHBoxLayout()
        root.addLayout(options)
        self.checks = {}
        for key, label, *actions in spec["checks"]:
            check = QtWidgets.QCheckBox(label)
            if actions:
                check.toggled.connect(lambda on, values=actions: self.action(values[0 if on else 1]))
            options.addWidget(check)
            self.checks[key] = check
        options.addStretch()
        bar = QtWidgets.QHBoxLayout()
        root.addLayout(bar)
        self.buttons = []
        for key, label in spec["actions"]:
            button = QtWidgets.QPushButton(label)
            button.clicked.connect(lambda checked=False, key=key: self.action(key))
            self.buttons.append(button)
            bar.addWidget(button)
        close = QtWidgets.QPushButton("Close")
        close.clicked.connect(self.close)
        bar.addWidget(close)
        splitter = QtWidgets.QSplitter(QtCore.Qt.Orientation.Vertical)
        self.table = QtWidgets.QTreeWidget()
        self.table.setHeaderLabels(spec["columns"])
        self.table.setRootIsDecorated(False)
        self.table.setColumnWidth(0, 420)
        self.rows = {}
        self.summary = None
        if "summary" in spec:
            self.summary = QtWidgets.QLabel(spec["summary"])
            root.addWidget(self.summary)
        self.log = QtWidgets.QPlainTextEdit()
        self.log.setReadOnly(True)
        self.log.setMaximumBlockCount(2000)
        splitter.addWidget(self.table)
        splitter.addWidget(self.log)
        root.addWidget(splitter)
        if self.has_tray:
            details = QtWidgets.QCheckBox("Activity Log")
            details.toggled.connect(self.log.setVisible)
            self.log.hide()
            root.addWidget(details)
        self.status = QtWidgets.QLabel("Idle" if self.has_tray else "Ready")
        root.addWidget(self.status)
        self.input = bytearray()

    def action(self, key):
        if key == "clear":
            self.table.clear()
            self.rows.clear()
            self.log.clear()
            if self.summary:
                self.summary.setText(self.spec["summary"])
            if not self.has_tray:
                self.status.setText("Ready")
            return
        if self.has_tray:
            if key == self.spec["sheet"]["open"]:
                self.open_sheet()
            self.jobs += 1
        else:
            for button in self.buttons:
                button.setEnabled(False)
        self.status.setText("Running")
        emit(
            {
                "action": key,
                "fields": {k: w.text() for k, w in self.fields.items()},
                "checks": {k: w.isChecked() for k, w in self.checks.items()},
            }
        )

    def open_sheet(self):
        if self.sheet is None:
            spec = self.spec["sheet"]
            self.sheet = QtWidgets.QDialog(self)
            self.sheet.setWindowTitle(spec["title"])
            self.sheet.resize(520, 420)
            box = QtWidgets.QVBoxLayout(self.sheet)
            bar = QtWidgets.QHBoxLayout()
            box.addLayout(bar)
            for key, title in spec["actions"]:
                button = QtWidgets.QPushButton(title)
                button.clicked.connect(lambda _, key=key: self.action(key))
                bar.addWidget(button)
            close = QtWidgets.QPushButton("Close")
            close.clicked.connect(self.sheet.hide)
            bar.addWidget(close)
            self.sheet_text = QtWidgets.QPlainTextEdit()
            self.sheet_text.setReadOnly(True)
            box.addWidget(self.sheet_text)
        self.sheet.show()
        self.sheet.raise_()
        self.sheet.activateWindow()

    def present(self):
        if self.tray:
            self.tray.hide()
        if sys.argv[2] == "virtual":
            self.showFullScreen()
        else:
            self.show()
        self.raise_()
        self.activateWindow()

    def toggle(self):
        if self.isVisible():
            self.close()
        else:
            self.present()

    def closeEvent(self, event):
        if self.has_tray:
            event.ignore()
            if self.sheet:
                self.sheet.hide()
            self.hide()
            self.tray.show()
            self.tray.raise_()
        else:
            super().closeEvent(event)

    def prepare_tray(self, virtual):
        self.tray = QtWidgets.QWidget()
        self.tray.setWindowTitle(self.spec["title"])
        self.tray.setWindowFlags(QtCore.Qt.WindowType.Tool | QtCore.Qt.WindowType.FramelessWindowHint)
        row = QtWidgets.QHBoxLayout(self.tray)
        button = QtWidgets.QPushButton(self.spec["title"])
        button.setToolTip(self.spec["tray"]["description"])
        icon = self.spec["tray"].get("icon")
        if icon:
            png = base64.b64decode(icon)
            pixmap = QtGui.QPixmap()
            pixmap.loadFromData(png)
            button.setIcon(QtGui.QIcon(pixmap))
            self.setWindowIcon(button.icon())
            os.makedirs("/work/icons", exist_ok=True)
            with open("/work/icons/" + self.spec["tray"]["id"] + ".png", "wb") as out:
                out.write(png)
        button.clicked.connect(self.present)
        row.addWidget(button)
        quit_button = QtWidgets.QPushButton("Quit")
        quit_button.clicked.connect(lambda: QtCore.QCoreApplication.exit(0))
        row.addWidget(quit_button)
        self.tray.move(0, 0)
        self.bus = None
        try:
            self.bus = TrayBus(self.spec["tray"], self.spec["title"], virtual)
        except (OSError, RuntimeError) as error:
            self.log.appendPlainText(str(error))
            self.present()
        else:
            self.bus.toggle.connect(self.toggle)
            self.tray.show()

    def browse(self, key, path):
        if self.has_tray:
            self.jobs += 1
        emit(
            {
                "action": "directory",
                "fields": {"field": key, "path": path},
                "checks": {},
            }
        )

    def show_folders(self, key, listing):
        if self.picker is None:
            dialog = QtWidgets.QDialog(self)
            dialog.setModal(True)
            dialog.setWindowTitle("Choose a folder")
            dialog.resize(600, 460)
            layout = QtWidgets.QVBoxLayout(dialog)
            location = QtWidgets.QLabel()
            layout.addWidget(location)
            folders = QtWidgets.QListWidget()
            layout.addWidget(folders)
            buttons = QtWidgets.QDialogButtonBox()
            up = buttons.addButton(
                "Parent folder", QtWidgets.QDialogButtonBox.ButtonRole.ActionRole
            )
            choose = buttons.addButton(
                "Use this folder", QtWidgets.QDialogButtonBox.ButtonRole.AcceptRole
            )
            cancel = buttons.addButton(QtWidgets.QDialogButtonBox.StandardButton.Cancel)
            cancel.clicked.connect(dialog.reject)
            choose.clicked.connect(dialog.accept)
            dialog.accepted.connect(lambda: self.fields[key].setText(location.text()))
            dialog.finished.connect(lambda _: setattr(self, "picker", None))
            folders.itemDoubleClicked.connect(
                lambda item: self.browse(
                    key, os.path.join(location.text(), item.text())
                )
            )
            up.clicked.connect(
                lambda: self.browse(key, os.path.dirname(location.text()))
            )
            layout.addWidget(buttons)
            self.picker = (dialog, location, folders, up)
        dialog, location, folders, up = self.picker
        location.setText(listing["location"])
        folders.clear()
        folders.addItems(listing["children"])
        up.setEnabled(bool(listing["parent"]))
        dialog.show()
        dialog.raise_()
        dialog.activateWindow()
        folders.setFocus()

    def apply(self, msg):
        kind, a, b = msg
        if kind == "directories":
            self.show_folders(a, json.loads(b))
        elif kind == "line":
            self.log.appendPlainText(a)
        elif kind == "row":
            if a not in self.rows:
                row = QtWidgets.QTreeWidgetItem(self.table)
                row.setText(0, a)
                self.rows[a] = row
            self.rows[a].setText(1, b)
        elif kind == "row_detail" and a in self.rows:
            self.rows[a].setText(2, b)
        elif kind == "summary" and self.summary:
            self.summary.setText(a)
        elif kind == "sheet_text" and self.sheet:
            self.sheet_text.setPlainText(a)
        elif kind == "job_done":
            self.jobs = max(0, self.jobs - 1)
            self.status.setText("Running" if self.jobs else "Idle")
            self.log.appendPlainText(a)
        elif kind == "activate":
            self.present()
        elif kind == "quit":
            QtCore.QCoreApplication.exit(0)
        elif kind == "done":
            self.status.setText(a)
            for button in self.buttons:
                button.setEnabled(True)

    def receive(self):
        data = os.read(0, 65536)
        if not data:
            QtCore.QCoreApplication.exit(0)
            return
        self.input.extend(data)
        while b"\n" in self.input:
            line, _, rest = self.input.partition(b"\n")
            self.input = bytearray(rest)
            self.apply(json.loads(line))
        if len(self.input) > 2**20:
            QtCore.QCoreApplication.exit(0)


def application():
    app = QtWidgets.QApplication(["RustV"])
    window = Window(json.loads(sys.argv[1]))
    if window.has_tray and sys.argv[2] != "snapshot":
        app.setQuitOnLastWindowClosed(False)
        window.prepare_tray(sys.argv[2] == "virtual")
    else:
        window.showFullScreen() if sys.argv[2] == "virtual" else window.show()
    if sys.argv[2] == "snapshot":
        app.processEvents()
        buffer = QtCore.QBuffer()
        buffer.open(QtCore.QIODevice.OpenModeFlag.WriteOnly)
        if not window.grab().save(buffer, "PNG"):
            raise RuntimeError("could not capture SDK display")
        sys.stdout.buffer.write(bytes(buffer.data()))
        return
    notifier = QtCore.QSocketNotifier(0, QtCore.QSocketNotifier.Type.Read)
    notifier.activated.connect(window.receive)
    emit({"ready": True})
    status = app.exec()
    if window.has_tray and window.bus is not None:
        window.bus.stop()
    sys.exit(status)


if __name__ == "__main__":
    if sys.argv[2] != "virtual":
        application()
    else:
        # Both X11 and RFB live in this private namespace. The owner-only
        # sockets expose the display and optional private tray bus to the caller.
        read_fd, write_fd = os.pipe()
        server = subprocess.Popen(
            [
                "/usr/bin/Xtigervnc",
                "-displayfd",
                str(write_fd),
                "-nolisten",
                "tcp",
                "-localhost",
                "-rfbport",
                "-1",
                "-rfbunixpath",
                "/work/session/display.sock",
                "-rfbunixmode",
                "0600",
                "-SecurityTypes",
                "None",
                "-geometry",
                "1040x720",
                "-depth",
                "24",
                "-AcceptCutText=0",
                "-SendCutText=0",
                "-ac",
            ],
            stdin=subprocess.DEVNULL,
            stdout=sys.stderr,
            pass_fds=[write_fd],
        )
        os.close(write_fd)
        try:
            if not select.select([read_fd], [], [], 10)[0]:
                raise RuntimeError("SDK display server did not start")
            number = os.read(read_fd, 32).strip()
            if not number.isdigit():
                raise RuntimeError("SDK display server exited before it was ready")
            os.environ["DISPLAY"] = ":" + number.decode("ascii")
            application()
        finally:
            os.close(read_fd)
            server.terminate()
            server.wait()
