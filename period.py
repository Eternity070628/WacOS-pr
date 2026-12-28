import pathlib as p, os, subprocess as sp, time, shutil, sys
root=p.Path(os.environ['RUNNER_TEMP'])/'periodic'
root.mkdir()
data=root/'data'
data.mkdir()
(data/'qa1504.txt').write_text('probe')
target=root/'source'
sp.run([str(p.Path('writer.exe').resolve()),str(target),str(data)],check=True)
exe=p.Path('target/release/WacOSFinder.exe').resolve()
assert exe.is_file()
cases={}
for name,args in [('idle',['--new-instance',str(data)]),('reserve',['--reserva']),('clean',['--new-instance',str(data)]),('search',['--new-instance','--buscar','qa1504',str(data)])]:
    wd=root/name
    d=wd/'Shell'
    d.mkdir(parents=True)
    if name!='clean':
        for suffix in ('','.vivo'):
            shutil.copyfile(str(target)+suffix,d/('indice.db'+suffix))
    env=dict(os.environ,APPDATA=str(wd),RUST_BACKTRACE='1')
    with (wd/'trace.log').open('wb') as out:
        proc=sp.Popen([str(exe),*args],cwd=wd,env=env,stdout=out,stderr=out)
    cases[name]=(proc,d)
start=time.monotonic()
for sec in [8,60,115,123,180,238,249,266]:
    time.sleep(max(0,sec-(time.monotonic()-start)))
    for name,(proc,d) in cases.items():
        if name!='clean' and sec in (60,123,180,249):
            (d/'indice.db.vivo').touch()
        if name!='clean' and sec in (115,238):
            shutil.copyfile(target,d/'indice.db.novo')
            os.replace(d/'indice.db.novo',d/'indice.db')
        trace=(d.parent/'trace.log').read_text(errors='replace')
        print(name,sec,'rc',proc.poll(),'reads',trace.count('QA_READ'),'timers',trace.count('QA_TICK'),'started','QA_READY' in trace,'panic','panicked' in trace,flush=True)
    if all(proc.poll()!=None for proc,d in cases.values()):break
bad=False
for name,(proc,d) in cases.items():
    trace=(d.parent/'trace.log').read_text(errors='replace')
    print(name,'trace',trace[:600],trace[-280:])
    if proc.poll()!=None or 'QA_READY' not in trace or trace.count('QA_TICK')<100 or (name=='search' and 'QA_READ' not in trace):bad=True
    if proc.poll()==None:proc.terminate()
sys.exit(int(bad))