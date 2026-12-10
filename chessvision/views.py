"""Native ChessVision panels, board picker, and transparent arrows."""
import sys
import tempfile
from math import tanh
from pathlib import Path

import chess
from PySide6.QtCore import QPoint, QPointF, QRect, QRectF, QSize, Qt, Signal
from PySide6.QtGui import QColor, QGuiApplication, QIcon, QPainter, QPainterPath, QPalette, QPen, QPixmap
from PySide6.QtWidgets import (
    QComboBox, QFrame, QGridLayout, QHBoxLayout, QLabel, QLineEdit, QPushButton, QVBoxLayout, QWidget,
)

from .grading import RANK_GRADES
from .art import RANK_COLORS, draw_arrow, draw_moves, draw_promotion_hints
from .capture import screen_key

# Graphite neutrals, one brass accent (focus and "on" states). The grade arrows carry the color.
INK = '#ececed'
SECONDARY = '#a9a9ae'
MUTED = '#7c7c82'
BRASS = '#c9a45c'
STATUS_IDLE = '#6e6e74'
STATUS_BUSY = '#c9a45c'
STATUS_LIVE = '#5fa877'
STATUS_ERROR = '#d0705a'


def _chevron():
    path = Path(tempfile.gettempdir()) / 'chessvision-chevron.svg'
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10">'
           f'<path d="M2 3.5l3 3 3-3" fill="none" stroke="{SECONDARY}" stroke-width="1.5" '
           f'stroke-linecap="round" stroke-linejoin="round"/></svg>')
    try:
        if not path.exists() or path.read_text() != svg:
            path.write_text(svg)
    except OSError:
        return ''
    return path.as_posix()


STYLE = """
QWidget#control { background: #18181a; color: %(ink)s; }
QLabel { color: %(ink)s; font-size: 13px; }
QLabel[role="muted"] { color: %(muted)s; }
QLabel[role="secondary"] { color: %(secondary)s; }
QLabel[role="wordmark"] { font-size: 15px; font-weight: 600; }
QLabel[role="section"] { color: %(secondary)s; font-size: 13px; font-weight: 500; }
QLabel[role="state"] { font-size: 14px; font-weight: 500; }
QLabel[role="notation"] { font-family: Menlo, Consolas, monospace; font-size: 13px; }
QFrame#sheet { background: #1f1f22; border: 1px solid #2c2c30; border-radius: 12px; }
QFrame#rule { background: #2a2a2e; border: 0; }
QPushButton { min-height: 28px; padding: 0 10px; color: %(ink)s; border-radius: 8px;
              border: 1px solid #333337; background: #242427; font-size: 13px; }
QPushButton:hover { background: #2c2c30; }
QPushButton:pressed { background: #202023; }
QPushButton:focus, QComboBox:focus, QLineEdit:focus { border: 1px solid %(brass)s; }
QPushButton:disabled { color: #5a5a5f; background: #1c1c1f; border-color: #262629; }
QPushButton#primary { min-height: 36px; background: %(ink)s; color: #18181a;
                      border-color: %(ink)s; font-size: 14px; font-weight: 500; }
QPushButton#primary:hover { background: #ffffff; border-color: #ffffff; }
QPushButton#primary:pressed { background: #d4d4d7; border-color: #d4d4d7; }
QPushButton#primary:focus { border: 2px solid %(brass)s; }
QPushButton#link, QPushButton#switch { background: transparent; border-color: transparent;
                                      color: %(secondary)s; padding: 0 8px; }
QPushButton#link:hover, QPushButton#switch:hover { background: #242427; color: %(ink)s; }
QPushButton#switch:checked { background: #242427; border-color: #333337; color: %(brass)s; }
QPushButton#link:focus, QPushButton#switch:focus { border-color: %(brass)s; }
QPushButton#link:disabled { color: #5a5a5f; }
QComboBox, QLineEdit { background: #1f1f22; color: %(ink)s; font-size: 13px; min-height: 28px;
    padding: 0 8px; border: 1px solid #333337; border-radius: 8px;
    selection-background-color: #4a3f2a; selection-color: #ffffff; }
QComboBox:hover, QLineEdit:hover { border-color: #3d3d42; }
QComboBox::drop-down { border: 0; width: 24px; }
QComboBox::down-arrow { image: url(%(chevron)s); width: 10px; height: 10px; }
QComboBox QAbstractItemView { background: #242427; color: %(ink)s; border: 1px solid #333337;
    outline: 0; padding: 4px; selection-color: #ffffff; selection-background-color: #313135; }
QToolTip { background: #242427; color: %(ink)s; border: 1px solid #333337; padding: 4px 8px; }
"""


