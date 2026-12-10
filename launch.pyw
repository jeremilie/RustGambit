"""Start the app from the portable package and report startup errors."""
import ctypes
import logging
import os
from pathlib import Path
import sys

if __name__ == '__main__':
    home = Path(os.environ.get('LOCALAPPDATA') or Path.home()) / 'ChessVision'
    log = home / 'chessvision.log'
    try:
        home.mkdir(parents=True, exist_ok=True)
        logging.basicConfig(filename=log, encoding='utf-8', level=logging.ERROR)
    except OSError:
        log = None
    try:
        if sys.platform == 'win32':
            ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID('ChessVision.Desktop')
        from chessvision.app import main
        sys.exit(main())
    except Exception as error:
        logging.exception('ChessVision could not start')
        message = f'ChessVision could not start.\n\n{error}'
        if log:
            message += f'\n\nLog: {log}'
        if sys.platform == 'win32':
            ctypes.windll.user32.MessageBoxW(None, message, 'ChessVision', 0x10)
        raise
