#!/usr/bin/env python3
"""Run the generated-media WebRTC loopback lab on localhost. No external traffic."""
import functools, http.server, json, os, shutil, threading
from pathlib import Path
from playwright.sync_api import sync_playwright

root=Path(__file__).resolve().parents[1]/'web-receiver'/'lab'
handler=functools.partial(http.server.SimpleHTTPRequestHandler,directory=str(root))
with http.server.ThreadingHTTPServer(('127.0.0.1',0),handler) as server:
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    try:
        with sync_playwright() as p:
            executable=os.environ.get('CHROMIUM') or shutil.which('chromium')
            args=['--no-sandbox'] if hasattr(os,'geteuid') and os.geteuid()==0 else []
            browser=p.chromium.launch(executable_path=executable,headless=True,args=args)
            try:
                page=browser.new_page()
                page.goto(f'http://127.0.0.1:{server.server_port}/')
                page.click('#start');page.wait_for_function('window.labResult !== null && window.labResult !== undefined',timeout=20000)
                result=page.evaluate('window.labResult');print(json.dumps(result,indent=2));assert result['ok'],result
                page.click('#stop')
            finally: browser.close()
    finally: server.shutdown();thread.join()