def style():
    return STYLE % dict(ink=INK, secondary=SECONDARY, muted=MUTED, brass=BRASS, chevron=_chevron())


def label(text, role=''):
    widget = QLabel(text)
    widget.setProperty('role', role)
    widget.setTextFormat(Qt.TextFormat.PlainText)
    return widget


def button(text, name=''):
    widget = QPushButton(text)
    widget.setObjectName(name)
    widget.setCursor(Qt.CursorShape.PointingHandCursor)
    return widget


def rule():
    widget = QFrame()
    widget.setObjectName('rule')
    widget.setFixedHeight(1)
    return widget


def icon_pixmap(size=128):
    """Graphite tile, a quiet 3x3 corner of a board and one brass move arrow."""
    graphic = QPixmap(size, size)
    graphic.fill(Qt.GlobalColor.transparent)
    painter = QPainter(graphic)
    painter.setRenderHint(QPainter.RenderHint.Antialiasing)
    painter.scale(size / 128, size / 128)
    painter.setPen(Qt.PenStyle.NoPen)
    painter.setBrush(QColor('#1c1c1f'))
    painter.drawRoundedRect(QRectF(4, 4, 120, 120), 28, 28)
    for row in range(3):
        for col in range(3):
            color = '#3a3a3f' if (row + col) % 2 else '#2a2a2e'
            painter.fillRect(QRectF(22 + col * 28, 22 + row * 28, 28, 28), QColor(color))
    draw_arrow(painter, QPointF(36, 92), QPointF(92, 36), 50, BRASS)
    painter.end()
    return graphic


def app_icon():
    return QIcon(icon_pixmap())


class ColorMark(QWidget):
    def __init__(self, color, arrow=False):
        super().__init__()
        self.color = color
        self.arrow = arrow
        self.setFixedSize(24 if arrow else 8, 16 if arrow else 8)

    def paintEvent(self, _):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        if self.arrow:
            draw_arrow(painter, QPointF(3, 13), QPointF(21, 3), 20, self.color)
        else:
            painter.setPen(Qt.PenStyle.NoPen)
            painter.setBrush(QColor(self.color))
            painter.drawEllipse(QRectF(0, 0, 8, 8))


