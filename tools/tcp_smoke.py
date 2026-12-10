#!/usr/bin/env python3
"""Two independent loopback CLI processes, synthetic media only, temp data removed."""
import json, pathlib, queue, subprocess, sys, tempfile, threading
root=pathlib.Path(__file__).resolve().parents[1]
ref=root/'reference/tcp-v0.1/ncast.py'
with tempfile.TemporaryDirectory() as td:
    tmp=pathlib.Path(td);out=tmp/'cast.ts'
    rx=subprocess.Popen([sys.executable,str(ref),'--home',str(tmp/'rx'),'receive','--bind','127.0.0.1','--port','0','--pair','--out',str(out),'--accept-all'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
    q=queue.Queue()
    def read():
        for line in rx.stdout:
            if line.startswith('ncast://'): q.put(line.strip());return
    thread=threading.Thread(target=read,daemon=True);thread.start()
    try:
        token=q.get(timeout=10)
        base=[sys.executable,str(ref),'--home',str(tmp/'tx'),'send']
        media=['--source','test','--width','640','--height','360','--fps','30','--duration','1']
        # Token is ephemeral and only present in the test child arguments on loopback.
        subprocess.run(base+["--token",token]+media,check=True,timeout=20,capture_output=True)
        def probe():
            # Sender exits just before receiver finishes writing; poll for full frame count.
            import time
            for _ in range(30):
                p=subprocess.run(['ffprobe','-v','error','-select_streams','v:0','-count_frames','-show_entries','stream=codec_name,width,height,nb_read_frames','-of','json',str(out)],capture_output=True,text=True,timeout=5)
                if p.returncode==0:
                    streams=json.loads(p.stdout).get('streams',[])
                    if streams and streams[0].get('nb_read_frames')=='30': return streams[0]
                time.sleep(.1)
            raise AssertionError('Expected 30 decoded frames')
        first=probe();assert first['codec_name']=='h264' and first['width']==640 and first['height']==360
        peer=next(iter(json.loads((tmp/'tx'/'peers.json').read_text())))
        out.unlink() # prove reconnect created a new file, rather than reading the first one
        subprocess.run(base+['--peer',peer]+media,check=True,timeout=20,capture_output=True)
        second=probe();assert second==first
        print(json.dumps({'pair':first,'reconnect':second},indent=2))
    finally:
        rx.terminate()
        try:rx.wait(timeout=5)
        except subprocess.TimeoutExpired:rx.kill();rx.wait()
        rx.stdout.close()
