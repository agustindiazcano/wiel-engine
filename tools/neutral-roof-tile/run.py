import subprocess,sys,resource,time,json,pathlib
P=pathlib.Path(__file__).resolve().parent
argv=sys.argv[1:];tag='-'.join(argv)
with open(P/(tag+'.log'),'w') as f:
 t=time.perf_counter();p=subprocess.run(['blender','-b','-t','2','--factory-startup','--python-exit-code','25','--python',str(P/'roof.py'),'--']+argv,stdout=f,stderr=subprocess.STDOUT)
 report={'args':argv,'status':p.returncode,'elapsed_s':time.perf_counter()-t,'peak_rss_kib':resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss}
 (P/(tag+'-process.json')).write_text(json.dumps(report,indent=2));print(report)
 if p.returncode:raise SystemExit(p.returncode)