class ControlWindow(QWidget):
    closing = Signal()

    def __init__(self):
        super().__init__()
        self.setObjectName('control')
        self.setWindowTitle('ChessVision')
        self.setWindowIcon(app_icon())
        self.setFixedWidth(420)
        self.setStyleSheet(style())

        root = QVBoxLayout(self)
        root.setContentsMargins(20, 20, 20, 20)
        root.setSpacing(0)

        heading = QHBoxLayout()
        heading.setSpacing(12)
        mark = QLabel()
        mark.setPixmap(icon_pixmap(72))
        mark.setFixedSize(36, 36)
        mark.setScaledContents(True)
        heading.addWidget(mark)
        captions = QVBoxLayout()
        captions.setSpacing(0)
        captions.addWidget(label('ChessVision', 'wordmark'))
        captions.addWidget(label('Live board analysis with Stockfish', 'muted'))
        heading.addLayout(captions)
        heading.addStretch()
        root.addLayout(heading)
        root.addSpacing(20)

        # The candidate moves read like a scoresheet: rank, move, evaluation.
        sheet = QFrame()
        sheet.setObjectName('sheet')
        card = QVBoxLayout(sheet)
        card.setContentsMargins(16, 12, 16, 4)
        card.setSpacing(0)
        title_line = QHBoxLayout()
        title_line.addWidget(label('Candidate moves', 'section'))
        title_line.addStretch()
        evaluation = label('Eval for White', 'muted')
        evaluation.setToolTip('Evaluation in pawns from White’s perspective. M indicates mate.')
        title_line.addWidget(evaluation)
        card.addLayout(title_line)
        card.addSpacing(8)
        self.moves = []
        self.move_badges = []
        for index, color in enumerate(RANK_COLORS):
            card.addWidget(rule())
            line = QWidget()
            line.setFixedHeight(40)
            row = QHBoxLayout(line)
            row.setContentsMargins(0, 0, 0, 0)
            row.setSpacing(8)
            mark = ColorMark(color, arrow=True)
            row.addWidget(mark)
            rank = label(('Best', 'Second', 'Third')[index], 'secondary')
            self.move_badges.append((mark, rank))
            rank.setFixedWidth(96)
            row.addWidget(rank)
            notation = label('—', 'notation')
            row.addWidget(notation, 1)
            score = label('—', 'notation')
            score.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
            row.addWidget(score)
            self.moves.append((notation, score))
            card.addWidget(line)
        root.addWidget(sheet)
        root.addSpacing(20)

        monitor = QVBoxLayout()
        monitor.setSpacing(4)
        status_row = QHBoxLayout()
        status_row.setSpacing(8)
        self.light = ColorMark(STATUS_IDLE)
        self.state = label('Ready', 'state')
        status_row.addWidget(self.light)
        status_row.addWidget(self.state, 1)
        monitor.addLayout(status_row)
        self.detail = label('Open a chessboard, then start analysis', 'muted')
        self.detail.setWordWrap(True)
        self.detail.setMinimumHeight(36)
        self.detail.setAlignment(Qt.AlignmentFlag.AlignTop)
        self.detail.setContentsMargins(16, 0, 0, 0)
        monitor.addWidget(self.detail)
        self.screen_settings = button('Open screen recording settings', 'link')
        self.screen_settings.hide()
        monitor.addWidget(self.screen_settings, alignment=Qt.AlignmentFlag.AlignLeft)
        root.addLayout(monitor)
        root.addSpacing(12)

        self.toggle = button('Start analysis', 'primary')
        root.addWidget(self.toggle)
        root.addSpacing(12)

        footer = QHBoxLayout()
        footer.setSpacing(4)
        self.settings = button('Board settings', 'link')
        self.settings.setCheckable(True)
        footer.addWidget(self.settings)
        footer.addStretch()
        self.eval_toggle = button('Eval bar', 'switch')
        self.eval_toggle.setCheckable(True)
        self.eval_toggle.setToolTip('Show the floating evaluation bar')
        self.eval_toggle.setAccessibleName('Evaluation bar')
        footer.addWidget(self.eval_toggle)
        root.addLayout(footer)

        self.options = QWidget()
        form = QGridLayout(self.options)
        form.setContentsMargins(0, 16, 0, 0)
        form.setHorizontalSpacing(8)
        form.setVerticalSpacing(8)
        form.setColumnMinimumWidth(0, 88)
        self.orientation = QComboBox()
        for text, data in (('Auto', None), ('White at bottom', False), ('Black at bottom', True)):
            self.orientation.addItem(text, data)
        self.turn = QComboBox()
        for text, data in (('Auto', None), ('White', chess.WHITE), ('Black', chess.BLACK)):
            self.turn.addItem(text, data)
        self.fen = QLineEdit()
        self.fen.setPlaceholderText('Optional full FEN')
        self.fen.setClearButtonEnabled(True)
        self.fen.setToolTip('A full FEN includes whose turn it is, castling rights, and en passant.')
        palette = self.fen.palette()
        palette.setColor(QPalette.ColorRole.PlaceholderText, QColor(MUTED))
        self.fen.setPalette(palette)
        for row, (title, control) in enumerate((('Orientation', self.orientation), ('Side to move', self.turn),
                                                ('Position FEN', self.fen))):
            field = label(title, 'secondary')
            field.setBuddy(control)
            control.setAccessibleName(title)
            form.addWidget(field, row, 0)
            form.addWidget(control, row, 1, 1, 2)
        self.pick = button('Select board area')
        self.clear_area = button('Use auto-detect')
        self.clear_area.setEnabled(False)
        form.addWidget(self.pick, 3, 1)
        form.addWidget(self.clear_area, 3, 2)
        self.options.hide()
        self.settings.toggled.connect(self._show_settings)
        root.addWidget(self.options)
        self.adjustSize()

    def _show_settings(self, visible):
        self.options.setVisible(visible)
        self.settings.setText('Hide board settings' if visible else 'Board settings')
        self.layout().activate()
        self.resize(self.width(), self.sizeHint().height())

    def display(self, state, detail, lines=(), color=STATUS_IDLE):
        self.state.setText(state)
        self.detail.setText(detail)
        self.light.color = color
        self.light.update()
        for index, (notation, score) in enumerate(self.moves):
            mark, rank = self.move_badges[index]
            grade = (lines[index].grade if index < len(lines) else None) or RANK_GRADES[index]
            mark.color = grade.color
            mark.update()
            rank.setText(f'{index + 1}. {grade.label}' if index < len(lines) else ('Best', 'Second', 'Third')[index])
            notation.setText(lines[index].display_notation if index < len(lines) else '—')
            score.setText(lines[index].score if index < len(lines) else '—')

    def closeEvent(self, event):
        self.closing.emit()
        event.accept()


