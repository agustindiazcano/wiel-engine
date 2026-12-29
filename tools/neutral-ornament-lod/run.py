import pathlib,subprocess,sys,time,resource,json
P=pathlib.Path(__file__).resolve().parent;O=P/'results';args=sys.argv[1:]
if not args or not all(x.replace('-','').isalnum() and len(x)<80 for x in args): raise ValueError('invalid label or mode')
tag='-'.join(args)
t=time.perf_counter()
with open(O/(tag+'.log'),'w') as f:
 p=subprocess.run(['blender','-b','-t','2','--factory-startup','--disable-autoexec','--python-exit-code','25','--python',str(P/'render.py'),'--']+args,stdout=f,stderr=subprocess.STDOUT)
report={'args':args,'status':p.returncode,'seconds':time.perf_counter()-t,'peak_rss_kib':resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss}
(O/(tag+'-process.json')).write_text(json.dumps(report,indent=2));print(report,flush=True);raise SystemExit(p.returncode)
