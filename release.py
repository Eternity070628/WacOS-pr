import pathlib as p, os, subprocess as sp, time, shutil, sys
root=p.Path(os.environ['RUNNER_TEMP'])/'periodic'
root.mkdir()
data=root/'data'
data.mkdir()
(data/'qa1504.txt').write_text('probe')
target=root/'source'
sp.run([str(p.Path('writer.exe').resolve()),str(target),str(data)],check=True)
import ctypes as c, zipfile
from ctypes import wintypes as w
with zipfile.ZipFile('finder-package.zip') as z:
    found=[f for f in z.namelist() if p.PurePosixPath(f.replace('\\','/')).name.lower()=='wacosfinder.exe']
    print('Finder binary',found)
    assert len(found)==1
    exe=root/'WacOSFinder.exe'
    exe.write_bytes(z.read(found[0]))
user=c.windll.user32
def windows(proc):
    result=[]
    @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
    def visit(hwnd,param):
        pid=w.DWORD()
        user.GetWindowThreadProcessId(hwnd,c.byref(pid))
        if pid.value==proc.pid:
            cl=c.create_unicode_buffer(80)
            user.GetClassNameW(hwnd,cl,80)
            if cl.value in ('ArquivosJanela','#32770'):
                result.append((cl.value, bool(user.IsWindowVisible(hwnd)),bool(user.IsHungAppWindow(hwnd))))
        return True
    user.EnumWindows(visit,0)
    return result
assert exe.is_file()
cases={}
for name,args in [('idle',['--new-instance',str(data)]),('reserve',['--reserva']),('clean',['--new-instance',str(data)]),('search',['--new-instance','--buscar','qa1504',str(data)])]:
    wd=root/name
    d=wd/'Shell'
    d.mkdir(parents=True)
    if name!='clean':
        for suffix in ('','.vivo'):
            shutil.copyfile(str(target)+suffix,d/('indice.db'+suffix))
    (d/'ajustes.txt').write_text('liquid_glass=1\ngolden_gate=0\nleopard=0\nsystem1=0\n')
    env=dict(os.environ,APPDATA=str(wd),RUST_BACKTRACE='1')
    with (wd/'trace.log').open('wb') as out:
        proc=sp.Popen([str(exe),*args],cwd=wd,env=env,stdout=out,stderr=out)
    cases[name]=(proc,d)
start=time.monotonic()
bad=False
for sec in [10,60,115,125,180,238,246,270]:
    time.sleep(max(0,sec-(time.monotonic()-start)))
    for name,(proc,d) in cases.items():
        if name!='clean' and sec in (60,125,180,246):
            (d/'indice.db.vivo').touch()
        if name!='clean' and sec in (115,238):
            shutil.copyfile(target,d/'indice.db.novo')
            os.replace(d/'indice.db.novo',d/'indice.db')
        wins=windows(proc)
        print(name,sec,'exit',proc.poll(),'windows',wins,flush=True)
        if proc.poll()!=None or not any(t[0]=='ArquivosJanela' and not t[2] for t in wins):bad=True
    if all(proc.poll()!=None for proc,d in cases.values()):break
for name,(proc,d) in cases.items():
    if proc.poll()==None:proc.terminate()
    print(name,(d.parent/'trace.log').read_text(errors='replace')[-400:])
sys.exit(int(bad))