class EvaluationBar(QWidget):
    def __init__(self):
        super().__init__(None, Qt.WindowType.Tool | Qt.WindowType.FramelessWindowHint
                         | Qt.WindowType.WindowStaysOnTopHint | Qt.WindowType.WindowDoesNotAcceptFocus)
        self.setWindowTitle('ChessVision Evaluation')
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        if sys.platform == 'darwin':
            self.setAttribute(Qt.WidgetAttribute.WA_MacAlwaysShowToolWindow)
        self.resize(60, 302)
        self.setCursor(Qt.CursorShape.OpenHandCursor)
        self.setToolTip('Drag to move. Positive scores favor White. M indicates mate.')
        self.score_text = '—'
        self.white_fraction = .5
        self.flipped = False
        self.drag_offset = None

    def set_evaluation(self, text='—', centipawns=None, flipped=False):
        fraction = .5 if centipawns is None else .5 + .5 * tanh(centipawns / 450)
        if (text, fraction, flipped) != (self.score_text, self.white_fraction, self.flipped):
            self.score_text, self.white_fraction, self.flipped = text, fraction, flipped
            self.setAccessibleName(f'Evaluation from White’s perspective: {text}')
            self.update()

    def showEvent(self, event):
        super().showEvent(event)
        self.keep_above_game()

    def keep_above_game(self):
        if self.isVisible() and sys.platform == 'darwin' and QGuiApplication.platformName() == 'cocoa':
            from .mac_capture import present_overlay
            present_overlay(self)

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            self.drag_offset = event.globalPosition().toPoint() - self.pos()
            self.setCursor(Qt.CursorShape.ClosedHandCursor)
            event.accept()
        else:
            super().mousePressEvent(event)

    def mouseMoveEvent(self, event):
        if self.drag_offset is not None:
            self.move(event.globalPosition().toPoint() - self.drag_offset)
            event.accept()

    def mouseReleaseEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            self.drag_offset = None
            self.setCursor(Qt.CursorShape.OpenHandCursor)
            event.accept()

    def paintEvent(self, _):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        width, height = self.width(), self.height()
        meter = QRectF(1, 1, width - 2, height - 2)
        light, dark = QColor('#f2efe5'), QColor('#38383b')
        split = meter.top() + meter.height() * (self.white_fraction if self.flipped else 1 - self.white_fraction)
        outline = QPainterPath()
        outline.addRoundedRect(meter, 10, 10)
        painter.fillPath(outline, light if self.flipped else dark)
        painter.save()
        painter.setClipPath(outline)
        painter.fillRect(QRectF(meter.left(), split, meter.width(), meter.bottom() - split),
                         dark if self.flipped else light)
        painter.restore()
        painter.strokePath(outline, QPen(QColor('#4a4a4f'), 1))

        top, bottom = ('W', 'B') if self.flipped else ('B', 'W')
        for side, y in ((top, 12), (bottom, height - 12)):
            on_white = y < split if self.flipped else y >= split
            painter.setPen(dark if on_white else light)
            painter.drawText(QRectF(0, y - 8, width, 16), Qt.AlignmentFlag.AlignCenter, side)

        score_y = max(33, min(height - 33, split))
        pill = QRectF(6, score_y - 10, width - 12, 20)
        painter.setPen(QPen(QColor('#4a4a4f'), 1))
        painter.setBrush(QColor('#1c1c1f'))
        painter.drawRoundedRect(pill, 6, 6)
        painter.setPen(light)
        painter.drawText(pill, Qt.AlignmentFlag.AlignCenter, self.score_text)


class ArrowOverlay(QWidget):
    def __init__(self):
        super().__init__(None, Qt.WindowType.Tool | Qt.WindowType.FramelessWindowHint
                         | Qt.WindowType.WindowStaysOnTopHint | Qt.WindowType.WindowTransparentForInput
                         | Qt.WindowType.WindowDoesNotAcceptFocus)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        if sys.platform == 'darwin':
            self.setAttribute(Qt.WidgetAttribute.WA_MacAlwaysShowToolWindow)
        self.moves = ()
        self.flipped = False
        self.choices_only = False
        self.colors = ()

    def present(self, geometry, lines, flipped, choices_only=False):
        if not lines:
            self.hide()
            return
        moves = tuple(line.move for line in lines)
        colors = tuple((line.grade or RANK_GRADES[i]).color for i, line in enumerate(lines))
        requires_repaint = (self.moves != moves or self.flipped != flipped
                            or self.choices_only != choices_only or self.colors != colors)
        self.colors = colors
        self.choices_only = choices_only
        self.moves, self.flipped = moves, flipped
        screen = QGuiApplication.screenAt(geometry.center())
        if screen is not None and screen != self.screen():
            self.setScreen(screen)
        if self.geometry() != geometry:
            self.setGeometry(geometry)
            requires_repaint = True
        if not self.isVisible():
            self.show()
        if sys.platform == 'darwin' and QGuiApplication.platformName() == 'cocoa':
            from .mac_capture import present_overlay
            present_overlay(self)
        if requires_repaint:
            self.update()

    def paintEvent(self, _):
        painter = QPainter(self)
        painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_Source)
        painter.fillRect(self.rect(), Qt.GlobalColor.transparent)
        painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceOver)
        if self.choices_only:
            draw_promotion_hints(painter, list(enumerate(self.moves)), self.width(), self.height(), self.flipped, self.colors)
        else:
            draw_moves(painter, self.moves, self.width(), self.height(), self.flipped, self.colors)


class AreaPicker(QWidget):
    selected = Signal(str, object)
    cancelled = Signal()

    def __init__(self, screen):
        super().__init__(None, Qt.WindowType.Tool | Qt.WindowType.FramelessWindowHint
                         | Qt.WindowType.WindowStaysOnTopHint)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setCursor(Qt.CursorShape.CrossCursor)
        self.name = screen_key(screen)
        self.setScreen(screen)
        self.setGeometry(screen.geometry())
        self.start = None
        self.end = None

    def _selection(self):
        if self.start is None:
            return QRect()
        dx, dy = self.end.x() - self.start.x(), self.end.y() - self.start.y()
        side = min(abs(dx), abs(dy))
        x = self.start.x() - side if dx < 0 else self.start.x()
        y = self.start.y() - side if dy < 0 else self.start.y()
        return QRect(x, y, side, side)

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.RightButton:
            self.cancelled.emit()
        elif event.button() == Qt.MouseButton.LeftButton:
            self.start = self.end = event.position().toPoint()
            self.update()

    def mouseMoveEvent(self, event):
        if self.start is not None:
            self.end = event.position().toPoint()
            self.update()

    def mouseReleaseEvent(self, event):
        if self.start is None:
            return
        self.end = event.position().toPoint()
        rect = self._selection().intersected(self.rect())
        if rect.width() >= 100 and rect.isValid():
            self.selected.emit(self.name, (rect.x() / self.width(), rect.y() / self.height(),
                                           rect.width() / self.width()))
        else:
            self.start = None
            self.update()

    def keyPressEvent(self, event):
        if event.key() == Qt.Key.Key_Escape:
            self.cancelled.emit()
        else:
            super().keyPressEvent(event)

    def paintEvent(self, _):
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        painter.fillRect(self.rect(), QColor(12, 12, 14, 96))
        rect = self._selection()
        if not rect.isNull():
            painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_Clear)
            painter.fillRect(rect, Qt.GlobalColor.transparent)
            painter.setCompositionMode(QPainter.CompositionMode.CompositionMode_SourceOver)
            painter.setPen(QPen(QColor(BRASS), 2))
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.drawRect(rect.adjusted(1, 1, -1, -1))
        text = 'Drag across the board’s outer corners    Esc to cancel'
        font = painter.font()
        font.setPixelSize(13)
        painter.setFont(font)
        width = min(painter.fontMetrics().horizontalAdvance(text) + 40, self.width() - 40)
        message = QRectF(20, 20, width, 40)
        painter.setPen(QPen(QColor('#333337'), 1))
        painter.setBrush(QColor('#1c1c1f'))
        painter.drawRoundedRect(message, 10, 10)
        painter.setPen(QColor(INK))
        painter.drawText(message, Qt.AlignmentFlag.AlignCenter, text)
